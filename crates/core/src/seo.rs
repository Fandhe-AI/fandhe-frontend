//! SEO 用の `<head>` 内ノード（description・canonical・Open Graph・Twitter カード）を
//! 1 回で組む部品 [`SeoHead`]（イシュー #3902）。
//!
//! # 役割と呼び出し文脈
//!
//! [`SeoHead::nodes`] はページの `<head>` の子ノード列を返す。単独のページ（`Node`）
//! ではないため、そのまま `generate_pages`（`fandhe-frontend-server`）へ渡すことは
//! できない。SSG では `<head>` の子に差し込んで完成した `html` ノードを組み、パスと
//! 組（`(String, Node)`）にして `generate_pages` へ渡す。`fandhe-frontend-app` の
//! `Document::head_node` / `Document::to_node` を使う方法もある（core は app に依存
//! しないため、ここの例は core の `el` だけで組む）。`<title>` は本部品が出さないので
//! 呼び出し側（`Document` 等）で別に置く。title は `og:title` / `twitter:title` にだけ使う。
//!
//! # Examples
//!
//! ```
//! use fandhe_frontend_core::{el, render, text, SeoHead};
//!
//! let seo = SeoHead::new("About", "About us", "https://example.com/about").unwrap();
//! let mut head = vec![el("title", vec![], vec![text("About")])];
//! head.extend(seo.nodes());
//! let page = el(
//!     "html",
//!     vec![("lang", "en")],
//!     vec![el("head", vec![], head), el("body", vec![], vec![])],
//! );
//! // generate_pages へは `&[(String, Node)]` として渡す。
//! let pages = vec![("/about".to_string(), page)];
//! assert!(render(&pages[0].1).contains(r#"<link rel="canonical""#));
//! ```
//!
//! # 安全性の不変条件
//!
//! - 出力は [`crate::el`] のみで組み立て、`raw_html` や文字列の直接組み立てを使わない。
//!   title / description / site_name / locale 等の値は属性値として `render()` 時に
//!   既定エスケープされる（REQ-1）。
//! - `core` の `URL_ATTRS` に `content` は含まれないため、`og:url` / `og:image` の
//!   `content` は描画時に URL 検証されない。この非対称を埋めるため、canonical と画像の
//!   URL は **構築時に** 検査し、通らなければ [`SeoError`] を返す（fail-closed）。
//! - `og:url` は canonical と常に同じ値（同じ `String`）から作る。
//!
//! # URL 検査の仕様
//!
//! 受理条件（スキーム・ホスト・IPv4・ポート・パス類・非対応事項）の正は公開 API の
//! [`SeoHead`] の rustdoc「URL の検証条件」とする（二重管理を避けるためここへは書かない）。

use crate::{el, Node};
use std::fmt;

/// SEO head 構築時の検証エラー。
///
/// URL が絶対 http/https URL として不正な場合に [`SeoHead::new`] /
/// [`SeoHead::image`] が返す。メッセージは英語固定文言で、入力値そのものは
/// 含めない（ログ経由の情報漏えい・注入の防止）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeoError {
    /// URL が不正。`field` はどの引数か（`"canonical"` / `"image"`）、
    /// `reason` は不正の理由。
    InvalidUrl {
        /// 不正だった引数名。
        field: &'static str,
        /// 不正の理由（固定文言）。
        reason: &'static str,
    },
}

impl fmt::Display for SeoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SeoError::InvalidUrl { field, reason } => {
                write!(f, "invalid {field} URL: {reason}")
            }
        }
    }
}

impl std::error::Error for SeoError {}

/// Twitter カード（`twitter:*` メタ）の出力方針。既定は [`TwitterCard::Auto`]。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TwitterCard {
    /// 画像があれば `summary_large_image`、なければ `summary` を出す。
    #[default]
    Auto,
    /// 常に `summary` を出す。
    Summary,
    /// 常に `summary_large_image` を出す。
    SummaryLargeImage,
    /// `twitter:*` タグを一切出さない（Open Graph のみ）。
    Off,
}

