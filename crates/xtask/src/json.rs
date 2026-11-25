//! `xtask` 内部専用の最小 JSON パーサ。
//!
//! 読む入力は 2 種類ある（呼び出し元を `grep 'crate::json'` で確認）。
//!
//! - 自プロセスの周辺が生成する整形式 JSON: `cargo metadata --format-version 1` の出力
//!   （`check_deps`・`check_dep_versions`・`check_version_bump`・`wasm_node_smoke`。
//!   `list_build_scripts` は `check_deps` の結果の [`Json`] を使う）、`bench_ssr`・`bench_state_update` の
//!   自身の出力（baseline ファイル）、`check_vercel_output` が検査するビルド成果物の設定 JSON。
//! - 外部由来の入力: `check_ruleset_sync` が読む GitHub REST API の応答、`check_version_bump` が
//!   読む crates.io sparse index の行、`check_release_index` が検証する crates.io sparse index の応答
//!   （イシュー #3959。公開してよいか（既公開でないか）の判定を支えるため、[`parse_strict`] を使う）。
//!
//! パース結果は [`Json`] の木として返る。
//!
//! 外部依存ゼロ（`coding-rust.md` / `xtask/Cargo.toml` 参照）の制約下で `serde_json` を使わずに
//! これらを解析するための代替実装であり、汎用 JSON 実装ではない（コメント・仕様は最小限）。
//!
//! # 寛容モードと厳密モード
//!
//! - [`parse`]（寛容）: 厳密化（イシュー #3959）より前から存在する全呼び出し元が使う。受理範囲は
//!   厳密化前と同一で、整数部の先頭ゼロ（`01`）、`\u` の 4 桁に含まれる 16 進数字以外（`\u+041`）、
//!   高位サロゲートと低位サロゲートの間に他の文字やエスケープを挟む組み合わせも受理する。
//!   `check_version_bump::extract_versions` のように解析できない行を黙って捨てる呼び出し元の
//!   挙動（どの行が一覧に残るか）を変えないため、あえて緩いまま保つ。
//! - [`parse_strict`]（厳密）: `check_release_index` だけが使う。crates.io の sparse index の各行の検証が
//!   公開可否の判定を支えるため、数値は整数部の先頭ゼロ（`01`・`-01`）を拒否し、`\uXXXX` は 4 桁すべてが
//!   ASCII 16 進数字、高位サロゲートは直後が `\u` の低位サロゲートでなければ拒否する。
//!
//! 両モード共通で、空白は JSON 空白（空白・タブ・LF・CR）だけ、`NaN`・`Infinity`・末尾カンマ・
//! コメント・制御文字を含む文字列・重複キーは拒否する。
//!
//! # パニックしない
//!
//! 不正な入力（途中切断・不正エスケープ・数値形式不正・深すぎるネスト）は
//! すべて [`JsonError`] として返し、`unwrap()` / `panic!` は使わない。
//! `cargo metadata` の出力は外部プロセスの出力、API・index の応答は外部ネットワークの入力であり、
//! 信頼しきらない（security.md: A08 データ整合性）。

use std::collections::HashSet;
use std::fmt;

/// パース済み JSON 値。
///
/// 上記の利用者が必要とする型のみを表現する（top-level はオブジェクトまたは配列を想定）。
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    /// 数値と元の字句。[`parse_strict`] だけが数値をこの形で返す（[`parse`] は常に [`Json::Number`]）。
    ///
    /// f64 へ変換すると `2`・`2.0`・`2e0` が区別できなくなるため、整数表記そのものを要求する検証
    /// （`check_release_index` の `v` が `u32` であること）のために元の字句を保持する。
    /// 厳密版の木を読む側は [`Json::as_f64`] で値を、[`Json::is_plain_unsigned_integer`] で表記を調べる。
    NumberLiteral {
        value: f64,
        text: String,
    },
    String(String),
    Array(Vec<Json>),
    /// キー順序を保持する（`cargo metadata` の出力順に依存する処理はしないが、
    /// デバッグ時の再現性のため Vec で保持し HashMap は使わない）。
    Object(Vec<(String, Json)>),
}

