//! イシュー #3959: `release.yml` の「crates.io 既公開バージョンの検証」ステップが呼ぶ、
//! sparse index 照合サブコマンド `check-release-index`。
//!
//! 公開（`cargo publish`）は非冪等で、同じ版を再実行しても crates.io に拒否されるだけでなく、
//! 公開直前に「未公開であること」を確かめられなかった状態で先へ進めてはならない。
//! 以前は bash（curl で取得した本文を `grep -qF` で断片一致させる実装）で照合していたが、断片一致・
//! 解析できない行の読み飛ばし・書式の違いによる誤判定が codex レビューで続いたため、判定を本モジュールの 1 か所（Rust）に集約した。
//! `release.yml` 側は本コマンドを `cargo run -p xtask` で呼ぶだけで、判定を持たない。
//!
//! `check_version_bump::query_index` / `extract_versions` は使わない（別目的の別実装）。
//! あちらは `from_utf8_lossy` による置換・2xx 全般の受理・解析できない行の無視をするため、
//! 本コマンドの要件（下記）を満たさない。両者を共通化すると version-bump-guard と
//! patch-template-smoke の挙動が変わるため、意図的に分けている。
//!
//! # 判定（[`judge`]、I/O を持たない純粋関数）
//!
//! - HTTP 404: 未公開として継続（本文の内容は見ない。ただし本文の上限は 404 にも適用し、超える応答は停止する）。
//! - HTTP 200 以外（201・206 など他の 2xx を含む）: 完全な index の応答とは限らないため環境エラー。
//! - HTTP 200: 本文全体を UTF-8 として検証（置換しない）→ `\n` で分割 → JSON 空白（空白・タブ・CR）
//!   だけの行を除く**全行**を [`crate::json::parse_strict`]（RFC 8259 に厳密な解析。先頭ゼロの数値・16 進数字以外を含む `\u`・対でないサロゲートを拒否する。
//!   他の呼び出し元が使う寛容な `json::parse` は使わない）で解析し、各行が次を満たすことを要求する。
//!   1 行でも満たさなければ、他の行が正しくても環境エラー（停止）。
//!   - JSON オブジェクトである（重複キー・NaN・不正なエスケープ・途切れた行は解析で落ちる）。
//!   - `name` が文字列で、`--crate` と完全一致する（別クレートの応答の取り違えを防ぐ）。
//!   - `vers` が文字列で、SemVer 2.0.0 の文法に合う（[`semver_without_build`]）。
//!   - cargo の registry index 形式の必須項目が揃う: `deps`（配列。各要素は `name`・`req` が文字列、
//!     `features` が文字列の配列、`optional`・`default_features` が真偽値、`target` は存在すれば文字列か null）・
//!     `cksum`（64 桁の 16 進数の文字列）・`features`（値が文字列の配列のオブジェクト）・`yanked`（真偽値）。
//!     任意項目は省略可で、存在すれば cargo が受理する型であること（行: `links`・`rust_version`・`pubtime` は文字列か null、
//!     `v` は `u32` の範囲の整数か null、`features2` は値が文字列の配列のオブジェクトか null。`deps` の要素: `registry`・`package`・
//!     `bindep_target` は文字列か null、`public` は真偽値か null、`artifact` は文字列の配列か null、`lib` は真偽値）。
//!     未知の項目は検証せず拒否もしない（[`has_required_index_fields`]）。
//!   - 書式つきの 4 項目は、型だけでなく cargo が読み込み時に受け入れる書式まで検証する
//!     （[`crate::release_index_formats`]）: `deps[].req` は semver の `VersionReq` の文法、`deps[].kind` は
//!     `normal`・`dev`・`build`（null と省略は可）、`rust_version` は `major[.minor[.patch]]`（プレリリース・build metadata 不可）、
//!     `pubtime` は `YYYY-MM-DDTHH:MM:SSZ`（jiff の解析規則）。null と省略は可。
//!
//!   有効な行が 1 行も無い応答（空・空行のみ）も停止する。
//! - 全行の検証後、build metadata（`+` 以降）を除いて入力版と一致する行があれば「既公開」（停止）。
//!   SemVer の優先順位は build metadata を区別せず、crates.io も `+` 違いの再公開を拒否するため。
//!
//! 書式だけが違う正しい応答（区切りの空白・等価な Unicode エスケープ・CRLF など JSON として等価な
//! 表記）は受理する。受理は JSON としての解釈で決まり、文字列の部分一致には依存しない。
//!
//! # 出力と終了コード
//!
//! 0: 継続してよい（未公開または 404）。1: 既公開、または未公開と確認できない（環境エラー）。
//! 2: 引数不備（stdout は空）。結果は stdout の 1 行 `release-index-check: result=<..> [status=<3 桁>]`
//! （`grep '^release-index-check:'` の契約）。詳細は stderr の固定文で、環境起因のもの（終了コード 1 のうち既公開以外）は
//! 行頭が `environment error: `（続けて `xtask check-release-index: <理由>`）になる。呼び出し元は
//! `version-bump-guard` と同じく行頭でこれを分類できる。既公開と使い方の誤りの文言は `xtask check-release-index: ` で始まり、
//! `environment error: ` では始まらない。**本文由来の文字列・`name`/`vers` の値・curl の stderr・
//! 引数の値・パスは一切出力しない**（出すのは 3 桁と確認済みの HTTP status・行番号・curl の
//! 終了コード・固定文だけ。[`crate::json::JsonError`] の文言は重複キー名などを含むため使わない）。
//!
//! # 引数と取得（単一 URL・単一応答）
//!
//! `--crate`（crates.io の規則: 先頭は ASCII 英字、以降は ASCII 英数字・`-`・`_`、64 文字以下。
//! [`is_valid_crate_name`]）と `--version`（厳密な SemVer 2.0.0。build metadata 付きも可）は、照会の前に検証する。
//! `--index-base-url` はテスト専用の差し替え口で、既定値（`https://index.crates.io`）との完全一致か、
//! ループバックの擬似サーバー `http://127.0.0.1:<1〜65535 のポート>`（末尾の `/` は 1 つまで）だけを
//! 受け付け、それ以外は固定文の使用法エラー（終了コード 2、値は出さない）にする（[`is_allowed_base_url`]）。
//! curl には検証済みの値だけで組み立てた**具体的な 1 つの URL** を `--globoff`（`{}`・`[]` の展開をしない）
//! で渡し、`--proto` で実際に使うスキームだけ（既定は https、ループバックは http）を許す。ループバックでは
//! `--noproxy '*'` で環境のプロキシを経由しない（本番の https 照会のプロキシの挙動は変えない）。
//! 応答は 1 つ、`-w` の status も 1 つという前提で出力を分離する。`-q` で curlrc を読まない。
//!
//! # 既知の限界
//!
//! - 応答本文は [`MAX_BODY_BYTES`]（16 MiB）までしか受け入れない。超える応答（Content-Length が無い・
//!   chunked・close 終端の無限の応答を含む）は curl を kill して環境エラーで停止する。1 行は
//!   [`MAX_LINE_BYTES`]（1 MiB。行末の `\r` は 1 つだけ除いて数える）まで（空白だけの行は解析しないため行の上限は適用せず、本文の上限だけが
//!   効く）。実 index の最大は応答が約 4.3 MiB、1 行が約 53 KiB（どちらも `web-sys`）なので、正しい応答が
//!   止まることはない。解析中のメモリは本文の上限と、1 行分の JSON 木（行の上限の数十倍）で有界になる。
//! - 上限の超過を検知できるのは、本文の上限 + 5 バイト（本文の上限 + status 部の最大 4 バイト
//!   [`STATUS_TRAILER_BYTES`] + 1）を受信した時点である。本文と curl の `-w '\n%{http_code}'` の
//!   末尾を同じパイプで受けるため、本文が上限を 1〜4 バイトだけ超えて接続が止まった応答は、その場では
//!   打ち切れない。この場合は `--max-time`（30 秒）で curl が終了し、取得失敗（環境エラー）として停止する。
//!   どちらの場合も公開は止まる（挙動の差は、停止までの時間と報告される理由だけ）。
//! - 行の境目ちょうどで切れた HTTP 200 の応答は、短い正常な応答と区別できない。Content-Length か
//!   チャンク転送の応答なら、curl が途中の切断を 0 以外の終了コードで報告する（本コマンドは環境エラー
//!   として停止する）。どちらも無い応答の切断と、宣言された長さ自体が短い応答は curl でも分からず、
//!   crates.io が同じ版の再公開を拒否することが支えになる。
//! - 公開直後で index（CDN）に新しい版がまだ反映されていない応答は、未公開と区別できない。
//!   この場合も crates.io の再公開拒否が支えになる。
//! - curl と cargo の実行環境（`PATH`・プロキシや CA を指す環境変数）は呼び出し元を信頼する。
//!   環境を差し替えられる変更は、ワークフローのレビューで見る。
//! - 404 は index のパスで決まるため、`--crate` に大文字を渡した場合は小文字化したパスで照会する
//!   （index の規約）。応答の `name` は完全一致で見るので、大文字小文字や `-`/`_` の違う名前は
//!   200 の経路では停止側へ倒れるが、404 は未公開として扱う。呼び出し元（`release.yml`）の
//!   `--crate` は選択入力で、前段の `cargo pkgid` を通った実在クレート名に限られる。
//! - index の書式が将来変わる（必須項目を持たない行を足す等）と、正しい応答でも停止する
//!   （fail-closed。意図した厳しさ）。

use crate::check_version_bump::{index_path, DEFAULT_INDEX_BASE_URL};
use crate::json::{self, Json};
use crate::release_index_formats::{
    is_valid_dep_kind, is_valid_pubtime, is_valid_rust_version, is_valid_version_req,
};
use std::fmt;
use std::io::{ErrorKind, Read, Write};
use std::process::{Child, Command, ExitCode, ExitStatus, Stdio};

/// 判定の結果（継続してよいもの、または既公開）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// HTTP 404: クレート自体が未公開。
    NotFound,
    /// HTTP 200 で全行が有効、かつ入力版は載っていない。
    Unpublished,
    /// HTTP 200 で全行が有効、かつ入力版が載っている（build metadata を除いて一致）。
    AlreadyPublished,
}

/// 1 行が有効な index エントリでない理由（固定文で表示し、値は含めない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineProblem {
    /// JSON として解析できない（途切れ・NaN・重複キー・不正なエスケープ・複数の値など）。
    NotJson,
    /// JSON だがオブジェクトでない。
    NotObject,
    /// `name` が無い・文字列でない・`--crate` と完全一致しない。
    NameMismatch,
    /// `vers` が無い・文字列でない・SemVer 2.0.0 として不正。
    BadVersion,
    /// 必須項目（`deps`・`cksum`・`features`・`yanked`）のいずれかが無い・型が違う
    /// （`cksum` は 64 桁の 16 進数の文字列でなければならない）。
    BadRequiredField,
    /// 1 行が [`MAX_LINE_BYTES`] を超える（解析前に拒否する）。
    TooLong,
}

/// 応答を「未公開」と判断できない理由。すべて環境エラー（終了コード 1）として扱う。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResponseError {
    /// 404 でも 200 でもない HTTP status。
    UnexpectedStatus(u16),
    /// 本文が UTF-8 として不正（置換せず停止する）。
    NotUtf8,
    /// 行番号（1 始まり）の行が有効なエントリでない。
    InvalidLine { line: usize, problem: LineProblem },
    /// 有効なエントリが 1 行も無い（空・空行のみ）。
    NoEntries,
}

impl fmt::Display for ResponseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ResponseError::UnexpectedStatus(status) => write!(
                f,
                "unexpected HTTP status {status:03} from the crates.io sparse index."
            ),
            ResponseError::NotUtf8 => {
                write!(f, "the crates.io sparse index response is not valid UTF-8.")
            }
            ResponseError::InvalidLine { line, problem } => {
                let what = match problem {
                    LineProblem::NotJson => "is not valid JSON",
                    LineProblem::NotObject => "is not a JSON object",
                    LineProblem::NameMismatch => {
                        "does not have a `name` equal to the requested crate"
                    }
                    LineProblem::BadVersion => "does not have a valid SemVer 2.0 `vers`",
                    LineProblem::BadRequiredField => {
                        "does not have valid index fields (`deps`, `cksum`, `features`, `yanked` and the optional fields)"
                    }
                    LineProblem::TooLong => "is longer than the supported line length",
                };
                write!(
                    f,
                    "line {line} of the crates.io sparse index response {what}."
                )
            }
            ResponseError::NoEntries => write!(
                f,
                "the crates.io sparse index response has no version entries."
            ),
        }
    }
}

/// SemVer 2.0.0 の文法に合う `s` から build metadata（`+` 以降）を除いた部分を返す。不正なら `None`。
///
/// 文法は semver.org の 2.0.0 に従う: `MAJOR.MINOR.PATCH` は先頭ゼロなしの数値識別子、
/// prerelease の識別子は空でなく ASCII 英数字と `-` のみで、数字だけの識別子は先頭ゼロ不可、
/// build の識別子は空でなく ASCII 英数字と `-` のみ（数字だけでも先頭ゼロ可）。
/// 数値は整数へ変換せず桁数を制限しない。
fn semver_without_build(s: &str) -> Option<&str> {
    let (main, build) = match s.split_once('+') {
        Some((main, build)) => (main, Some(build)),
        None => (s, None),
    };
    if let Some(build) = build {
        if !build.split('.').all(is_identifier) {
            return None;
        }
    }
    let (core, pre) = match main.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (main, None),
    };
    let mut parts = core.split('.');
    for _ in 0..3 {
        if !is_numeric_identifier(parts.next()?) {
            return None;
        }
    }
    if parts.next().is_some() {
        return None;
    }
    if let Some(pre) = pre {
        let ok = pre.split('.').all(|id| {
            is_identifier(id)
                && (!id.bytes().all(|b| b.is_ascii_digit()) || is_numeric_identifier(id))
        });
        if !ok {
            return None;
        }
    }
    Some(main)
}

