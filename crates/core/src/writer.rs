//! HTML 出力の唯一の書き込み口 [`HtmlWriter`]。
//!
//! 非エスケープの書き込み（`push_str`/`push`）はこのファイルに閉じる。
//! 出力できる未エスケープ文字列は `Node::RawHtml` の 1 腕と、固定リテラル・
//! 検証済みのタグ名・属性名だけである。

use super::escape::{push_dq_attr_value, push_text, EscapeCtx, StrictCtx};
use super::{
    classify_tag, is_event_handler_attr, is_safe_srcset, is_safe_url, is_url_attr,
    is_valid_attr_name, Node, TagClass,
};

/// エスケープ済みの HTML を組み立てるライター。
///
/// - タグ名・属性名は `&'static str` に限り、出力前に検証する（不正なら出力しない）。
/// - テキストと属性値は必ずエスケープする。生の HTML を書ける経路は
///   [`Node::RawHtml`]（[`raw_html`](crate::raw_html)）を [`node`](Self::node) に渡す場合だけ。
/// - `fmt::Write` は実装しない（生の文字列を書く口になるため）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::HtmlWriter;
///
/// let mut w = HtmlWriter::new();
/// w.element("p", &[("class", "a\"b")], |w| w.text("<b>"));
/// assert_eq!(w.finish(), "<p class=\"a&quot;b\">&lt;b&gt;</p>");
/// ```
///
/// 内部バッファへ直接書くことはできない。
///
/// ```compile_fail
/// let mut w = fandhe_frontend_core::HtmlWriter::new();
/// w.buf.push_str("<script>");
/// ```
///
/// タグ名は `&'static str` のみ。
///
/// ```compile_fail
/// let mut w = fandhe_frontend_core::HtmlWriter::new();
/// let s = String::from("div");
/// w.element(&s, &[], |_| {});
/// ```
///
/// 属性名も `&'static str` のみ。
///
/// ```compile_fail
/// let mut w = fandhe_frontend_core::HtmlWriter::new();
/// let k = String::from("class");
/// w.element("div", &[(k.as_str(), "v")], |_| {});
/// ```
///
/// `fmt::Write` は未実装。
///
/// ```compile_fail
/// use std::fmt::Write;
/// let mut w = fandhe_frontend_core::HtmlWriter::new();
/// write!(w, "<b>").unwrap();
/// ```
#[derive(Debug, Default)]
pub struct HtmlWriter {
    buf: String,
}

impl HtmlWriter {
    /// 空のライターを作る。
    pub fn new() -> Self {
        Self::default()
    }