impl Json {
    /// オブジェクトからキーを引く。オブジェクトでない場合・キーが存在しない場合は `None`。
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(items) => Some(items.as_slice()),
            _ => None,
        }
    }

    /// `check_ruleset_sync`（イシュー #2325）が GitHub REST API の
    /// `rules/branches/{branch}` レスポンス（`parameters.required_status_checks[].integration_id`）を
    /// 読むために追加した数値アクセサ。数値以外は `None`。
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Number(n) => Some(*n),
            Json::NumberLiteral { value, .. } => Some(*value),
            _ => None,
        }
    }

    /// 数値の元の字句が符号なしの 10 進整数表記（`0`、または先頭ゼロなしの数字列。`-`・`.`・指数部を含まない）か。
    ///
    /// 元の字句を持つ [`Json::NumberLiteral`]（[`parse_strict`] の結果）だけが真になり得る。
    /// 字句を持たない [`Json::Number`] は表記を判定できないため偽（fail-closed）。
    pub fn is_plain_unsigned_integer(&self) -> bool {
        match self {
            Json::NumberLiteral { text, .. } => {
                !text.is_empty()
                    && text.bytes().all(|b| b.is_ascii_digit())
                    && (text == "0" || !text.starts_with('0'))
            }
            _ => false,
        }
    }

    /// 同上。`parameters.strict_required_status_checks_policy` の読み取りに使う。
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }
}

/// パース失敗時のエラー。位置（バイトオフセット）と理由のみを保持する。
///
/// 機微情報の露出防止（security.md）のため、入力全体の再掲や環境変数等は含めない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonError {
    pub offset: usize,
    pub message: String,
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "JSON parse error at byte {}: {}",
            self.offset, self.message
        )
    }
}

impl std::error::Error for JsonError {}

/// 再帰下降パーサの最大ネスト深さ。
///
/// スタックオーバーフロー（DoS）を防ぐための防御的上限であり、
/// `cargo metadata` の実出力（数十段程度）を十分に超える値を設定する。
const MAX_DEPTH: usize = 128;

/// `input` を寛容モードで JSON としてパースする。
///
/// 厳密化（#3959）より前から存在する全呼び出し元（`cargo metadata` の出力・API の応答・自身の出力ファイル・
/// `check_version_bump` の index 行）の解析元。受理範囲は厳密化前と同一で、整数部の先頭ゼロ（`01`）、
/// `\u` の 4 桁に含まれる 16 進数字以外（`\u+041`）、高位サロゲートと低位サロゲートの間に他の文字や
/// エスケープを挟む組み合わせも受理する。先頭・末尾の JSON 空白は許容し、末尾に余分なトークンがある場合は
/// エラーとする。RFC 8259 に厳密な解析が必要な呼び出し元は [`parse_strict`] を使う。
pub fn parse(input: &str) -> Result<Json, JsonError> {
    parse_with(input, false)
}

/// `input` を RFC 8259 に厳密な文法で JSON としてパースする。
///
/// `check_release_index` の行の解析だけが使う。[`parse`] に加えて次を拒否する。
/// 整数部の先頭ゼロ（`01`・`-01`）、`\u` の 4 桁のうち ASCII 16 進数字以外を含むもの（`\u+041`）、
/// 直後が `\u` の低位サロゲートでない高位サロゲート。
pub fn parse_strict(input: &str) -> Result<Json, JsonError> {
    parse_with(input, true)
}

fn parse_with(input: &str, strict: bool) -> Result<Json, JsonError> {
    let bytes = input.as_bytes();
    let mut pos = 0usize;
    skip_whitespace(bytes, &mut pos);
    let value = parse_value(bytes, &mut pos, 0, strict)?;
    skip_whitespace(bytes, &mut pos);
    if pos != bytes.len() {
        return Err(JsonError {
            offset: pos,
            message: "trailing data after JSON value".to_string(),
        });
    }
    Ok(value)
}

fn skip_whitespace(bytes: &[u8], pos: &mut usize) {
    while *pos < bytes.len() && matches!(bytes[*pos], b' ' | b'\t' | b'\n' | b'\r') {
        *pos += 1;
    }
}

fn peek(bytes: &[u8], pos: usize) -> Result<u8, JsonError> {
    bytes.get(pos).copied().ok_or(JsonError {
        offset: pos,
        message: "unexpected end of input".to_string(),
    })
}