/// `<head>` 内の SEO 用ノード列を組み立てるビルダー。
///
/// # URL の検証条件
///
/// canonical（[`SeoHead::new`]）と画像（[`SeoHead::image`]）の URL は構築時に次を
/// すべて満たす必要があり、満たさなければ [`SeoError::InvalidUrl`] を返す
/// （外部依存なしの自前検査）。
///
/// - スキームは `http` / `https`（大文字小文字不問）で、直後に `//` が続く絶対 URL。
///   相対 URL・scheme 相対 `//host`・`javascript:` 等は不可。
/// - 全体が ASCII の可視文字のみ（空白・制御文字・非 ASCII・`\` は不可）。国際化
///   ドメインは punycode（`xn--`）で渡す。
/// - authority に userinfo（`@`）を含めない。
/// - ホストは登録名（英数字と `-` のラベルを `.` で連結。ラベル 63 文字以内・先頭末尾が
///   `-` でない・全体 253 文字以内・空ラベルと末尾 `.` は不可）か IPv4 リテラル。
///   WHATWG の「ends in a number」に合わせ、最後のラベルが 10 進数字のみ、または
///   `0x` / `0X` + 16 進数字（`0x` 単独を含む）なら IPv4 候補とし、`0` 単体を除き先頭
///   ゼロのない 0〜255 の 10 進オクテット 4 つでなければ不可（`1.2.3`・`256.1.1.1`・
///   `192.168.0.099`・`example.123`・`example.0x10`・`0x7f.0.0.1` は不可）。
///   **IPv6 リテラル（`[...]`）は受理しない**。
/// - `xn--` で始まるラベルは Punycode（RFC 3492）として復号して検査し、復号に失敗するもの、
///   復号結果が ASCII のみのもの、制御文字（U+0000〜U+001F・U+007F〜U+009F）・サロゲートを含むものは不可
///   （`xn--a.example` は不可、`xn--wgv71a.jp` は可）。UTS #46 の完全な IDNA 妥当性
///   （禁止文字・双方向規則・正規化等）は検査しない。
/// - ポートは省略可。指定する場合は `:` の後が `0` 単体を除き先頭ゼロのない 10 進数字で、
///   値は 0〜65535（`host:`・`:000443`・`:99999` は不可）。先頭ゼロ付きポートは
///   canonical を正規形に限る方針で意図的に拒否する。
/// - パス・クエリ・フラグメント（最初の `#` 以降）は RFC 3986 の unreserved・
///   sub-delims・`:` `@` `/` `?` と、正しい `%XX`（16 進 2 桁）のみ許可する。不正な `%`、
///   `<>"{}|^`` ` ``・`[` `]`、フラグメント内の 2 個目の `#` は不可。
///
/// 値の検査は構文のみで、到達性や実在は確認しない。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::{render, SeoHead};
///
/// let seo = SeoHead::new("Title", "Desc", "https://example.com/a").unwrap();
/// let html: String = seo.nodes().iter().map(render).collect();
/// assert!(html.contains(r#"<link rel="canonical" href="https://example.com/a">"#));
/// assert!(html.contains(r#"<meta property="og:url" content="https://example.com/a">"#));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeoHead {
    title: String,
    description: String,
    canonical: String,
    site_name: Option<String>,
    locale: Option<String>,
    og_type: String,
    image: Option<String>,
    twitter_card: TwitterCard,
    noindex: bool,
}

impl SeoHead {
    /// title・description・canonical から組み立てる。
    ///
    /// canonical は絶対 http/https URL でなければならない（条件は [`SeoHead`] の
    /// 「URL の検証条件」を参照）。title は `og:title` / `twitter:title` にのみ使い、`<title>` は出さない。
    ///
    /// # Errors
    ///
    /// canonical が不正な URL の場合 [`SeoError::InvalidUrl`]。
    pub fn new(
        title: impl Into<String>,
        description: impl Into<String>,
        canonical: impl Into<String>,
    ) -> Result<Self, SeoError> {
        let canonical = canonical.into();
        validate_absolute_url("canonical", &canonical)?;
        Ok(Self {
            title: title.into(),
            description: description.into(),
            canonical,
            site_name: None,
            locale: None,
            og_type: "website".to_string(),
            image: None,
            twitter_card: TwitterCard::Auto,
            noindex: false,
        })
    }

    /// `og:site_name` を設定する。
    pub fn site_name(mut self, site_name: impl Into<String>) -> Self {
        self.site_name = Some(site_name.into());
        self
    }

    /// `og:locale`（例: `ja_JP`）を設定する。値は属性値として既定エスケープされる。
    pub fn locale(mut self, locale: impl Into<String>) -> Self {
        self.locale = Some(locale.into());
        self
    }

    /// `og:type` を上書きする（既定 `website`）。
    pub fn og_type(mut self, og_type: impl Into<String>) -> Self {
        self.og_type = og_type.into();
        self
    }