    /// 出力バイト数の見積もりで初期容量を確保したライターを作る。
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            buf: String::with_capacity(capacity),
        }
    }

    /// 要素を書く。`children` で子を書く。
    ///
    /// 不正なタグ名は要素ごと出力せず `children` も呼ばない。void 要素は開始タグのみ
    /// 出力し `children` を呼ばない。属性は [`Node::Element`] と同じ検査（名前検証・
    /// `on*` 除外・URL/srcset 検証）を通り、値はエスケープされる。
    pub fn element(
        &mut self,
        tag: &'static str,
        attrs: &[(&'static str, &str)],
        children: impl FnOnce(&mut Self),
    ) {
        let class = classify_tag(tag);
        if class == TagClass::Invalid {
            return;
        }
        open_tag(&mut self.buf, tag);
        for (k, v) in attrs {
            write_attr::<StrictCtx>(&mut self.buf, k, v);
        }
        self.buf.push('>');
        if class == TagClass::Void {
            return;
        }
        children(self);
        close_tag(&mut self.buf, tag);
    }

    /// テキストをエスケープして書く。
    pub fn text(&mut self, s: &str) {
        push_text_escaped::<StrictCtx>(&mut self.buf, s);
    }

    /// ノード木を書く。[`render`](crate::render) と同一の出力になる。
    #[inline]
    pub fn node(&mut self, node: &Node) {
        write_node::<StrictCtx>(&mut self.buf, node);
    }

    /// 書き込み済みの HTML を取り出す。
    pub fn finish(self) -> String {
        self.buf
    }
}

/// `P` の規則でノード木を描画する（`render_with` の `Minimal` 用）。
pub(crate) fn render_node<P: EscapeCtx>(node: &Node, capacity: usize) -> String {
    let mut buf = String::with_capacity(capacity);
    write_node::<P>(&mut buf, node);
    buf
}

/// 本文テキストのエスケープ点。
#[inline]
fn push_text_escaped<P: EscapeCtx>(buf: &mut String, s: &str) {
    push_text::<P>(buf, s);
}

#[inline]
fn open_tag(buf: &mut String, tag: &str) {
    buf.push('<');
    buf.push_str(tag);
}

#[inline]
fn close_tag(buf: &mut String, tag: &str) {
    buf.push_str("</");
    buf.push_str(tag);
    buf.push('>');
}

/// 属性 1 件を検査して書く。不合格は何も出さない（fail-closed）。
///
/// URL 判定はエスケープ前の raw な値に対して行う。
#[inline]
fn write_attr<P: EscapeCtx>(buf: &mut String, k: &str, v: &str) {
    if !is_valid_attr_name(k) {
        return;
    }
    if is_event_handler_attr(k) {
        return;
    }
    if is_url_attr(k) {
        if !is_safe_url(v) {
            return;
        }
    } else if k.eq_ignore_ascii_case("srcset") && !is_safe_srcset(v) {
        return;
    }
    buf.push(' ');
    buf.push_str(k);
    // 開き引用符・エスケープ・閉じ引用符は `push_dq_attr_value` が 1 箇所で書く。
    push_dq_attr_value::<P>(buf, v);
}

fn write_node<P: EscapeCtx>(buf: &mut String, node: &Node) {
    match node {
        Node::Text(s) => push_text_escaped::<P>(buf, s),
        // 唯一の非エスケープ出力点（raw_html オプトイン境界）。
        Node::RawHtml(s) => buf.push_str(s),
        Node::Element {
            tag,
            attrs,
            children,
        } => {
            let class = classify_tag(tag);
            if class == TagClass::Invalid {
                return;
            }
            open_tag(buf, tag);
            for (k, v) in attrs {
                write_attr::<P>(buf, k, v);
            }
            buf.push('>');
            if class == TagClass::Void {
                // void 要素は children を出さない（RawHtml の子も破棄、
                // `docs/design/void-element-serialization.md`）。
                return;
            }
            for child in children {
                write_node::<P>(buf, child);
            }
            close_tag(buf, tag);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{el, render, text};

    #[test]
    fn element_text_and_node_basic() {
        let mut w = HtmlWriter::new();
        w.element("ul", &[("class", "x")], |w| {
            w.element("li", &[], |w| w.text("a<b"));
        });
        assert_eq!(w.finish(), "<ul class=\"x\"><li>a&lt;b</li></ul>");
    }

    #[test]
    fn void_element_has_no_children_call() {
        let mut called = false;
        let mut w = HtmlWriter::new();
        w.element("br", &[], |_| called = true);
        assert!(!called);
        assert_eq!(w.finish(), "<br>");
    }

    #[test]
    fn invalid_tag_is_dropped_without_children_call() {
        let mut called = false;
        let mut w = HtmlWriter::new();
        w.element("a b", &[], |_| called = true);
        assert!(!called);
        assert_eq!(w.finish(), "");
    }

    #[test]
    fn unsafe_attrs_are_skipped() {
        let mut w = HtmlWriter::new();
        w.element(
            "a",
            &[
                ("onclick", "x()"),
                ("a b", "v"),
                ("href", "javascript:alert(1)"),
                ("srcset", "javascript:alert(1) 1x"),
                ("title", "t\"<"),
            ],
            |_| {},
        );
        assert_eq!(w.finish(), "<a title=\"t&quot;&lt;\"></a>");
    }

    #[test]
    fn element_api_matches_node_api() {
        let tree = el(
            "div",
            vec![("class", "c"), ("href", "https://e.com/?a=1&b=2")],
            vec![
                text("<x>"),
                el("img", vec![("src", "/a.png")], vec![text("dropped")]),
            ],
        );
        let mut w = HtmlWriter::new();
        w.element(
            "div",
            &[("class", "c"), ("href", "https://e.com/?a=1&b=2")],
            |w| {
                w.text("<x>");
                w.element("img", &[("src", "/a.png")], |_| {});
            },
        );
        let mut n = HtmlWriter::new();
        n.node(&tree);
        let rendered = render(&tree);
        assert_eq!(w.finish(), rendered);
        assert_eq!(n.finish(), rendered);
    }
}
