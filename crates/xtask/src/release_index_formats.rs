//! イシュー #3959: `check_release_index` が sparse index の行を検証するときの、書式つきの文字列項目の判定。
//!
//! cargo は index の行を読み込む時点で、次の 4 項目を型だけでなく書式まで検証する（書式が合わない行は、
//! その版を含む index 全体が読めない）。本モジュールはその書式を外部クレート（semver・jiff）なしで再現し、
//! `check_release_index` が「cargo が受け入れる書式だけを受け入れる」ために使う。I/O を持たない純粋関数だけで構成する。
//!
//! | 項目 | cargo 側の型 | 本モジュールの関数 |
//! |------|--------------|--------------------|
//! | `deps[].req` | `semver::VersionReq`（cargo が `VersionReq::parse` で解釈する） | [`is_valid_version_req`] |
//! | `deps[].kind` | `Option<Cow<str>>`（cargo-util-schemas は `normal`・`dev`・`build` と文書化） | [`is_valid_dep_kind`] |
//! | `rust_version` | `cargo_util_schemas::manifest::RustVersion` | [`is_valid_rust_version`] |
//! | `pubtime` | `jiff::Timestamp`（`cargo_util_schemas::index::parse_pubtime`） | [`is_valid_pubtime`] |
//!
//! # 根拠
//!
//! - `req`: `semver` 1.0.28 の `src/parse.rs`（`VersionReq::from_str`・`comparator`・`version_req`・
//!   `numeric_identifier`・`identifier`）の制御構造をそのまま移した。演算子 `=` `>` `>=` `<` `<=` `~` `^`
//!   （省略は caret）、部分的な版、ワイルドカード（`*`・`x`・`X`）、プレリリース、build metadata
//!   （パースするが比較子には残らない）、空白（先頭・演算子と版の間・比較子の後ろは半角スペースだけ）、
//!   比較子は 32 個まで、数値は先頭ゼロ不可で `u64` に収まること、空文字列は拒否、`*` 単独は受理。
//! - `kind`: `cargo-util-schemas` 0.15.0 の `RegistryDependency::kind` の rustdoc（`"dev"`, `"build"`, and `"normal"`）。
//!   cargo 本体の読み込みは未知の値を `normal` として受けるほど寛容だが、crates.io が返す値はこの 3 種に限られるため、
//!   本コマンドは文書化された 3 種だけを受理する（未知の値は index の破損として停止する側）。
//! - `rust_version`: `cargo-util-schemas` 0.15.0 の `RustVersion::from_str`。`PartialVersion::from_str` が
//!   まず `semver::Version::parse` を試し、失敗したら `VersionReq::parse` で「演算子なし（`^` で始まらない）の単一の
//!   caret 比較子」だけを受けて部分的な版（`1`・`1.70`）として扱う。そのうえで `RustVersion` がプレリリースと
//!   build metadata を拒否する。
//! - `pubtime`: `cargo-util-schemas` 0.15.0 の `parse_pubtime`。jiff 0.2 の
//!   `civil::DateTime::strptime("%Y-%m-%dT%H:%M:%SZ", s)` が通り、かつ文字列長がちょうど 20 バイト
//!   （ゼロ埋めの強制）で、`to_zoned(UTC)` が成功すること。jiff の数値項目の癖（先頭の ASCII 空白の読み飛ばし、
//!   年の符号、1 桁の月日など）は、20 バイトの条件を満たす範囲で cargo が受け入れるため、同じ規則で再現している。
//!   判断の根拠が弱い周辺（`60` 秒を `59` に丸める挙動）は cargo と同じく寛容に受理する。
//!
//! 上記 4 つの根拠は `semver` 1.0.28・`jiff` 0.2.46 を直接呼ぶ使い捨てのオラクルとの差分ファジングで確かめた
//! （リポジトリには含めない。仕様が変わった場合は本モジュールのテスト表を更新する）。

/// `deps[].kind` として受理する値か。`normal`・`dev`・`build` の完全一致だけを受け入れる。
pub(crate) fn is_valid_dep_kind(kind: &str) -> bool {
    matches!(kind, "normal" | "dev" | "build")
}