    /// `og:image`（と Twitter 有効時の `twitter:image`）を設定する。
    ///
    /// # Errors
    ///
    /// 画像 URL が絶対 http/https URL として不正な場合 [`SeoError::InvalidUrl`]
    /// （`field` は `"image"`）。検証条件は [`SeoHead`] の「URL の検証条件」と同一。
    pub fn image(mut self, image: impl Into<String>) -> Result<Self, SeoError> {
        let image = image.into();
        validate_absolute_url("image", &image)?;
        self.image = Some(image);
        Ok(self)
    }

    /// Twitter カードの出力方針を設定する（既定 [`TwitterCard::Auto`]）。
    pub fn twitter_card(mut self, card: TwitterCard) -> Self {
        self.twitter_card = card;
        self
    }

    /// `true` で `<meta name="robots" content="noindex">` を出す。
    pub fn noindex(mut self, noindex: bool) -> Self {
        self.noindex = noindex;
        self
    }

    /// head へ差し込むノード列を返す。`<title>` は含まない。
    ///
    /// 順序は description・robots・canonical・og:*・twitter:* で決定的。
    pub fn nodes(&self) -> Vec<Node> {
        let mut out = vec![meta("name", "description", &self.description)];
        if self.noindex {
            out.push(meta("name", "robots", "noindex"));
        }
        out.push(el(
            "link",
            vec![("rel", "canonical"), ("href", &self.canonical)],
            vec![],
        ));
        out.push(meta("property", "og:title", &self.title));
        out.push(meta("property", "og:description", &self.description));
        out.push(meta("property", "og:url", &self.canonical));
        out.push(meta("property", "og:type", &self.og_type));
        if let Some(v) = &self.site_name {
            out.push(meta("property", "og:site_name", v));
        }
        if let Some(v) = &self.locale {
            out.push(meta("property", "og:locale", v));
        }
        if let Some(v) = &self.image {
            out.push(meta("property", "og:image", v));
        }
        let card = match self.twitter_card {
            TwitterCard::Off => None,
            TwitterCard::Summary => Some("summary"),
            TwitterCard::SummaryLargeImage => Some("summary_large_image"),
            TwitterCard::Auto if self.image.is_some() => Some("summary_large_image"),
            TwitterCard::Auto => Some("summary"),
        };
        if let Some(card) = card {
            out.push(meta("name", "twitter:card", card));
            out.push(meta("name", "twitter:title", &self.title));
            out.push(meta("name", "twitter:description", &self.description));
            if let Some(v) = &self.image {
                out.push(meta("name", "twitter:image", v));
            }
        }
        out
    }
}

/// `<meta {key}="{name}" content="{content}">` ノードを組む。
fn meta(key: &str, name: &str, content: &str) -> Node {
    el("meta", vec![(key, name), ("content", content)], vec![])
}

/// 絶対 http/https URL の構築時検査（仕様はモジュール rustdoc）。
fn validate_absolute_url(field: &'static str, url: &str) -> Result<(), SeoError> {
    let err = |reason| SeoError::InvalidUrl { field, reason };
    if url.is_empty() || !url.bytes().all(|b| b.is_ascii_graphic()) || url.contains('\\') {
        return Err(err("must be non-empty printable ASCII without backslash"));
    }
    let rest = if let Some(r) = strip_prefix_ci(url, "https://") {
        r
    } else if let Some(r) = strip_prefix_ci(url, "http://") {
        r
    } else {
        return Err(err("must be an absolute http or https URL"));
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = rest.get(..end).unwrap_or("");
    if authority.contains('@') {
        return Err(err("userinfo is not allowed"));
    }
    if authority.starts_with('[') {
        return Err(err("IPv6 literal hosts are not supported"));
    }
    let (host, port) = match authority.split_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (authority, None),
    };
    if let Some(p) = port {
        let ok = p.len() <= 5 && is_plain_decimal(p) && p.parse::<u32>().is_ok_and(|n| n <= 65535);
        if !ok {
            return Err(err("invalid port"));
        }
    }
    if !is_valid_host(host) {
        return Err(err("invalid host"));
    }
    // authority 以降（パス・クエリ・フラグメント）。フラグメントは最初の `#` 以降。
    let tail = rest.get(end..).unwrap_or("");
    let (before_fragment, fragment) = match tail.split_once('#') {
        Some((a, f)) => (a, Some(f)),
        None => (tail, None),
    };
    if !is_valid_url_tail(before_fragment) || fragment.is_some_and(|f| !is_valid_url_tail(f)) {
        return Err(err("invalid path, query or fragment"));
    }
    Ok(())
}

