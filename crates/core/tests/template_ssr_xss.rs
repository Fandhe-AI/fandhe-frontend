//! `template!` の SSR 描画経路の XSS 回帰テスト（REQ-1）。

use fandhe_frontend_core::{render_template, template, Template};

const PAYLOADS: &[&str] = &[
    "<script>alert(1)</script>",
    "</p><img src=x onerror=alert(1)>",
    "\" onmouseover=\"alert(1)",
    "'><script>alert(1)</script>",
];

#[test]
fn text_binding_never_emits_markup() {
    static T: Template = template!("p"[text]);
    for p in PAYLOADS {
        let h = render_template(&T, &[T.bindings()[0].checked(p)]).unwrap();
        let inner = &h["<p>".len()..h.len() - "</p>".len()];
        assert!(!inner.contains('<') && !inner.contains('>'), "{h}");
        assert!(!h.contains("<script") && !h.contains("<img"), "{h}");
    }
}

#[test]
fn attribute_binding_cannot_break_out_of_quotes() {
    static T: Template = template!("p"("class" = bind, "title" = bind)["x"]);
    let b = T.bindings();
    for p in PAYLOADS {
        let h = render_template(&T, &[b[0].checked(p), b[1].checked(p)]).unwrap();
        assert_eq!(h.matches('"').count(), 4, "{h}");
        assert!(
            !h.contains("<script") && !h.contains("\" onmouseover"),
            "{h}"
        );
        assert!(!h.contains('\''), "{h}");
        assert_eq!(h.matches('<').count(), 2, "{h}");
        assert_eq!(h.matches('>').count(), 2, "{h}");
    }
    let h = render_template(&T, &[b[0].checked("\"'"), None]).unwrap();
    assert_eq!(h, "<p class=\"&quot;&#x27;\">x</p>");
}

#[test]
fn dangerous_urls_are_rejected_and_omitted() {
    static T: Template = template!("a"("href" = bind)["x"]);
    let b = &T.bindings()[0];
    for bad in [
        "javascript:alert(1)",
        "JAVASCRIPT:alert(1)",
        " javascript:alert(1)",
        "java\tscript:alert(1)",
        "\u{1}javascript:alert(1)",
        "data:text/html,<script>alert(1)</script>",
    ] {
        let v = b.checked(bad);
        assert!(v.is_none(), "{bad:?}");
        assert_eq!(render_template(&T, &[v]).unwrap(), "<a>x</a>");
    }
    assert_eq!(
        render_template(&T, &[b.checked("/x")]).unwrap(),
        "<a href=\"/x\">x</a>"
    );
}

#[test]
fn srcset_with_dangerous_candidate_is_omitted() {
    static T: Template = template!("img" ("srcset" = bind) []);
    let v = T.bindings()[0].checked("/a 1x, javascript:x 2x");
    assert!(v.is_none());
    assert_eq!(render_template(&T, &[v]).unwrap(), "<img>");
}

#[test]
fn rcdata_text_cannot_close_the_element() {
    static T: Template = template!("textarea"[text]);
    static U: Template = template!("title"[text]);
    for t in [&T, &U] {
        let h = render_template(
            t,
            &[t.bindings()[0].checked("</textarea></title><script>alert(1)</script>")],
        )
        .unwrap();
        assert_eq!(h.matches("</").count(), 1, "{h}");
        assert!(!h.contains("<script"), "{h}");
    }
}

#[test]
fn static_parts_are_escaped_like_html() {
    static T: Template = template!("p" ("title" = "a\"<b>") [ ("b" [ "<i>&" ]) text ]);
    let h = render_template(&T, &[None]).unwrap();
    assert_eq!(h, T.html().replace("> </p>", "><!----></p>"));
    assert!(!h.contains("<i>") && h.contains("&lt;i&gt;&amp;"));
}

#[test]
fn nested_child_rows_are_escaped_and_urls_checked() {
    use fandhe_frontend_core::HtmlWriter;
    static P: Template = template!("ul"[rows]);
    static C: Template = template!("li"("title" = bind)[("a"("href" = bind)[text])]);
    for p in PAYLOADS {
        let b = C.bindings();
        let row = vec![
            b[0].checked(p),
            b[1].checked("javascript:alert(1)"),
            b[2].checked(p),
        ];
        let mut w = HtmlWriter::new();
        w.template_nested(&P, &[], &C, &[row]).unwrap();
        let h = w.finish();
        assert!(!h.contains("<script") && !h.contains("<img"), "{h}");
        assert!(!h.contains("javascript:"), "{h}");
        assert!(!h.contains("href"), "{h}");
        assert!(!h.contains("\" onmouseover=\""), "{h}");
    }
}