/// 比較子の演算子（semver の `Op`。`Wildcard` は演算子なしでワイルドカードを含む場合）。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    Exact,
    Greater,
    GreaterEq,
    Less,
    LessEq,
    Tilde,
    Caret,
    Wildcard,
}

/// 解釈した比較子のうち、判定に必要な部分だけ。
struct Comparator {
    op: Op,
    has_pre: bool,
}

/// 比較子の数の上限（semver の `MAX_COMPARATORS`）。
const MAX_COMPARATORS: usize = 32;

/// `s` が semver 1.x の `VersionReq::parse` で受理される版要件か。
///
/// 空文字列は拒否し、`*`（前後の半角スペースは可）は受理する。空白は半角スペースだけを読み飛ばす
/// （タブ・改行などは拒否）。
pub(crate) fn is_valid_version_req(s: &str) -> bool {
    parse_version_req(s).is_some()
}

/// 版要件を解釈し、比較子の並びを返す。`*` 単独は空の並び。不正なら `None`。
fn parse_version_req(text: &str) -> Option<Vec<Comparator>> {
    let text = text.trim_start_matches(' ');
    if let Some(rest) = strip_wildcard(text) {
        // `*` は単独のときだけ有効（後ろにカンマや他の文字が続けば拒否）。
        return rest.trim_start_matches(' ').is_empty().then(Vec::new);
    }
    let mut out = Vec::new();
    let mut input = text;
    loop {
        let (comparator, rest) = parse_comparator(input)?;
        out.push(comparator);
        if rest.is_empty() {
            return Some(out);
        }
        // 比較子の後ろはカンマだけが許され、カンマの後ろには必ず次の比較子が要る（`1,` は拒否）。
        let after = rest.strip_prefix(',')?;
        if out.len() == MAX_COMPARATORS {
            return None;
        }
        input = after.trim_start_matches(' ');
    }
}

/// 先頭が `*`・`x`・`X` ならそれを除いた残りを返す。
fn strip_wildcard(input: &str) -> Option<&str> {
    input
        .strip_prefix('*')
        .or_else(|| input.strip_prefix('x'))
        .or_else(|| input.strip_prefix('X'))
}

/// 演算子を読む。演算子がなければ caret で、2 つ目の値は「演算子を省略したか」。
fn parse_op(input: &str) -> (Op, &str, bool) {
    let b = input.as_bytes();
    match b.first() {
        Some(b'=') => (Op::Exact, &input[1..], false),
        Some(b'>') if b.get(1) == Some(&b'=') => (Op::GreaterEq, &input[2..], false),
        Some(b'>') => (Op::Greater, &input[1..], false),
        Some(b'<') if b.get(1) == Some(&b'=') => (Op::LessEq, &input[2..], false),
        Some(b'<') => (Op::Less, &input[1..], false),
        Some(b'~') => (Op::Tilde, &input[1..], false),
        Some(b'^') => (Op::Caret, &input[1..], false),
        _ => (Op::Caret, input, true),
    }
}

/// 数値識別子（先頭ゼロ不可・`u64` に収まる）を読み、残りを返す。
fn numeric_identifier(input: &str) -> Option<&str> {
    let len = input.bytes().take_while(u8::is_ascii_digit).count();
    if len == 0 || (len > 1 && input.starts_with('0')) {
        return None;
    }
    input[..len].parse::<u64>().ok()?;
    Some(&input[len..])
}

/// プレリリース（`pre == true`）または build metadata の識別子列を読み、消費したバイト数を返す。
///
/// 各セグメントは空でなく ASCII 英数字と `-` だけ。プレリリースでは数字だけのセグメントの先頭ゼロを拒否する。
/// 空（読めるセグメントが無い）は `None`（呼び出し側はどちらも空を拒否する）。
fn identifier_len(input: &str, pre: bool) -> Option<usize> {
    let b = input.as_bytes();
    let mut pos = 0;
    loop {
        let start = pos;
        let mut has_nondigit = false;
        while let Some(&c) = b.get(pos) {
            if c.is_ascii_digit() {
                pos += 1;
            } else if c.is_ascii_alphabetic() || c == b'-' {
                has_nondigit = true;
                pos += 1;
            } else {
                break;
            }
        }
        let segment = pos - start;
        if segment == 0 || (pre && segment > 1 && !has_nondigit && b[start] == b'0') {
            return None;
        }
        if b.get(pos) == Some(&b'.') {
            pos += 1;
        } else {
            return Some(pos);
        }
    }
}

