//! SEO 用の `<head>` 内ノード（description・canonical・Open Graph・Twitter カード）を 1 回で組む部品 [`SeoHead`]。
//!
//! [`SeoHead::nodes`] はページの `<head>` の子ノード列を返す。`<head>` への組み込みと SSG（`generate_pages`）へ
//! 渡すページの組み立て例は [`SeoHead`] の rustdoc を参照。`<title>` は本部品が出さないので呼び出し側
//! （`Document` 等）で別に置く。title は `og:title` / `twitter:title` にだけ使う。
//!
//! # 安全性の不変条件
//!
//! - 出力は [`crate::el`] のみで組み立て、`raw_html` や文字列の直接組み立てを使わない。title / description /
//!   site_name / locale 等の値は属性値として `render()` 時に既定エスケープされる（REQ-1）。
//! - `core` の `URL_ATTRS` に `content` は含まれないため、`og:url` / `og:image` の `content` は描画時に URL 検証
//!   されない。この非対称を埋めるため、canonical と画像の URL は **構築時に** 検査し、通らなければ [`SeoError`]
//!   を返す（fail-closed）。受理条件の正は [`SeoHead`] の rustdoc「URL の検証条件」。
//! - `og:url` は canonical と常に同じ値（同じ `String`）から作る。

use crate::{el, Node};
use std::fmt;

/// SEO head 構築時の検証エラー。
///
/// URL が絶対 http/https URL として不正な場合に [`SeoHead::new`] /
/// [`SeoHead::image`] が返す。メッセージは英語固定文言で、入力値そのものは
/// 含めない（ログ経由の情報漏えい・注入の防止）。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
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
#[non_exhaustive]
pub enum TwitterCard {
    /// 画像があれば `summary_large_image`、なければ `summary` を出す。
    #[default]
    Auto,
    /// 常に `summary` を出す。
    Summary,
    /// `summary_large_image` を出す。画像が未設定の場合は `summary` へフォールバックする。
    SummaryLargeImage,
    /// `twitter:*` タグを一切出さない（Open Graph のみ）。
    Off,
}

