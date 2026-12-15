//! `template!` の SSR 描画（`render_template` / `HtmlWriter::template`）の契約テスト。

use fandhe_frontend_core::{
    el, render, render_template, template, text, BindKind, BoundValue, HtmlWriter, Template,
    TemplateValueError,
};

type Vals<'b, 'v> = Vec<Option<BoundValue<'b, 'v>>>;

/// 束縛点を種別どおりの値で埋める（属性は None、テキストは " "）。
fn placeholders(t: &'static Template) -> Vals<'static, 'static> {
    t.bindings()
        .iter()
        .map(|b| match b.kind() {
            BindKind::Text => b.checked(" "),
            _ => None,
        })
        .collect()
}

macro_rules! same_as_html {
    ($($t:tt)*) => {{
        static T: Template = template!($($t)*);
        assert_eq!(render_template(&T, &placeholders(&T)).unwrap(), T.html());
    }};
}

#[test]
fn placeholder_values_reproduce_html_byte_for_byte() {
    same_as_html!("div" ("class" = "a\"b", "title" = bind) [ ("p" [ ("b" [ "x<y" ]) text ]) ("span" [ text ]) ]);
    same_as_html!("table"[("tbody"[("tr"[("td"[text])("td"["a&b"])])])]);
    same_as_html!("ul"[("li"[text])("li"["x"])]);
    same_as_html!("p" [ "a" ("br" []) ("i" [ text ]) ("img" ("src" = bind, "alt" = "i") []) ]);
    same_as_html!("div" [ ("param" ("name" = "n") []) ("keygen" []) ("basefont" []) ("bgsound" []) ]);
    same_as_html!("select"[("option"["a"])("option"["b"])]);
    same_as_html!("pre" [ ("b" [ "x" ]) text ]);
}

#[test]
fn matches_node_tree_render() {
    static T: Template =
        template!("a"("class" = "k", "href" = bind, "title" = bind)["t<"("b"[text])]);
    let b = T.bindings();
    let got = render_template(
        &T,
        &[
            b[0].checked("/u?a=1&b=2"),
            b[1].checked("q\"'<"),
            b[2].checked("<i>&"),
        ],
    )
    .unwrap();
    let want = render(&el(
        "a",
        vec![("class", "k"), ("href", "/u?a=1&b=2"), ("title", "q\"'<")],
        vec![text("t<"), el("b", vec![], vec![text("<i>&")])],
    ));
    assert_eq!(got, want);
}

#[test]
fn empty_text_binding_keeps_child_positions() {
    static T: Template = template!("div"[text("span"[text])]);
    let b = T.bindings();
    let h = |a: &str, c: &str| render_template(&T, &[b[0].checked(a), b[1].checked(c)]).unwrap();
    assert_eq!(h("", "x"), "<div><!----><span>x</span></div>");
    assert_eq!(h("a", ""), "<div>a<span><!----></span></div>");
    assert_eq!(
        render_template(&T, &[None, None]).unwrap(),
        "<div><!----><span><!----></span></div>"
    );
}

#[test]
fn empty_text_in_rcdata_writes_nothing() {
    static T: Template = template!("textarea"[text]);
    assert_eq!(
        render_template(&T, &[T.bindings()[0].checked("")]).unwrap(),
        "<textarea></textarea>"
    );
    static U: Template = template!("title"[text]);
    assert_eq!(render_template(&U, &[None]).unwrap(), "<title></title>");
}

#[test]
fn leading_lf_is_doubled_only_for_first_child_of_pre_like() {
    static P: Template = template!("pre"[text]);
    let r =
        |t: &'static Template, v: &str| render_template(t, &[t.bindings()[0].checked(v)]).unwrap();
    assert_eq!(r(&P, "\nabc"), "<pre>\n\nabc</pre>");
    assert_eq!(r(&P, "a\nbc"), "<pre>a\nbc</pre>");
    static A: Template = template!("textarea"[text]);
    assert_eq!(r(&A, "\nx"), "<textarea>\n\nx</textarea>");
    static D: Template = template!("div"[text]);
    assert_eq!(r(&D, "\nx"), "<div>\nx</div>");
    static Q: Template = template!("pre" [ ("b" []) text ]);
    assert_eq!(r(&Q, "\nx"), "<pre><b></b>\nx</pre>");
}

