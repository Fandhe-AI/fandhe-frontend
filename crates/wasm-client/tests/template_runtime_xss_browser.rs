//! 新しい CSR ランタイム（`ParsedTemplate` / `TemplateInstance`）の XSS 回帰（REQ-1、イシュー #4376）。
//!
//! - 要件 1（テキスト束縛は要素にならない）: `text_binding_payloads_never_become_elements`
//! - 要件 2（属性値から脱出できない・`on*` は束縛点にならない）:
//!   `attr_binding_cannot_break_out_of_quotes` / `event_handler_attrs_are_never_present`
//! - 要件 3（危険 URL の拒否）: `url_bindings_are_classified_as_url_attr` /
//!   `dangerous_urls_are_rejected_by_checked_without_dom_change` / `entity_like_url_is_written_literally`
//! - 要件 4（静的部分へ実行時の文字列を渡せない）は crate doc の `compile_fail` と
//!   `template_runtime_boundary.rs` が担う。

#![cfg(target_arch = "wasm32")]

use fandhe_frontend_core::{template, BindKind, Template};
use fandhe_frontend_wasm_client::{ParsedTemplate, TemplateInstance};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;
use web_sys::{Document, Element, HtmlTemplateElement, MutationObserver, MutationObserverInit};

wasm_bindgen_test_configure!(run_in_browser);

const TEXT: Template = template!("div"[text("p"[text])("span"[("b"[text])])]);
const ATTR: Template = template!(
    "div"("class" = bind, "title" = bind, "data-x" = bind)[("input"("value" = bind)[])]
);
const URL_A: Template = template!("a"("href" = bind, "ping" = bind)[text]);
const URL_IMG: Template = template!("img"("src" = bind, "srcset" = bind)[]);
const URL_FORM: Template =
    template!("form"("action" = bind)[("button"("formaction" = bind)[text])]);
const URL_CITE: Template = template!("blockquote"("cite" = bind)[text]);
const URL_VIDEO: Template = template!("video"("poster" = bind)[]);

const DANGEROUS_TAGS: &str = "script, img, svg, iframe, object, embed, style, link";

fn doc() -> Document {
    web_sys::window().unwrap().document().unwrap()
}

fn inst(t: Template) -> TemplateInstance {
    ParsedTemplate::new(&doc(), t)
        .unwrap()
        .instantiate()
        .unwrap()
}

fn set(i: &mut TemplateInstance, idx: usize, v: &str) {
    let b = &i.bindings()[idx];
    i.set(b.checked(v).unwrap()).unwrap();
}

/// `f` 実行中の MutationObserver の記録の `type` を返す。
fn record_types(root: &Element, f: impl FnOnce()) -> Vec<String> {
    let cb = wasm_bindgen::closure::Closure::<dyn FnMut(JsValue, JsValue)>::new(|_, _| {});
    let obs = MutationObserver::new(cb.as_ref().unchecked_ref()).unwrap();
    let init = MutationObserverInit::new();
    init.set_character_data(true);
    init.set_attributes(true);
    init.set_subtree(true);
    init.set_child_list(true);
    obs.observe_with_options(root, &init).unwrap();
    f();
    let recs = obs.take_records();
    obs.disconnect();
    recs.iter()
        .map(|r| {
            js_sys::Reflect::get(&r, &"type".into())
                .unwrap()
                .as_string()
                .unwrap()
        })
        .collect()
}

fn element_count(root: &Element) -> u32 {
    root.query_selector_all("*").unwrap().length()
}

fn attr_names(e: &Element) -> Vec<String> {
    let mut v: Vec<String> = e
        .get_attribute_names()
        .iter()
        .map(|n| n.as_string().unwrap())
        .collect();
    v.sort();
    v
}

/// 出力のシリアライズを新しい `<template>` へ入れ直した複製（SSR 等で再パースされた状態の模擬）。
/// テスト側だけで使い、入力はランタイムが書いた DOM のシリアライズに限る。
fn reparse(root: &Element) -> Element {
    let tpl: HtmlTemplateElement = doc().create_element("template").unwrap().unchecked_into();
    tpl.set_inner_html(&root.outer_html());
    tpl.content().first_element_child().unwrap()
}

/// ルートと全子孫要素。
fn all_elements(root: &Element) -> Vec<Element> {
    let mut v = vec![root.clone()];
    let list = root.query_selector_all("*").unwrap();
    for i in 0..list.length() {
        v.push(list.item(i).unwrap().unchecked_into());
    }
    v
}