/// `<head>` 内の SEO 用ノード列を組み立てるビルダー。
///
/// # URL の検証条件
///
/// canonical（[`SeoHead::new`]）と画像（[`SeoHead::image`]）の URL は構築時に次をすべて満たす必要があり、
/// 満たさなければ [`SeoError::InvalidUrl`] を返す（外部依存なしの自前検査で、構文のみ見て到達性は確認しない）。
///
/// - スキームは `http` / `https`（大文字小文字不問）で、直後に `//` が続く絶対 URL。
///   相対 URL・scheme 相対 `//host`・`javascript:` 等は不可。
/// - 全体が ASCII の可視文字のみ（空白・制御文字・非 ASCII・`\` は不可）。authority に userinfo（`@`）を含めない。
/// - ホストは登録名（英数字と `-` のラベルを `.` で連結。ラベル 63 文字以内・先頭末尾が `-` でない・
///   全体 253 文字以内・空ラベルと末尾 `.` は不可）か IPv4 リテラル。**IPv6 リテラル（`[...]`）は受理しない**。
/// - WHATWG の「ends in a number」に合わせ、最後のラベルが 10 進数字のみ、または `0x` / `0X` + 16 進数字
///   （`0x` 単独を含む）なら IPv4 候補とし、`0` 単体を除き先頭ゼロのない 0〜255 の 10 進オクテット 4 つでなければ不可
///   （`1.2.3`・`256.1.1.1`・`192.168.0.099`・`example.123`・`example.0x10`・`0x7f.0.0.1` は不可）。
/// - 国際化ドメイン（`xn--` で始まるラベル。大文字小文字不問）は fail-closed で受け付けない。
///   外部依存なしでは UTS #46 / IDNA を検証できず、ブラウザーが解析できる URL だけを受理する契約を守れない
///   （`xn--wgv71a.jp` も不可）。
/// - ポートは省略可。指定する場合は `:` の後が `0` 単体を除き先頭ゼロのない 10 進数字で、値は 0〜65535
///   （`host:`・`:000443`・`:99999` は不可。canonical を正規形に限る方針で先頭ゼロ付きも拒否する）。
/// - パス・クエリ・フラグメント（最初の `#` 以降）は RFC 3986 の unreserved・sub-delims・`:` `@` `/` `?` と、
///   正しい `%XX`（16 進 2 桁）のみ許可する。不正な `%`、`<>"{}|^`` ` ``・`[` `]`、フラグメント内の 2 個目の `#` は不可。
///
/// # Twitter カード
///
/// [`TwitterCard::SummaryLargeImage`] は画像が必要なため、画像未設定のときは `summary` を出す（フォールバック）。
/// 既定では `twitter:site` / `twitter:site:id` は出さず、[`SeoHead::twitter_site`]（`@username`）または
/// [`SeoHead::twitter_site_id`]（数値のユーザー ID）で設定する。`og:site_name` は表示名で、アカウント識別子の代わりにならない。
///
/// ```
/// use fandhe_frontend_core::{render, SeoHead};
///
/// let seo = SeoHead::new("Title", "Desc", "https://example.com/a")
///     .unwrap()
///     .twitter_site("@example");
/// let html: String = seo.nodes().iter().map(render).collect();
/// assert!(html.contains(r#"<meta name="twitter:site" content="@example">"#));
/// ```
///
/// # 画像
///
/// [`SeoHead::image`] は `http` も受理するが、X Developer Policy（<https://docs.x.com/developer-terms/policy>）は
/// カードのアセットすべてに HTTPS を求める。Twitter カードを使う場合は `https` の画像 URL を渡すこと。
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
///
/// ## `<head>` への組み込みと SSG
///
/// `nodes()` は `<head>` の子ノード列で単独のページではない。`<head>` の子に差し込んで完成した `html` ノードを組み、
/// パスと組（`(String, Node)`）にして `generate_pages`（`fandhe-frontend-server`）へ渡す。
/// `fandhe-frontend-app` の `Document::head_node` / `Document::to_node` でもよい（core は app に依存しないため、例は `el` だけで組む）。
///
/// ```
/// use fandhe_frontend_core::{el, render, text, SeoHead};
///
/// let seo = SeoHead::new("About", "About us", "https://example.com/about").unwrap();
/// let mut head = vec![
///     el("meta", vec![("charset", "utf-8")], vec![]),
///     el("title", vec![], vec![text("About")]),
/// ];
/// head.extend(seo.nodes());
/// let page = el(
///     "html",
///     vec![("lang", "en")],
///     vec![el("head", vec![], head), el("body", vec![], vec![])],
/// );
/// // generate_pages へは `&[(String, Node)]` として渡す。
/// let pages = vec![("/about".to_string(), page)];
/// assert!(render(&pages[0].1).contains(r#"<link rel="canonical""#));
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
    twitter_account: Option<TwitterAccount>,
    image_alt: Option<String>,
    image_size: Option<(u32, u32)>,
    noindex: bool,
}

/// `twitter:site` と `twitter:site:id` のどちらを出すか。排他にして併用を型で防ぐ。
#[derive(Debug, Clone, PartialEq, Eq)]
enum TwitterAccount {
    /// `twitter:site`（`@username`）。
    Username(String),
    /// `twitter:site:id`（数値のユーザー ID）。
    Id(String),
}