/// 10 進数字のみで構成され、`0` 単体を除き先頭が `0` でない（空は不可）。
fn is_plain_decimal(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && (s == "0" || !s.starts_with('0'))
}

/// パス・クエリ・フラグメントの許容文字検査（RFC 3986）。
///
/// unreserved・sub-delims・`:` `@` `/` `?` と正しい `%XX`（16 進 2 桁）のみ許可し、
/// それ以外（不正な `%`・`#`・`[` `]`・`<>"{}|\^`` ` ``・空白・非 ASCII）は拒否する。
fn is_valid_url_tail(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    while let Some(&c) = b.get(i) {
        if c == b'%' {
            let hex = |o: usize| b.get(i + o).is_some_and(|h| h.is_ascii_hexdigit());
            if !(hex(1) && hex(2)) {
                return false;
            }
            i += 3;
            continue;
        }
        let ok = c.is_ascii_alphanumeric()
            || matches!(
                c,
                b'-' | b'.'
                    | b'_'
                    | b'~'
                    | b'!'
                    | b'$'
                    | b'&'
                    | b'\''
                    | b'('
                    | b')'
                    | b'*'
                    | b'+'
                    | b','
                    | b';'
                    | b'='
                    | b':'
                    | b'@'
                    | b'/'
                    | b'?'
            );
        if !ok {
            return false;
        }
        i += 1;
    }
    true
}

/// 先頭が `prefix`（ASCII 大文字小文字不問）なら残りを返す。
fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    if head.eq_ignore_ascii_case(prefix) {
        s.get(prefix.len()..)
    } else {
        None
    }
}

/// 登録名または IPv4 リテラルとして妥当なホストか。
fn is_valid_host(host: &str) -> bool {
    if host.is_empty() || host.len() > 253 {
        return false;
    }
    let labels: Vec<&str> = host.split('.').collect();
    for l in &labels {
        let b = l.as_bytes();
        if b.is_empty()
            || b.len() > 63
            || b.first() == Some(&b'-')
            || b.last() == Some(&b'-')
            || !b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'-')
        {
            return false;
        }
    }
    // WHATWG の「ends in a number」: 末尾ラベルが 10 進数字のみ、または 0x/0X + 16 進数字
    // （`0x` 単独を含む）なら IPv4 候補。候補は正規 10 進 4 オクテットのみ許可する。
    let ends_in_number = labels.last().is_some_and(|l| {
        l.bytes().all(|c| c.is_ascii_digit())
            || l.strip_prefix("0x")
                .or_else(|| l.strip_prefix("0X"))
                .is_some_and(|h| h.bytes().all(|c| c.is_ascii_hexdigit()))
    });
    if ends_in_number {
        return labels.len() == 4
            && labels
                .iter()
                .all(|l| is_plain_decimal(l) && l.parse::<u8>().is_ok());
    }
    labels.iter().all(|l| is_valid_xn_label(l))
}

/// `xn--` ラベルを Punycode（RFC 3492）で復号して検査する。`xn--` で始まらない
/// ラベルは常に妥当。復号失敗・復号結果が ASCII のみ・制御文字（U+0000〜U+001F・U+007F〜U+009F）や
/// サロゲートを含む場合は不正。UTS #46 の完全な IDNA 妥当性は検査しない。
fn is_valid_xn_label(label: &str) -> bool {
    let Some(rest) = label
        .get(..4)
        .filter(|p| p.eq_ignore_ascii_case("xn--"))
        .and(label.get(4..))
    else {
        return true;
    };
    match punycode_decode(rest) {
        Some(cps) => {
            cps.iter().any(|&c| c >= 0x80)
                && cps.iter().all(|&c| !matches!(c, 0..=0x1F | 0x7F..=0x9F))
        }
        None => false,
    }
}

