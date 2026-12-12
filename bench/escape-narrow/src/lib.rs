//! エスケープ文字集合を絞った描画の時間差を測るプロトタイプ（イシュー #4234）。
//!
//! 製品の既定エスケープ（REQ-1）は変えない。本 crate は `publish = false` の
//! 計測専用で、製品コードから到達できない。
//!
//! `render_with` は `fandhe-frontend-core` の非公開 `render_into` を
//! origin/main 7ac0c75f 時点で写したもの。違いはエスケープ関数だけに保ち、
//! [`Strict`]（core の `escape_html_into`）との比で集合の効果だけを測る。
//!
//! 絞り込み版の安全は次の前提に限る。属性値は常に二重引用符で囲む
//! （レンダラが保証）。`'` を残してよいのは本文と二重引用符の属性値のみ。
//! 単一引用符・引用符なしの属性値、raw text 要素、JS・CSS 文脈では安全でない。
#![forbid(unsafe_code)]

pub mod xss;

use fandhe_frontend_core::{
    el, escape_html_into, footer, h1, header, is_event_handler_attr, is_safe_srcset, is_safe_url,
    is_url_attr, p, table, tbody, td, text, tr, Node,
};

/// 本文・属性値のエスケープ関数の組。
pub trait Escaper {
    fn text(s: &str, out: &mut String);
    fn attr(s: &str, out: &mut String);
}

/// 既定（5 文字）。core の公開関数をそのまま使う。
pub struct Strict;
impl Escaper for Strict {
    fn text(s: &str, out: &mut String) {
        escape_html_into(s, out)
    }
    fn attr(s: &str, out: &mut String) {
        escape_html_into(s, out)
    }
}

/// 絞り込み版（本文は `& < >`、二重引用符の属性値は `& " < >`）。
pub struct Narrow;
impl Escaper for Narrow {
    fn text(s: &str, out: &mut String) {
        escape_text_narrow_into(s, out)
    }
    fn attr(s: &str, out: &mut String) {
        escape_attr_narrow_into(s, out)
    }
}

/// 陰性対照用。属性値にも本文用の絞り込み関数（`"` を残す）を使う誤用。
pub struct NarrowTextInAttr;
impl Escaper for NarrowTextInAttr {
    fn text(s: &str, out: &mut String) {
        escape_text_narrow_into(s, out)
    }
    fn attr(s: &str, out: &mut String) {
        escape_text_narrow_into(s, out)
    }
}

/// 本文用: `& < >` だけを置換する。走査方式は core と同じ（区間一括コピー）。
pub fn escape_text_narrow_into(input: &str, out: &mut String) {
    let bytes = input.as_bytes();
    let mut last_end = 0;
    while let Some(offset) = bytes[last_end..]
        .iter()
        .position(|&b| matches!(b, b'&' | b'<' | b'>'))
    {
        let idx = last_end + offset;
        let entity = match bytes[idx] {
            b'&' => "&amp;",
            b'<' => "&lt;",
            _ => "&gt;",
        };
        out.push_str(&input[last_end..idx]);
        out.push_str(entity);
        last_end = idx + 1;
    }
    out.push_str(&input[last_end..]);
}

/// 二重引用符属性値用: `& " < >` を置換する。
pub fn escape_attr_narrow_into(input: &str, out: &mut String) {
    let bytes = input.as_bytes();
    let mut last_end = 0;
    while let Some(offset) = bytes[last_end..]
        .iter()
        .position(|&b| matches!(b, b'&' | b'<' | b'>' | b'"'))
    {
        let idx = last_end + offset;
        let entity = match bytes[idx] {
            b'&' => "&amp;",
            b'<' => "&lt;",
            b'>' => "&gt;",
            _ => "&quot;",
        };
        out.push_str(&input[last_end..idx]);
        out.push_str(entity);
        last_end = idx + 1;
    }
    out.push_str(&input[last_end..]);
}

const VOID_ELEMENTS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];

fn is_valid_attr_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ':')
}

fn is_valid_tag_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn estimated_html_len(node: &Node) -> usize {
    match node {
        Node::Text(s) | Node::RawHtml(s) => s.len(),
        Node::Element {
            tag,
            attrs,
            children,
        } => {
            let mut len = tag.len().saturating_mul(2).saturating_add(5);
            for (k, v) in attrs {
                len = len
                    .saturating_add(k.len())
                    .saturating_add(v.len())
                    .saturating_add(4);
            }
            for child in children {
                len = len.saturating_add(estimated_html_len(child));
            }
            len
        }
    }
}

/// core の `render` と同じ骨格で、エスケープ関数だけを `E` で差し替える。
pub fn render_with<E: Escaper>(node: &Node) -> String {
    let mut out = String::with_capacity(estimated_html_len(node));
    render_into::<E>(node, &mut out);
    out
}