impl SeoHead {
    /// title・description・canonical から組み立てる。
    ///
    /// canonical は絶対 http/https URL でなければならない（条件は [`SeoHead`] の
    /// 「URL の検証条件」を参照）。title は `og:title` / `twitter:title` にのみ使い、`<title>` は出さない。
    ///
    /// # Errors
    ///
    /// canonical が不正な URL の場合、またはフラグメント（`#` 以降。空の `#` を含む）を
    /// 含む場合 [`SeoError::InvalidUrl`]。画像 URL はフラグメントを受理する。
    pub fn new(
        title: impl Into<String>,
        description: impl Into<String>,
        canonical: impl Into<String>,
    ) -> Result<Self, SeoError> {
        let canonical = canonical.into();
        validate_absolute_url("canonical", &canonical)?;
        // canonical はフラグメント不可（空の `#` も不可）。黙って除去せず拒否する。
        if canonical.contains('#') {
            return Err(SeoError::InvalidUrl {
                field: "canonical",
                reason: "fragment is not allowed in canonical",
            });
        }
        Ok(Self {
            title: title.into(),
            description: description.into(),
            canonical,
            site_name: None,
            locale: None,
            og_type: "website".to_string(),
            image: None,
            twitter_card: TwitterCard::Auto,
            twitter_account: None,
            image_alt: None,
            image_size: None,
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
    /// `og:image` は Open Graph の必須項目でプレビュー表示に必要なため、設定を強く推奨する
    /// （未設定でも `og:title` / `og:type` / `og:url` は出力する）。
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

    /// `twitter:site`（サイトの X アカウント。例: `@username`）を設定する。
    ///
    /// Twitter カードが有効なとき（[`TwitterCard::Off`] 以外）だけ `twitter:card` の直後に出す。
    /// [`SeoHead::twitter_site_id`] とは排他で、後に呼んだ方が前の設定を置き換える。値の構文は検証せず、
    /// 空文字も除外せず `content=""` として出す（属性値として既定エスケープされる）。
    ///
    /// 任意として扱う理由: 公式の記述が食い違う。旧 Cards markup は `twitter:site` と `twitter:site:id` の両方に
    /// 「Either twitter:site or twitter:site:id is required.」と書く一方、カード種別ごとの表と Getting started では
    /// `twitter:site` の Required が「No」。現行の docs.x.com にメタタグ仕様はなく、根拠は 2026 年 1〜2 月保存の
    /// 旧公式ページ（以降の変更と実機表示は未確認）。併用時の挙動も文書化されていないため、出力は片方だけにする。
    pub fn twitter_site(mut self, site: impl Into<String>) -> Self {
        self.twitter_account = Some(TwitterAccount::Username(site.into()));
        self
    }

    /// `twitter:site:id`（サイトの X アカウントの数値ユーザー ID）を設定する。
    ///
    /// 出力条件・排他・検証方針は [`SeoHead::twitter_site`] と同じ（後に呼んだ方が前の
    /// 設定を置き換える）。
    pub fn twitter_site_id(mut self, site_id: impl Into<String>) -> Self {
        self.twitter_account = Some(TwitterAccount::Id(site_id.into()));
        self
    }

    /// `og:image:alt`（と Twitter 有効時の `twitter:image:alt`）を設定する。
    ///
    /// 画像（[`SeoHead::image`]）が設定されているときだけ、それぞれ `og:image` /
    /// `twitter:image` の直後に出す。画像なしでは出さない。`image()` とは独立のセッターで、
    /// 呼ぶ順序は問わない。値の構文は検証せず、属性値として既定エスケープされる。
    /// `twitter:image:alt` の上限は 420 文字（旧公式ページの記載）だが、切り詰めない。
    pub fn image_alt(mut self, alt: impl Into<String>) -> Self {
        self.image_alt = Some(alt.into());
        self
    }

    /// `og:image:width` / `og:image:height` を設定する。
    ///
    /// 画像（[`SeoHead::image`]）があるときだけ、`og:image:alt`（なければ `og:image`）の
    /// 直後に width・height の順で出す。`image()` とは独立のセッターで、呼ぶ順序は問わない。
    /// Open Graph のプロパティなので `TwitterCard` の設定に関係なく出し、`twitter:*` は出さない。
    /// 値は検査せず 10 進で出力する。
    pub fn image_size(mut self, width: u32, height: u32) -> Self {
        self.image_size = Some((width, height));
        self
    }

    /// `true` で `<meta name="robots" content="noindex">` を出す。
    pub fn noindex(mut self, noindex: bool) -> Self {
        self.noindex = noindex;
        self
    }

    /// head へ差し込むノード列を返す。`<title>` は含まない。
    ///
    /// 順序は description・robots・canonical・og:*・twitter:* で決定的。`og:image:alt` は
    /// `og:image` の直後、`og:image:width` / `og:image:height` は `og:image:alt`（なければ
    /// `og:image`）の直後、`twitter:site` / `twitter:site:id` は `twitter:card` の直後、
    /// `twitter:image:alt` は `twitter:image` の直後に出す（出す条件は各セッターを参照）。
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
            if let Some(alt) = &self.image_alt {
                out.push(meta("property", "og:image:alt", alt));
            }
            if let Some((w, h)) = self.image_size {
                out.push(meta("property", "og:image:width", &w.to_string()));
                out.push(meta("property", "og:image:height", &h.to_string()));
            }
        }
        let card = match self.twitter_card {
            TwitterCard::Off => None,
            TwitterCard::Summary => Some("summary"),
            TwitterCard::SummaryLargeImage if self.image.is_some() => Some("summary_large_image"),
            TwitterCard::SummaryLargeImage => Some("summary"),
            TwitterCard::Auto if self.image.is_some() => Some("summary_large_image"),
            TwitterCard::Auto => Some("summary"),
        };
        if let Some(card) = card {
            out.push(meta("name", "twitter:card", card));
            match &self.twitter_account {
                Some(TwitterAccount::Username(v)) => out.push(meta("name", "twitter:site", v)),
                Some(TwitterAccount::Id(v)) => out.push(meta("name", "twitter:site:id", v)),
                None => {}
            }
            out.push(meta("name", "twitter:title", &self.title));
            out.push(meta("name", "twitter:description", &self.description));
            if let Some(v) = &self.image {
                out.push(meta("name", "twitter:image", v));
                if let Some(alt) = &self.image_alt {
                    out.push(meta("name", "twitter:image:alt", alt));
                }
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
    // 国際化ドメイン（xn-- ラベル）は完全な IDNA 検証ができないため一律拒否（fail-closed）。
    !labels.iter().any(|l| is_xn_label(l))
}

/// `xn--` で始まる（大文字小文字不問）ラベルか。
fn is_xn_label(label: &str) -> bool {
    label
        .get(..4)
        .is_some_and(|p| p.eq_ignore_ascii_case("xn--"))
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
    fn canonical_rejects_fragment_but_image_accepts() {
        for u in ["https://example.com/#team", "https://example.com/#"] {
            let e = SeoHead::new("t", "d", u).unwrap_err();
            assert!(matches!(
                e,
                SeoError::InvalidUrl {
                    field: "canonical",
                    ..
                }
            ));
        }
        assert!(SeoHead::new("t", "d", "https://example.com/p?q=1").is_ok());
        assert!(base().image("https://e.com/i.png#frag").is_ok());
    }

    #[test]
    fn idn_labels_are_rejected() {
        for u in [
            "https://xn--wgv71a.jp/",
            "https://XN--WGV71A.jp/",
            "https://Xn--mnchen-3ya.de/",
            "https://sub.xn--wgv71a.jp/",
            "https://xn--a.example/",
        ] {
            assert!(SeoHead::new("t", "d", u).is_err(), "{u}");
            assert!(base().image(u).is_err(), "{u}");
        }
        assert!(SeoHead::new("t", "d", "https://axn--b.example/").is_ok());
    }

    #[test]
    fn summary_large_image_falls_back_without_image() {
        let h = html(&base().twitter_card(TwitterCard::SummaryLargeImage));
        assert!(h.contains(r#"name="twitter:card" content="summary""#));
        assert!(!h.contains("summary_large_image"));
        let h = html(
            &base()
                .image("https://e.com/i.png")
                .unwrap()
                .twitter_card(TwitterCard::SummaryLargeImage),
        );
        assert!(h.contains(r#"content="summary_large_image""#));
    }

    #[test]
    fn valid_urls_are_accepted() {
        for u in [
            "http://example.com",
            "HTTPS://Example.COM/a?b=c#d",
            "https://localhost:8080/",
            "https://127.0.0.1:65535/x",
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
        ] {
            // canonical はフラグメント不可、image は可。
            assert_eq!(SeoHead::new("t", "d", u).is_ok(), !u.contains('#'), "{u}");
            assert!(base().image(u).is_ok(), "{u}");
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

    fn metas(seo: &SeoHead) -> Vec<String> {
        seo.nodes().iter().map(render).collect()
    }

    fn with_image() -> SeoHead {
        base().image("https://e.com/i.png").unwrap()
    }

    #[test]
    fn twitter_site_and_image_alt_full_order_is_deterministic() {
        let seo = with_image()
            .site_name("S")
            .locale("ja_JP")
            .twitter_site("@example")
            .image_alt("A cat");
        assert_eq!(
            metas(&seo),
            vec![
                r#"<meta name="description" content="D">"#,
                r#"<link rel="canonical" href="https://example.com/p">"#,
                r#"<meta property="og:title" content="T">"#,
                r#"<meta property="og:description" content="D">"#,
                r#"<meta property="og:url" content="https://example.com/p">"#,
                r#"<meta property="og:type" content="website">"#,
                r#"<meta property="og:site_name" content="S">"#,
                r#"<meta property="og:locale" content="ja_JP">"#,
                r#"<meta property="og:image" content="https://e.com/i.png">"#,
                r#"<meta property="og:image:alt" content="A cat">"#,
                r#"<meta name="twitter:card" content="summary_large_image">"#,
                r#"<meta name="twitter:site" content="@example">"#,
                r#"<meta name="twitter:title" content="T">"#,
                r#"<meta name="twitter:description" content="D">"#,
                r#"<meta name="twitter:image" content="https://e.com/i.png">"#,
                r#"<meta name="twitter:image:alt" content="A cat">"#,
            ]
        );
    }

    #[test]
    fn twitter_site_id_is_emitted_right_after_card() {
        let v = metas(&base().twitter_site_id("12345"));
        let i = v
            .iter()
            .position(|m| m.contains(r#"name="twitter:card""#))
            .unwrap();
        assert_eq!(v[i + 1], r#"<meta name="twitter:site:id" content="12345">"#);
        assert!(!v.iter().any(|m| m.contains(r#"name="twitter:site" "#)));
    }

    #[test]
    fn twitter_site_and_image_alt_absent_by_default() {
        let h = html(&with_image());
        assert!(!h.contains("twitter:site"));
        assert!(!h.contains("image:alt"));
    }

    #[test]
    fn twitter_site_is_not_emitted_when_off() {
        let h = html(
            &with_image()
                .twitter_card(TwitterCard::Off)
                .twitter_site("@example")
                .image_alt("A"),
        );
        assert!(!h.contains("twitter:"));
        assert!(h.contains(r#"<meta property="og:image:alt" content="A">"#));
        let h = html(&base().twitter_card(TwitterCard::Off).twitter_site_id("1"));
        assert!(!h.contains("twitter:"));
    }

    #[test]
    fn twitter_site_and_site_id_override_each_other() {
        let h = html(&base().twitter_site("@a").twitter_site_id("42"));
        assert!(h.contains(r#"<meta name="twitter:site:id" content="42">"#));
        assert!(!h.contains(r#"name="twitter:site""#));
        assert!(!h.contains("@a"));
        let h = html(&base().twitter_site_id("42").twitter_site("@a"));
        assert!(h.contains(r#"<meta name="twitter:site" content="@a">"#));
        assert!(!h.contains("twitter:site:id"));
        assert!(!h.contains("42"));
        let h = html(&base().twitter_site("@a").twitter_site("@b"));
        assert!(h.contains("@b") && !h.contains("@a"));
    }

    #[test]
    fn image_size_follows_image_alt() {
        let m = metas(&with_image().image_alt("A").image_size(1200, 630));
        let i = m.iter().position(|t| t.contains("og:image:alt")).unwrap();
        assert_eq!(
            m[i + 1],
            r#"<meta property="og:image:width" content="1200">"#
        );
        assert_eq!(
            m[i + 2],
            r#"<meta property="og:image:height" content="630">"#
        );
    }

    #[test]
    fn image_size_follows_image_without_alt() {
        let m = metas(&with_image().image_size(1200, 630));
        let i = m.iter().position(|t| t.contains(r#""og:image""#)).unwrap();
        assert_eq!(
            m[i + 1],
            r#"<meta property="og:image:width" content="1200">"#
        );
        assert_eq!(
            m[i + 2],
            r#"<meta property="og:image:height" content="630">"#
        );
    }

    #[test]
    fn image_size_absent_by_default() {
        let h = html(&with_image().image_alt("A"));
        assert!(!h.contains("og:image:width") && !h.contains("og:image:height"));
    }

    #[test]
    fn image_size_without_image_emits_nothing() {
        let h = html(&base().image_size(1, 2));
        assert!(!h.contains("og:image"));
    }

    #[test]
    fn image_size_setter_order_relative_to_image_does_not_matter() {
        let a = base()
            .image_size(1, 2)
            .image("https://e.com/i.png")
            .unwrap();
        assert_eq!(
            a,
            base()
                .image("https://e.com/i.png")
                .unwrap()
                .image_size(1, 2)
        );
        let h = html(&a);
        assert!(h.contains(r#"og:image:width" content="1""#));
        assert!(h.contains(r#"og:image:height" content="2""#));
    }

    #[test]
    fn image_size_last_call_wins_and_accepts_boundaries() {
        let h = html(&with_image().image_size(1, 2).image_size(0, u32::MAX));
        assert!(h.contains(r#"og:image:width" content="0""#));
        assert!(h.contains(r#"og:image:height" content="4294967295""#));
        assert!(!h.contains(r#"content="2""#));
    }

    #[test]
    fn image_size_is_emitted_when_twitter_off() {
        let h = html(
            &with_image()
                .twitter_card(TwitterCard::Off)
                .image_size(1200, 630),
        );
        assert!(h.contains(r#"og:image:width" content="1200""#));
        assert!(h.contains(r#"og:image:height" content="630""#));
        assert!(!h.contains("twitter:"));
    }

    #[test]
    fn image_size_does_not_change_twitter_tags() {
        let tw = |s: &SeoHead| -> Vec<String> {
            metas(s)
                .into_iter()
                .filter(|t| t.contains("twitter:"))
                .collect()
        };
        let plain = with_image().image_alt("A");
        assert!(!tw(&plain).is_empty());
        assert_eq!(tw(&plain), tw(&plain.clone().image_size(1200, 630)));
    }

    #[test]
    fn image_alt_without_image_emits_nothing() {
        let h = html(&base().image_alt("A"));
        assert!(!h.contains("image:alt"));
        assert!(!h.contains(r#"content="A""#));
    }

    #[test]
    fn image_alt_setter_order_relative_to_image_does_not_matter() {
        let a = base().image_alt("A").image("https://e.com/i.png").unwrap();
        assert_eq!(
            a,
            base().image("https://e.com/i.png").unwrap().image_alt("A")
        );
        let h = html(&a);
        assert!(h.contains(r#"og:image:alt" content="A""#));
        assert!(h.contains(r#"twitter:image:alt" content="A""#));
    }

    #[test]
    fn twitter_image_alt_follows_twitter_image_for_summary() {
        let v = metas(
            &with_image()
                .twitter_card(TwitterCard::Summary)
                .image_alt("A"),
        );
        let i = v
            .iter()
            .position(|m| m.contains(r#"name="twitter:image""#))
            .unwrap();
        assert_eq!(v[i + 1], r#"<meta name="twitter:image:alt" content="A">"#);
        assert_eq!(i + 2, v.len());
    }

    #[test]
    fn twitter_site_and_image_alt_values_are_escaped() {
        let evil = r#""><script>alert(1)</script>"#;
        let escaped = "&quot;&gt;&lt;script&gt;alert(1)&lt;/script&gt;";
        // 別タグの実体参照で合格しないよう、タグごとに `content` 全体を照合する。
        let h = html(&with_image().twitter_site(evil).image_alt(evil));
        assert!(!h.contains("<script"));
        for key in [
            r#"name="twitter:site""#,
            r#"property="og:image:alt""#,
            r#"name="twitter:image:alt""#,
        ] {
            let tag = format!(r#"<meta {key} content="{escaped}">"#);
            assert!(h.contains(&tag), "{tag} が無い: {h}");
        }
        let h = html(&with_image().twitter_site_id(evil));
        assert!(!h.contains("<script"));
        let tag = format!(r#"<meta name="twitter:site:id" content="{escaped}">"#);
        assert!(h.contains(&tag), "{tag} が無い: {h}");
    }

    #[test]
    fn empty_values_follow_existing_setters() {
        let h = html(&with_image().site_name("").twitter_site("").image_alt(""));
        assert!(h.contains(r#"<meta property="og:site_name" content="">"#));
        assert!(h.contains(r#"<meta name="twitter:site" content="">"#));
        assert!(h.contains(r#"<meta property="og:image:alt" content="">"#));
        assert!(h.contains(r#"<meta name="twitter:image:alt" content="">"#));
    }
}