fn parse_value(
    bytes: &[u8],
    pos: &mut usize,
    depth: usize,
    strict: bool,
) -> Result<Json, JsonError> {
    if depth > MAX_DEPTH {
        return Err(JsonError {
            offset: *pos,
            message: "nesting too deep".to_string(),
        });
    }
    skip_whitespace(bytes, pos);
    let c = peek(bytes, *pos)?;
    match c {
        b'{' => parse_object(bytes, pos, depth, strict),
        b'[' => parse_array(bytes, pos, depth, strict),
        b'"' => parse_string(bytes, pos, strict).map(Json::String),
        b't' => parse_literal(bytes, pos, "true", Json::Bool(true)),
        b'f' => parse_literal(bytes, pos, "false", Json::Bool(false)),
        b'n' => parse_literal(bytes, pos, "null", Json::Null),
        b'-' | b'0'..=b'9' => parse_number(bytes, pos, strict),
        _ => Err(JsonError {
            offset: *pos,
            message: format!("unexpected byte 0x{c:02x}"),
        }),
    }
}

fn parse_literal(bytes: &[u8], pos: &mut usize, lit: &str, value: Json) -> Result<Json, JsonError> {
    let end = *pos + lit.len();
    if end > bytes.len() || &bytes[*pos..end] != lit.as_bytes() {
        return Err(JsonError {
            offset: *pos,
            message: format!("expected literal `{lit}`"),
        });
    }
    *pos = end;
    Ok(value)
}

fn parse_object(
    bytes: &[u8],
    pos: &mut usize,
    depth: usize,
    strict: bool,
) -> Result<Json, JsonError> {
    // '{' を消費
    *pos += 1;
    let mut entries = Vec::new();
    // 重複キーの検出用（キー数 n に対して償却 O(n)。線形走査だと数十万キーの 1 行で二乗の時間がかかる）。
    let mut seen: HashSet<String> = HashSet::new();
    skip_whitespace(bytes, pos);
    if peek(bytes, *pos)? == b'}' {
        *pos += 1;
        return Ok(Json::Object(entries));
    }
    loop {
        skip_whitespace(bytes, pos);
        if peek(bytes, *pos)? != b'"' {
            return Err(JsonError {
                offset: *pos,
                message: "expected string key".to_string(),
            });
        }
        let key = parse_string(bytes, pos, strict)?;
        skip_whitespace(bytes, pos);
        if peek(bytes, *pos)? != b':' {
            return Err(JsonError {
                offset: *pos,
                message: "expected `:` after object key".to_string(),
            });
        }
        *pos += 1;
        let value = parse_value(bytes, pos, depth + 1, strict)?;
        // PR #3322 レビュー指摘（Codex P1）への対処: RFC 8259 は重複キーの
        // 扱いを未規定のまま許容しているが、`Json::get` は最初の一致キーを
        // 返す実装のため、重複キーを黙って許すと「後勝ち」を期待する読み手
        // （人間・他ツール）と「先勝ち」で読む本パーサとで解釈が食い違う。
        // `check_vercel_output::read_config_json` はこの食い違いを悪用され
        // ると、有効な `routes` の後ろに不正な `routes` を追記しても
        // 最初の値だけを検証して PASS してしまう（本パーサ利用箇所すべてに
        // 影響する構造的な問題のため、`json` モジュール側で fail-closed に
        // 拒否する）。
        if !seen.insert(key.clone()) {
            return Err(JsonError {
                offset: *pos,
                message: format!("duplicate object key `{key}`"),
            });
        }
        entries.push((key, value));
        skip_whitespace(bytes, pos);
        match peek(bytes, *pos)? {
            b',' => {
                *pos += 1;
            }
            b'}' => {
                *pos += 1;
                break;
            }
            _ => {
                return Err(JsonError {
                    offset: *pos,
                    message: "expected `,` or `}` in object".to_string(),
                })
            }
        }
    }
    Ok(Json::Object(entries))
}

fn parse_array(
    bytes: &[u8],
    pos: &mut usize,
    depth: usize,
    strict: bool,
) -> Result<Json, JsonError> {
    // '[' を消費
    *pos += 1;
    let mut items = Vec::new();
    skip_whitespace(bytes, pos);
    if peek(bytes, *pos)? == b']' {
        *pos += 1;
        return Ok(Json::Array(items));
    }
    loop {
        let value = parse_value(bytes, pos, depth + 1, strict)?;
        items.push(value);
        skip_whitespace(bytes, pos);
        match peek(bytes, *pos)? {
            b',' => {
                *pos += 1;
            }
            b']' => {
                *pos += 1;
                break;
            }
            _ => {
                return Err(JsonError {
                    offset: *pos,
                    message: "expected `,` or `]` in array".to_string(),
                })
            }
        }
    }
    Ok(Json::Array(items))
}