fn holder(root: &Element, name: &str) -> Element {
    all_elements(root)
        .into_iter()
        .find(|e| e.has_attribute(name))
        .unwrap()
}

fn assert_no_on_attrs(root: &Element) {
    for e in all_elements(root) {
        for n in attr_names(&e) {
            assert!(!n.starts_with("on"), "event handler attribute present: {n}");
        }
    }
}

#[wasm_bindgen_test]
fn text_binding_payloads_never_become_elements() {
    const PAYLOADS: [&str; 9] = [
        "<script>alert(1)</script>",
        "<img src=x onerror=alert(1)>",
        "<svg onload=alert(1)>",
        "</div><script>alert(1)</script>",
        "<!--",
        "-->",
        "<![CDATA[x]]>",
        "&lt;script&gt;",
        "\"'><iframe srcdoc=x>",
    ];
    let mut i = inst(TEXT);
    let root = i.root().clone();
    let base = element_count(&root);
    assert_eq!(base, 3);
    for p in PAYLOADS {
        let types = record_types(&root, || {
            for idx in 0..3 {
                set(&mut i, idx, p);
            }
        });
        assert!(
            !types.is_empty() && types.iter().all(|t| t == "characterData"),
            "text writes must only mutate character data: {types:?}"
        );
        assert_eq!(element_count(&root), base);
        assert!(root.query_selector(DANGEROUS_TAGS).unwrap().is_none());
        assert_eq!(root.text_content().unwrap(), p.repeat(3));

        let again = reparse(&root);
        assert_eq!(element_count(&again), base);
        assert!(again.query_selector(DANGEROUS_TAGS).unwrap().is_none());
        assert_eq!(again.text_content().unwrap(), p.repeat(3));
    }
}

const ATTR_PAYLOADS: [&str; 6] = [
    "\"><script>alert(1)</script>",
    "\" onmouseover=\"alert(1)",
    "' onfocus='alert(1)' autofocus='",
    "` onerror=alert(1) ",
    "x\" style=\"background:url(javascript:alert(1))",
    "&quot; onclick=&quot;alert(1)",
];

fn expected_attr_names(e: &Element) -> Vec<String> {
    match e.tag_name().as_str() {
        "DIV" => vec!["class".into(), "data-x".into(), "title".into()],
        _ => vec!["value".into()],
    }
}

#[wasm_bindgen_test]
fn attr_binding_cannot_break_out_of_quotes() {
    let mut i = inst(ATTR);
    let root = i.root().clone();
    assert_eq!(element_count(&root), 1);
    for p in ATTR_PAYLOADS {
        for idx in 0..4 {
            set(&mut i, idx, p);
        }
        assert_eq!(element_count(&root), 1);
        for (el, name) in [
            (&root, "class"),
            (&root, "title"),
            (&root, "data-x"),
            (&holder(&root, "value"), "value"),
        ] {
            assert_eq!(el.get_attribute(name).unwrap(), p);
        }
        for el in all_elements(&root) {
            assert_eq!(attr_names(&el), expected_attr_names(&el));
        }
        let again = reparse(&root);
        assert_eq!(element_count(&again), 1);
        for el in all_elements(&again) {
            assert_eq!(attr_names(&el), expected_attr_names(&el));
        }
        assert_eq!(again.get_attribute("title").unwrap(), p);
        assert_eq!(holder(&again, "value").get_attribute("value").unwrap(), p);
    }
}

/// `on*` の束縛は core の `template!` がコンパイル時に拒否する（crate doc の `compile_fail`）。
/// 実行時の二重ガードは `template_dom.rs` の単体テストが固定する。ここでは書き込み後に
/// どの要素にも `on*` 属性が現れないことだけを確かめる。
#[wasm_bindgen_test]
fn event_handler_attrs_are_never_present() {
    let mut i = inst(ATTR);
    for p in ATTR_PAYLOADS {
        for idx in 0..4 {
            set(&mut i, idx, p);
        }
        assert_no_on_attrs(i.root());
        assert_no_on_attrs(&reparse(i.root()));
    }
}