/// 比較子 1 つを読み、後ろの半角スペースを除いた残りを返す（semver の `comparator`）。
fn parse_comparator(input: &str) -> Option<(Comparator, &str)> {
    let (mut op, text, default_op) = parse_op(input);
    let text = text.trim_start_matches(' ');
    let mut text = numeric_identifier(text)?;

    let mut has_wildcard = false;
    if let Some(after_dot) = text.strip_prefix('.') {
        if let Some(rest) = strip_wildcard(after_dot) {
            has_wildcard = true;
            if default_op {
                op = Op::Wildcard;
            }
            text = rest;
        } else {
            text = numeric_identifier(after_dot)?;
        }
    }

    let mut has_patch = false;
    if let Some(after_dot) = text.strip_prefix('.') {
        if let Some(rest) = strip_wildcard(after_dot) {
            if default_op {
                op = Op::Wildcard;
            }
            text = rest;
        } else if has_wildcard {
            // `1.*.3` のように、ワイルドカードの後ろに数値は置けない。
            return None;
        } else {
            text = numeric_identifier(after_dot)?;
            has_patch = true;
        }
    }

    let mut has_pre = false;
    if has_patch {
        if let Some(after) = text.strip_prefix('-') {
            let len = identifier_len(after, true)?;
            has_pre = true;
            text = &after[len..];
        }
        if let Some(after) = text.strip_prefix('+') {
            let len = identifier_len(after, false)?;
            text = &after[len..];
        }
    }

    Some((Comparator { op, has_pre }, text.trim_start_matches(' ')))
}

/// `s` が `semver::Version::parse` で受理される厳密な版なら、`(プレリリースあり, build metadata あり)` を返す。
fn parse_strict_version(s: &str) -> Option<(bool, bool)> {
    let rest = numeric_identifier(s)?.strip_prefix('.')?;
    let rest = numeric_identifier(rest)?.strip_prefix('.')?;
    let mut text = numeric_identifier(rest)?;
    let (mut has_pre, mut has_build) = (false, false);
    if let Some(after) = text.strip_prefix('-') {
        let len = identifier_len(after, true)?;
        has_pre = true;
        text = &after[len..];
    }
    if let Some(after) = text.strip_prefix('+') {
        let len = identifier_len(after, false)?;
        has_build = true;
        text = &after[len..];
    }
    text.is_empty().then_some((has_pre, has_build))
}

/// `s` が cargo の `RustVersion`（`major[.minor[.patch]]`。プレリリースと build metadata は不可）か。
pub(crate) fn is_valid_rust_version(s: &str) -> bool {
    if let Some((has_pre, has_build)) = parse_strict_version(s) {
        return !has_pre && !has_build;
    }
    // cargo は厳密な版として読めないときだけ、`VersionReq` を借りて部分的な版（`1`・`1.70`）として読む。
    // 単一の caret 比較子（演算子の省略）でなければ拒否し、`^` で始まる文字列も拒否する。
    match parse_version_req(s) {
        Some(comparators) => {
            comparators.len() == 1
                && comparators[0].op == Op::Caret
                && !s.starts_with('^')
                && !comparators[0].has_pre
        }
        None => false,
    }
}

/// jiff の数値項目（最大 `max_digits` 桁）を読む。先頭の ASCII 空白は読み飛ばし、1 桁以上を要求する。
fn parse_number(input: &[u8], max_digits: usize) -> Option<(i64, &[u8])> {
    let skipped = input.iter().take_while(|b| b.is_ascii_whitespace()).count();
    let input = &input[skipped..];
    let digits = input
        .iter()
        .take(max_digits)
        .take_while(|b| b.is_ascii_digit())
        .count();
    if digits == 0 {
        return None;
    }
    let n = input[..digits]
        .iter()
        .fold(0i64, |n, b| n * 10 + i64::from(b - b'0'));
    Some((n, &input[digits..]))
}

/// 区切りの 1 文字を読む（jiff の書式中のリテラルは完全一致）。
fn expect_byte(input: &[u8], expected: u8) -> Option<&[u8]> {
    match input.split_first() {
        Some((&b, rest)) if b == expected => Some(rest),
        _ => None,
    }
}