fn parse_string(bytes: &[u8], pos: &mut usize, strict: bool) -> Result<String, JsonError> {
    // '"' を消費
    *pos += 1;
    let mut out = String::new();
    // 寛容モード専用: サロゲートペアを組み立てるための保留領域（厳密化前の挙動）。
    let mut pending_high_surrogate: Option<u16> = None;
    loop {
        let c = peek(bytes, *pos)?;
        match c {
            b'"' => {
                *pos += 1;
                if pending_high_surrogate.is_some() {
                    return Err(JsonError {
                        offset: *pos,
                        message: "unpaired UTF-16 surrogate".to_string(),
                    });
                }
                return Ok(out);
            }
            b'\\' => {
                *pos += 1;
                let esc = peek(bytes, *pos)?;
                match esc {
                    b'"' => {
                        out.push('"');
                        *pos += 1;
                    }
                    b'\\' => {
                        out.push('\\');
                        *pos += 1;
                    }
                    b'/' => {
                        out.push('/');
                        *pos += 1;
                    }
                    b'b' => {
                        out.push('\u{0008}');
                        *pos += 1;
                    }
                    b'f' => {
                        out.push('\u{000C}');
                        *pos += 1;
                    }
                    b'n' => {
                        out.push('\n');
                        *pos += 1;
                    }
                    b'r' => {
                        out.push('\r');
                        *pos += 1;
                    }
                    b't' => {
                        out.push('\t');
                        *pos += 1;
                    }
                    b'u' => {
                        *pos += 1;
                        let unit = parse_hex4(bytes, pos, strict)?;
                        if !strict {
                            if let Some(high) = pending_high_surrogate.take() {
                                if (0xDC00..=0xDFFF).contains(&unit) {
                                    let c = 0x10000
                                        + (u32::from(high) - 0xD800) * 0x400
                                        + (u32::from(unit) - 0xDC00);
                                    match char::from_u32(c) {
                                        Some(ch) => out.push(ch),
                                        None => {
                                            return Err(JsonError {
                                                offset: *pos,
                                                message: "invalid surrogate pair".to_string(),
                                            })
                                        }
                                    }
                                } else {
                                    return Err(JsonError {
                                        offset: *pos,
                                        message: "expected low surrogate".to_string(),
                                    });
                                }
                                continue;
                            } else if (0xD800..=0xDBFF).contains(&unit) {
                                pending_high_surrogate = Some(unit);
                                continue;
                            }
                        }
                        if (0xD800..=0xDBFF).contains(&unit) {
                            // 高位サロゲートは直後に `\uXXXX` の低位サロゲートが続く場合だけ受理する
                            // （通常文字・他のエスケープを挟んだ組み合わせは RFC 8259 §7 の
                            // 「surrogate pair」ではないため拒否する）。
                            if bytes.get(*pos) != Some(&b'\\') || bytes.get(*pos + 1) != Some(&b'u')
                            {
                                return Err(JsonError {
                                    offset: *pos,
                                    message: "unpaired UTF-16 surrogate".to_string(),
                                });
                            }
                            *pos += 2;
                            let low = parse_hex4(bytes, pos, strict)?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err(JsonError {
                                    offset: *pos,
                                    message: "expected low surrogate".to_string(),
                                });
                            }
                            let c = 0x10000
                                + (u32::from(unit) - 0xD800) * 0x400
                                + (u32::from(low) - 0xDC00);
                            match char::from_u32(c) {
                                Some(ch) => out.push(ch),
                                None => {
                                    return Err(JsonError {
                                        offset: *pos,
                                        message: "invalid surrogate pair".to_string(),
                                    })
                                }
                            }
                        } else if (0xDC00..=0xDFFF).contains(&unit) {
                            return Err(JsonError {
                                offset: *pos,
                                message: "unexpected low surrogate".to_string(),
                            });
                        } else {
                            match char::from_u32(u32::from(unit)) {
                                Some(ch) => out.push(ch),
                                None => {
                                    return Err(JsonError {
                                        offset: *pos,
                                        message: "invalid \\u escape".to_string(),
                                    })
                                }
                            }
                        }
                    }
                    other => {
                        return Err(JsonError {
                            offset: *pos,
                            message: format!("invalid escape `\\{}`", other as char),
                        })
                    }
                }
            }
            0x00..=0x1F => {
                return Err(JsonError {
                    offset: *pos,
                    message: "unescaped control character in string".to_string(),
                })
            }
            _ => {
                // UTF-8 の非 ASCII 先頭バイトも含め、バイト列としてそのまま読み進め、
                // 文字境界で String へ復元する。
                let start = *pos;
                let width = utf8_len(c);
                let end = start + width;
                if end > bytes.len() {
                    return Err(JsonError {
                        offset: start,
                        message: "invalid UTF-8 sequence".to_string(),
                    });
                }
                let s = std::str::from_utf8(&bytes[start..end]).map_err(|_| JsonError {
                    offset: start,
                    message: "invalid UTF-8 sequence".to_string(),
                })?;
                out.push_str(s);
                *pos = end;
            }
        }
    }
}