#[wasm_bindgen_test]
fn url_bindings_are_classified_as_url_attr() {
    let cases: [(Template, Vec<BindKind>); 5] = [
        (
            URL_A,
            vec![
                BindKind::UrlAttr("href"),
                BindKind::UrlAttr("ping"),
                BindKind::Text,
            ],
        ),
        (
            URL_IMG,
            vec![BindKind::UrlAttr("src"), BindKind::UrlAttr("srcset")],
        ),
        (
            URL_FORM,
            vec![
                BindKind::UrlAttr("action"),
                BindKind::UrlAttr("formaction"),
                BindKind::Text,
            ],
        ),
        (URL_CITE, vec![BindKind::UrlAttr("cite"), BindKind::Text]),
        (URL_VIDEO, vec![BindKind::UrlAttr("poster")]),
    ];
    for (t, kinds) in cases {
        let got: Vec<BindKind> = t.bindings().iter().map(|b| b.kind()).collect();
        assert_eq!(got, kinds);
    }
}

#[wasm_bindgen_test]
fn dangerous_urls_are_rejected_by_checked_without_dom_change() {
    const URLS: [&str; 10] = [
        "javascript:alert(1)",
        "JaVaScRiPt:alert(1)",
        " javascript:alert(1)",
        "\tjavascript:alert(1)",
        "java\tscript:alert(1)",
        "java\nscript:alert(1)",
        "\u{1}javascript:alert(1)",
        "data:text/html,<script>alert(1)</script>",
        "vbscript:msgbox(1)",
        "blob:https://example.com/x",
    ];
    const SRCSETS: [&str; 3] = [
        "/a.png 1x, javascript:alert(1) 2x",
        "javascript:alert(1) 1x",
        "data:image/svg+xml,x 1x",
    ];
    for t in [URL_A, URL_IMG, URL_FORM, URL_CITE, URL_VIDEO] {
        let mut i = inst(t);
        let root = i.root().clone();
        for (idx, b) in t.bindings().iter().enumerate() {
            let BindKind::UrlAttr(name) = b.kind() else {
                continue;
            };
            let is_srcset = name == "srcset";
            let (ok, bad): (&str, &[&str]) = if is_srcset {
                ("/a.png 1x, /b.png 2x", &SRCSETS)
            } else {
                ("/ok", &URLS)
            };
            // 陽性対照: 安全な値は書かれる（全拒否による空振りを防ぐ）。
            set(&mut i, idx, ok);
            let el = holder(&root, name);
            assert_eq!(el.get_attribute(name).unwrap(), ok);
            for p in bad {
                // `checked` は DOM に触れない純関数なので、拒否されれば書き込み自体が起きない。
                assert!(b.checked(p).is_none(), "{name}: {p}");
                assert_eq!(el.get_attribute(name).unwrap(), ok);
            }
            i.clear(b).unwrap();
            assert!(!el.has_attribute(name));
        }
        assert_no_on_attrs(&root);
    }
}

#[wasm_bindgen_test]
fn entity_like_url_is_written_literally() {
    let mut i = inst(URL_A);
    let p = "&#106;avascript:alert(1)";
    // `:` より前に `#` があるため core はスキームなし（相対 URL）として受理する。
    // 実体参照は復号されず、字面のまま書かれる。
    assert!(i.bindings()[0].checked(p).is_some());
    set(&mut i, 0, p);
    let a = i.root().clone();
    assert_eq!(a.get_attribute("href").unwrap(), p);
    let resolved = js_sys::Reflect::get(&a, &"href".into())
        .unwrap()
        .as_string()
        .unwrap();
    assert!(!resolved.to_ascii_lowercase().starts_with("javascript:"));
}

const NESTED: Template = template!(
    "div"("id" = bind)[
        ("p"[text ("a"("href" = bind)[text]) text])
        ("ul"[("li"[text]) ("li"("title" = bind)[text]) ("li"[text])])
        text
    ]
);