#[test]
fn nul_only_text_binding_keeps_child_positions() {
    // パーサは本文の NUL を捨てるため、NUL だけの値は空として扱う。
    static T: Template = template!("p"[text("span"[])]);
    let r = |v: &str| render_template(&T, &[T.bindings()[0].checked(v)]).unwrap();
    assert_eq!(r("\0"), "<p><!----><span></span></p>");
    assert_eq!(r("\0\0"), "<p><!----><span></span></p>");
    assert_eq!(r("\0a"), "<p>\0a<span></span></p>");
    static P: Template = template!("pre"[text]);
    assert_eq!(
        render_template(&P, &[P.bindings()[0].checked("\0")]).unwrap(),
        "<pre><!----></pre>"
    );
    // RCDATA では NUL は U+FFFD になり Text が作られるため、そのまま書く。
    static A: Template = template!("textarea"[text]);
    assert_eq!(
        render_template(&A, &[A.bindings()[0].checked("\0")]).unwrap(),
        "<textarea>\0</textarea>"
    );
}

#[test]
fn leading_cr_is_treated_as_leading_lf_for_pre_like() {
    // CR は前処理で LF になり、先頭なら落とされるため `\n` を足す。
    static P: Template = template!("pre" [ text ("span" []) ]);
    let r = |v: &str| render_template(&P, &[P.bindings()[0].checked(v)]).unwrap();
    assert_eq!(r("\r"), "<pre>\n\r<span></span></pre>");
    assert_eq!(r("\r\n"), "<pre>\n\r\n<span></span></pre>");
    assert_eq!(r("\rabc"), "<pre>\n\rabc<span></span></pre>");
    assert_eq!(r("\0\n"), "<pre>\n\0\n<span></span></pre>");
    static L: Template = template!("listing"[text]);
    assert_eq!(
        render_template(&L, &[L.bindings()[0].checked("\r")]).unwrap(),
        "<listing>\n\r</listing>"
    );
    static A: Template = template!("textarea"[text]);
    assert_eq!(
        render_template(&A, &[A.bindings()[0].checked("\rx")]).unwrap(),
        "<textarea>\n\rx</textarea>"
    );
    static D: Template = template!("div"[text]);
    assert_eq!(
        render_template(&D, &[D.bindings()[0].checked("\rx")]).unwrap(),
        "<div>\rx</div>"
    );
}

#[test]
fn none_attribute_is_omitted() {
    static T: Template = template!("a"("href" = bind, "class" = bind)["x"]);
    let b = T.bindings();
    assert_eq!(
        render_template(&T, &[None, b[1].checked("c")]).unwrap(),
        "<a class=\"c\">x</a>"
    );
}

#[test]
fn count_mismatch_writes_nothing() {
    static T: Template = template!("p"[text]);
    let b = &T.bindings()[0];
    let mut w = HtmlWriter::new();
    w.text("pre");
    assert_eq!(
        w.template(&T, &[]),
        Err(TemplateValueError::CountMismatch {
            expected: 1,
            got: 0
        })
    );
    assert_eq!(
        w.template(&T, &[b.checked("a"), b.checked("b")]),
        Err(TemplateValueError::CountMismatch {
            expected: 1,
            got: 2
        })
    );
    assert_eq!(w.finish(), "pre");
}

#[test]
fn value_from_another_binding_is_rejected() {
    static T: Template = template!("p"("title" = bind)[text]);
    static U: Template = template!("p"[("b"[text])]);
    let b = T.bindings();
    // 同じテンプレートの別添字。
    assert_eq!(
        render_template(&T, &[b[1].checked("a"), b[0].checked("b")]),
        Err(TemplateValueError::BindingMismatch { index: 0 })
    );
    // 別テンプレートで種類・パスの違う束縛。
    assert_eq!(
        render_template(&T, &[b[0].checked("a"), U.bindings()[0].checked("b")]),
        Err(TemplateValueError::BindingMismatch { index: 1 })
    );
    assert!(TemplateValueError::BindingMismatch { index: 1 }
        .to_string()
        .contains("value 1"));
}

#[test]
fn same_shape_binding_from_another_template_is_accepted() {
    // T の 2 番目の束縛は、先に深い兄弟（p > i > text）を辿った後のパス [1]。
    static T: Template = template!("div"[("p"[("b"[])("i"[text])])text]);
    static U: Template = template!("div"[("p"[])text]);
    assert_eq!(T.bindings()[1].path(), U.bindings()[0].path());
    assert_eq!(T.bindings()[1], U.bindings()[0]);
    let got = render_template(
        &T,
        &[T.bindings()[0].checked("a"), U.bindings()[0].checked("z")],
    )
    .unwrap();
    assert_eq!(got, "<div><p><b></b><i>a</i></p>z</div>");
}

