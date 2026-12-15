//! HTML 出力の唯一の書き込み口 [`HtmlWriter`]。
//!
//! 非エスケープの書き込み（`push_str`/`push`）はこのファイルに閉じる。
//! 出力できる未エスケープ文字列は `Node::RawHtml` の 1 腕と、固定リテラル・
//! 検証済みのタグ名・属性名だけである。

use std::fmt;

use super::escape::{push_dq_attr_value, push_text, EscapeCtx, StrictCtx};
use super::template::__private::{TChild, TNode, TVal};
use super::template::is_void;
use super::{
    classify_tag, is_event_handler_attr, is_safe_srcset, is_safe_url, is_url_attr,
    is_valid_attr_name, BoundValue, Node, TagClass, Template, TemplateNestError,
    TemplateValueError,
};

/// エスケープ済みの HTML を組み立てるライター。
///
/// - タグ名・属性名は `&'static str` に限り、出力前に検証する（不正なら出力しない）。
/// - テキストと属性値は必ずエスケープする。生の HTML を書ける経路は
///   [`Node::RawHtml`]（[`raw_html`](crate::raw_html)）を [`node`](Self::node) に渡す場合だけ。
/// - `HtmlWriter` 自体は `fmt::Write` を実装しない（生の文字列を書く口になるため）。
///   書式化は [`text_display`](Self::text_display) / [`text_fmt`](Self::text_fmt) が全断片をエスケープして書く。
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
        self.element_ext(tag, attrs, None, None, children);
    }

    /// [`element`](Self::element) の拡張版。`skip` と完全一致する属性を除き、`extra` を末尾に足す。
    /// 束縛点・keyed の属性付加で属性列の複製を避けるための crate 内専用口。
    pub(crate) fn element_ext(
        &mut self,
        tag: &'static str,
        attrs: &[(&'static str, &str)],
        skip: Option<&'static str>,
        extra: Option<(&'static str, &str)>,
        children: impl FnOnce(&mut Self),
    ) {
        let class = classify_tag(tag);
        if class == TagClass::Invalid {
            return;
        }
        open_tag(&mut self.buf, tag);
        for (k, v) in attrs {
            if skip != Some(*k) {
                write_attr::<StrictCtx>(&mut self.buf, k, v);
            }
        }
        if let Some((k, v)) = extra {
            write_attr::<StrictCtx>(&mut self.buf, k, v);
        }
        self.buf.push('>');
        if class == TagClass::Void {
            return;
        }
        children(self);
        close_tag(&mut self.buf, tag);
    }

    /// 現在の書き込み位置。[`rollback`](Self::rollback) に渡す。
    pub(crate) fn mark(&self) -> usize {
        self.buf.len()
    }

    /// `mark` より後に書いた内容を捨てる（fail-closed の巻き戻し）。
    pub(crate) fn rollback(&mut self, mark: usize) {
        self.buf.truncate(mark);
    }

    /// 追加で `additional` バイト分の容量を確保する。出力内容には影響しない。
    pub fn reserve(&mut self, additional: usize) {
        self.buf.reserve(additional);
    }

    /// 文書型宣言 `<!DOCTYPE html>` と改行を書く（固定リテラル）。
    pub fn doctype(&mut self) {
        self.buf.push_str("<!DOCTYPE html>\n");
    }

    /// `Display` な値の文字列表現をエスケープして書く。中間 `String` を作らない。
    pub fn text_display<D: fmt::Display>(&mut self, value: D) {
        let _ = fmt::write(&mut EscapingSink(&mut self.buf), format_args!("{value}"));
    }

    /// `format_args!` の結果をエスケープして書く。書式文字列のリテラル部も引数もすべてテキスト扱い。
    pub fn text_fmt(&mut self, args: fmt::Arguments<'_>) {
        let _ = fmt::write(&mut EscapingSink(&mut self.buf), args);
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

    /// テンプレートに値を埋めて書く（SSR 用）。[`render_template`](crate::render_template) と同一の出力。
    ///
    /// `values[i]` は `t.bindings()[i]` に対応する。書き始める前に個数と対応を検査し、
    /// 不一致なら何も書かずに `Err`。動的な値は [`BoundValue`] からだけ取り、
    /// テキストと属性値はエスケープ、属性は名前・URL も再検査する。
    /// ハイドレーション用の補正は [`template`](crate::template) モジュールの契約を参照。
    pub fn template(
        &mut self,
        t: &Template,
        values: &[Option<BoundValue<'_, '_>>],
    ) -> Result<(), TemplateValueError> {
        check_values(t, values)?;
        write_template_node(&mut self.buf, t.tree(), values, &mut 0, None);
        Ok(())
    }

    /// 子一覧（`rows` の置き場）つきのテンプレートを、子の行ごとの値と一緒に書く。
    ///
    /// - 前提: `t` は置き場を持ち、`child` は [`Template::nest_check`] を通る
    /// - エラー: 検証は書く前にすべて行い、不合格なら何も書かない。子の行数は
    ///   [`MAX_KEYED_LIST_ITEMS`](crate::keyed::MAX_KEYED_LIST_ITEMS) 以下。
    ///   親の行をまたぐ総数の上限は呼び出し側が持つ
    pub fn template_nested<'b, 'v, R: AsRef<[Option<BoundValue<'b, 'v>>]>>(
        &mut self,
        t: &Template,
        values: &[Option<BoundValue<'_, '_>>],
        child: &Template,
        rows: &[R],
    ) -> Result<(), TemplateNestError> {
        t.nest_check(child)?;
        if rows.len() > crate::keyed::MAX_KEYED_LIST_ITEMS {
            return Err(TemplateNestError::TooManyRows { count: rows.len() });
        }
        check_values(t, values).map_err(TemplateNestError::Parent)?;
        let rows: Vec<&[Option<BoundValue<'b, 'v>>]> = rows.iter().map(AsRef::as_ref).collect();
        for (row, r) in rows.iter().enumerate() {
            check_values(child, r).map_err(|error| TemplateNestError::Row { row, error })?;
        }
        write_template_node(
            &mut self.buf,
            t.tree(),
            values,
            &mut 0,
            Some((child.tree(), &rows)),
        );
        Ok(())
    }

    /// 書き込み済みの HTML を取り出す。
    pub fn finish(self) -> String {
        self.buf
    }
}

/// 書式化の出力先。全断片をテキストとしてエスケープする（`HtmlWriter` 自体は `fmt::Write` にしない）。
struct EscapingSink<'a>(&'a mut String);

impl fmt::Write for EscapingSink<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        push_text_escaped::<StrictCtx>(self.0, s);
        Ok(())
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

/// RCDATA 要素（子の `<!---->` がコメントにならない）。
fn is_rcdata(tag: &str) -> bool {
    matches!(tag, "textarea" | "title")
}

/// 先頭の LF をパーサが 1 つ落とす要素。
fn drops_leading_lf(tag: &str) -> bool {
    matches!(tag, "pre" | "textarea" | "listing")
}

/// 値列の個数と、各値がその位置の束縛点のものかを検査する。
fn check_values(
    t: &Template,
    values: &[Option<BoundValue<'_, '_>>],
) -> Result<(), TemplateValueError> {
    let binds = t.bindings();
    if values.len() != binds.len() {
        return Err(TemplateValueError::CountMismatch {
            expected: binds.len(),
            got: values.len(),
        });
    }
    for (index, (b, v)) in binds.iter().zip(values).enumerate() {
        if v.is_some_and(|v| v.binding() != b) {
            return Err(TemplateValueError::BindingMismatch { index });
        }
    }
    Ok(())
}

/// 子の行の雛形の記述木と、行ごとの値列。
type NestedRows<'a, 'b, 'v> = (&'a TNode, &'a [&'a [Option<BoundValue<'b, 'v>>]]);