fn utf8_len(first_byte: u8) -> usize {
    if first_byte & 0x80 == 0 {
        1
    } else if first_byte & 0xE0 == 0xC0 {
        2
    } else if first_byte & 0xF0 == 0xE0 {
        3
    } else {
        4
    }
}

fn parse_hex4(bytes: &[u8], pos: &mut usize, strict: bool) -> Result<u16, JsonError> {
    if *pos + 4 > bytes.len() {
        return Err(JsonError {
            offset: *pos,
            message: "truncated \\u escape".to_string(),
        });
    }
    // 厳密モードでは、`u16::from_str_radix` が先頭の `+` を受理することを塞ぐため、4 桁すべてが
    // ASCII 16 進数字であることを先に確認する（RFC 8259 §7 の `4HEXDIG`）。寛容モードは従来どおり。
    let digits = &bytes[*pos..*pos + 4];
    if strict && !digits.iter().all(u8::is_ascii_hexdigit) {
        return Err(JsonError {
            offset: *pos,
            message: "invalid \\u escape hex digits".to_string(),
        });
    }
    let s = std::str::from_utf8(digits).map_err(|_| JsonError {
        offset: *pos,
        message: "invalid \\u escape".to_string(),
    })?;
    let value = u16::from_str_radix(s, 16).map_err(|_| JsonError {
        offset: *pos,
        message: "invalid \\u escape hex digits".to_string(),
    })?;
    *pos += 4;
    Ok(value)
}

fn parse_number(bytes: &[u8], pos: &mut usize, strict: bool) -> Result<Json, JsonError> {
    let start = *pos;
    if peek(bytes, *pos)? == b'-' {
        *pos += 1;
    }
    let int_start = *pos;
    if strict && *pos < bytes.len() && bytes[*pos] == b'0' {
        // RFC 8259 §6: 整数部は `0` か、`0` 以外で始まる数字列。`01`・`-01` は拒否する。
        *pos += 1;
        if *pos < bytes.len() && bytes[*pos].is_ascii_digit() {
            return Err(JsonError {
                offset: *pos,
                message: "invalid number: leading zero".to_string(),
            });
        }
    } else {
        while *pos < bytes.len() && bytes[*pos].is_ascii_digit() {
            *pos += 1;
        }
    }
    if *pos == int_start {
        return Err(JsonError {
            offset: *pos,
            message: "invalid number: missing digits".to_string(),
        });
    }
    if *pos < bytes.len() && bytes[*pos] == b'.' {
        *pos += 1;
        let frac_start = *pos;
        while *pos < bytes.len() && bytes[*pos].is_ascii_digit() {
            *pos += 1;
        }
        if *pos == frac_start {
            return Err(JsonError {
                offset: *pos,
                message: "invalid number: missing fraction digits".to_string(),
            });
        }
    }
    if *pos < bytes.len() && matches!(bytes[*pos], b'e' | b'E') {
        *pos += 1;
        if *pos < bytes.len() && matches!(bytes[*pos], b'+' | b'-') {
            *pos += 1;
        }
        let exp_start = *pos;
        while *pos < bytes.len() && bytes[*pos].is_ascii_digit() {
            *pos += 1;
        }
        if *pos == exp_start {
            return Err(JsonError {
                offset: *pos,
                message: "invalid number: missing exponent digits".to_string(),
            });
        }
    }
    let s = std::str::from_utf8(&bytes[start..*pos]).map_err(|_| JsonError {
        offset: start,
        message: "invalid number encoding".to_string(),
    })?;
    let n: f64 = s.parse().map_err(|_| JsonError {
        offset: start,
        message: "invalid number literal".to_string(),
    })?;
    if strict {
        return Ok(Json::NumberLiteral {
            value: n,
            text: s.to_string(),
        });
    }
    Ok(Json::Number(n))
}

