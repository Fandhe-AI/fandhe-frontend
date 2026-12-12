//! `HtmlWriter` が core と同じ出力・同じポリシーを守ることを固定する。
//! ペイロードは `crates/core/tests/xss_escape.rs` と同系統（重複除去済み）。

use bench_direct_writer::HtmlWriter;
use fandhe_frontend_core::{el, render, text, Node};

const PAYLOADS: [&str; 12] = [
    "<script>alert('xss')</script>",
    "<img src=x onerror=alert(1)>",
    "\"><script>alert(1)</script>",
    "' onmouseover='alert(1)",
    "&lt;script&gt;",
    "&amp;lt;",
    "</title><script>alert(1)</script>",
    "こんにちは<script>alert(1)</script>世界",
    "a&b<c>d\"e'f",
    "&",
    "",
    "<<&&>>\"\"''",
];

fn via_core(tag: &'static str, attr: &str, body: &str) -> String {
    render(&el(tag, vec![("title", attr)], vec![text(body)]))
}

#[test]
fn text_and_attr_match_core() {
    for p in PAYLOADS {
        let mut w = HtmlWriter::new();
        w.element("div", &[("title", p)], |w| w.text(p));
        assert_eq!(w.finish(), via_core("div", p, p), "payload={p}");
    }
}

#[test]
fn text_fmt_escapes_each_fragment_in_args_and_format() {
    for p in PAYLOADS {
        let mut w = HtmlWriter::new();
        w.element("p", &[], |w| w.text_fmt(format_args!("a&{p}<{p}>\"'")));
        let joined = format!("a&{p}<{p}>\"'");
        assert_eq!(w.finish(), render(&el("p", vec![], vec![text(joined)])));
    }
}

#[test]
fn text_display_escapes() {
    struct D(&'static str);
    impl std::fmt::Display for D {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("<")?;
            f.write_str(self.0)?;
            f.write_str(">")
        }
    }
    let mut w = HtmlWriter::new();
    w.text_display(D("&\"'"));
    assert_eq!(w.finish(), "&lt;&amp;&quot;&#x27;&gt;");
}

#[test]
fn fixed_literal_output() {
    let mut w = HtmlWriter::new();
    w.element("p", &[("title", "\"><b>")], |w| {
        w.text("<script>alert(1)</script>")
    });
    assert_eq!(
        w.finish(),
        "<p title=\"&quot;&gt;&lt;b&gt;\">&lt;script&gt;alert(1)&lt;/script&gt;</p>"
    );
}

#[test]
fn unsafe_attrs_are_dropped_like_core() {
    let attrs: [(&'static str, &str); 6] = [
        ("href", "javascript:alert(1)"),
        ("onclick", "x()"),
        ("srcset", "javascript:x 1x"),
        ("bad name", "v"),
        ("src", "/ok.png"),
        ("class", "a\"b"),
    ];
    let mut w = HtmlWriter::new();
    w.element("div", &attrs, |_| {});
    let out = w.finish();
    assert!(!out.contains("javascript:"));
    assert!(!out.contains("onclick"));
    assert!(!out.contains("bad name"));
    let core = render(&el("div", attrs.to_vec(), vec![]));
    assert_eq!(out, core);
    assert_eq!(out, "<div src=\"/ok.png\" class=\"a&quot;b\"></div>");
}

#[test]
fn invalid_tag_skips_element_and_children() {
    let mut called = false;
    let mut w = HtmlWriter::new();
    w.element("bad tag", &[], |_| called = true);
    assert!(!called);
    assert_eq!(w.finish(), "");
    assert_eq!(render(&el("bad tag", vec![], vec![])), "");
}

#[test]
fn void_element_has_no_close_and_no_children() {
    let mut called = false;
    let mut w = HtmlWriter::new();
    w.element("br", &[], |_| called = true);
    w.element("img", &[("alt", "x\"y")], |_| called = true);
    assert!(!called);
    assert_eq!(
        w.finish(),
        render(&el("br", vec![], vec![])) + &render(&el("img", vec![("alt", "x\"y")], vec![]))
    );
}

#[test]
fn node_matches_core_including_raw_html_boundary() {
    #[expect(
        clippy::disallowed_methods,
        reason = "ESCAPE-REVIEWED: raw_html オプトインの境界が core と同一であることを固定する検証。固定の信頼済み文字列のみ"
    )]
    let raw = fandhe_frontend_core::raw_html("<b>raw</b>");
    let tree = el(
        "div",
        vec![("onclick", "x()"), ("class", "a'b")],
        vec![
            text("t<&>\"'"),
            el("br", vec![], vec![text("dropped")]),
            raw,
            el("bad tag", vec![], vec![]),
            Node::Text("日本<語>".to_string()),
        ],
    );
    let mut w = HtmlWriter::new();
    w.node(&tree);
    assert_eq!(w.finish(), render(&tree));
}

#[test]
fn xtask_replica_variants_escape_label() {
    use bench_direct_writer::xpath;
    let escaped =
        "Row 0 &amp; &quot;quoted&quot; &#x27;single&#x27; &lt;script&gt;alert(1)&lt;/script&gt;";
    let data = xpath::make_data(3);
    for out in [
        xpath::xw(3),
        xpath::xw_fmt(3),
        xpath::xw_reuse(3),
        xpath::xw_nocap(3),
        xpath::xw_predata(&data),
    ] {
        assert!(!out.contains("<script>alert(1)</script>"));
        assert!(out.contains(escaped));
    }
}