/// 記述木を値つきで書く。`next` は次に使う値の添字（束縛点は文書順で属性が先、子が後）。
/// `nested` が `None` のとき、置き場は空の要素として書く。
fn write_template_node(
    buf: &mut String,
    node: &TNode,
    values: &[Option<BoundValue<'_, '_>>],
    next: &mut usize,
    nested: Option<NestedRows<'_, '_, '_>>,
) {
    open_tag(buf, node.tag);
    for a in node.attrs {
        match a.value {
            TVal::Static(v) => write_attr::<StrictCtx>(buf, a.name, v),
            TVal::Bind => {
                let v = values.get(*next).copied().flatten();
                *next += 1;
                if let Some(v) = v {
                    write_attr::<StrictCtx>(buf, a.name, v.as_str());
                }
            }
        }
    }
    buf.push('>');
    if is_void(node.tag) {
        return;
    }
    for (i, c) in node.children.iter().enumerate() {
        match c {
            TChild::Text(s) => push_text_escaped::<StrictCtx>(buf, s),
            TChild::El(e) => write_template_node(buf, e, values, next, nested),
            TChild::Rows => {
                if let Some((tree, rows)) = nested {
                    for r in rows {
                        write_template_node(buf, tree, r, &mut 0, None);
                    }
                }
            }
            TChild::BindText => {
                let s = values
                    .get(*next)
                    .copied()
                    .flatten()
                    .map_or("", |v| v.as_str());
                *next += 1;
                let rcdata = is_rcdata(node.tag);
                // RCDATA 以外ではパーサが NUL を捨てるため、NUL を除いた先頭で空・先頭改行を判定する。
                let head = if rcdata {
                    s
                } else {
                    s.trim_start_matches('\0')
                };
                if head.is_empty() {
                    if !rcdata {
                        buf.push_str("<!---->");
                    }
                } else {
                    // CR は前処理で LF になるため、`\r` 始まりも先頭の LF として落とされる。
                    if i == 0 && drops_leading_lf(node.tag) && head.starts_with(['\n', '\r']) {
                        buf.push('\n');
                    }
                    push_text_escaped::<StrictCtx>(buf, s);
                }
            }
        }
    }
    close_tag(buf, node.tag);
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
    fn text_display_and_fmt_escape_every_fragment() {
        let mut w = HtmlWriter::new();
        w.text_display("<i>");
        w.text_display(42);
        w.text_fmt(format_args!("<b>{}</b>&{}", "<script>", 1));
        assert_eq!(
            w.finish(),
            "&lt;i&gt;42&lt;b&gt;&lt;script&gt;&lt;/b&gt;&amp;1"
        );
    }

    #[test]
    fn doctype_and_reserve_do_not_change_output() {
        let mut w = HtmlWriter::new();
        w.reserve(1024);
        w.doctype();
        w.element("p", &[], |w| w.text("x"));
        assert_eq!(w.finish(), "<!DOCTYPE html>\n<p>x</p>");
    }

    #[test]
    fn element_ext_skips_and_appends() {
        let mut w = HtmlWriter::new();
        w.element_ext(
            "span",
            &[("a", "1"), ("data-x", "old"), ("b", "2")],
            Some("data-x"),
            Some(("data-x", "n\"")),
            |w| w.text("t"),
        );
        assert_eq!(
            w.finish(),
            "<span a=\"1\" b=\"2\" data-x=\"n&quot;\">t</span>"
        );
    }

    #[test]
    fn rollback_discards_output_after_mark() {
        let mut w = HtmlWriter::new();
        w.text("a");
        let m = w.mark();
        w.text("b");
        w.rollback(m);
        assert_eq!(w.finish(), "a");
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