/// テスト専用: 深いネストの入力を生成する（`MAX_DEPTH` 超過の検証用）。
#[cfg(test)]
fn nested_arrays(depth: usize) -> String {
    let mut s = "[".repeat(depth);
    s.push_str(&"]".repeat(depth));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_primitives() {
        assert_eq!(parse("null").unwrap(), Json::Null);
        assert_eq!(parse("true").unwrap(), Json::Bool(true));
        assert_eq!(parse("false").unwrap(), Json::Bool(false));
        assert_eq!(parse("123").unwrap(), Json::Number(123.0));
        assert_eq!(parse("-1.5e2").unwrap(), Json::Number(-150.0));
        assert_eq!(
            parse("\"hello\"").unwrap(),
            Json::String("hello".to_string())
        );
    }

    #[test]
    fn parses_escapes_and_unicode() {
        assert_eq!(
            parse(r#""a\"b\\c\/d\n\t""#).unwrap(),
            Json::String("a\"b\\c/d\n\t".to_string())
        );
        // 日本語（マルチバイト UTF-8）がそのまま復元されること
        assert_eq!(parse("\"依存\"").unwrap(), Json::String("依存".to_string()));
        // \uXXXX エスケープ
        assert_eq!(parse(r#""é""#).unwrap(), Json::String("é".to_string()));
        // サロゲートペア（絵文字等の非 BMP 文字）
        assert_eq!(parse(r#""😀""#).unwrap(), Json::String("😀".to_string()));
    }

    #[test]
    fn parses_array_and_object() {
        let v = parse(r#"{"a": [1, 2, 3], "b": {"c": null}}"#).unwrap();
        assert_eq!(
            v.get("a").unwrap().as_array().unwrap(),
            &[Json::Number(1.0), Json::Number(2.0), Json::Number(3.0)]
        );
        assert_eq!(v.get("b").unwrap().get("c").unwrap(), &Json::Null);
    }

    #[test]
    fn rejects_truncated_input() {
        assert!(parse(r#"{"a": "#).is_err());
        assert!(parse(r#""unterminated"#).is_err());
        assert!(parse("[1, 2").is_err());
    }

    #[test]
    fn rejects_invalid_escape() {
        assert!(parse(r#""\x41""#).is_err());
        assert!(parse(r#""\u12""#).is_err());
    }

    #[test]
    fn rejects_too_deep_nesting() {
        let input = nested_arrays(MAX_DEPTH + 10);
        assert!(parse(&input).is_err());
    }

    #[test]
    fn rejects_trailing_data() {
        assert!(parse("null null").is_err());
    }

    /// PR #3322 レビュー指摘（Codex P1）の回帰テスト:
    /// `check_vercel_output::read_config_json` は `Json::get` が最初の
    /// 一致キーを返すことを前提に検証している。重複キーを許すと
    /// 「有効な値の後に不正な値」を追記しても最初の値だけが検証され
    /// PASS してしまうため、パーサ側で拒否する。
    #[test]
    fn rejects_duplicate_object_keys() {
        assert!(parse(r#"{"a": 1, "a": 2}"#).is_err());
        // ネストしたオブジェクト内の重複キーも拒否する。
        assert!(parse(r#"{"a": {"b": 1, "b": 2}}"#).is_err());
        // 異なるキーは引き続き許容する。
        assert!(parse(r#"{"a": 1, "b": 2}"#).is_ok());
    }

    /// RFC 8259 §6: 整数部の先頭ゼロ（`01`・`-01`・`00`）は拒否し、`0`・`-0`・`0.5`・`0e1` は受理する。
    #[test]
    fn strict_rejects_leading_zero_numbers() {
        for bad in ["01", "-01", "00", "01.5", "[01]", r#"{"a":007}"#, "-00"] {
            assert!(parse_strict(bad).is_err(), "{bad}");
        }
        for (ok, expected) in [
            ("0", 0.0),
            ("-0", -0.0),
            ("0.5", 0.5),
            ("0e1", 0.0),
            ("-0.0", -0.0),
            ("10", 10.0),
            ("1e10", 1e10),
        ] {
            let parsed = parse_strict(ok).unwrap();
            assert_eq!(parsed.as_f64(), Some(expected), "{ok}");
            assert_eq!(
                parsed,
                Json::NumberLiteral {
                    value: expected,
                    text: ok.to_string()
                },
                "{ok}"
            );
        }
    }

    /// 厳密版は数値の元の字句を保持し、符号なしの 10 進整数表記だけを真とする。寛容版は字句を持たず常に偽。
    #[test]
    fn strict_keeps_number_literal_and_detects_plain_unsigned_integer() {
        for plain in [
            "0",
            "2",
            "10",
            "4294967295",
            "4294967296",
            "123456789012345678901",
        ] {
            assert!(
                parse_strict(plain).unwrap().is_plain_unsigned_integer(),
                "{plain}"
            );
        }
        for other in [
            "-0", "-1", "2.0", "0.0", "0.5", "2e0", "2E0", "1e2", "2e+0", "0e1", "-0.0",
        ] {
            assert!(
                !parse_strict(other).unwrap().is_plain_unsigned_integer(),
                "{other}"
            );
        }
        for lenient in ["0", "2", "2.0", "2e0"] {
            assert!(
                !parse(lenient).unwrap().is_plain_unsigned_integer(),
                "{lenient}"
            );
        }
        assert!(!Json::Null.is_plain_unsigned_integer());
        assert!(!Json::String("2".to_string()).is_plain_unsigned_integer());
        let obj = parse_strict(r#"{"v":2}"#).unwrap();
        assert!(obj.get("v").unwrap().is_plain_unsigned_integer());
    }

    /// `\u` の 4 桁はすべて ASCII 16 進数字でなければならない（`from_str_radix` は `+` を受理する）。
    #[test]
    fn strict_rejects_non_hex_digits_in_unicode_escape() {
        for bad in [
            r#""\u+041""#,
            r#""\u-041""#,
            r#""\u 041""#,
            r#""\u00g1""#,
            r#""\u00é""#,
        ] {
            assert!(parse_strict(bad).is_err(), "{bad}");
        }
        assert_eq!(
            parse_strict(r#""\u0041""#).unwrap(),
            Json::String("A".to_string())
        );
        assert_eq!(
            parse_strict(r#""\u00e9""#).unwrap(),
            Json::String("é".to_string())
        );
        assert_eq!(
            parse_strict(r#""\u00E9""#).unwrap(),
            Json::String("é".to_string())
        );
    }

    /// 高位サロゲートの直後が低位サロゲートの `\u` でなければ拒否する
    /// （通常文字・他のエスケープ・別の高位サロゲートを挟んだ結合、文字列の終端を含む）。
    #[test]
    fn strict_rejects_high_surrogate_not_followed_by_low_surrogate_escape() {
        for bad in [
            r#""\ud800a\udc00""#,
            r#""\ud800\n\udc00""#,
            r#""\ud800\ud800\udc00""#,
            r#""\ud800""#,
            r#""\ud800x""#,
            r#""\ud800\u0041""#,
            r#""\ud800\u+c00""#,
            r#""\udc00""#,
            r#""\udc00\ud800""#,
        ] {
            assert!(parse_strict(bad).is_err(), "{bad}");
        }
        assert_eq!(
            parse_strict(r#""\ud83d\ude00""#).unwrap(),
            Json::String("😀".to_string())
        );
        assert_eq!(
            parse_strict(r#""a\ud83d\ude00b""#).unwrap(),
            Json::String("a😀b".to_string())
        );
    }

    /// 重複キーは等価なエスケープで綴られていても同じキーとして拒否する。
    #[test]
    fn strict_rejects_duplicate_keys_spelled_with_equivalent_escapes() {
        assert!(parse_strict(r#"{"vers":1,"\u0076ers":2}"#).is_err());
        assert_eq!(
            parse_strict(r#"{"\u0076ers":"1.0.0"}"#)
                .unwrap()
                .get("vers")
                .and_then(Json::as_str),
            Some("1.0.0")
        );
    }

    /// RFC 8259 の構文: 末尾カンマ・不正な区切り・JSON 空白以外（BOM・NBSP・VT・FF・NaN・Infinity）は拒否する。
    #[test]
    fn strict_rejects_other_non_rfc_8259_forms() {
        for bad in [
            "[1,]",
            r#"{"a":1,}"#,
            "[,1]",
            "[1 2]",
            r#"{"a" 1}"#,
            "\u{feff}{}",
            "\u{a0}{}",
            "\u{b}{}",
            "\u{c}{}",
            "NaN",
            "Infinity",
            "-Infinity",
            "+1",
            ".5",
            "1.",
            "1e",
            "1e+",
            "'a'",
            "tru",
            "nulll",
            "[1]]",
            r#"{"a":1}x"#,
            "\"a\u{1}b\"",
            "\"a\tb\"",
        ] {
            assert!(parse_strict(bad).is_err(), "{bad:?}");
        }
        // JSON 空白（空白・タブ・LF・CR）は許容する。
        assert!(parse_strict(" \t\r\n{ \"a\" :\t1 , \"b\":[ ] }\r\n").is_ok());
    }

    /// 重複キーの検査は償却 O(1)。30 万キーの 1 行でも短時間で解析でき、末尾の重複は拒否される。
    #[test]
    fn parses_objects_with_many_keys_in_linear_time() {
        let n = 300_000;
        let mut line = String::from("{");
        for i in 0..n {
            if i > 0 {
                line.push(',');
            }
            line.push_str(&format!("\"k{i}\":{i}"));
        }
        let ok = format!("{line}}}");
        let started = std::time::Instant::now();
        let parsed = parse(&ok).expect("30 万キーの 1 行");
        // 実測（dev プロファイル）: HashSet 版は約 0.6 秒、線形走査（`entries.iter().any`）の旧実装は
        // 約 340 秒（10 万キーでも約 38 秒）。閾値 30 秒は旧実装への退行を確実に検出しつつ、
        // 遅い CI でも揺らぎで落ちない余裕を持つ。旧実装の二重の待ちを避けるため、重複側の解析の前に判定する。
        assert!(started.elapsed().as_secs() < 30, "{:?}", started.elapsed());
        match &parsed {
            Json::Object(entries) => {
                assert_eq!(entries.len(), n);
                // 挿入順を保持する。
                assert_eq!(entries[0].0, "k0");
                assert_eq!(entries[n - 1].0, format!("k{}", n - 1));
            }
            other => panic!("{other:?}"),
        }
        let dup = format!("{line},\"k0\":0}}");
        assert!(parse(&dup).is_err());
        assert!(parse_strict(&dup).is_err());
    }

    /// `parse`（寛容モード）は厳密化（#3959）より前の受理範囲のまま。`origin/main` の `json.rs` で
    /// `Ok` だった入力を受理し続ける（`check_version_bump` など既存の呼び出し元の挙動を変えない）。
    #[test]
    fn lenient_parse_keeps_pre_strict_acceptance() {
        for (ok, expected) in [
            ("01", 1.0),
            ("-01", -1.0),
            ("00", 0.0),
            ("007", 7.0),
            ("01.5", 1.5),
        ] {
            assert_eq!(parse(ok).unwrap(), Json::Number(expected), "{ok}");
            assert!(parse_strict(ok).is_err(), "{ok}");
        }
        assert!(parse(r#"{"a":007}"#).is_ok());
        // `\u` の 4 桁に `+` を含むものは `from_str_radix` が受理するため従来は Ok だった。
        assert_eq!(parse(r#""\u+041""#).unwrap(), Json::String("A".to_string()));
        assert!(parse_strict(r#""\u+041""#).is_err());
        // 高位サロゲートの後に他の文字・エスケープを挟んでから低位サロゲートが来る組み合わせ（従来は Ok）。
        assert!(parse(r#""\ud800a\udc00""#).is_ok());
        assert!(parse(r#""\ud800\n\udc00""#).is_ok());
        assert!(parse_strict(r#""\ud800a\udc00""#).is_err());
        // 寛容モードでも拒否するもの（従来から Err）。
        for bad in [
            r#""\ud800""#,
            r#""\udc00""#,
            r#""\ud800\u0041""#,
            r#""\ud800\ud800\udc00""#,
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        assert_eq!(
            parse(r#""\ud83d\ude00""#).unwrap(),
            Json::String("😀".to_string())
        );
    }
}
