//! `owned_dom`（feature `owned-dom`、既定 on）の XSS 回帰テスト（REQ-1、イシュー #4377）。

#![cfg(all(target_arch = "wasm32", feature = "owned-dom"))]

#[path = "support/owned_dom_app.rs"]
mod app;

use app::{empty_page, has_dangerous_attr, ssr_page, App};
use fandhe_frontend_wasm_full::owned_dom::OwnedRuntime;
use wasm_bindgen_test::*;
use web_sys::{Document, Element};

wasm_bindgen_test_configure!(run_in_browser);

fn doc() -> Document {
    web_sys::window().unwrap().document().unwrap()
}

const PAYLOADS: [&str; 6] = [
    "<script>window.__x=1</script>",
    "<img src=x onerror=alert(1)>",
    "\" onmouseover=\"alert(1)",
    "'><svg onload=alert(1)>",
    "</li><script>alert(1)</script>",
    "&lt;b&gt;",
];

fn hostile_app(p: &str) -> App {
    App {
        n: 1,
        href: "javascript:alert(1)".into(),
        label: p.into(),
        rows: vec![(p.into(), p.into()), ("k2".into(), format!("!{p}"))],
    }
}

fn assert_inert(root: &Element, p: &str) {
    assert!(
        root.query_selector("script, img, svg, b")
            .unwrap()
            .is_none(),
        "{p}"
    );
    assert!(!has_dangerous_attr(root), "{p}");
    let a = root.query_selector("a").unwrap().unwrap();
    assert!(!a.has_attribute("href"), "{p}");
    assert_eq!(a.text_content().unwrap(), p);
    let li = root.query_selector("li").unwrap().unwrap();
    assert_eq!(li.text_content().unwrap(), p);
}

#[wasm_bindgen_test]
fn payloads_stay_text_on_mount_and_update() {
    for p in PAYLOADS {
        let root = empty_page(&doc());
        let rt = OwnedRuntime::mount("root", hostile_app(p)).unwrap();
        assert_inert(&root, p);
        rt.dispatch_action("push", &format!("new|{p}")).unwrap();
        rt.dispatch_action("label", p).unwrap();
        rt.dispatch_action("href", "data:text/html,<script>alert(1)</script>")
            .unwrap();
        assert!(
            root.query_selector("script, img, svg, b")
                .unwrap()
                .is_none(),
            "{p}"
        );
        assert!(!has_dangerous_attr(&root), "{p}");
    }
}

#[wasm_bindgen_test]
fn payloads_stay_text_on_hydrate() {
    for p in PAYLOADS {
        let app = hostile_app(p);
        let root = ssr_page(&doc(), &app);
        let _rt = OwnedRuntime::hydrate("root", hostile_app(p)).unwrap();
        assert_inert(&root, p);
    }
}

#[wasm_bindgen_test]
fn injected_children_and_handlers_do_not_survive_hydrate() {
    let app = App {
        n: 1,
        label: "x".into(),
        rows: vec![("a".into(), "A".into())],
        ..App::default()
    };
    let root = ssr_page(&doc(), &app);
    let hdr = doc().get_element_by_id("hdr").unwrap();
    let span = hdr.query_selector("span").unwrap().unwrap();
    let img = doc().create_element("img").unwrap();
    img.set_attribute("onerror", "alert(1)").unwrap();
    span.append_child(&img).unwrap();
    let li = doc()
        .get_element_by_id("list")
        .unwrap()
        .first_element_child()
        .unwrap();
    li.set_attribute("onclick", "alert(1)").unwrap();
    let _rt = OwnedRuntime::hydrate(
        "root",
        App {
            n: 1,
            label: "x".into(),
            rows: vec![("a".into(), "A".into())],
            ..App::default()
        },
    )
    .unwrap();
    assert!(root.query_selector("img").unwrap().is_none());
    assert!(!has_dangerous_attr(&root));
}

#[wasm_bindgen_test]
fn data_payload_html_is_only_text() {
    let root = empty_page(&doc());
    let rt = OwnedRuntime::mount("root", App::default()).unwrap();
    rt.dispatch_action("push", "k|<img src=x onerror=alert(1)>")
        .unwrap();
    assert!(root.query_selector("img").unwrap().is_none());
    assert_eq!(
        doc()
            .get_element_by_id("list")
            .unwrap()
            .text_content()
            .unwrap(),
        "<img src=x onerror=alert(1)>"
    );
}

/// 属性なしで作られた行・コンテナへ後から外部が危険属性を足しても、次の更新で除かれる。
#[wasm_bindgen_test]
fn attrs_added_after_create_are_stripped_on_next_dispatch() {
    let root = empty_page(&doc());
    let rt = OwnedRuntime::mount("root", App::default()).unwrap();
    rt.dispatch_action("push", "k|v").unwrap();
    let list = doc().get_element_by_id("list").unwrap();
    let li = list.first_element_child().unwrap();
    li.set_attribute("onclick", "alert(1)").unwrap();
    li.set_attribute("data-ok", "1").unwrap();
    list.set_attribute("onmouseover", "alert(1)").unwrap();
    list.set_attribute("href", "javascript:alert(1)").unwrap();
    list.set_attribute("srcset", "javascript:alert(1) 1x")
        .unwrap();
    rt.dispatch_action("push", "k2|v2").unwrap();
    assert!(!has_dangerous_attr(&root));
    assert_eq!(li.get_attribute("data-ok").as_deref(), Some("1"));
}

#[wasm_bindgen_test]
fn payloads_written_through_refresher_stay_text() {
    for p in PAYLOADS {
        let root = empty_page(&doc());
        let rt = OwnedRuntime::mount("root", App::default()).unwrap();
        let r = rt.refresher();
        let shared = rt.shared_component();
        {
            let mut c = shared.borrow_mut();
            *c = hostile_app(p);
        }
        assert!(r.refresh().is_ok());
        assert_inert(&root, p);
        {
            let c = shared.borrow();
            assert!(r.apply(&c).is_ok());
        }
        assert_inert(&root, p);
        assert!(!has_dangerous_attr(&root));
    }
}

/// View Transition 経由の反映でも、値は文字列のまま書かれ危険属性は付かない。
#[cfg(feature = "view-transitions")]
#[wasm_bindgen_test]
fn payloads_written_through_view_transition_stay_text() {
    use js_sys::Reflect;
    use wasm_bindgen::JsValue;

    // `startViewTransition` を非関数にし、同期フォールバックで反映させる。
    struct Shadow;
    impl Shadow {
        fn install() -> Self {
            Reflect::set(
                &doc(),
                &JsValue::from_str("startViewTransition"),
                &JsValue::from_str("not-a-function"),
            )
            .unwrap();
            Shadow
        }
    }
    impl Drop for Shadow {
        fn drop(&mut self) {
            let obj: js_sys::Object = wasm_bindgen::JsCast::unchecked_into(doc());
            let _ = Reflect::delete_property(&obj, &JsValue::from_str("startViewTransition"));
        }
    }

    for p in PAYLOADS {
        let root = empty_page(&doc());
        let _shadow = Shadow::install();
        let rt = OwnedRuntime::mount("root", App::default()).unwrap();
        *rt.shared_component().borrow_mut() = hostile_app(p);
        rt.apply_with_view_transition();
        assert_inert(&root, p);
    }
}