/// 空でなく、ASCII 英数字と `-` だけの識別子か。
fn is_identifier(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// 数字だけで、`0` 以外は先頭ゼロなしの識別子か。
fn is_numeric_identifier(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) && (id == "0" || !id.starts_with('0'))
}

/// JSON 空白（空白・タブ・CR）だけの行か。`str::trim` は NBSP・VT・FF・U+2028 なども空白として
/// 読み飛ばすため使わない（読み飛ばした行を「無い」ものとして扱うと、解析できない行を見逃す）。
fn is_blank_line(line: &str) -> bool {
    line.bytes().all(|b| matches!(b, b' ' | b'\t' | b'\r'))
}

/// 受け入れる 1 行の長さの上限（バイト）。実 index の最大は `web-sys` の約 53 KiB（2026-11 実測）で、
/// 約 19 倍の余裕を持たせた値。巨大な 1 行の JSON 木（要素 1 つあたり本文 2 バイトに対し数十バイト）が
/// メモリを使い切らないための安全網で、[`MAX_BODY_BYTES`] とあわせて解析時のメモリを有界にする。
const MAX_LINE_BYTES: usize = 1024 * 1024;

/// cargo の registry index 形式（Cargo Book「Registry Index」）の必須項目 `deps`（配列）・
/// `cksum`（64 桁の 16 進数の文字列。大文字小文字は仕様に明記がないため寛容に受理する）・
/// `features`（文字列の配列を値に持つオブジェクト）・`yanked`（真偽値）が揃っているか。
/// `name`・`vers` は呼び出し側が先に検証する。`deps` の各要素は [`is_valid_index_dep`] で検証する。
/// 任意項目（`links`・`v`・`features2`・`rust_version`・`pubtime`）は省略を許し、存在すれば
/// [`has_valid_optional_index_fields`] で cargo が受理する型かを検証する。未知の項目は見ない。
fn has_required_index_fields(value: &Json) -> bool {
    let deps_ok = match value.get("deps") {
        Some(Json::Array(deps)) => deps.iter().all(is_valid_index_dep),
        _ => false,
    };
    let cksum_ok = value
        .get("cksum")
        .and_then(Json::as_str)
        .is_some_and(|c| c.len() == 64 && c.bytes().all(|b| b.is_ascii_hexdigit()));
    let features_ok = match value.get("features") {
        Some(Json::Object(features)) => features.iter().all(|(_, v)| is_string_array(v)),
        _ => false,
    };
    let yanked_ok = matches!(value.get("yanked"), Some(Json::Bool(_)));
    deps_ok && cksum_ok && features_ok && yanked_ok && has_valid_optional_index_fields(value)
}

/// 行直下の既知の任意項目が、省略されているか cargo の受理する型であるか。
///
/// 根拠は cargo の `cargo-util-schemas` の `IndexPackage`（いずれも `Option<_>` で、JSON の null と省略を
/// 許し、型違いは行全体の読み込み失敗になる）: `links` は文字列、`rust_version` は文字列で
/// [`is_valid_rust_version`] の書式、`pubtime` は文字列で [`is_valid_pubtime`] の書式（cargo が
/// 読み込み時に解釈するため書式まで検証する）、`v` は `u32`、`features2` は文字列の配列を値に持つオブジェクト。
/// 未知の項目は将来の追加で誤停止しないよう見ない。
fn has_valid_optional_index_fields(value: &Json) -> bool {
    let nullable_string = |key: &str| {
        matches!(
            value.get(key),
            None | Some(Json::Null) | Some(Json::String(_))
        )
    };
    let v_ok = match value.get("v") {
        None | Some(Json::Null) => true,
        Some(num @ Json::NumberLiteral { value, .. }) => {
            num.is_plain_unsigned_integer() && is_u32(*value)
        }
        _ => false,
    };
    let features2_ok = match value.get("features2") {
        None | Some(Json::Null) => true,
        Some(Json::Object(map)) => map.iter().all(|(_, v)| is_string_array(v)),
        _ => false,
    };
    // `rust_version`・`pubtime` は型に加えて cargo が読み込み時に検証する書式まで確かめる。
    let formatted = |key: &str, valid: fn(&str) -> bool| match value.get(key) {
        None | Some(Json::Null) => true,
        Some(Json::String(s)) => valid(s),
        _ => false,
    };
    nullable_string("links")
        && formatted("rust_version", is_valid_rust_version)
        && formatted("pubtime", is_valid_pubtime)
        && v_ok
        && features2_ok
}

/// JSON の数値（f64 表現）が `u32` の範囲に収まるか。有限・非負・小数部なし・`u32::MAX` 以下。
///
/// 表記（`2.0`・`2e0` を拒否すること）は呼び出し側が [`Json::is_plain_unsigned_integer`] で別に確かめる。
fn is_u32(n: f64) -> bool {
    n.is_finite() && n >= 0.0 && n.fract() == 0.0 && n <= f64::from(u32::MAX)
}

/// 文字列だけの配列か。
fn is_string_array(value: &Json) -> bool {
    matches!(value, Json::Array(items) if items.iter().all(|i| matches!(i, Json::String(_))))
}

/// `deps` の 1 要素（依存 1 件）が Cargo Book の形か。`name`、`req`（semver の `VersionReq` として
/// 解釈できる文字列。[`is_valid_version_req`]）、`features`（文字列の配列）、
/// `optional`・`default_features`（真偽値）は必須。`kind` は Cargo Book が「必須だが持たない古い項目が
/// 少数ある」とし cargo 自身も省略を許す（`Option`）ため、存在すれば `normal`・`dev`・`build`
/// （[`is_valid_dep_kind`]）か null、`target` は文字列か null であることを検証する。`registry`・`package`・
/// `bindep_target` は文字列または null、`public` は真偽値または null、`artifact` は文字列の配列または null、
/// `lib` は真偽値（cargo の `RegistryDependency` が `Option<_>` / `#[serde(default)] bool` で受けるため、
/// 省略可で、型違いは cargo が読めない）。未知の項目は検証も拒否もしない。
fn is_valid_index_dep(dep: &Json) -> bool {
    if !matches!(dep, Json::Object(_)) {
        return false;
    }
    let string_ok = |key: &str| matches!(dep.get(key), Some(Json::String(_)));
    let bool_ok = |key: &str| matches!(dep.get(key), Some(Json::Bool(_)));
    let nullable_string_ok = |key: &str| {
        matches!(
            dep.get(key),
            None | Some(Json::String(_)) | Some(Json::Null)
        )
    };
    let req_ok = matches!(dep.get("req"), Some(Json::String(r)) if is_valid_version_req(r));
    let kind_ok = match dep.get("kind") {
        None | Some(Json::Null) => true,
        Some(Json::String(k)) => is_valid_dep_kind(k),
        _ => false,
    };
    string_ok("name")
        && req_ok
        && kind_ok
        && dep.get("features").is_some_and(is_string_array)
        && bool_ok("optional")
        && bool_ok("default_features")
        && nullable_string_ok("target")
        && nullable_string_ok("registry")
        && nullable_string_ok("package")
        && nullable_string_ok("bindep_target")
        && matches!(
            dep.get("public"),
            None | Some(Json::Null) | Some(Json::Bool(_))
        )
        && matches!(dep.get("lib"), None | Some(Json::Bool(_)))
        && match dep.get("artifact") {
            None | Some(Json::Null) => true,
            Some(other) => is_string_array(other),
        }
}

/// 1 行を検証して `vers` を返す。
fn check_line(line: &str, crate_name: &str) -> Result<String, LineProblem> {
    // CRLF の行末の `\r`（JSON 空白）は、LF の応答との差を作らないよう 1 つだけ除いて数える。
    let content_len = line.strip_suffix('\r').unwrap_or(line).len();
    if content_len > MAX_LINE_BYTES {
        return Err(LineProblem::TooLong);
    }
    let value = json::parse_strict(line).map_err(|_| LineProblem::NotJson)?;
    if !matches!(value, Json::Object(_)) {
        return Err(LineProblem::NotObject);
    }
    if value.get("name").and_then(Json::as_str) != Some(crate_name) {
        return Err(LineProblem::NameMismatch);
    }
    let vers = value
        .get("vers")
        .and_then(Json::as_str)
        .ok_or(LineProblem::BadVersion)?;
    let without_build = semver_without_build(vers).ok_or(LineProblem::BadVersion)?;
    if !has_required_index_fields(&value) {
        return Err(LineProblem::BadRequiredField);
    }
    Ok(without_build.to_string())
}

/// 取得済みの応答（本文の生バイト列と HTTP status）から判定する純粋関数。
///
/// `version` は呼び出し側が [`semver_without_build`] で検証済みであること（本関数は build metadata を
/// 除いた文字列で比較する。不正な値を渡すと既公開の取りこぼしになるため、`run` が先に検証する）。
fn judge(
    body: &[u8],
    status: u16,
    crate_name: &str,
    version: &str,
) -> Result<Outcome, ResponseError> {
    if status == 404 {
        return Ok(Outcome::NotFound);
    }
    if status != 200 {
        return Err(ResponseError::UnexpectedStatus(status));
    }
    let text = std::str::from_utf8(body).map_err(|_| ResponseError::NotUtf8)?;
    let wanted = semver_without_build(version).unwrap_or(version);
    let mut entries = 0usize;
    let mut listed = false;
    for (index, line) in text.split('\n').enumerate() {
        if is_blank_line(line) {
            continue;
        }
        let vers = check_line(line, crate_name).map_err(|problem| ResponseError::InvalidLine {
            line: index + 1,
            problem,
        })?;
        entries += 1;
        if vers == wanted {
            listed = true;
        }
    }
    if entries == 0 {
        return Err(ResponseError::NoEntries);
    }
    Ok(if listed {
        Outcome::AlreadyPublished
    } else {
        Outcome::Unpublished
    })
}

/// curl による取得の失敗（すべて環境エラー。外部由来の文字列を持たない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FetchError {
    /// `curl` が PATH に無い。
    CurlMissing,
    /// curl を起動できなかった（不在以外）。
    SpawnFailed,
    /// curl が 0 以外で終了した（`None` はシグナル終了）。
    CurlFailed(Option<i32>),
    /// 出力の末尾が `\n` + 3 桁の status になっていない。
    MalformedOutput,
    /// 応答の本文が [`MAX_BODY_BYTES`] を超えた（長さ不明の応答でも読み取りを打ち切る）。
    ResponseTooLarge,
    /// curl の標準出力の読み取り、または終了待ちに失敗した。
    ReadFailed,
    /// 許可されない index のベース URL（[`is_allowed_base_url`]）。通常は `parse_args` が先に拒否する。
    InvalidBaseUrl,
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FetchError::CurlMissing => write!(
                f,
                "curl is not available on this runner. Install curl or use a runner image with curl preinstalled."
            ),
            FetchError::SpawnFailed => write!(f, "failed to start curl."),
            FetchError::CurlFailed(Some(code)) => write!(
                f,
                "failed to reach the crates.io sparse index (curl exit code {code}). Check network reachability to crates.io."
            ),
            FetchError::CurlFailed(None) => write!(
                f,
                "failed to reach the crates.io sparse index (curl was terminated by a signal)."
            ),
            FetchError::MalformedOutput => write!(
                f,
                "unexpected curl output (the HTTP status line is missing or malformed)."
            ),
            FetchError::ResponseTooLarge => write!(
                f,
                "the crates.io sparse index response is larger than the supported size limit."
            ),
            FetchError::ReadFailed => write!(f, "failed to read the output of curl."),
            FetchError::InvalidBaseUrl => write!(f, "the index base URL is not allowed."),
        }
    }
}

/// curl の標準出力（本文 + `\n` + status）を本文と status に分ける。status はちょうど 3 桁の
/// ASCII 数字でなければ `None`。分離は最後の `\n` で行う（本文自体は改行で終わってよい）。
fn split_curl_output(stdout: &[u8]) -> Option<(&[u8], u16)> {
    let newline = stdout.iter().rposition(|b| *b == b'\n')?;
    let (body, rest) = stdout.split_at(newline);
    let digits = &rest[1..];
    if digits.len() != 3 || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let status = digits
        .iter()
        .fold(0u16, |acc, d| acc * 10 + u16::from(d - b'0'));
    Some((body, status))
}

/// 受け入れる応答本文の上限（バイト）。実 index の最大は `web-sys` の約 4.3 MiB（2026-11 実測。次点は
/// `aws-sdk-ec2` の約 1.4 MiB）で、その約 3.7 倍の余裕を持たせた値。上限は fail-closed の安全網
/// （予期しない巨大・無限の応答でメモリを使い切らない）であり、これを超える正しい応答は環境エラーで
/// 停止する。CLI・環境変数では変えられない（弱める経路を作らない）。
const MAX_BODY_BYTES: usize = 16 * 1024 * 1024;

/// curl の出力の末尾（`\n` + 3 桁の status）のバイト数。
const STATUS_TRAILER_BYTES: usize = 4;

/// 応答の読み取りの失敗。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReadError {
    /// 本文が上限を超えた。
    TooLarge,
    /// 読み取り中の I/O エラー。
    Io,
}