#[test]
fn binding_is_compared_by_value_not_address() {
    const T: Template = template!("p"[text]);
    // 毎回別の const 実体から取った束縛でも通る。
    let v = T.bindings()[0].checked("ok");
    assert_eq!(render_template(&T, &[v]).unwrap(), "<p>ok</p>");
}

mod nested {
    use super::*;
    use fandhe_frontend_core::TemplateNestError;

    static PARENT: Template = template!("li"[text("ul"("class" = "c")[rows])]);
    static CHILD: Template = template!("li"("data-k" = bind)[("a"("href" = bind)[text])]);

    fn child_vals<'b, 'v>(k: &'v str, href: &'v str, label: &'v str) -> Vals<'b, 'v> {
        let b = CHILD.bindings();
        vec![b[0].checked(k), b[1].checked(href), b[2].checked(label)]
    }

    #[test]
    fn rows_slot_is_empty_element_and_path_is_stable() {
        assert_eq!(PARENT.html(), "<li> <ul class=\"c\"></ul></li>");
        assert_eq!(PARENT.rows_path(), Some(&[1u16][..]));
        assert_eq!(PARENT.bindings().len(), 1);
        assert!(!CHILD.has_rows());
        let h = render_template(&PARENT, &[PARENT.bindings()[0].checked("g")]).unwrap();
        assert_eq!(h, "<li>g<ul class=\"c\"></ul></li>");
    }

    #[test]
    fn nested_output_equals_concatenated_template_output() {
        let rows = vec![child_vals("1", "/a", "x"), child_vals("2", "/b", "")];
        let mut w = HtmlWriter::new();
        w.template_nested(&PARENT, &[PARENT.bindings()[0].checked("g")], &CHILD, &rows)
            .unwrap();
        let mut inner = String::new();
        for r in &rows {
            inner.push_str(&render_template(&CHILD, r).unwrap());
        }
        assert_eq!(
            w.finish(),
            format!("<li>g<ul class=\"c\">{inner}</ul></li>")
        );
        assert!(inner.contains("<!---->"));
    }

    #[test]
    fn invalid_input_writes_nothing() {
        let good = child_vals("1", "/a", "x");
        let mut bad = child_vals("1", "/a", "x");
        bad.pop();
        let parent = [PARENT.bindings()[0].checked("g")];
        for (rows, want) in [
            (
                vec![good.clone(), bad],
                TemplateNestError::Row {
                    row: 1,
                    error: TemplateValueError::CountMismatch {
                        expected: 3,
                        got: 2,
                    },
                },
            ),
            (
                vec![vec![PARENT.bindings()[0].checked("x"), None, None]],
                TemplateNestError::Row {
                    row: 0,
                    error: TemplateValueError::BindingMismatch { index: 0 },
                },
            ),
        ] {
            let mut w = HtmlWriter::new();
            assert_eq!(
                w.template_nested(&PARENT, &parent, &CHILD, &rows),
                Err(want)
            );
            assert_eq!(w.finish(), "");
        }
        let many = vec![good; fandhe_frontend_core::keyed::MAX_KEYED_LIST_ITEMS + 1];
        let mut w = HtmlWriter::new();
        assert!(matches!(
            w.template_nested(&PARENT, &parent, &CHILD, &many),
            Err(TemplateNestError::TooManyRows { .. })
        ));
        assert_eq!(w.finish(), "");
    }

    #[test]
    fn nest_check_rules() {
        static NOSLOT: Template = template!("li"[text]);
        static A_SLOT: Template = template!("a"[rows]);
        static A_ROW: Template = template!("div"[("a"["x"])]);
        static P_SLOT: Template = template!("p"[rows]);
        static DIV_ROW: Template = template!("div"["x"]);
        assert_eq!(
            NOSLOT.nest_check(&CHILD),
            Err(TemplateNestError::NoRowsSlot)
        );
        assert_eq!(
            PARENT.nest_check(&PARENT),
            Err(TemplateNestError::ChildHasRowsSlot)
        );
        assert_eq!(
            A_SLOT.nest_check(&A_ROW),
            Err(TemplateNestError::ChildNotAllowed)
        );
        assert_eq!(
            P_SLOT.nest_check(&DIV_ROW),
            Err(TemplateNestError::ChildNotAllowed)
        );
        assert_eq!(PARENT.nest_check(&CHILD), Ok(()));
        let mut w = HtmlWriter::new();
        let rows: Vec<Vals> = vec![vec![]];
        assert_eq!(
            w.template_nested(&NOSLOT, &[NOSLOT.bindings()[0].checked("x")], &CHILD, &rows),
            Err(TemplateNestError::NoRowsSlot)
        );
        assert_eq!(w.finish(), "");
    }
}