/// RFC 3492 の Punycode 復号（`xn--` 除去後の ASCII 文字列）。サロゲート・Unicode
/// 範囲外・桁あふれ・不正な桁文字は `None`。
fn punycode_decode(input: &str) -> Option<Vec<u32>> {
    const BASE: u32 = 36;
    let (basic, rest) = match input.rfind('-') {
        Some(p) => (input.get(..p)?, input.get(p + 1..)?),
        None => ("", input),
    };
    if !basic.is_ascii() {
        return None;
    }
    let mut out: Vec<u32> = basic.bytes().map(u32::from).collect();
    let (mut n, mut i, mut bias) = (128u32, 0u32, 72u32);
    let mut digits = rest.bytes().peekable();
    while digits.peek().is_some() {
        let old_i = i;
        let mut w = 1u32;
        let mut k = BASE;
        loop {
            let d = match digits.next()? {
                c @ b'a'..=b'z' => u32::from(c - b'a'),
                c @ b'A'..=b'Z' => u32::from(c - b'A'),
                c @ b'0'..=b'9' => u32::from(c - b'0') + 26,
                _ => return None,
            };
            i = i.checked_add(d.checked_mul(w)?)?;
            let t = if k <= bias {
                1
            } else if k >= bias + 26 {
                26
            } else {
                k - bias
            };
            if d < t {
                break;
            }
            w = w.checked_mul(BASE - t)?;
            k += BASE;
        }
        let len = u32::try_from(out.len()).ok()?.checked_add(1)?;
        bias = punycode_adapt(i - old_i, len, old_i == 0);
        n = n.checked_add(i / len)?;
        i %= len;
        if n > 0x10FFFF || (0xD800..=0xDFFF).contains(&n) {
            return None;
        }
        out.insert(usize::try_from(i).ok()?, n);
        i += 1;
    }
    Some(out)
}

