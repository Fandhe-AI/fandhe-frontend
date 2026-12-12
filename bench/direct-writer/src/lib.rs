//! ノード木を作らず直接書き出すライター型のプロトタイプ（イシュー #4233）。
//!
//! 製品の既定エスケープ（REQ-1）は変えない。本 crate は `publish = false` の
//! 計測専用で、製品コードから到達できない。
//!
//! [`HtmlWriter`] は生のマークアップを受け取る公開 API を持たない。
//! テキスト・属性値は常に `escape_html_into` を通し、タグ名・属性名は
//! `&'static str` に限る。実行時の検査（タグ名・属性名・イベントハンドラ・
//! URL・srcset・void 要素）は core の `render_into` と同じものを省かない。
//! `Node::RawHtml` を出すのは [`HtmlWriter::node`] の内部だけで、core の
//! オプトイン境界の写しである。
//!
//! `is_valid_attr_name` / `is_valid_tag_name` / `classify_tag` /
//! `estimated_html_len` / `page` / `row` は ecff7be5 時点の core と
//! `crates/xtask/src/bench_ssr.rs` の写し。
#![forbid(unsafe_code)]

pub mod xpath;

use fandhe_frontend_core::{
    el, escape_html_into, footer, h1, header, is_event_handler_attr, is_safe_srcset, is_safe_url,
    is_url_attr, p, table, tbody, td, text, tr, Node,
};
use std::fmt;

/// 直書きライター。出力バッファは非公開で、未エスケープ文字列を書く口を持たない。
///
/// 非公開バッファへは直接書けない。
///
/// ```compile_fail
/// let mut w = bench_direct_writer::HtmlWriter::new();
/// w.buf.push_str("<script>");
/// ```
///
/// 実行時の `String` はタグ名に渡せない（`&'static str` のみ）。
///
/// ```compile_fail
/// let mut w = bench_direct_writer::HtmlWriter::new();
/// let s = String::from("div");
/// w.element(&s, &[], |_| {});
/// ```
///
/// 実行時の `String` は属性名に渡せない。
///
/// ```compile_fail
/// let mut w = bench_direct_writer::HtmlWriter::new();
/// let k = String::from("class");
/// w.element("div", &[(&k, "v")], |_| {});
/// ```
#[derive(Default)]
pub struct HtmlWriter {
    buf: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TagClass {
    Invalid,
    Void,
    Normal,
}

fn classify_tag(tag: &str) -> TagClass {
    match tag {
        "area" | "base" | "br" | "col" | "embed" | "hr" | "img" | "input" | "link" | "meta"
        | "source" | "track" | "wbr" => TagClass::Void,
        _ if is_valid_tag_name(tag) => TagClass::Normal,
        _ => TagClass::Invalid,
    }
}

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

/// 書き込まれる断片ごとに `escape_html_into` を通す `fmt::Write`。
struct Escaping<'a>(&'a mut String);

impl fmt::Write for Escaping<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        escape_html_into(s, self.0);
        Ok(())
    }
}