/// 西暦 `year` が閏年か。
fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// `year` 年 `month` 月の日数。
fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// `s` が cargo の `parse_pubtime` で受理される `pubtime` か。
///
/// 通常は `YYYY-MM-DDTHH:MM:SSZ`（例: `2025-11-12T19:30:12Z`）。cargo と同じく UTC 以外の表記・
/// `T` の代わりの空白・小文字の `t`/`z`・桁が足りない値で長さが 20 バイトにならないものは拒否する。
/// jiff の数値項目の癖で 20 バイトに収まるもの（`+2025-1-12T19:30:12Z` 等）は cargo が受け入れるため受理する。
pub(crate) fn is_valid_pubtime(s: &str) -> bool {
    if s.len() != 20 {
        return false;
    }
    let b = s.as_bytes();
    // 年だけは符号を取り、数値の前の空白読み飛ばしはその後に行う（jiff の `%Y`）。
    let (sign, b) = match b.first() {
        Some(b'-') => (-1, &b[1..]),
        Some(b'+') => (1, &b[1..]),
        _ => (1, b),
    };
    let parsed = (|| {
        let (year, b) = parse_number(b, 4)?;
        let b = expect_byte(b, b'-')?;
        let (month, b) = parse_number(b, 2)?;
        let b = expect_byte(b, b'-')?;
        let (day, b) = parse_number(b, 2)?;
        let b = expect_byte(b, b'T')?;
        let (hour, b) = parse_number(b, 2)?;
        let b = expect_byte(b, b':')?;
        let (minute, b) = parse_number(b, 2)?;
        let b = expect_byte(b, b':')?;
        let (second, b) = parse_number(b, 2)?;
        let b = expect_byte(b, b'Z')?;
        b.is_empty()
            .then_some((sign * year, month, day, hour, minute, second))
    })();
    let Some((year, month, day, hour, minute, second)) = parsed else {
        return false;
    };
    // jiff は 60 秒を 59 秒へ丸める（閏秒を持たない）ため、60 まで受理する。
    if !(1..=12).contains(&month)
        || !(1..=days_in_month(year, month)).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return false;
    }
    // `Timestamp` の範囲（UTC で -9999-01-02T01:59:59 〜 9999-12-30T22:00:00）に収まること。
    // 範囲外は `to_zoned` が失敗する。秒の丸め（60 → 59）後の値で比べる。
    let key = (year, month, day, hour, minute, second.min(59));
    ((-9999, 1, 2, 1, 59, 59)..=(9999, 12, 30, 22, 0, 0)).contains(&key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dep_kind_accepts_only_the_three_documented_values() {
        for ok in ["normal", "dev", "build"] {
            assert!(is_valid_dep_kind(ok), "[{ok}]");
        }
        for bad in [
            "Normal",
            "DEV",
            "test",
            "",
            " dev",
            "dev ",
            "build\n",
            "development",
        ] {
            assert!(!is_valid_dep_kind(bad), "[{bad:?}]");
        }
    }

    #[test]
    fn version_req_accepts_semver_grammar() {
        let ok = [
            "^1.0",
            "1",
            "1.2",
            "1.2.3",
            "^1",
            "=1.0.0",
            "=1.0.0-beta.1",
            "=1.2.3-alpha.1+build.5",
            ">=1.2, <2",
            ">=1.2,<2",
            ">= 1.2",
            " >=1.2",
            ">=1.2 ",
            ">=1.2 , <2",
            ">1",
            "<=1.2.3",
            "<2.0.0",
            "~1.2.3",
            "~1",
            "~ 1.2",
            "*",
            " * ",
            "x",
            "X",
            "1.*",
            "1.x",
            "1.X",
            "1.2.*",
            "1.2.x",
            ">=1.*",
            "1.2.3-alpha.1",
            "1.2.3-0",
            "1.2.3-0a",
            "1.2.3+meta",
            "1.2.3+007",
            "0.0.0",
            "18446744073709551615",
            "^0.2.3, <0.2.9",
        ];
        for s in ok {
            assert!(is_valid_version_req(s), "[{s}] は受理");
        }
    }

    #[test]
    fn version_req_rejects_what_semver_rejects() {
        let bad = [
            "",
            " ",
            "foo",
            "1.2.3.4",
            ">>1",
            "1,",
            ",1",
            "^",
            ">=",
            "1.",
            "1.2.",
            "01",
            "1.02",
            "1.2.03",
            "18446744073709551616",
            "*, 1",
            "1, *",
            "* 1",
            "*,",
            "1.*.3",
            "1.2.*.4",
            "1.*-alpha",
            "1.2.*-alpha",
            "1.2-alpha",
            "1.2.3-",
            "1.2.3-01",
            "1.2.3-a..b",
            "1.2.3-a.",
            "1.2.3+",
            "1.2.3+a..b",
            "1.2.3 4",
            "1.2.3\t",
            "\t1.2.3",
            "1\n",
            "=",
            "!=1",
            "==1",
            "^^1",
            "~~1",
            "<>1",
            "=>1",
            "v1.2.3",
            "1.2.3_",
            "１",
            "1 , , 2",
            "1,,2",
        ];
        for s in bad {
            assert!(!is_valid_version_req(s), "[{s:?}] は拒否");
        }
    }

    #[test]
    fn version_req_allows_up_to_32_comparators() {
        let join = |n: usize| vec![">=1"; n].join(",");
        assert!(is_valid_version_req(&join(32)));
        assert!(!is_valid_version_req(&join(33)));
        assert!(!is_valid_version_req(&format!("{},", join(31))));
    }

    #[test]
    fn rust_version_accepts_major_minor_patch_only() {
        for s in ["1", "1.70", "1.70.0", "0", "2.0.0", "1.31", "1.85"] {
            assert!(is_valid_rust_version(s), "[{s}] は受理");
        }
        for s in [
            "",
            "foo",
            "1.70.0-nightly",
            "1.70.0-alpha.1",
            "1.70.0+build",
            "1.70.0-a+b",
            "^1.70",
            "=1.70",
            ">=1.70",
            "~1.70",
            "1.*",
            "1.70.*",
            "*",
            "1.70, 1.71",
            "1.70.0.1",
            "1.",
            "01.70",
            "1.070",
            "v1.70",
            "1.70-alpha",
            "1.2.3-0a ",
        ] {
            assert!(!is_valid_rust_version(s), "[{s:?}] は拒否");
        }
    }

    #[test]
    fn pubtime_accepts_real_index_format() {
        for s in [
            "2025-11-12T19:30:12Z",
            "2014-12-05T20:20:39Z",
            "2025-01-02T09:03:02Z",
            "2024-02-29T00:00:00Z",
            "2025-12-31T23:59:59Z",
            "1970-01-01T00:00:00Z",
            "2025-06-30T23:59:60Z",
            // jiff の数値項目の癖（20 バイトに収まるものは cargo が受け入れる）。
            "+2025-1-12T19:30:12Z",
        ] {
            assert!(is_valid_pubtime(s), "[{s}] は受理");
        }
        for s in [
            "",
            "2025-11-12T19:30:12",
            "2025-11-12T19:30:12z",
            "2025-11-12t19:30:12Z",
            "2025-11-12 19:30:12Z",
            "2025-11-12T19:30:12-04",
            "2025-11-12T19:30:12+00:00",
            "2025-11-12T19:30:12.123Z",
            "2025-11-12T19:30:12Z ",
            " 2025-11-12T19:30:12Z",
            "2025-11-2T19:30:12+4",
            "2025-11-12T9:30:12Z",
            "2025-11-12T19:3:12Z",
            "2025-11-12T19:30:2Z",
            "2025-13-12T19:30:12Z",
            "2025-00-12T19:30:12Z",
            "2025-02-29T19:30:12Z",
            "2025-04-31T19:30:12Z",
            "2025-11-12T24:00:00Z",
            "2025-11-12T19:60:12Z",
            "2025-11-12T19:30:61Z",
            "2025/11/12T19:30:12Z",
            "20251112T193012Z",
            "2025-11-12",
            "9999-12-31T23:59:59Z",
            "not-a-timestamp-----",
        ] {
            assert!(!is_valid_pubtime(s), "[{s:?}] は拒否");
        }
    }
}