/// `reader` から curl の出力（本文 + `\n` + status）を読む。本文が `max_body` バイト以下なら受け入れ
/// （ちょうど上限は受理）、1 バイトでも超えたら、残りを読まずに `TooLarge` を返す。`Read::take` で
/// 読む量を `max_body + 4 + 1` に抑えるため、Content-Length の無い応答（chunked・close 終端）でも
/// メモリは有界になる。
///
/// 超過を検知できるのは `max_body + STATUS_TRAILER_BYTES + 1`（= 上限 + 5）バイトを受信した時点で、
/// 本文と curl の `-w` の末尾（最大 4 バイト）を同じパイプで受けるため、上限を 1〜4 バイト超えた
/// ところで接続が止まった応答は即座には `TooLarge` にできない。その場合は curl の `--max-time`（30 秒）で
/// EOF になり、呼び出し側が取得失敗（環境エラー）として停止する。どちらでも公開は止まる。
fn read_response<R: Read>(reader: R, max_body: usize) -> Result<Vec<u8>, ReadError> {
    let accepted = max_body + STATUS_TRAILER_BYTES;
    let mut buf = Vec::new();
    reader
        .take(accepted as u64 + 1)
        .read_to_end(&mut buf)
        .map_err(|_| ReadError::Io)?;
    if buf.len() > accepted {
        return Err(ReadError::TooLarge);
    }
    Ok(buf)
}

/// curl の出力（所有）を本文と status に分ける。本文は複製せず、受け取った `Vec` を切り詰めて返す。
fn into_body_and_status(mut stdout: Vec<u8>) -> Option<(Vec<u8>, u16)> {
    let (body_len, status) = {
        let (body, status) = split_curl_output(&stdout)?;
        (body.len(), status)
    };
    stdout.truncate(body_len);
    Some((stdout, status))
}

/// 子プロセスを kill し、`wait` して終了状態を回収する（ゾンビを残さない）。`wait` できなかったときは `None`。
/// すでに終了済みの子でも `wait` で終了状態を返す（`kill` の失敗は無視する）。`fetch` が応答を読み切らずに
/// 打ち切る 2 か所から呼ぶ。
fn stop_child(child: &mut Child) -> Option<ExitStatus> {
    let _ = child.kill();
    child.wait().ok()
}

/// crates.io sparse index（`base_url`）から `crate_name` の応答を取得し、(本文の生バイト列, status) を返す。
///
/// `crate_name` は呼び出し側が検証済み（ASCII 英数字・`-`・`_`。[`parse_args`]）であること。
/// `base_url` は [`is_allowed_base_url`] を満たす値だけを受け付ける（満たさなければ curl を起動しない）。
/// curl には**ちょうど 1 つの具体的な URL** を渡し（`--globoff` でグロブを展開させず、検証済みの
/// ベース URL とクレート名だけで組み立てる）、応答も 1 つ・`-w` の status も 1 つという前提で出力を分離する。
/// curl は `-q`（curlrc を読まない）を先頭に付け、`-f`・`-L` は付けない（404 を curl の失敗と取り違えず、
/// リダイレクトを追わない）。URL は `--url` で渡し、先頭が `-` の値をオプションと解釈させない。
/// stdout は生バイトのまま [`MAX_BODY_BYTES`] までだけ読み（超えたら curl を kill して待ち、固定の環境
/// エラー。404 の応答にも適用する）、curl の stderr は `/dev/null` へ捨てる（外部由来の文字列を出力へ
/// 出さず、読まないパイプで curl を詰まらせない）。処理時間の上限は curl の `--connect-timeout`/
/// `--max-time` と、呼び出し元ジョブの `timeout-minutes` に依存する（xtask 自身にはデッドラインを持たない。
/// curl が応答の途中で止まっても、`--max-time` で curl が終了すれば読み取りは EOF になる）。
fn fetch(base_url: &str, crate_name: &str) -> Result<(Vec<u8>, u16), FetchError> {
    if !is_allowed_base_url(base_url) {
        return Err(FetchError::InvalidBaseUrl);
    }
    // 許可された値は既定（https）か、ループバック（http）のどちらかだけ。
    let loopback = base_url != DEFAULT_INDEX_BASE_URL;
    let url = format!(
        "{}/{}",
        base_url.trim_end_matches('/'),
        index_path(&crate_name.to_ascii_lowercase())
    );
    let mut command = Command::new("curl");
    command.args([
        "-q",
        "-sS",
        "--connect-timeout",
        "10",
        "--max-time",
        "30",
        // URL のグロブ（`{a,b}`・`[1-2]`）を展開しない。展開されると複数の応答が 1 つの出力に連なる。
        "--globoff",
        // 実際に使うスキームだけを許す（既定は https、ループバックは http）。
        "--proto",
        if loopback { "=http" } else { "=https" },
    ]);
    if loopback {
        // 擬似サーバーへの接続は環境のプロキシ設定（http_proxy・ALL_PROXY 等）を経由しない。
        // 本番（https の index.crates.io）のプロキシの挙動は変えない。
        command.args(["--noproxy", "*"]);
    }
    let mut child = command
        .args(["-w", "\n%{http_code}", "--url"])
        .arg(&url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| match e.kind() {
            ErrorKind::NotFound => FetchError::CurlMissing,
            _ => FetchError::SpawnFailed,
        })?;
    let Some(stdout) = child.stdout.take() else {
        let _ = stop_child(&mut child);
        return Err(FetchError::ReadFailed);
    };
    let read = read_response(stdout, MAX_BODY_BYTES);
    let output = match read {
        Ok(output) => output,
        Err(e) => {
            // 読むのをやめた curl は、書き込み先が閉じたパイプで止まるか SIGPIPE で終わるまで
            // 残り得るため、確実に終了させて `wait` する（ゾンビを残さない）。
            let _ = stop_child(&mut child);
            return Err(match e {
                ReadError::TooLarge => FetchError::ResponseTooLarge,
                ReadError::Io => FetchError::ReadFailed,
            });
        }
    };
    let status = child.wait().map_err(|_| FetchError::ReadFailed)?;
    if !status.success() {
        return Err(FetchError::CurlFailed(status.code()));
    }
    into_body_and_status(output).ok_or(FetchError::MalformedOutput)
}

/// コマンドライン引数。
#[derive(Debug, Clone, PartialEq, Eq)]
struct Options {
    crate_name: String,
    version: String,
    index_base_url: String,
}

/// 引数不備の理由（固定文。入力値は含めない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UsageError {
    UnknownArgument,
    MissingValue,
    EmptyValue,
    Duplicate,
    CrateRequired,
    VersionRequired,
    InvalidCrateName,
    InvalidVersion,
    InvalidIndexBaseUrl,
}

impl fmt::Display for UsageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            UsageError::UnknownArgument => "unknown argument",
            UsageError::MissingValue => "an option is missing its value",
            UsageError::EmptyValue => "an option has an empty value",
            UsageError::Duplicate => "an option was given more than once",
            UsageError::CrateRequired => "`--crate <NAME>` is required",
            UsageError::VersionRequired => "`--version <VER>` is required",
            UsageError::InvalidCrateName => {
                "`--crate` is not a valid crates.io crate name (an ASCII letter first, then ASCII letters, digits, `-` or `_`; at most 64 characters)"
            }
            UsageError::InvalidVersion => "`--version` is not a valid SemVer 2.0.0 version",
            UsageError::InvalidIndexBaseUrl => {
                "`--index-base-url` is not an allowed value (only the default, or a loopback test server `http://127.0.0.1:<port>`)"
            }
        };
        write!(f, "{text}")
    }
}

/// crates.io が新規公開時に課すクレート名の最大長（文字数。ASCII のみ許すのでバイト数と同じ）。
const MAX_CRATE_NAME_LEN: usize = 64;

/// crates.io のクレート名の規則を満たすか。照会前に適用し、URL への混入とオプションの取り違えを防ぐ。
///
/// 規則は crates.io のソース（`crates/crates_io_validation` の `validate_crate_name`）に合わせる:
/// (1) 空でない、(2) 64 文字以下、(3) 先頭は ASCII 英字（数字・`_`・`-`・非 ASCII は不可）、
/// (4) 以降は ASCII 英数字・`-`・`_`。Cargo Book（manifest の `name`）は英数字・`-`・`_` のみで空でないこと
/// だけを求めるが、crates.io への公開はより狭い上の規則による。これ以上の規則（予約名・Windows の
/// 予約デバイス名など）は足さない。この規則は新規公開に対するもので、規則の導入前に公開された先頭が数字・
/// `_` の古い名前は受け付けない（fail-closed。本コマンドの呼び出し元は `fandhe-*` の実在クレートだけ）。
fn is_valid_crate_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    let Some((first, rest)) = bytes.split_first() else {
        return false;
    };
    bytes.len() <= MAX_CRATE_NAME_LEN
        && first.is_ascii_alphabetic()
        && rest
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'-' || *b == b'_')
}

/// ループバックの擬似サーバーのポート（1〜65535 の 10 進数、先頭ゼロ・符号なし）か。
fn is_valid_port(port: &str) -> bool {
    !port.is_empty()
        && port.len() <= 5
        && port.bytes().all(|b| b.is_ascii_digit())
        && !port.starts_with('0')
        && port.parse::<u32>().is_ok_and(|n| n <= 65535)
}

/// `--index-base-url`（テスト専用の差し替え口）として許可する値か。許可するのは、既定値
/// （[`DEFAULT_INDEX_BASE_URL`]）との完全一致と、ループバックの擬似サーバー
/// `http://127.0.0.1:<ポート>`（末尾の `/` は 1 つまで）だけ。パス・クエリ・フラグメント・認証情報・
/// 空白・別のホスト（`localhost` を含む）・他のスキーム・curl の URL グロブ（`{}`・`[]`）になり得る
/// 文字はすべて拒否する。差し替え口を、任意の宛先やファイルへ向けられる経路にしないための実装上の強制。
fn is_allowed_base_url(url: &str) -> bool {
    if url == DEFAULT_INDEX_BASE_URL {
        return true;
    }
    let Some(rest) = url.strip_prefix("http://127.0.0.1:") else {
        return false;
    };
    is_valid_port(rest.strip_suffix('/').unwrap_or(rest))
}

/// 引数を解釈する（純粋関数）。各オプションは 1 回だけ指定でき、空の値は拒否する
/// （`--` 始まりの値も値として読み、クレート名・版としての検証で落とす）。`--version` は厳密な SemVer 2.0.0 でなければならない
/// （ワークフローの形式検証は `01.2.3` なども通す緩い形式のため、ここで止める）。
fn parse_args(args: &[String]) -> Result<Options, UsageError> {
    let mut crate_name: Option<String> = None;
    let mut version: Option<String> = None;
    let mut index_base_url: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let slot = match args[i].as_str() {
            "--crate" => &mut crate_name,
            "--version" => &mut version,
            "--index-base-url" => &mut index_base_url,
            _ => return Err(UsageError::UnknownArgument),
        };
        let value = args.get(i + 1).ok_or(UsageError::MissingValue)?;
        if value.is_empty() {
            return Err(UsageError::EmptyValue);
        }
        if slot.is_some() {
            return Err(UsageError::Duplicate);
        }
        *slot = Some(value.clone());
        i += 2;
    }
    let crate_name = crate_name.ok_or(UsageError::CrateRequired)?;
    let version = version.ok_or(UsageError::VersionRequired)?;
    if !is_valid_crate_name(&crate_name) {
        return Err(UsageError::InvalidCrateName);
    }
    if semver_without_build(&version).is_none() {
        return Err(UsageError::InvalidVersion);
    }
    if let Some(url) = &index_base_url {
        if !is_allowed_base_url(url) {
            return Err(UsageError::InvalidIndexBaseUrl);
        }
    }
    Ok(Options {
        crate_name,
        version,
        index_base_url: index_base_url.unwrap_or_else(|| DEFAULT_INDEX_BASE_URL.to_string()),
    })
}

/// `result=` の値。
fn result_name(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::NotFound => "NOT_FOUND",
        Outcome::Unpublished => "UNPUBLISHED",
        Outcome::AlreadyPublished => "ALREADY_PUBLISHED",
    }
}

/// 標準出力へ 1 行出す。書き込みに失敗（閉じたパイプ等）してもパニックせず、判定と終了コードを変えない
/// （`println!` は失敗時にパニックし、既公開の停止が別の異常終了に置き換わるため使わない）。
fn out_line(line: &str) {
    let _ = writeln!(std::io::stdout().lock(), "{line}");
}

/// 標準エラーへ 1 行出す（失敗しても同様にパニックしない）。
fn err_line(line: &str) {
    let _ = writeln!(std::io::stderr().lock(), "{line}");
}

