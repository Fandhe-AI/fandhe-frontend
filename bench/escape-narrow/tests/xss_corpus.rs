//! XSS コーパスを既定版・絞り込み版の両方で本文・二重引用符属性の両文脈に通す。
use bench_escape_narrow::xss::{attr_ok, text_ok, PAYLOADS};
use bench_escape_narrow::{render_with, Narrow, NarrowTextInAttr, Strict};
use fandhe_frontend_core::{el, text};

#[test]
fn strict_passes_all_contexts() {
    for p in PAYLOADS {
        assert!(text_ok::<Strict>(p), "strict text: {p}");
        assert!(attr_ok::<Strict>(p), "strict attr: {p}");
    }
}

#[test]
fn narrow_passes_all_contexts() {
    for p in PAYLOADS {
        assert!(text_ok::<Narrow>(p), "narrow text: {p}");
        assert!(attr_ok::<Narrow>(p), "narrow attr: {p}");
    }
}

#[test]
fn negative_control_misuse_of_text_escaper_in_attr_fails() {
    // 判定が空振りしていないことの確認。
    assert!(!attr_ok::<NarrowTextInAttr>("\"><script>alert(1)</script>"));
    let html = render_with::<NarrowTextInAttr>(&el(
        "p",
        vec![("data-x", "\"><script>alert(1)</script>")],
        vec![],
    ));
    assert!(html.contains("<script>") || html.contains("\"><"), "{html}");
}

#[test]
fn fixed_literals() {
    let b = |s| render_with::<Narrow>(&el("p", vec![], vec![text(s)]));
    assert_eq!(
        b("\"><script>alert(1)</script>"),
        "<p>\"&gt;&lt;script&gt;alert(1)&lt;/script&gt;</p>"
    );
    assert_eq!(b("&lt;script&gt;"), "<p>&amp;lt;script&amp;gt;</p>");
    let a = render_with::<Narrow>(&el(
        "p",
        vec![("data-x", "\"><script>alert(1)</script>' x")],
        vec![],
    ));
    assert_eq!(
        a,
        "<p data-x=\"&quot;&gt;&lt;script&gt;alert(1)&lt;/script&gt;' x\"></p>"
    );
    let s = render_with::<Strict>(&el("p", vec![], vec![text("'")]));
    assert_eq!(s, "<p>&#x27;</p>");
}