fn render_into<E: Escaper>(node: &Node, out: &mut String) {
    match node {
        Node::Text(s) => E::text(s, out),
        Node::RawHtml(s) => out.push_str(s),
        Node::Element {
            tag,
            attrs,
            children,
        } => {
            if !is_valid_tag_name(tag) {
                return;
            }
            out.push('<');
            out.push_str(tag);
            for (k, v) in attrs {
                if !is_valid_attr_name(k) {
                    continue;
                }
                if is_event_handler_attr(k) {
                    continue;
                }
                if is_url_attr(k) {
                    if !is_safe_url(v) {
                        continue;
                    }
                } else if k.eq_ignore_ascii_case("srcset") && !is_safe_srcset(v) {
                    continue;
                }
                out.push(' ');
                out.push_str(k);
                out.push_str("=\"");
                E::attr(v, out);
                out.push('"');
            }
            out.push('>');
            if VOID_ELEMENTS.contains(tag) {
                return;
            }
            for child in children {
                render_into::<E>(child, out);
            }
            out.push_str("</");
            out.push_str(tag);
            out.push('>');
        }
    }
}

/// ワークロード 1 行の本文ラベル。
pub fn row_label(i: usize) -> String {
    format!("Row {i} & \"quoted\" 'single' <script>alert(1)</script>")
}

fn row(i: usize) -> Node {
    tr(
        vec![],
        vec![
            td(vec![], vec![text(i.to_string())]),
            td(vec![], vec![text(row_label(i))]),
        ],
    )
}

/// `xtask bench-ssr` の `page` と同じ形のワークロード。
pub fn page(rows: usize) -> Node {
    let body = el(
        "body",
        vec![],
        vec![
            header(vec![], vec![h1(vec![], vec![text("Benchmark")])]),
            table(
                vec![("id", "bench-table")],
                vec![tbody(vec![], (0..rows).map(row).collect())],
            ),
            footer(
                vec![],
                vec![p(vec![], vec![text(format!("generated {rows} rows"))])],
            ),
        ],
    );
    el("html", vec![], vec![body])
}

/// 検証用: 絞り込み版が出すはずの 1 行ラベルの期待値（固定リテラル由来）。
pub fn expected_narrow_label(i: usize) -> String {
    format!("Row {i} &amp; \"quoted\" 'single' &lt;script&gt;alert(1)&lt;/script&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::render;

    fn t(s: &str) -> String {
        let mut o = String::new();
        escape_text_narrow_into(s, &mut o);
        o
    }
    fn a(s: &str) -> String {
        let mut o = String::new();
        escape_attr_narrow_into(s, &mut o);
        o
    }

    #[test]
    fn text_narrow_replaces_three_and_passes_quotes() {
        assert_eq!(t("a&b<c>d\"e'f"), "a&amp;b&lt;c&gt;d\"e'f");
        assert_eq!(t(""), "");
        assert_eq!(t("<<&&>>"), "&lt;&lt;&amp;&amp;&gt;&gt;");
        assert_eq!(t("日本<語>"), "日本&lt;語&gt;");
        assert_eq!(t("&"), "&amp;");
    }

    #[test]
    fn attr_narrow_replaces_quote_and_passes_apostrophe() {
        assert_eq!(a("a&b<c>d\"e'f"), "a&amp;b&lt;c&gt;d&quot;e'f");
        assert_eq!(a("\"\""), "&quot;&quot;");
        assert_eq!(a("é\"é"), "é&quot;é");
        assert_eq!(a(""), "");
    }

    fn tricky() -> Node {
        el(
            "div",
            vec![
                ("class", "a\"b'c&d"),
                ("href", "javascript:alert(1)"),
                ("onclick", "x()"),
                ("bad name", "v"),
                ("srcset", "javascript:x 1x"),
                ("src", "/ok.png"),
            ],
            vec![
                text("t<&>\"'"),
                el("br", vec![], vec![text("dropped")]),
                el("img", vec![("alt", "x\"y")], vec![]),
                Node::RawHtml("<b>raw</b>".to_string()),
                el("bad tag", vec![], vec![]),
                page(10),
            ],
        )
    }

    #[test]
    fn strict_copy_matches_core_byte_for_byte() {
        assert_eq!(render_with::<Strict>(&tricky()), render(&tricky()));
        assert_eq!(render_with::<Strict>(&page(10)), render(&page(10)));
    }

    #[test]
    fn narrow_matches_core_when_no_special_chars() {
        let n = el(
            "ul",
            vec![("id", "x")],
            vec![el("li", vec![], vec![text("plain 日本語")])],
        );
        assert_eq!(render_with::<Narrow>(&n), render(&n));
    }

    #[test]
    fn narrow_workload_labels_match_literal() {
        let html = render_with::<Narrow>(&page(3));
        for i in 0..3 {
            assert!(html.contains(&expected_narrow_label(i)));
        }
        assert!(!html.contains("<script>"));
    }
}