/// RFC 3492 §6.1 のバイアス適応関数。
fn punycode_adapt(delta: u32, num_points: u32, first: bool) -> u32 {
    let mut delta = if first { delta / 700 } else { delta / 2 };
    delta += delta / num_points;
    let mut k = 0;
    while delta > 455 {
        delta /= 35;
        k += 36;
    }
    k + 36 * delta / (delta + 38)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render;

    fn html(seo: &SeoHead) -> String {
        seo.nodes().iter().map(render).collect()
    }

    fn base() -> SeoHead {
        SeoHead::new("T", "D", "https://example.com/p").unwrap()
    }

    #[test]
    fn canonical_and_og_url_are_identical() {
        let h = html(&base());
        assert!(h.contains(r#"<link rel="canonical" href="https://example.com/p">"#));
        assert!(h.contains(r#"<meta property="og:url" content="https://example.com/p">"#));
        assert!(!h.contains("<title"));
    }

    #[test]
    fn invalid_urls_are_rejected() {
        for u in [
            "",
            "/relative",
            "example.com",
            "//example.com",
            "ftp://example.com",
            "javascript:alert(1)",
            "https://",
            "https://:80/",
            "https://example.com:/",
            "https://example.com:99999/",
            "https://example.com:80a/",
            "https://exa mple.com/",
            "https://user@example.com/",
            "https://[::1]/",
            "https://-a.com/",
            "https://a..com/",
            "https://a.com./",
            "https://exa_mple.com/",
            "https://256.1.1.1/",
            "https://1.2.3/",
            "https://例え.jp/",
            "https:\\\\example.com",
            "https://192.168.0.099/",
            "https://01.2.3.4/",
            "https://example.com:000443/",
            "https://example.com:00/",
            "https://example.com/image%ZZ.png",
            "https://example.com/a%2",
            "https://example.com/a%",
            "https://example.com/a b",
            "https://example.com/a\"b",
            "https://example.com/a<b>",
            "https://example.com/a{b}",
            "https://example.com/a|b",
            "https://example.com/a^b",
            "https://example.com/a`b",
            "https://example.com/[x]",
            "https://example.com/é",
            "https://example.com/?q=%GG",
            "https://example.com/#frag%zz",
            "https://example.com/#a#b",
            "https://example.com/#a<b",
            "https://example.com/a\u{7f}",
            "https://example.0x10/",
            "https://example.0x20/",
            "https://example.0X1F/",
            "https://example.0x/",
            "https://1.2.3.0x4/",
            "https://example.123/",
            "https://0x7f.0.0.1/",
            "https://xn--a.example/",
            "https://xn--/",
            "https://xn--a-/",
            "https://xn--!!/",
            "https://example.xn--a/",
        ] {
            assert!(SeoHead::new("t", "d", u).is_err(), "{u}");
            assert!(base().image(u).is_err(), "{u}");
        }
    }

    #[test]
    fn punycode_decoding_and_label_checks() {
        assert_eq!(
            punycode_decode("mnchen-3ya"),
            Some(vec![109, 252, 110, 99, 104, 101, 110])
        );
        assert_eq!(punycode_decode("wgv71a"), Some(vec![0x65E5, 0x672C]));
        // U+0080（C1 制御文字）へ復号されるラベルは不可
        assert_eq!(punycode_decode("a"), Some(vec![0x80]));
        assert!(!is_valid_xn_label("xn--a"));
        assert!(!is_valid_xn_label("xn--"));
        assert!(!is_valid_xn_label("xn--abc-"));
        assert!(is_valid_xn_label("xn--mnchen-3ya"));
        assert!(is_valid_xn_label("plain"));
        // 桁あふれ・不正文字は復号失敗
        assert_eq!(punycode_decode("zzzzzzzzzzzzzzzzzzzz"), None);
        assert_eq!(punycode_decode("a_b"), None);
    }

    #[test]
    fn valid_urls_are_accepted() {
        for u in [
            "http://example.com",
            "HTTPS://Example.COM/a?b=c#d",
            "https://localhost:8080/",
            "https://127.0.0.1:65535/x",
            "https://xn--r8jz45g.jp/",
            "https://a-b.example.co.jp/p%20q",
            "https://0.0.0.0/",
            "https://10.0.0.1:0/",
            "https://example.com:443/",
            "https://example.com/a:b@c/d;e=f,g+h!i$j&k'l(m)n*o~p_q.r-s",
            "https://example.com/a%2Fb%2f?x=1&y=%E3%81%82#sec/1?x:@",
            "https://example.com?q=1",
            "https://example.com#top",
            "https://a1.example/",
            "https://example.0xg/",
            "https://xn--wgv71a.jp/",
            "https://XN--WGV71A.jp/",
            "https://xn--mnchen-3ya.de/",
        ] {
            assert!(SeoHead::new("t", "d", u).is_ok(), "{u}");
        }
    }

    #[test]
    fn error_field_names_the_argument() {
        let e = base().image("/x.png").unwrap_err();
        assert_eq!(
            e,
            SeoError::InvalidUrl {
                field: "image",
                reason: "must be an absolute http or https URL"
            }
        );
        assert!(e.to_string().contains("image"));
    }

    #[test]
    fn twitter_off_emits_no_twitter_tags() {
        let h = html(
            &base()
                .image("https://e.com/i.png")
                .unwrap()
                .twitter_card(TwitterCard::Off),
        );
        assert!(!h.contains("twitter:"));
        assert!(h.contains("og:image"));
    }

    #[test]
    fn twitter_auto_depends_on_image() {
        let h = html(&base());
        assert!(h.contains(r#"name="twitter:card" content="summary""#));
        assert!(!h.contains("twitter:image"));
        let h = html(&base().image("https://e.com/i.png").unwrap());
        assert!(h.contains(r#"content="summary_large_image""#));
        assert!(h.contains(r#"name="twitter:image" content="https://e.com/i.png""#));
        let h = html(&base().twitter_card(TwitterCard::SummaryLargeImage));
        assert!(h.contains(r#"content="summary_large_image""#));
    }

    #[test]
    fn optional_tags_and_defaults() {
        let h = html(&base());
        assert!(h.contains(r#"og:type" content="website""#));
        assert!(!h.contains("og:site_name") && !h.contains("og:locale") && !h.contains("robots"));
        let h = html(
            &base()
                .site_name("S")
                .locale("ja_JP")
                .og_type("article")
                .noindex(true),
        );
        assert!(h.contains(r#"og:site_name" content="S""#));
        assert!(h.contains(r#"og:locale" content="ja_JP""#));
        assert!(h.contains(r#"og:type" content="article""#));
        assert!(h.contains(r#"<meta name="robots" content="noindex">"#));
    }

    #[test]
    fn xss_in_text_values_is_escaped() {
        let seo = SeoHead::new(
            r#""><script>alert(1)</script>"#,
            r#"' onload="x" <img src=x>"#,
            "https://example.com/",
        )
        .unwrap()
        .site_name("<b>&")
        .locale("\"><script>")
        .og_type("\"><script>");
        let h = html(&seo);
        assert!(!h.contains("<script"));
        assert!(!h.contains("<img"));
        assert!(!h.contains("<b>"));
        assert!(h.contains("&lt;script&gt;"));
        assert!(h.contains("&quot;"));
    }
}
