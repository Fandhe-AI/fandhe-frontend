//! SEO 用の `<head>` 内ノード（description・canonical・Open Graph・Twitter カード）を
//! 1 回で組む部品 [`SeoHead`]（イシュー #3902）。
//!
//! # 役割と呼び出し文脈
//!
//! 利用者は `Document`（`fandhe-frontend-app`）の head 追加ノード、または
//! `generate_pages`（`fandhe-frontend-server`）へ渡す `Node` 列として
//! [`SeoHead::nodes`] の結果を差し込む。`core` に置くのは `Document` を使わない
//! SSG 利用者にも届けるため。`<title>` は `Document` 側が出すため本部品は出さず、
//! title は `og:title` / `twitter:title` にだけ使う。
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
//! # URL 検査の仕様（外部依存なしの自前実装）
//!
//! 受理するのは次をすべて満たす文字列のみ。
//!
//! - スキームは `http` / `https`（大文字小文字不問）で、直後に `//` が続く絶対 URL。
//! - ASCII の可視文字のみ（空白・制御文字・非 ASCII・`\` を含まない）。国際化ドメインは
//!   punycode（`xn--`）形式で渡す。
//! - authority に userinfo（`@`）を含まない。
//! - ホストは次のいずれか。空・先頭末尾の `.`・空ラベルは不可。
//!   - 登録名: 英数字と `-` からなるラベルを `.` で連結したもの（ラベル 63 文字以内・
//!     先頭末尾が `-` でない・全体 253 文字以内）。
//!   - IPv4 リテラル: 最後のラベルが数字のみの場合は 4 つの 0〜255 の 10 進オクテット
//!     でなければ不正（`1.2.3` や `256.1.1.1` は不正）。
//!   - **IPv6 リテラル（`[...]`）は受理しない**。SEO 用の公開 URL で用いる場面がなく、
//!     検査実装の複雑さと攻撃面を増やすだけのため意図的に非対応とする。
//! - ポートは省略可。指定する場合は `:` の後に 1 文字以上の 10 進数字のみで、値は
//!   0〜65535（空ポート `host:` は不正）。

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
    /// canonical は絶対 http/https URL でなければならない（検査仕様はモジュール
    /// rustdoc）。title は `og:title` / `twitter:title` にのみ使い、`<title>` は出さない。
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
    /// 画像 URL が絶対 http/https URL として不正な場合 [`SeoError::InvalidUrl`]。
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
        let ok = !p.is_empty()
            && p.len() <= 5
            && p.bytes().all(|b| b.is_ascii_digit())
            && p.parse::<u32>().is_ok_and(|n| n <= 65535);
        if !ok {
            return Err(err("invalid port"));
        }
    }
    if !is_valid_host(host) {
        return Err(err("invalid host"));
    }
    Ok(())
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
    let last_numeric = labels
        .last()
        .is_some_and(|l| l.bytes().all(|c| c.is_ascii_digit()));
    if last_numeric {
        return labels.len() == 4
            && labels
                .iter()
                .all(|l| l.bytes().all(|c| c.is_ascii_digit()) && l.parse::<u8>().is_ok());
    }
    true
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
        ] {
            assert!(SeoHead::new("t", "d", u).is_err(), "{u}");
            assert!(base().image(u).is_err(), "{u}");
        }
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