/// `check-release-index` サブコマンドの本体。呼び出し元は `release.yml` の既公開バージョン検証ステップ
/// （`cargo run -p xtask -- check-release-index --crate <NAME> --version <VER>`）。
pub fn run(args: &[String]) -> ExitCode {
    let options = match parse_args(args) {
        Ok(options) => options,
        Err(e) => {
            err_line(&format!("xtask check-release-index: usage error: {e}"));
            return ExitCode::from(2);
        }
    };
    let (body, status) = match fetch(&options.index_base_url, &options.crate_name) {
        Ok(response) => response,
        Err(e) => {
            out_line("release-index-check: result=ENVIRONMENT_ERROR");
            err_line(&format!(
                "environment error: xtask check-release-index: {e}"
            ));
            return ExitCode::FAILURE;
        }
    };
    match judge(&body, status, &options.crate_name, &options.version) {
        Ok(outcome) => {
            out_line(&format!(
                "release-index-check: result={} status={status:03}",
                result_name(outcome)
            ));
            if outcome == Outcome::AlreadyPublished {
                err_line(
                    "xtask check-release-index: the requested version is already published on crates.io.",
                );
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            out_line(&format!(
                "release-index-check: result=ENVIRONMENT_ERROR status={status:03}"
            ));
            err_line(&format!(
                "environment error: xtask check-release-index: {e}"
            ));
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CRATE: &str = "demo-crate";
    /// 64 桁の 16 進数（必須項目 `cksum` の有効な値）。
    const CKSUM: &str = "0123456789abcdefABCDEF0123456789abcdef0123456789abcdef0123456789";
    /// `name`・`vers` 以外の必須項目（有効な値）を、先頭にカンマ付きで並べた文字列リテラル。
    /// `concat!` で固定の行リテラルへ差し込むためマクロにしている。
    macro_rules! req {
        () => {
            ",\"deps\":[],\"cksum\":\"0123456789abcdefABCDEF0123456789abcdef0123456789abcdef0123456789\",\"features\":{},\"yanked\":false"
        };
    }

    /// 正規形のエントリ 1 行（`name`・`vers` 以外は index の実際の形に近いダミー）。
    fn entry(name: &str, vers: &str) -> String {
        format!(
            "{{\"name\":\"{name}\",\"vers\":\"{vers}\",\"deps\":[],\"cksum\":\"{CKSUM}\",\"features\":{{}},\"yanked\":false}}\n"
        )
    }

    fn body(versions: &[&str]) -> String {
        versions.iter().map(|v| entry(CRATE, v)).collect()
    }

    fn judge_str(text: &str, status: u16, version: &str) -> Result<Outcome, ResponseError> {
        judge(text.as_bytes(), status, CRATE, version)
    }

    #[test]
    fn semver_accepts_valid_versions_and_strips_build_metadata() {
        for (input, stripped) in [
            ("0.0.0", "0.0.0"),
            ("1.2.3", "1.2.3"),
            ("10.20.30", "10.20.30"),
            ("1.0.0-rc.1", "1.0.0-rc.1"),
            ("1.0.0-0", "1.0.0-0"),
            ("1.0.0-alpha-1", "1.0.0-alpha-1"),
            ("1.0.0-0a", "1.0.0-0a"),
            ("1.0.0-a.01b", "1.0.0-a.01b"),
            ("1.0.0--", "1.0.0--"),
            ("1.0.0+build.5", "1.0.0"),
            ("1.0.0+001", "1.0.0"),
            ("1.0.0-rc.1+build-1.01", "1.0.0-rc.1"),
            ("99999999999999999999999.0.0", "99999999999999999999999.0.0"),
        ] {
            assert_eq!(semver_without_build(input), Some(stripped), "{input}");
        }
    }

    #[test]
    fn semver_rejects_invalid_versions() {
        for input in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "01.2.3",
            "1.02.3",
            "1.2.03",
            "v1.2.3",
            " 1.2.3",
            "1.2.3 ",
            "1.2.3\n",
            "1.2.3-",
            "1.2.3-.a",
            "1.2.3-a.",
            "1.2.3-a..b",
            "1.2.3-01",
            "1.2.3-a.01",
            "1.2.3-a_b",
            "1.2.3+",
            "1.2.3+a..b",
            "1.2.3+a+b",
            "1.2.3+a_b",
            "1.2.3-rc.1+",
            "1..3",
            "a.b.c",
            "1.2.3-\u{e9}",
            "1.2.3+\u{e9}",
            "١.٢.٣",
            "+1.2.3",
            "-1.2.3",
        ] {
            assert_eq!(semver_without_build(input), None, "{input:?}");
        }
    }

    #[test]
    fn status_404_is_not_found_without_reading_the_body() {
        assert_eq!(
            judge(b"\xff\xfe", 404, CRATE, "1.0.0"),
            Ok(Outcome::NotFound)
        );
        assert_eq!(judge(b"", 404, CRATE, "1.0.0"), Ok(Outcome::NotFound));
    }

    #[test]
    fn statuses_other_than_200_and_404_are_environment_errors() {
        for status in [
            100, 201, 204, 206, 299, 301, 302, 304, 400, 403, 410, 429, 500, 503, 0, 999,
        ] {
            assert_eq!(
                judge_str(&body(&["0.9.0"]), status, "1.0.0"),
                Err(ResponseError::UnexpectedStatus(status)),
                "{status}"
            );
        }
    }

    #[test]
    fn exact_version_among_entries_is_already_published() {
        assert_eq!(
            judge_str(&body(&["1.0.1", "1.0.0", "1.0.2"]), 200, "1.0.0"),
            Ok(Outcome::AlreadyPublished)
        );
        assert_eq!(
            judge_str(&body(&["1.0.0-rc.1"]), 200, "1.0.0-rc.1"),
            Ok(Outcome::AlreadyPublished)
        );
    }

    #[test]
    fn near_miss_versions_are_not_already_published() {
        for (listed, wanted) in [
            ("1.0.0-rc-1", "1.0.0-rc.1"),
            ("1.0.0-rc.1", "1.0.0"),
            ("1.0.0", "1.0.0-rc.1"),
            ("11.0.0", "1.0.0"),
            ("0.1.10", "0.1.1"),
            ("1.0.0-rc.10", "1.0.0-rc.1"),
        ] {
            assert_eq!(
                judge_str(&body(&[listed]), 200, wanted),
                Ok(Outcome::Unpublished),
                "{listed} / {wanted}"
            );
        }
        assert_eq!(
            judge_str(&body(&["1.0.1", "1.0.2", "0.9.0"]), 200, "1.0.0"),
            Ok(Outcome::Unpublished)
        );
    }

    #[test]
    fn build_metadata_is_ignored_when_matching() {
        for (listed, wanted) in [
            ("1.0.0+build.5", "1.0.0+build.5"),
            ("1.0.0+build.5", "1.0.0"),
            ("1.0.0", "1.0.0+build.5"),
            ("1.0.0+a", "1.0.0+b"),
            ("1.0.0-rc.1+a", "1.0.0-rc.1"),
        ] {
            assert_eq!(
                judge_str(&body(&[listed]), 200, wanted),
                Ok(Outcome::AlreadyPublished),
                "{listed} / {wanted}"
            );
        }
    }

    #[test]
    fn empty_or_blank_only_bodies_are_rejected() {
        for text in ["", "\n", "\n\n", " \t\r\n", "   "] {
            assert_eq!(
                judge_str(text, 200, "1.0.0"),
                Err(ResponseError::NoEntries),
                "{text:?}"
            );
        }
    }

    #[test]
    fn blank_lines_between_valid_lines_are_ignored() {
        let valid = body(&["0.9.0", "0.8.0"]);
        for text in [
            valid.trim_end_matches('\n').to_string(),
            format!("\n  \n{valid}\t\n\n{valid}   \n\n"),
            format!("{valid}\r\n"),
        ] {
            assert_eq!(judge_str(&text, 200, "1.0.0"), Ok(Outcome::Unpublished));
        }
    }

    #[test]
    fn every_non_blank_line_must_be_valid_even_if_other_lines_are() {
        let valid = body(&["0.9.0", "0.8.0"]);
        let cases: Vec<(&str, String, usize, LineProblem)> = vec![
            ("truncated-tail", format!("{valid}{{\"name\":\"demo-crate\",\"vers\":\"1.0."), 3, LineProblem::NotJson),
            ("truncated-fragment-only", "{\"vers\":\"0.9.0".to_string(), 1, LineProblem::NotJson),
            ("garbage-tail", format!("{valid}not json\n"), 3, LineProblem::NotJson),
            ("garbage-head", format!("not json\n{valid}"), 1, LineProblem::NotJson),
            ("html-error-page", "<html><body><h1>502 Bad Gateway</h1></body></html>\n".to_string(), 1, LineProblem::NotJson),
            ("plain-word", "versions are temporarily unavailable\n".to_string(), 1, LineProblem::NotJson),
            ("non-object-array", format!("{valid}[1]\n"), 3, LineProblem::NotObject),
            ("non-object-string", format!("{valid}\"x\"\n"), 3, LineProblem::NotObject),
            ("no-name", format!("{valid}{{\"vers\":\"0.7.0\"}}\n"), 3, LineProblem::NameMismatch),
            ("no-vers", format!("{valid}{{\"name\":\"demo-crate\"}}\n"), 3, LineProblem::BadVersion),
            ("empty-vers", format!("{valid}{{\"name\":\"demo-crate\",\"vers\":\"\"}}\n"), 3, LineProblem::BadVersion),
            ("vers-not-string", format!("{valid}{{\"name\":\"demo-crate\",\"vers\":1}}\n"), 3, LineProblem::BadVersion),
            ("vers-null", format!("{valid}{{\"name\":\"demo-crate\",\"vers\":null}}\n"), 3, LineProblem::BadVersion),
            ("vers-nested-only", "{\"name\":\"demo-crate\",\"x\":{\"vers\":\"0.9.0\"}}\n".to_string(), 1, LineProblem::BadVersion),
            ("vers-not-semver", format!("{valid}{{\"name\":\"demo-crate\",\"vers\":\"1a0b0\"}}\n"), 3, LineProblem::BadVersion),
            ("vers-leading-zero", format!("{valid}{{\"name\":\"demo-crate\",\"vers\":\"01.0.0\"}}\n"), 3, LineProblem::BadVersion),
            ("vers-two-parts", format!("{valid}{{\"name\":\"demo-crate\",\"vers\":\"1.0\"}}\n"), 3, LineProblem::BadVersion),
            ("name-other-crate", format!("{valid}{}", entry("other-crate", "0.7.0")), 3, LineProblem::NameMismatch),
            ("name-case-differs", format!("{valid}{}", entry("Demo-Crate", "0.7.0")), 3, LineProblem::NameMismatch),
            ("name-underscore-differs", format!("{valid}{}", entry("demo_crate", "0.7.0")), 3, LineProblem::NameMismatch),
            ("name-prefix-only", format!("{valid}{}", entry("demo", "0.7.0")), 3, LineProblem::NameMismatch),
            ("name-not-string", format!("{valid}{{\"name\":1,\"vers\":\"0.7.0\"}}\n"), 3, LineProblem::NameMismatch),
            ("nul-in-line", format!("{valid}{{\"name\":\"demo-crate\",\"vers\":\"0.7.0\"\0}}\n"), 3, LineProblem::NotJson),
            ("nan", format!("{valid}{{\"name\":\"demo-crate\",\"vers\":\"0.7.0\",\"x\":NaN}}\n"), 3, LineProblem::NotJson),
            ("infinity", format!("{valid}{{\"name\":\"demo-crate\",\"vers\":\"0.7.0\",\"x\":Infinity}}\n"), 3, LineProblem::NotJson),
            ("leading-zero-number", format!("{valid}{{\"name\":\"demo-crate\",\"vers\":\"0.7.0\",\"x\":01}}\n"), 3, LineProblem::NotJson),
            ("duplicate-vers", format!("{valid}{{\"name\":\"demo-crate\",\"vers\":\"0.2.0\",\"vers\":\"0.1.0\"}}\n"), 3, LineProblem::NotJson),
            ("duplicate-name", format!("{valid}{{\"name\":\"demo-crate\",\"name\":\"demo-crate\",\"vers\":\"0.1.0\"}}\n"), 3, LineProblem::NotJson),
            ("duplicate-vers-escaped", format!("{valid}{{\"vers\":\"0.2.0\",\"\\u0076ers\":\"0.1.0\",\"name\":\"demo-crate\"}}\n"), 3, LineProblem::NotJson),
            ("bom-head", format!("\u{feff}{valid}"), 1, LineProblem::NotJson),
            ("nbsp-line", format!("{valid}\u{a0}\n"), 3, LineProblem::NotJson),
            ("vt-line", format!("{valid}\u{b}\n"), 3, LineProblem::NotJson),
            ("ff-line", format!("{valid}\u{c}\n"), 3, LineProblem::NotJson),
            ("line-separator-line", format!("{valid}\u{2028}\n"), 3, LineProblem::NotJson),
            ("two-values-on-one-line", format!("{valid}{{\"name\":\"demo-crate\",\"vers\":\"0.6.0\"}}{{\"name\":\"demo-crate\",\"vers\":\"0.5.0\"}}\n"), 3, LineProblem::NotJson),
            ("bad-escape", format!("{valid}{{\"name\":\"demo-crate\",\"vers\":\"0.\\x\"}}\n"), 3, LineProblem::NotJson),
            ("lone-surrogate", format!("{valid}{{\"name\":\"demo-crate\",\"vers\":\"0.7.0\",\"x\":\"\\ud800\"}}\n"), 3, LineProblem::NotJson),
        ];
        for (name, text, line, problem) in cases {
            assert_eq!(
                judge_str(&text, 200, "1.0.0"),
                Err(ResponseError::InvalidLine { line, problem }),
                "[{name}]"
            );
        }
    }

    /// 任意項目は省略・null・正しい型を受理し、型違いは環境エラーにする。未知の項目は受理する。
    /// 型は cargo の `IndexPackage` / `RegistryDependency` に合わせる。
    #[test]
    fn optional_fields_are_type_checked_like_cargo() {
        let valid = body(&["0.9.0"]);
        let h64 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let row = |extra: &str| {
            format!(
                "{{\"name\":\"demo-crate\",\"vers\":\"0.7.0\",\"deps\":[],\"cksum\":\"{h64}\",\"features\":{{}},\"yanked\":false{extra}}}\n"
            )
        };
        let dep_row = |extra: &str| {
            let dep = format!(
                "{{\"name\":\"serde\",\"req\":\"^1\",\"features\":[],\"optional\":false,\"default_features\":true{extra}}}"
            );
            format!(
                "{{\"name\":\"demo-crate\",\"vers\":\"0.7.0\",\"deps\":[{dep}],\"cksum\":\"{h64}\",\"features\":{{}},\"yanked\":false}}\n"
            )
        };
        let accepted: Vec<(&str, String)> = vec![
            ("none", row("")),
            ("links-str", row(",\"links\":\"z\"")),
            ("links-null", row(",\"links\":null")),
            ("v-1", row(",\"v\":1")),
            ("v-2", row(",\"v\":2")),
            ("v-0", row(",\"v\":0")),
            ("v-u32-max", row(",\"v\":4294967295")),
            ("v-null", row(",\"v\":null")),
            ("features2-obj", row(",\"features2\":{\"a\":[\"dep:b\"]}")),
            ("features2-null", row(",\"features2\":null")),
            ("rust-version-str", row(",\"rust_version\":\"1.70\"")),
            ("rust-version-null", row(",\"rust_version\":null")),
            ("pubtime-str", row(",\"pubtime\":\"2025-11-12T19:30:12Z\"")),
            ("pubtime-null", row(",\"pubtime\":null")),
            ("unknown-fields", row(",\"future\":[1,{},null],\"v\":2")),
            ("registry-str", dep_row(",\"registry\":\"r\"")),
            ("registry-null", dep_row(",\"registry\":null")),
            ("package-str", dep_row(",\"package\":\"p\"")),
            ("package-null", dep_row(",\"package\":null")),
            ("public-true", dep_row(",\"public\":true")),
            ("public-null", dep_row(",\"public\":null")),
            ("artifact-arr", dep_row(",\"artifact\":[\"bin\"]")),
            ("artifact-null", dep_row(",\"artifact\":null")),
            ("bindep-target-str", dep_row(",\"bindep_target\":\"t\"")),
            ("lib-bool", dep_row(",\"lib\":true")),
            ("dep-unknown", dep_row(",\"future\":1")),
        ];
        for (name, text) in &accepted {
            assert_eq!(
                judge_str(&format!("{valid}{text}"), 200, "1.0.0"),
                Ok(Outcome::Unpublished),
                "[{name}]"
            );
        }
        let rejected: Vec<(&str, String)> = vec![
            ("links-number", row(",\"links\":1")),
            ("links-array", row(",\"links\":[]")),
            ("v-string", row(",\"v\":\"2\"")),
            ("v-fraction", row(",\"v\":1.5")),
            ("v-negative", row(",\"v\":-1")),
            ("v-over-u32", row(",\"v\":4294967296")),
            ("v-2-float-form", row(",\"v\":2.0")),
            ("v-2-exp-lower", row(",\"v\":2e0")),
            ("v-2-exp-upper", row(",\"v\":2E0")),
            ("v-negative-zero", row(",\"v\":-0")),
            ("v-zero-fraction", row(",\"v\":0.0")),
            ("v-huge", row(",\"v\":1e400")),
            ("v-bool", row(",\"v\":true")),
            ("features2-array", row(",\"features2\":[]")),
            (
                "features2-string-value",
                row(",\"features2\":{\"a\":\"b\"}"),
            ),
            ("features2-bad-item", row(",\"features2\":{\"a\":[1]}")),
            ("rust-version-number", row(",\"rust_version\":1.7")),
            ("pubtime-number", row(",\"pubtime\":1")),
            ("registry-number", dep_row(",\"registry\":1")),
            ("package-bool", dep_row(",\"package\":false")),
            ("public-string", dep_row(",\"public\":\"true\"")),
            ("artifact-string", dep_row(",\"artifact\":\"bin\"")),
            ("artifact-bad-item", dep_row(",\"artifact\":[1]")),
            ("bindep-target-number", dep_row(",\"bindep_target\":1")),
            ("lib-null", dep_row(",\"lib\":null")),
            ("lib-string", dep_row(",\"lib\":\"x\"")),
        ];
        for (name, text) in &rejected {
            assert_eq!(
                judge_str(&format!("{valid}{text}"), 200, "1.0.0"),
                Err(ResponseError::InvalidLine {
                    line: 2,
                    problem: LineProblem::BadRequiredField
                }),
                "[{name}]"
            );
        }
    }

    /// 書式つきの 4 項目（`deps[].req`・`deps[].kind`・`rust_version`・`pubtime`）は、cargo が読み込み時に
    /// 受け入れる書式だけを受理する。受理・拒否の例を表で固定する（書式そのものの網羅は
    /// `release_index_formats` の単体テストが持つ）。
    #[test]
    fn formatted_fields_are_validated_like_cargo() {
        let valid = body(&["0.9.0"]);
        let h64 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let row = |extra: &str| {
            format!(
                "{{\"name\":\"demo-crate\",\"vers\":\"0.7.0\",\"deps\":[],\"cksum\":\"{h64}\",\"features\":{{}},\"yanked\":false{extra}}}\n"
            )
        };
        let dep_row = |req: &str, kind: &str| {
            let dep = format!(
                "{{\"name\":\"serde\",\"req\":\"{req}\",\"features\":[],\"optional\":false,\"default_features\":true{kind}}}"
            );
            format!(
                "{{\"name\":\"demo-crate\",\"vers\":\"0.7.0\",\"deps\":[{dep}],\"cksum\":\"{h64}\",\"features\":{{}},\"yanked\":false}}\n"
            )
        };
        let mut accepted: Vec<(String, String)> = Vec::new();
        let mut rejected: Vec<(String, String)> = Vec::new();
        for req in [
            "^1.0",
            "1",
            ">=1.2, <2",
            "~1.2.3",
            "=1.0.0-beta.1",
            "*",
            "1.*",
            ">= 1.2",
            "1.2.x",
            "^0.2.3, <0.2.9",
            "1.2.3+build",
        ] {
            accepted.push((format!("req {req}"), dep_row(req, "")));
        }
        for req in [
            "foo", "1.2.3.4", ">>1", "1,", "^", "", "01", "*, 1", "1.*.3", "1.2.3-", "!=1",
        ] {
            rejected.push((format!("req {req:?}"), dep_row(req, "")));
        }
        for kind in ["normal", "dev", "build"] {
            accepted.push((
                format!("kind {kind}"),
                dep_row("^1", &format!(",\"kind\":\"{kind}\"")),
            ));
        }
        accepted.push(("kind null".into(), dep_row("^1", ",\"kind\":null")));
        accepted.push(("kind omitted".into(), dep_row("^1", "")));
        for kind in ["Normal", "test", "", "DEV", "development"] {
            rejected.push((
                format!("kind {kind:?}"),
                dep_row("^1", &format!(",\"kind\":\"{kind}\"")),
            ));
        }
        for rv in ["1", "1.70", "1.70.0", "1.31"] {
            accepted.push((
                format!("rust_version {rv}"),
                row(&format!(",\"rust_version\":\"{rv}\"")),
            ));
        }
        for rv in [
            "",
            "foo",
            "1.70.0-nightly",
            "1.70.0+b",
            "^1.70",
            ">=1.70",
            "1.*",
            "1.2.3.4",
        ] {
            rejected.push((
                format!("rust_version {rv:?}"),
                row(&format!(",\"rust_version\":\"{rv}\"")),
            ));
        }
        for pt in [
            "2025-11-12T19:30:12Z",
            "2014-12-05T20:20:39Z",
            "2024-02-29T00:00:00Z",
        ] {
            accepted.push((
                format!("pubtime {pt}"),
                row(&format!(",\"pubtime\":\"{pt}\"")),
            ));
        }
        for pt in [
            "",
            "yesterday",
            "2025-11-12 19:30:12Z",
            "2025-11-12T19:30:12",
            "2025-11-12T19:30:12+00:00",
            "2025-11-12T19:30:12.5Z",
            "2025-02-30T00:00:00Z",
            "2025-13-01T00:00:00Z",
            "2025-11-12T9:30:12Z",
        ] {
            rejected.push((
                format!("pubtime {pt:?}"),
                row(&format!(",\"pubtime\":\"{pt}\"")),
            ));
        }
        for (name, text) in &accepted {
            assert_eq!(
                judge_str(&format!("{valid}{text}"), 200, "1.0.0"),
                Ok(Outcome::Unpublished),
                "[{name}] は受理"
            );
        }
        for (name, text) in &rejected {
            assert_eq!(
                judge_str(&format!("{valid}{text}"), 200, "1.0.0"),
                Err(ResponseError::InvalidLine {
                    line: 2,
                    problem: LineProblem::BadRequiredField
                }),
                "[{name}] は拒否"
            );
        }
    }

    /// `deps` の要素・`features` の値の型を検証する（Cargo Book の Registry Index）。
    #[test]
    fn dep_elements_and_feature_values_are_type_checked() {
        let valid = body(&["0.9.0"]);
        let h64 = "0123456789abcdefABCDEF0123456789abcdef0123456789abcdef0123456789";
        let line = |deps: &str, features: &str| {
            format!(
                "{{\"name\":\"demo-crate\",\"vers\":\"0.7.0\",\"deps\":{deps},\"cksum\":\"{h64}\",\"features\":{features},\"yanked\":false}}\n"
            )
        };
        let dep = |fields: &str| format!("[{{{fields}}}]");
        let base = "\"name\":\"serde\",\"req\":\"^1.0\",\"features\":[\"derive\"],\"optional\":false,\"default_features\":true";
        let accepted: Vec<(&str, String)> = vec![
            ("empty", line("[]", "{}")),
            ("base-without-target-and-kind", line(&dep(base), "{}")),
            (
                "target-and-kind-null",
                line(&dep(&format!("{base},\"target\":null,\"kind\":null")), "{}"),
            ),
            (
                "target-and-kind-strings",
                line(
                    &dep(&format!("{base},\"target\":\"cfg(windows)\",\"kind\":\"dev\"")),
                    "{\"default\":[],\"derive\":[\"dep:serde_derive\",\"x/y\"]}",
                ),
            ),
            (
                "optional-and-unknown-fields",
                line(
                    &dep(&format!("{base},\"registry\":null,\"package\":\"p\",\"public\":true,\"zzz\":[1,{{}}]")),
                    "{}",
                ),
            ),
            ("several-deps", line(&format!("[{{{base}}},{{{base}}}]"), "{}")),
        ];
        for (name, text) in &accepted {
            assert_eq!(
                judge_str(&format!("{valid}{text}"), 200, "1.0.0"),
                Ok(Outcome::Unpublished),
                "[{name}]"
            );
        }
        let without = |key: &str| {
            let fields: Vec<&str> = base
                .split(",\"")
                .map(|f| f.trim_start_matches('"'))
                .filter(|f| !f.starts_with(&format!("{key}\":")))
                .collect();
            fields
                .iter()
                .map(|f| format!("\"{f}"))
                .collect::<Vec<_>>()
                .join(",")
        };
        let mut rejected: Vec<(String, String)> = vec![
            ("dep-not-object".into(), line("[1]", "{}")),
            ("dep-null".into(), line("[null]", "{}")),
            ("dep-array".into(), line("[[]]", "{}")),
            ("dep-string".into(), line("[\"serde\"]", "{}")),
            (
                "good-then-bad".into(),
                line(&format!("[{{{base}}},3]"), "{}"),
            ),
            (
                "target-number".into(),
                line(&dep(&format!("{base},\"target\":1")), "{}"),
            ),
            (
                "kind-bool".into(),
                line(&dep(&format!("{base},\"kind\":false")), "{}"),
            ),
            (
                "kind-array".into(),
                line(&dep(&format!("{base},\"kind\":[]")), "{}"),
            ),
            ("feature-value-string".into(), line("[]", "{\"a\":\"b\"}")),
            ("feature-value-null".into(), line("[]", "{\"a\":null}")),
            ("feature-value-object".into(), line("[]", "{\"a\":{}}")),
            ("feature-element-number".into(), line("[]", "{\"a\":[1]}")),
            ("feature-element-null".into(), line("[]", "{\"a\":[null]}")),
            (
                "feature-second-value-bad".into(),
                line("[]", "{\"a\":[],\"b\":true}"),
            ),
        ];
        for key in ["name", "req", "features", "optional", "default_features"] {
            rejected.push((format!("dep-{key}-absent"), line(&dep(&without(key)), "{}")));
        }
        for (key, bad) in [
            ("name", "1"),
            ("name", "null"),
            ("req", "null"),
            ("req", "[]"),
            ("features", "\"derive\""),
            ("features", "null"),
            ("features", "[1]"),
            ("features", "[null]"),
            ("features", "{}"),
            ("optional", "\"false\""),
            ("optional", "null"),
            ("optional", "0"),
            ("default_features", "\"true\""),
            ("default_features", "null"),
            ("default_features", "1"),
        ] {
            let fields = format!("{},\"{key}\":{bad}", without(key));
            rejected.push((format!("dep-{key}-{bad}"), line(&dep(&fields), "{}")));
        }
        for (name, text) in &rejected {
            assert_eq!(
                judge_str(&format!("{valid}{text}"), 200, "1.0.0"),
                Err(ResponseError::InvalidLine {
                    line: 2,
                    problem: LineProblem::BadRequiredField
                }),
                "[{name}]"
            );
        }
    }

    /// 必須項目（`deps`・`cksum`・`features`・`yanked`）の欠落と型違いは、他の行が正しくても停止する。
    #[test]
    fn missing_or_mistyped_required_fields_stop_the_run() {
        let valid = body(&["0.9.0"]);
        let h64 = "0123456789abcdefABCDEF0123456789abcdef0123456789abcdef0123456789";
        let line = |deps: &str, cksum: &str, features: &str, yanked: &str| {
            let mut fields = vec![
                "\"name\":\"demo-crate\"".to_string(),
                "\"vers\":\"0.7.0\"".to_string(),
            ];
            for (key, value) in [
                ("deps", deps),
                ("cksum", cksum),
                ("features", features),
                ("yanked", yanked),
            ] {
                if value != "<absent>" {
                    fields.push(format!("\"{key}\":{value}"));
                }
            }
            format!("{{{}}}\n", fields.join(","))
        };
        let good_cksum = format!("\"{h64}\"");
        let short = format!("\"{}\"", &h64[..63]);
        let long = format!("\"{h64}0\"");
        let non_hex = format!("\"{}g\"", &h64[..63]);
        let non_ascii = format!("\"{}\u{e9}\"", &h64[..63]);
        // 基準の行は受理される（以降の拒否が必須項目だけに起因することの確認）。
        assert_eq!(
            judge_str(
                &format!("{valid}{}", line("[]", &good_cksum, "{}", "false")),
                200,
                "1.0.0"
            ),
            Ok(Outcome::Unpublished)
        );
        let cases: Vec<(&str, String)> = vec![
            ("deps-absent", line("<absent>", &good_cksum, "{}", "false")),
            ("deps-object", line("{}", &good_cksum, "{}", "false")),
            ("deps-null", line("null", &good_cksum, "{}", "false")),
            ("deps-string", line("\"[]\"", &good_cksum, "{}", "false")),
            ("cksum-absent", line("[]", "<absent>", "{}", "false")),
            ("cksum-null", line("[]", "null", "{}", "false")),
            ("cksum-number", line("[]", "1", "{}", "false")),
            ("cksum-empty", line("[]", "\"\"", "{}", "false")),
            ("cksum-63-digits", line("[]", &short, "{}", "false")),
            ("cksum-65-digits", line("[]", &long, "{}", "false")),
            ("cksum-non-hex", line("[]", &non_hex, "{}", "false")),
            ("cksum-non-ascii", line("[]", &non_ascii, "{}", "false")),
            (
                "features-absent",
                line("[]", &good_cksum, "<absent>", "false"),
            ),
            ("features-array", line("[]", &good_cksum, "[]", "false")),
            ("features-null", line("[]", &good_cksum, "null", "false")),
            ("yanked-absent", line("[]", &good_cksum, "{}", "<absent>")),
            ("yanked-string", line("[]", &good_cksum, "{}", "\"false\"")),
            ("yanked-number", line("[]", &good_cksum, "{}", "0")),
            ("yanked-null", line("[]", &good_cksum, "{}", "null")),
            (
                "only-name-and-vers",
                "{\"name\":\"demo-crate\",\"vers\":\"0.7.0\"}\n".to_string(),
            ),
        ];
        for (name, bad) in &cases {
            let problem = Err(ResponseError::InvalidLine {
                line: 2,
                problem: LineProblem::BadRequiredField,
            });
            assert_eq!(
                judge_str(&format!("{valid}{bad}"), 200, "1.0.0"),
                problem,
                "[{name}]"
            );
            // 照会した版が載っていても、必須項目を欠く行があれば既公開ではなく停止の扱いは変わらない。
            assert_eq!(
                judge_str(&format!("{valid}{bad}"), 200, "0.9.0"),
                problem,
                "[{name} listed]"
            );
            // 不正な行が先頭でも停止する。
            assert_eq!(
                judge_str(&format!("{bad}{valid}"), 200, "1.0.0"),
                Err(ResponseError::InvalidLine {
                    line: 1,
                    problem: LineProblem::BadRequiredField
                }),
                "[{name} first]"
            );
        }
    }

    /// 任意項目と未知の項目は検証せず、拒否もしない。`cksum` の大文字小文字は問わない。
    #[test]
    fn optional_and_unknown_fields_are_accepted() {
        let h64 = "0123456789abcdefABCDEF0123456789abcdef0123456789abcdef0123456789";
        let upper = h64.to_uppercase();
        let lines = [
            format!("{{\"name\":\"demo-crate\",\"vers\":\"0.7.0\"{}}}\n", req!()),
            format!(
                "{{\"name\":\"demo-crate\",\"vers\":\"0.7.0\"{},\"links\":null,\"v\":2,\"features2\":{{\"a\":[\"dep:b\"]}},\"rust_version\":\"1.70\"}}\n",
                req!()
            ),
            format!(
                "{{\"name\":\"demo-crate\",\"vers\":\"0.7.0\"{},\"unknown_future_field\":[1,{{\"a\":null}}],\"links\":\"native\"}}\n",
                req!()
            ),
            format!(
                "{{\"name\":\"demo-crate\",\"vers\":\"0.7.0\",\"deps\":[{{\"name\":\"x\",\"req\":\"^1\",\"features\":[],\"optional\":false,\"default_features\":true,\"anything\":1}}],\"cksum\":\"{upper}\",\"features\":{{\"a\":[]}},\"yanked\":true}}\n"
            ),
        ];
        for text in &lines {
            assert_eq!(
                judge_str(text, 200, "1.0.0"),
                Ok(Outcome::Unpublished),
                "{text}"
            );
            assert_eq!(
                judge_str(text, 200, "0.7.0"),
                Ok(Outcome::AlreadyPublished),
                "{text}"
            );
        }
    }

    /// 有効な行と必須項目を欠く行が混ざると、照会した版が有効な行にあっても停止する。
    #[test]
    fn valid_and_invalid_lines_mixed_stop_the_run() {
        let text = format!(
            "{}{{\"name\":\"demo-crate\",\"vers\":\"0.8.0\"}}\n{}",
            entry(CRATE, "0.9.0"),
            entry(CRATE, "1.0.0")
        );
        assert_eq!(
            judge_str(&text, 200, "1.0.0"),
            Err(ResponseError::InvalidLine {
                line: 2,
                problem: LineProblem::BadRequiredField
            })
        );
    }

    #[test]
    fn invalid_lines_stop_even_when_the_requested_version_is_listed() {
        let text = format!("{}not json\n", body(&["1.0.0"]));
        assert_eq!(
            judge_str(&text, 200, "1.0.0"),
            Err(ResponseError::InvalidLine {
                line: 2,
                problem: LineProblem::NotJson
            })
        );
        let text = format!("not json\n{}", body(&["1.0.0"]));
        assert_eq!(
            judge_str(&text, 200, "1.0.0"),
            Err(ResponseError::InvalidLine {
                line: 1,
                problem: LineProblem::NotJson
            })
        );
    }

    #[test]
    fn invalid_utf8_is_rejected_not_replaced() {
        let mut bytes = body(&["0.9.0"]).into_bytes();
        bytes.extend_from_slice(b"{\"name\":\"demo-crate\",\"vers\":\"0.8.\xff\"}\n");
        assert_eq!(
            judge(&bytes, 200, CRATE, "1.0.0"),
            Err(ResponseError::NotUtf8)
        );
        // 置換文字へ変換すれば別の（有効な）行に見えるバイト列でも、検証は生バイトで行う。
        assert_eq!(
            judge(b"\xc3\x28\n", 200, CRATE, "1.0.0"),
            Err(ResponseError::NotUtf8)
        );
        assert_eq!(
            judge(b"\xef\xbf\xbd", 200, CRATE, "1.0.0"),
            Err(ResponseError::InvalidLine {
                line: 1,
                problem: LineProblem::NotJson
            })
        );
    }

    #[test]
    fn format_variations_of_a_correct_response_are_accepted() {
        // 区切りの空白・等価な Unicode エスケープ・CRLF・名前やキーのエスケープ・キー順は JSON として等価。
        let cases = [
            ("spaced-format-other-version", concat!("{\"name\":\"demo-crate\", \"vers\":\"0.6.0\"", req!(), "}\n")),
            ("space-after-colon-other-version", concat!("{\"name\":\"demo-crate\",\"vers\": \"0.6.0\"", req!(), "}\n")),
            ("pretty-printed-single-line", "{ \"name\" : \"demo-crate\" , \"vers\" : \"0.6.0\" , \"deps\" : [ ] , \"cksum\" : \"0123456789abcdefABCDEF0123456789abcdef0123456789abcdef0123456789\" , \"features\" : { } , \"yanked\" : false }\n"),
            ("tab-separated", concat!("{\"name\":\t\"demo-crate\",\t\"vers\":\"0.6.0\"", req!(), "}\n")),
            ("crlf-line-endings", concat!("{\"name\":\"demo-crate\",\"vers\":\"0.6.0\"", req!(), "}\r\n{\"name\":\"demo-crate\",\"vers\":\"0.5.0\"", req!(), "}\r\n")),
            ("escaped-version-dots", concat!("{\"name\":\"demo-crate\",\"vers\":\"0\\u002e6\\u002e0\"", req!(), "}\n")),
            ("escaped-key-vers", concat!("{\"name\":\"demo-crate\",\"\\u0076ers\":\"0.6.0\"", req!(), "}\n")),
            ("escaped-key-name", concat!("{\"\\u006eame\":\"demo-crate\",\"vers\":\"0.6.0\"", req!(), "}\n")),
            ("escaped-name-value", concat!("{\"name\":\"demo\\u002dcrate\",\"vers\":\"0.6.0\"", req!(), "}\n")),
            ("escaped-slash-and-uppercase-hex", concat!("{\"name\":\"demo-crate\",\"vers\":\"0.6.0\",\"x\":\"\\/\\u00E9\"", req!(), "}\n")),
            ("vers-first", concat!("{\"vers\":\"0.6.0\",\"name\":\"demo-crate\"", req!(), "}\n")),
            ("numbers-and-nested", concat!("{\"name\":\"demo-crate\",\"vers\":\"0.6.0\",\"n\":[0,-0,1.5e+3,{\"a\":null,\"b\":true}]", req!(), "}\n")),
            ("no-trailing-newline", concat!("{\"name\":\"demo-crate\",\"vers\":\"0.6.0\"", req!(), "}")),
            ("non-ascii-in-other-field", concat!("{\"name\":\"demo-crate\",\"vers\":\"0.6.0\",\"description\":\"日本語 \u{1F600}\"", req!(), "}\n")),
        ];
        for (name, text) in cases {
            assert_eq!(
                judge_str(text, 200, "1.0.0"),
                Ok(Outcome::Unpublished),
                "[{name}]"
            );
        }
    }

    #[test]
    fn already_published_is_detected_through_format_variations() {
        let cases = [
            (
                "listed-with-space-after-colon",
                concat!(
                    "{\"name\":\"demo-crate\",\"vers\": \"1.0.0\"",
                    req!(),
                    "}\n"
                ),
            ),
            (
                "listed-with-unicode-escape",
                concat!(
                    "{\"name\":\"demo-crate\",\"vers\":\"1\\u002e0\\u002e0\"",
                    req!(),
                    "}\n"
                ),
            ),
            (
                "listed-with-crlf",
                concat!(
                    "{\"name\":\"demo-crate\",\"vers\":\"1.0.0\"",
                    req!(),
                    "}\r\n"
                ),
            ),
            (
                "listed-with-escaped-key",
                concat!(
                    "{\"name\":\"demo-crate\",\"\\u0076ers\":\"1.0.0\"",
                    req!(),
                    "}\n"
                ),
            ),
            (
                "listed-without-trailing-newline",
                concat!("{\"name\":\"demo-crate\",\"vers\":\"1.0.0\"", req!(), "}"),
            ),
        ];
        for (name, text) in cases {
            assert_eq!(
                judge_str(text, 200, "1.0.0"),
                Ok(Outcome::AlreadyPublished),
                "[{name}]"
            );
        }
    }

    #[test]
    fn split_curl_output_requires_exactly_three_digit_status_after_last_newline() {
        assert_eq!(split_curl_output(b"body\n200"), Some((&b"body"[..], 200)));
        assert_eq!(
            split_curl_output(b"line1\nline2\n\n404"),
            Some((&b"line1\nline2\n"[..], 404))
        );
        assert_eq!(split_curl_output(b"\n000"), Some((&b""[..], 0)));
        for bad in [
            &b""[..],
            b"200",
            b"body\n",
            b"body\n20",
            b"body\n2000",
            b"body\n20x",
            b"body\n 200",
            b"body\n200\n",
            b"body\n+20",
            b"body\n\xd9\xa2\xd9\xa0\xd9\xa0",
        ] {
            assert_eq!(split_curl_output(bad), None, "{bad:?}");
        }
    }

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parse_args_accepts_required_options_and_defaults_base_url() {
        let options = parse_args(&args(&[
            "--crate",
            "fandhe-frontend-cli",
            "--version",
            "0.5.3",
        ]))
        .expect("valid");
        assert_eq!(options.crate_name, "fandhe-frontend-cli");
        assert_eq!(options.version, "0.5.3");
        assert_eq!(options.index_base_url, DEFAULT_INDEX_BASE_URL);
        let options = parse_args(&args(&[
            "--version",
            "1.0.0-rc.1+b",
            "--index-base-url",
            "http://127.0.0.1:1",
            "--crate",
            "a_b-C1",
        ]))
        .expect("valid, any order");
        assert_eq!(options.crate_name, "a_b-C1");
        assert_eq!(options.index_base_url, "http://127.0.0.1:1");
    }

    #[test]
    fn parse_args_rejects_bad_arguments() {
        let ok = ["--crate", "demo-crate", "--version", "1.0.0"];
        let cases: Vec<(&str, Vec<&str>, UsageError)> = vec![
            ("no-args", vec![], UsageError::CrateRequired),
            (
                "no-version",
                vec!["--crate", "demo-crate"],
                UsageError::VersionRequired,
            ),
            (
                "no-crate",
                vec!["--version", "1.0.0"],
                UsageError::CrateRequired,
            ),
            (
                "unknown",
                [&ok[..], &["--other", "x"]].concat(),
                UsageError::UnknownArgument,
            ),
            (
                "positional",
                [&ok[..], &["x"]].concat(),
                UsageError::UnknownArgument,
            ),
            (
                "missing-value-crate",
                vec!["--version", "1.0.0", "--crate"],
                UsageError::MissingValue,
            ),
            (
                "missing-value-version",
                vec!["--crate", "demo-crate", "--version"],
                UsageError::MissingValue,
            ),
            (
                "missing-value-url",
                [&ok[..], &["--index-base-url"]].concat(),
                UsageError::MissingValue,
            ),
            (
                "empty-crate",
                vec!["--crate", "", "--version", "1.0.0"],
                UsageError::EmptyValue,
            ),
            (
                "empty-version",
                vec!["--crate", "demo-crate", "--version", ""],
                UsageError::EmptyValue,
            ),
            (
                "empty-url",
                [&ok[..], &["--index-base-url", ""]].concat(),
                UsageError::EmptyValue,
            ),
            (
                "dup-crate",
                [&ok[..], &["--crate", "demo-crate"]].concat(),
                UsageError::Duplicate,
            ),
            (
                "dup-version",
                [&ok[..], &["--version", "1.0.0"]].concat(),
                UsageError::Duplicate,
            ),
            (
                "dup-url",
                [
                    &ok[..],
                    &[
                        "--index-base-url",
                        "http://a",
                        "--index-base-url",
                        "http://b",
                    ],
                ]
                .concat(),
                UsageError::Duplicate,
            ),
            (
                "crate-swallows-option",
                vec!["--crate", "--version", "1.0.0"],
                UsageError::UnknownArgument,
            ),
            (
                "crate-swallows-option-with-more-args",
                vec!["--crate", "--version", "--version", "1.0.0"],
                UsageError::InvalidCrateName,
            ),
            (
                "crate-slash",
                vec!["--crate", "a/b", "--version", "1.0.0"],
                UsageError::InvalidCrateName,
            ),
            (
                "crate-dotdot",
                vec!["--crate", "..", "--version", "1.0.0"],
                UsageError::InvalidCrateName,
            ),
            (
                "crate-space",
                vec!["--crate", "a b", "--version", "1.0.0"],
                UsageError::InvalidCrateName,
            ),
            (
                "crate-newline",
                vec!["--crate", "a\nb", "--version", "1.0.0"],
                UsageError::InvalidCrateName,
            ),
            (
                "crate-question",
                vec!["--crate", "a?b", "--version", "1.0.0"],
                UsageError::InvalidCrateName,
            ),
            (
                "crate-non-ascii",
                vec!["--crate", "caf\u{e9}", "--version", "1.0.0"],
                UsageError::InvalidCrateName,
            ),
            (
                "version-two-parts",
                vec!["--crate", "demo-crate", "--version", "1.0"],
                UsageError::InvalidVersion,
            ),
            (
                "version-leading-zero",
                vec!["--crate", "demo-crate", "--version", "01.2.3"],
                UsageError::InvalidVersion,
            ),
            (
                "version-v-prefix",
                vec!["--crate", "demo-crate", "--version", "v1.0.0"],
                UsageError::InvalidVersion,
            ),
            (
                "version-newline",
                vec!["--crate", "demo-crate", "--version", "1.0.0\n"],
                UsageError::InvalidVersion,
            ),
            (
                "version-empty-prerelease-id",
                vec!["--crate", "demo-crate", "--version", "1.0.0-rc..1"],
                UsageError::InvalidVersion,
            ),
        ];
        for (name, items, expected) in cases {
            assert_eq!(parse_args(&args(&items)), Err(expected), "[{name}]");
        }
    }

    #[test]
    fn usage_and_response_messages_never_contain_input_values() {
        for e in [
            UsageError::UnknownArgument,
            UsageError::MissingValue,
            UsageError::EmptyValue,
            UsageError::Duplicate,
            UsageError::CrateRequired,
            UsageError::VersionRequired,
            UsageError::InvalidCrateName,
            UsageError::InvalidVersion,
            UsageError::InvalidIndexBaseUrl,
        ] {
            assert!(e.to_string().is_ascii());
        }
        let line = ResponseError::InvalidLine {
            line: 7,
            problem: LineProblem::NameMismatch,
        };
        assert_eq!(
            line.to_string(),
            "line 7 of the crates.io sparse index response does not have a `name` equal to the requested crate."
        );
        assert_eq!(
            ResponseError::UnexpectedStatus(206).to_string(),
            "unexpected HTTP status 206 from the crates.io sparse index."
        );
    }

    // -----------------------------------------------------------------------
    // 旧 bash + curl + `grep -qF` 実装（origin/main の release.yml。契約テストのケースは PR の途中版を含む）のケースの移行。
    // ラベルは旧ケース名のまま残す。期待が旧と変わるものには `changed:` を付ける
    // （書式違いの正しい応答は継続へ、等価な表記で入力版が載るものは既公開として停止へ、
    // `vers`/`name` の検証追加に伴うもの、build metadata を除く照合）。
    // -----------------------------------------------------------------------

    #[derive(Debug, PartialEq)]
    enum Expect {
        Continue,
        AlreadyPublished,
        Invalid,
    }

    fn classify(text: &str, version: &str) -> Expect {
        match judge_str(text, 200, version) {
            Ok(Outcome::Unpublished) => Expect::Continue,
            Ok(Outcome::AlreadyPublished) => Expect::AlreadyPublished,
            Ok(Outcome::NotFound) => unreachable!("200 never yields NotFound"),
            Err(_) => Expect::Invalid,
        }
    }

    /// 旧 `PUBLISHED_CHECK_CASES`（`empty-index-body` を除く 13 件。空の応答は `migrated_unconfirmed_cases` の
    /// `empty-body`）。(旧ケース名, index の版, 入力版, 期待)。
    #[test]
    fn migrated_published_check_cases() {
        use Expect::*;
        let cases: [(&str, &[&str], &str, Expect); 13] = [
            (
                "exact-prerelease",
                &["1.0.0-rc.1"],
                "1.0.0-rc.1",
                AlreadyPublished,
            ),
            (
                "dot-is-not-wildcard",
                &["1.0.0-rc-1"],
                "1.0.0-rc.1",
                Continue,
            ),
            // changed: `1a0b0` は SemVer 2.0 の版ではないため、`vers` の検証で停止する。
            ("dot-is-not-wildcard-core", &["1a0b0"], "1.0.0", Invalid),
            (
                "release-input-prerelease-published",
                &["1.0.0-rc.1"],
                "1.0.0",
                Continue,
            ),
            (
                "prerelease-input-release-published",
                &["1.0.0"],
                "1.0.0-rc.1",
                Continue,
            ),
            (
                "exact-build-metadata",
                &["1.0.0+build.5"],
                "1.0.0+build.5",
                AlreadyPublished,
            ),
            // changed: build metadata（`+` 以降）を除いて一致すれば既公開。
            (
                "release-input-build-published",
                &["1.0.0+build.5"],
                "1.0.0",
                AlreadyPublished,
            ),
            (
                "build-input-release-published",
                &["1.0.0"],
                "1.0.0+build.5",
                AlreadyPublished,
            ),
            ("no-substring-prefix-digit", &["11.0.0"], "1.0.0", Continue),
            ("no-substring-suffix-digit", &["0.1.10"], "0.1.1", Continue),
            ("exact-release", &["1.0.0"], "1.0.0", AlreadyPublished),
            (
                "exact-among-many-lines",
                &["1.0.1", "1.0.0", "1.0.2"],
                "1.0.0",
                AlreadyPublished,
            ),
            (
                "absent-among-many-lines",
                &["1.0.1", "1.0.2", "0.9.0"],
                "1.0.0",
                Continue,
            ),
        ];
        for (name, published, version, expected) in cases {
            assert_eq!(classify(&body(published), version), expected, "[{name}]");
        }
    }

    /// 旧 `unconfirmed_cases()`（26 件）と `listed-canonical-grep-miss`。(旧ケース名, 本文, 期待)。入力版は `1.0.0`。
    #[test]
    fn migrated_unconfirmed_cases() {
        use Expect::*;
        let valid = body(&["0.9.0", "0.8.0"]);
        let cases: Vec<(&str, String, Expect)> = vec![
            ("empty-body", String::new(), Invalid),
            ("blank-lines-only", "\n\n".to_string(), Invalid),
            (
                "html-error-page",
                "<html><body><h1>502 Bad Gateway</h1></body></html>\n".to_string(),
                Invalid,
            ),
            (
                "vers-value-not-string",
                "{\"name\":\"demo-crate\",\"vers\":1,\"yanked\":false}\n".to_string(),
                Invalid,
            ),
            (
                "plain-vers-word",
                "versions are temporarily unavailable\n".to_string(),
                Invalid,
            ),
            (
                "truncated-fragment",
                "{\"vers\":\"0.9.0".to_string(),
                Invalid,
            ),
            (
                "nested-vers-only",
                "{\"x\":{\"vers\":\"0.9.0\"}}\n".to_string(),
                Invalid,
            ),
            (
                "array-not-object",
                "[\"vers\",\"0.9.0\"]\n".to_string(),
                Invalid,
            ),
            (
                "vers-null",
                "{\"name\":\"demo-crate\",\"vers\":null}\n".to_string(),
                Invalid,
            ),
            // changed: 区切りの空白だけが違う正しい行。入力版が載っているので「既公開」で停止する。
            (
                "listed-with-space-after-colon",
                concat!(
                    "{\"name\":\"demo-crate\",\"vers\": \"1.0.0\"",
                    req!(),
                    "}\n"
                )
                .to_string(),
                AlreadyPublished,
            ),
            // changed: 等価な Unicode エスケープで書かれた入力版。「既公開」で停止する。
            (
                "listed-with-unicode-escape",
                concat!(
                    "{\"name\":\"demo-crate\",\"vers\":\"1\\u002e0\\u002e0\"",
                    req!(),
                    "}\n"
                )
                .to_string(),
                AlreadyPublished,
            ),
            (
                "valid-plus-truncated-tail",
                format!("{valid}{{\"name\":\"demo-crate\",\"vers\":\"1.0."),
                Invalid,
            ),
            ("valid-plus-garbage", format!("{valid}not json\n"), Invalid),
            ("garbage-then-valid", format!("not json\n{valid}"), Invalid),
            (
                "valid-plus-non-object-json",
                format!("{valid}[1]\n"),
                Invalid,
            ),
            (
                "valid-plus-line-without-vers",
                format!("{valid}{{\"name\":\"demo-crate\"}}\n"),
                Invalid,
            ),
            (
                "valid-plus-empty-vers",
                format!("{valid}{{\"name\":\"demo-crate\",\"vers\":\"\"}}\n"),
                Invalid,
            ),
            (
                "valid-plus-nul-line",
                format!("{valid}{{\"name\":\"demo-crate\",\"vers\":\"0.7.0\"\0}}\n"),
                Invalid,
            ),
            (
                "nan-line",
                format!("{valid}{{\"name\":\"demo-crate\",\"vers\":\"0.7.0\",\"x\":NaN}}\n"),
                Invalid,
            ),
            (
                "duplicate-key-canonical-like",
                format!("{valid}{{\"vers\":\"0.2.0\",\"vers\":\"0.1.0\"}}\n"),
                Invalid,
            ),
            (
                "duplicate-key-with-listed-version",
                format!(
                    "{valid}{{\"name\":\"demo-crate\",\"vers\": \"1.0.0\",\"vers\":\"0.1.0\"}}\n"
                ),
                Invalid,
            ),
            // changed: 区切りの空白だけが違う正しい行は受理され、入力版が無ければ継続する。
            (
                "spaced-format-other-version",
                format!(
                    "{valid}{{\"name\":\"demo-crate\", \"vers\":\"0.6.0\"{}}}\n",
                    req!()
                ),
                Continue,
            ),
            ("bom-prefixed-line", format!("\u{feff}{valid}"), Invalid),
            (
                "nbsp-prefixed-line",
                format!("{valid}\u{a0}{{\"name\":\"demo-crate\",\"vers\":\"0.6.0\"}}\n"),
                Invalid,
            ),
            // changed: CRLF は JSON 空白で、正しい応答として受理され、継続する。
            ("crlf-line-endings", valid.replace('\n', "\r\n"), Continue),
            (
                "two-json-values-on-one-line",
                format!("{valid}{{\"vers\":\"0.6.0\"}}{{\"vers\":\"0.5.0\"}}\n"),
                Invalid,
            ),
            // 旧: 1 回目の grep が 1（不一致）を返す代役で、正規形の行に載る入力版を最後の分岐が止める。
            (
                "listed-canonical-grep-miss",
                body(&["0.9.0", "1.0.0"]),
                AlreadyPublished,
            ),
        ];
        assert_eq!(cases.len(), 27);
        for (name, text, expected) in cases {
            assert_eq!(classify(&text, "1.0.0"), expected, "[{name}]");
        }
    }

    /// 旧 `continuing_cases()`（3 件）。
    #[test]
    fn migrated_continuing_cases() {
        let valid = body(&["0.9.0", "0.8.0"]);
        let cases = [
            (
                "no-trailing-newline",
                valid.trim_end_matches('\n').to_string(),
            ),
            (
                "blank-and-space-only-lines",
                format!("\n  \n{valid}\t\n\n{valid}   \n\n"),
            ),
            (
                "many-valid-lines",
                body(&["0.1.0", "0.2.0", "0.9.0", "1.0.1", "1.1.0"]),
            ),
        ];
        for (name, text) in cases {
            assert_eq!(classify(&text, "1.0.0"), Expect::Continue, "[{name}]");
        }
    }

    /// 旧 `BAD_STATUSES`（10 件）と `status-200-*`・`status-404-continues`。HTTP status の数値で判定する
    /// 数値部分（`""`・`abc` は curl 出力の分離で拒否されるため `split_curl_output` で確認する）。
    #[test]
    fn migrated_status_cases() {
        let valid = body(&["0.9.0"]);
        // status-200-valid-continues / status-200-version-listed-stops / status-404-continues
        assert_eq!(judge_str(&valid, 200, "1.0.0"), Ok(Outcome::Unpublished));
        assert_eq!(
            judge_str(&body(&["0.9.0", "1.0.0"]), 200, "1.0.0"),
            Ok(Outcome::AlreadyPublished)
        );
        assert_eq!(judge(b"\xff", 404, CRATE, "1.0.0"), Ok(Outcome::NotFound));
        // status-201 / 204 / 206 / 299 / 301 / 403 / 500 / 000
        for status in [201u16, 204, 206, 299, 301, 403, 500, 0] {
            assert_eq!(
                judge_str(&valid, status, "1.0.0"),
                Err(ResponseError::UnexpectedStatus(status)),
                "[status-{status:03}]"
            );
        }
        // status-empty / status-abc: 3 桁の ASCII 数字でない status は curl 出力の分離で拒否される。
        assert_eq!(split_curl_output(b"{}\n"), None, "[status-empty]");
        assert_eq!(split_curl_output(b"{}\nabc"), None, "[status-abc]");
    }

    /// `read_response` は本文が上限ちょうどなら受理し、1 バイトでも超えたら停止する（status 行の 4 バイトは
    /// 上限に含めない）。
    #[test]
    fn read_response_accepts_exactly_the_limit_and_rejects_one_more_byte() {
        let max = 10;
        let exact = [b"x".repeat(max), b"\n200".to_vec()].concat();
        assert_eq!(read_response(&exact[..], max), Ok(exact.clone()));
        let over = [b"x".repeat(max + 1), b"\n200".to_vec()].concat();
        assert_eq!(read_response(&over[..], max), Err(ReadError::TooLarge));
        // 本文が上限以下でも、status 行が欠けて 1 バイト余分に続けば（合計が上限 + 4 + 1）停止する。
        let junk_tail = [b"x".repeat(max), b"\n2000".to_vec()].concat();
        assert_eq!(read_response(&junk_tail[..], max), Err(ReadError::TooLarge));
        // 上限以下の空・短い応答はそのまま返す（status の検証は別の関数）。
        assert_eq!(read_response(&b""[..], max), Ok(Vec::new()));
        assert_eq!(read_response(&b"\n404"[..], max), Ok(b"\n404".to_vec()));
    }

    /// 無限に続く読み手でも、上限 + 5 バイトを超えて読まない（長さ不明の応答でメモリが有界になる）。
    #[test]
    fn read_response_stops_reading_an_endless_stream() {
        struct Endless(u64);
        impl Read for Endless {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                buf.fill(b'x');
                self.0 += buf.len() as u64;
                Ok(buf.len())
            }
        }
        let mut endless = Endless(0);
        assert_eq!(read_response(&mut endless, 1000), Err(ReadError::TooLarge));
        assert!(endless.0 < 1000 + 4 + 1 + 64 * 1024, "{}", endless.0);
    }

    #[test]
    fn read_response_reports_io_errors() {
        struct Failing;
        impl Read for Failing {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("boom"))
            }
        }
        assert_eq!(read_response(Failing, 10), Err(ReadError::Io));
    }

    #[test]
    fn body_is_split_from_the_status_without_copying_the_accepted_buffer() {
        let out = b"{\"a\":1}\n{\"b\":2}\n200".to_vec();
        assert_eq!(
            into_body_and_status(out),
            Some((b"{\"a\":1}\n{\"b\":2}".to_vec(), 200))
        );
        assert_eq!(into_body_and_status(b"x\n20".to_vec()), None);
        assert_eq!(into_body_and_status(Vec::new()), None);
    }

    #[test]
    fn response_size_limit_covers_the_largest_real_index() {
        // 実測した最大（web-sys、4,541,522 バイト、2026-11）に十分な余裕がある。
        const { assert!(MAX_BODY_BYTES >= 3 * 4_541_522) };
    }

    /// 1 行の長さの上限ちょうどは受理し、1 バイト超えは解析せずに停止する（巨大な 1 行の JSON 木でメモリを
    /// 使い切らない）。
    #[test]
    fn line_length_limit_is_enforced_before_parsing() {
        let head = concat!(
            "{\"name\":\"demo-crate\",\"vers\":\"0.9.0\"",
            req!(),
            ",\"pad\":\""
        );
        let tail = "\"}";
        let fill = MAX_LINE_BYTES - head.len() - tail.len();
        let exact = format!("{head}{}{tail}\n", "x".repeat(fill));
        assert_eq!(exact.trim_end().len(), MAX_LINE_BYTES);
        assert_eq!(judge_str(&exact, 200, "1.0.0"), Ok(Outcome::Unpublished));
        let over = format!("{head}{}{tail}\n", "x".repeat(fill + 1));
        assert_eq!(
            judge_str(&over, 200, "1.0.0"),
            Err(ResponseError::InvalidLine {
                line: 1,
                problem: LineProblem::TooLong
            })
        );
        // 8 MiB の `[1,1,...]` は、解析せずに行の長さで停止する。
        let array = format!("[{}1]\n", "1,".repeat(4 * 1024 * 1024));
        assert_eq!(
            judge_str(&array, 200, "1.0.0"),
            Err(ResponseError::InvalidLine {
                line: 1,
                problem: LineProblem::TooLong
            })
        );
        assert_eq!(MAX_BODY_BYTES, 16 * 1024 * 1024);
    }

    /// 行長の上限は行末の `\r`（JSON 空白）を除いた長さで判定し、LF と CRLF の応答で結果が変わらない。
    #[test]
    fn line_length_limit_ignores_crlf_line_ending() {
        let head = concat!(
            "{\"name\":\"demo-crate\",\"vers\":\"0.9.0\"",
            req!(),
            ",\"pad\":\""
        );
        let tail = "\"}";
        let fill = MAX_LINE_BYTES - head.len() - tail.len();
        for eol in ["\n", "\r\n"] {
            let exact = format!("{head}{}{tail}{eol}", "x".repeat(fill));
            assert_eq!(
                judge_str(&exact, 200, "1.0.0"),
                Ok(Outcome::Unpublished),
                "{eol:?}"
            );
            let over = format!("{head}{}{tail}{eol}", "x".repeat(fill + 1));
            assert_eq!(
                judge_str(&over, 200, "1.0.0"),
                Err(ResponseError::InvalidLine {
                    line: 1,
                    problem: LineProblem::TooLong
                }),
                "{eol:?}"
            );
        }
        // 最終行が改行なしの `\r` 終わりでも同じ。
        let tail_cr = format!("{head}{}{tail}\r", "x".repeat(fill));
        assert_eq!(judge_str(&tail_cr, 200, "1.0.0"), Ok(Outcome::Unpublished));
    }

    /// 厳密な解析を使う: 先頭ゼロの数値・16 進数字以外を含む `\u` を持つ行は停止する
    /// （寛容な `json::parse` なら受理される入力）。
    #[test]
    fn lines_are_parsed_strictly() {
        for line in [
            r#"{"name":"demo-crate","vers":"0.9.0","n":01}"#,
            r#"{"name":"demo-crate","vers":"0.9.0","s":"\u+041"}"#,
            r#"{"name":"demo-crate","vers":"0.9.0","s":"\ud800a\udc00"}"#,
        ] {
            assert_eq!(
                judge_str(&format!("{line}\n"), 200, "1.0.0"),
                Err(ResponseError::InvalidLine {
                    line: 1,
                    problem: LineProblem::NotJson
                }),
                "{line}"
            );
        }
    }

    #[test]
    fn index_base_url_is_limited_to_the_default_or_a_loopback_test_server() {
        for ok in [
            DEFAULT_INDEX_BASE_URL,
            "http://127.0.0.1:1",
            "http://127.0.0.1:9/",
            "http://127.0.0.1:8080",
            "http://127.0.0.1:65535/",
            "http://127.0.0.1:54321",
        ] {
            assert!(is_allowed_base_url(ok), "{ok}");
        }
        let rejected = [
            // curl の URL グロブ・クエリ・フラグメント・認証情報・空白・パス
            "http://127.0.0.1:8080/{a,b}",
            "http://127.0.0.1:8080/[1-2]",
            "http://127.0.0.1:8080/{a,b}/",
            "http://127.0.0.1:8080?x",
            "http://127.0.0.1:8080/?x",
            "http://127.0.0.1:8080#x",
            "http://127.0.0.1:8080/#x",
            "http://user@127.0.0.1:8080",
            "http://user:pw@127.0.0.1:8080",
            "http://127.0.0.1:8080@evil.example",
            "http://127.0.0.1:8080/a b",
            "http://127.0.0.1:8080 ",
            " http://127.0.0.1:8080",
            "http://127.0.0.1:8080\n",
            "http://127.0.0.1:8080/x",
            "http://127.0.0.1:8080//",
            "http://127.0.0.1:8080/\u{3000}",
            // 別のホスト・スキーム
            "http://localhost:8080",
            "http://127.0.0.2:8080",
            "http://127.0.0.1.evil.example:8080",
            "http://[::1]:8080",
            "http://0.0.0.0:8080",
            "https://127.0.0.1:8080",
            "HTTP://127.0.0.1:8080",
            "file:///etc/passwd",
            "ftp://127.0.0.1:8080",
            "gopher://127.0.0.1:8080",
            "//127.0.0.1:8080",
            "127.0.0.1:8080",
            // ポート
            "http://127.0.0.1",
            "http://127.0.0.1:",
            "http://127.0.0.1:0",
            "http://127.0.0.1:65536",
            "http://127.0.0.1:99999",
            "http://127.0.0.1:123456",
            "http://127.0.0.1:08080",
            "http://127.0.0.1:+80",
            "http://127.0.0.1:-80",
            "http://127.0.0.1:80a",
            "http://127.0.0.1:0x50",
            // 既定値の変形
            "https://index.crates.io/",
            "https://index.crates.io/x",
            "http://index.crates.io",
            "https://index.crates.io:443",
            "https://INDEX.crates.io",
            "https://index.crates.io.evil.example",
            "https://index.crates.io{a,b}",
            "https://index.crates.io?x",
            "https://index.crates.io#x",
        ];
        for bad in rejected {
            assert!(!is_allowed_base_url(bad), "{bad:?}");
            let args: Vec<String> = [
                "--crate",
                "demo",
                "--version",
                "1.0.0",
                "--index-base-url",
                bad,
            ]
            .map(String::from)
            .to_vec();
            assert_eq!(
                parse_args(&args),
                Err(UsageError::InvalidIndexBaseUrl),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn fetch_refuses_disallowed_base_urls_without_starting_curl() {
        assert_eq!(
            fetch("http://127.0.0.1:8080/{a,b}", "demo").unwrap_err(),
            FetchError::InvalidBaseUrl
        );
        assert_eq!(
            fetch("file:///etc/passwd", "demo").unwrap_err(),
            FetchError::InvalidBaseUrl
        );
    }

    /// crates.io のクレート名の規則（先頭は ASCII 英字、以降は ASCII 英数字・`-`・`_`、64 文字以下）の境界。
    #[test]
    fn crate_name_rules_follow_crates_io() {
        let accepted = [
            "a".to_string(),
            "Z".to_string(),
            "ab".to_string(),
            "a-".to_string(),
            "a_".to_string(),
            "a1".to_string(),
            "serde_json".to_string(),
            "fandhe-frontend-wasm-full".to_string(),
            "A-b_C-9".to_string(),
            format!("a{}", "b".repeat(63)),
        ];
        for name in &accepted {
            assert!(is_valid_crate_name(name), "{name}");
        }
        assert_eq!(accepted.last().unwrap().len(), 64);
        let rejected = [
            ("empty", String::new()),
            ("65 chars", format!("a{}", "b".repeat(64))),
            ("leading digit", "1abc".to_string()),
            ("single digit", "1".to_string()),
            ("leading underscore", "_abc".to_string()),
            ("single underscore", "_".to_string()),
            ("leading hyphen", "-abc".to_string()),
            ("single hyphen", "-".to_string()),
            ("non-ascii first", "\u{e9}abc".to_string()),
            ("non-ascii inside", "ab\u{e9}c".to_string()),
            ("full-width letter", "\u{ff41}bc".to_string()),
            ("dot", "a.b".to_string()),
            ("slash", "a/b".to_string()),
            ("space", "a b".to_string()),
            ("newline", "ab\n".to_string()),
            ("nul", "a\0b".to_string()),
            ("glob", "a{b,c}".to_string()),
            // 64 文字以下でもバイト数が 65 以上になる非 ASCII は、そもそも文字種で拒否される。
            ("multibyte 64 chars", "\u{e9}".repeat(64)),
        ];
        for (label, name) in rejected {
            assert!(!is_valid_crate_name(&name), "{label}");
            let args: Vec<String> = ["--crate", name.as_str(), "--version", "1.0.0"]
                .map(String::from)
                .to_vec();
            let expected = if name.is_empty() {
                UsageError::EmptyValue
            } else {
                UsageError::InvalidCrateName
            };
            assert_eq!(parse_args(&args), Err(expected), "{label}");
        }
    }

    /// `stop_child` は子を kill して `wait` し、終了状態を返す。`wait` を省くと終了状態が得られず（`None`）、
    /// 子がゾンビとして残る。ここでは終了状態が SIGKILL によるものであることで、`wait` されたことを確かめる。
    #[cfg(unix)]
    #[test]
    fn stop_child_kills_and_waits_for_the_child() {
        use std::os::unix::process::ExitStatusExt;
        let mut child = Command::new("sleep")
            .arg("20")
            .stdin(Stdio::null())
            .spawn()
            .expect("sleep を起動できる");
        let status = stop_child(&mut child).expect("wait されて終了状態が得られる");
        assert_eq!(status.signal(), Some(9), "{status:?}");
        // 回収済みなので、改めて `try_wait` しても同じ終了状態が返る（未回収なら `Ok(None)` か別の状態になる）。
        assert_eq!(child.try_wait().expect("try_wait"), Some(status));
    }

    /// 標準出力を閉じた（終了しかけているか、すでに終了した）子でも、`stop_child` は終了状態を回収して返す。
    /// kill と終了のどちらが先でも成り立つことだけを見る（時間待ちに依存しない）。
    #[cfg(unix)]
    #[test]
    fn stop_child_collects_the_status_of_a_child_that_closed_its_stdout() {
        let mut child = Command::new("true")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .expect("true を起動できる");
        let mut stdout = child.stdout.take().expect("stdout がある");
        let mut sink = Vec::new();
        stdout.read_to_end(&mut sink).expect("EOF まで読める");
        assert!(sink.is_empty());
        assert!(stop_child(&mut child).is_some());
    }
}