impl HtmlWriter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacity(n: usize) -> Self {
        Self {
            buf: String::with_capacity(n),
        }
    }

    /// 出力を取り出す。
    pub fn finish(self) -> String {
        self.buf
    }

    /// 開始タグ・属性・子・終了タグを 1 呼び出しで出す。不正なタグ名は要素ごと
    /// 出さず `children` も呼ばない。void 要素は終了タグも子も出さない。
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
        self.buf.push('<');
        self.buf.push_str(tag);
        for (k, v) in attrs {
            self.write_attr(k, v);
        }
        self.buf.push('>');
        if class == TagClass::Void {
            return;
        }
        children(self);
        self.close(tag);
    }

    /// 本文テキスト。常にエスケープする。
    pub fn text(&mut self, s: &str) {
        escape_html_into(s, &mut self.buf);
    }

    /// `Display` 値を本文として書く。断片ごとにエスケープする。
    pub fn text_display(&mut self, d: impl fmt::Display) {
        use fmt::Write;
        // Escaping は失敗しない。Display 側の失敗は出力を打ち切るだけにする。
        let _ = write!(Escaping(&mut self.buf), "{d}");
    }

    /// 書式付きの本文。リテラル部・引数部とも断片ごとにエスケープする。
    pub fn text_fmt(&mut self, args: fmt::Arguments<'_>) {
        let _ = fmt::write(&mut Escaping(&mut self.buf), args);
    }

    /// 構築済みの木を書き出す。core の `render_into` と同じ規則。
    pub fn node(&mut self, node: &Node) {
        match node {
            Node::Text(s) => self.text(s),
            // 唯一の非エスケープ出力点（core の raw_html オプトイン境界の写し）。
            Node::RawHtml(s) => self.buf.push_str(s),
            Node::Element {
                tag,
                attrs,
                children,
            } => {
                let class = classify_tag(tag);
                if class == TagClass::Invalid {
                    return;
                }
                self.buf.push('<');
                self.buf.push_str(tag);
                for (k, v) in attrs {
                    self.write_attr(k, v);
                }
                self.buf.push('>');
                if class == TagClass::Void {
                    return;
                }
                for child in children {
                    self.node(child);
                }
                self.close(tag);
            }
        }
    }

    fn close(&mut self, tag: &str) {
        self.buf.push_str("</");
        self.buf.push_str(tag);
        self.buf.push('>');
    }

    fn write_attr(&mut self, k: &str, v: &str) {
        if !is_valid_attr_name(k) || is_event_handler_attr(k) {
            return;
        }
        if is_url_attr(k) {
            if !is_safe_url(v) {
                return;
            }
        } else if k.eq_ignore_ascii_case("srcset") && !is_safe_srcset(v) {
            return;
        }
        self.buf.push(' ');
        self.buf.push_str(k);
        self.buf.push_str("=\"");
        escape_html_into(v, &mut self.buf);
        self.buf.push('"');
    }
}

/// ワークロード 1 行の本文ラベル。
pub fn row_label(i: usize) -> String {
    format!("Row {i} & \"quoted\" 'single' <script>alert(1)</script>")
}

/// 行データ（`(id, label)`）を作る。木構築込みと同じ割り当て条件にするため
/// 計測範囲に含める。
pub fn make_rows(n: usize) -> Vec<(String, String)> {
    (0..n).map(|i| (i.to_string(), row_label(i))).collect()
}

fn page_frame(
    w: &mut HtmlWriter,
    body: impl FnOnce(&mut HtmlWriter),
    footer_text: impl FnOnce(&mut HtmlWriter),
) {
    w.element("html", &[], |w| {
        w.element("body", &[], |w| {
            w.element("header", &[], |w| {
                w.element("h1", &[], |w| w.text("Benchmark"));
            });
            w.element("table", &[("id", "bench-table")], |w| {
                w.element("tbody", &[], body);
            });
            w.element("footer", &[], |w| {
                w.element("p", &[], footer_text);
            });
        });
    });
}

/// 主系列。行データから書き出す（`String::new()` から伸ばす）。
pub fn write_page(rows: &[(String, String)]) -> String {
    let mut w = HtmlWriter::new();
    let n = rows.len();
    page_frame(
        &mut w,
        |w| {
            for (id, label) in rows {
                w.element("tr", &[], |w| {
                    w.element("td", &[], |w| w.text(id));
                    w.element("td", &[], |w| w.text(label));
                });
            }
        },
        |w| w.text(&format!("generated {n} rows")),
    );
    w.finish()
}

/// 補系列。行ごとの割り当てなしで `Display` / `fmt::Arguments` を直接書く。
pub fn write_page_fmt(n: usize) -> String {
    let mut w = HtmlWriter::new();
    page_frame(
        &mut w,
        |w| {
            for i in 0..n {
                w.element("tr", &[], |w| {
                    w.element("td", &[], |w| w.text_display(i));
                    w.element("td", &[], |w| {
                        w.text_fmt(format_args!(
                            "Row {i} & \"quoted\" 'single' <script>alert(1)</script>"
                        ))
                    });
                });
            }
        },
        |w| w.text_fmt(format_args!("generated {n} rows")),
    );
    w.finish()
}

/// 補系列。構築済みの木を `HtmlWriter::node` で書き出す（core `render` と同じ容量見積もり）。
pub fn write_node(node: &Node) -> String {
    let mut w = HtmlWriter::with_capacity(estimated_html_len(node));
    w.node(node);
    w.finish()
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

fn row(i: usize) -> Node {
    tr(
        vec![],
        vec![
            td(vec![], vec![text(i.to_string())]),
            td(vec![], vec![text(row_label(i))]),
        ],
    )
}

/// `xtask bench-ssr` の `page` と同じ形のワークロード（木版）。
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
