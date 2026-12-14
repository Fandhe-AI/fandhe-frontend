//! クレート外から `template!` を使い、`$crate` パスと REQ-1 の出力を確かめる。

use fandhe_frontend_core::{template, BindKind, Template};

const XSS: Template =
    template!("p"("title" = "a\"b<c>")["<script>alert(1)</script>"("a"("href" = bind)[text])]);

#[test]
fn static_text_and_attr_are_escaped() {
    assert_eq!(
        XSS.html(),
        "<p title=\"a&quot;b&lt;c&gt;\">&lt;script&gt;alert(1)&lt;/script&gt;<a> </a></p>"
    );
    assert!(!XSS.html().contains("<script>"));
}

#[test]
fn bindings_are_exposed() {
    let b = XSS.bindings();
    assert_eq!(b.len(), 2);
    assert_eq!(b[0].kind(), BindKind::UrlAttr("href"));
    assert_eq!(b[0].path(), &[1]);
    assert!(b[0].checked("javascript:alert(1)").is_none());
    assert_eq!(b[1].kind(), BindKind::Text);
    assert_eq!(b[1].path(), &[1, 0]);
}

#[test]
fn usable_in_function_scope() {
    let t = template!("ul"[("li"[text])("li"["x"])]);
    assert_eq!(t.html(), "<ul><li> </li><li>x</li></ul>");
}