/// 共有接頭辞の走査でも、各束縛は想定した位置へ書かれ、隣のスロットへずれない。
#[wasm_bindgen_test]
fn nested_bindings_write_to_their_own_positions_only() {
    const PAYLOADS: [&str; 4] = [
        "<script>alert(1)</script>",
        "<img src=x onerror=alert(1)>",
        "\"><svg onload=alert(1)>",
        "&lt;b&gt;",
    ];
    for p in PAYLOADS {
        let mut i = inst(NESTED);
        let root = i.root().clone();
        let before = element_count(&root);
        let n = i.bindings().len();
        assert_eq!(n, 10);
        for idx in 0..n {
            let v = format!("{idx}:{p}");
            let b = &i.bindings()[idx];
            match b.kind() {
                BindKind::UrlAttr(_) => {
                    assert!(b.checked("javascript:alert(1)").is_none());
                    set(&mut i, idx, "/ok");
                }
                _ => set(&mut i, idx, &v),
            }
        }
        assert_eq!(element_count(&root), before, "{p}");
        assert_no_on_attrs(&root);
        assert!(root.query_selector(DANGEROUS_TAGS).unwrap().is_none());
        assert_eq!(root.get_attribute("id").unwrap(), format!("0:{p}"));
        let lis = root.query_selector_all("li").unwrap();
        assert_eq!(
            lis.item(0).unwrap().text_content().unwrap(),
            format!("5:{p}")
        );
        assert_eq!(
            lis.item(1).unwrap().text_content().unwrap(),
            format!("7:{p}")
        );
        assert_eq!(
            lis.item(2).unwrap().text_content().unwrap(),
            format!("8:{p}")
        );
        let a = root.query_selector("a").unwrap().unwrap();
        assert_eq!(a.get_attribute("href").unwrap(), "/ok");
        assert_eq!(a.text_content().unwrap(), format!("3:{p}"));
        let again = reparse(&root);
        assert_eq!(element_count(&again), before, "{p}");
    }
}

const ROW_XSS: Template = template!("li"[("a"("href" = bind)[text])("img"("srcset" = bind)[])]);

/// 一覧の挿入・更新・並べ替えで、script 風テキストはテキストのまま残り、
/// 危険な `href` / `srcset` 候補は `checked` が拒否して属性が書かれない。
#[wasm_bindgen_test]
fn xss_escape_template_list_insert_update_reorder_keeps_payload_inert() {
    use fandhe_frontend_wasm_client::TemplateList;
    const PAYLOAD: &str = "<script>alert(1)</script><img src=x onerror=alert(1)>";
    const BAD_SRCSET: &str = "/ok.png 1x, javascript:alert(1) 2x";
    let document = doc();
    let parsed = ParsedTemplate::new(&document, ROW_XSS).unwrap();
    let host = document.create_element("ul").unwrap();
    let mut list = TemplateList::new(host.clone(), parsed);
    let b = ROW_XSS.bindings();
    let fill = |label: &str,
                href: &str,
                srcset: &str,
                row: &mut TemplateInstance|
     -> Result<(), JsValue> {
        match b[0].checked(href) {
            Some(v) => {
                row.set(v)?;
            }
            None => row.clear(&b[0])?,
        }
        row.set(b[1].checked(label).unwrap())?;
        match b[2].checked(srcset) {
            Some(v) => {
                row.set(v)?;
            }
            None => row.clear(&b[2])?,
        }
        Ok(())
    };
    let check = |host: &Element| {
        assert!(host.query_selector("script").unwrap().is_none());
        // 静的な img 以外の要素は増えない（各行 a 1・img 1）。
        assert_eq!(
            host.query_selector_all("img").unwrap().length(),
            host.query_selector_all("li").unwrap().length()
        );
        assert!(host.query_selector("[onerror]").unwrap().is_none());
        assert!(host
            .query_selector("a[href^='javascript']")
            .unwrap()
            .is_none());
        assert!(host
            .query_selector("img[srcset*='javascript']")
            .unwrap()
            .is_none());
    };
    let rows = [("k1", PAYLOAD), ("k2", "plain")];
    list.update(&document, &["k1", "k2"], |i, row| {
        fill(rows[i].1, "javascript:alert(1)", BAD_SRCSET, row)
    })
    .unwrap();
    check(&host);
    assert!(host.text_content().unwrap().contains("<script>"));
    // 更新（同じキー）と並べ替え。
    list.update(&document, &["k2", "k1"], |_, row| {
        fill(PAYLOAD, "JaVa\tScRiPt:alert(1)", BAD_SRCSET, row)
    })
    .unwrap();
    check(&host);
    // 作り直し（空→挿入）。
    list.update(&document, &[] as &[&str], |_, _| Ok(()))
        .unwrap();
    list.update(&document, &["n1"], |_, row| {
        fill(PAYLOAD, "data:text/html,x", BAD_SRCSET, row)
    })
    .unwrap();
    check(&host);
}
