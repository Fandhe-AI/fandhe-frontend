//! `OwnedRuntime` の束縛点（属性・テキスト）を通る XSS ペイロードの実ブラウザ回帰テスト。
//!
//! `owned_dom_headless_browser` の同名テストはクリック配線（feature `headless-wiring`）で
//! 状態を変えるため、配線を外した構成（bench 相当の `--no-default-features`）では走らない。
//! 本ファイルは状態の変更を `dispatch_action` で行い、配線の有無にかかわらず
//! 同じエスケープの検証を実行する。

#![cfg(target_arch = "wasm32")]

#[path = "support/owned_dom_headless_app.rs"]
mod app;

use app::{empty_page, HeadlessView, Parts};
use fandhe_frontend_headless_ui::RadioGroup;
use fandhe_frontend_wasm_full::owned_dom::OwnedRuntime;
use fandhe_frontend_wasm_full::DispatchOutcome;
use wasm_bindgen_test::*;
use web_sys::Document;

wasm_bindgen_test_configure!(run_in_browser);

fn doc() -> Document {
    web_sys::window().unwrap().document().unwrap()
}

fn probe() -> String {
    doc()
        .query_selector("#hv [data-part=root]")
        .unwrap()
        .unwrap()
        .get_attribute("data-probe")
        .unwrap()
}

/// 属性（`data-value`・`data-probe`）とテキストの束縛点を通るペイロードが、文字どおりの
/// 値として入り、要素として解釈されないこと。
#[wasm_bindgen_test]
fn xss_payload_stays_literal_via_dispatch_action() {
    let payload = "<script>window.__x=1</script><img src=x onerror=\"window.__x=1\">";
    let parts: Parts = [("item", Some(payload)), ("", None), ("", None)];
    empty_page(&doc());
    let rt = OwnedRuntime::mount(
        "root",
        HeadlessView {
            inner: RadioGroup::default(),
            scope: "radio-group",
            parts,
        },
    )
    .unwrap();
    let item = doc().query_selector("#hv button").unwrap().unwrap();
    assert_eq!(item.get_attribute("data-value").as_deref(), Some(payload));
    assert_eq!(
        rt.dispatch_action("select", payload).unwrap(),
        DispatchOutcome::Dispatched
    );
    assert!(rt.shared_component().borrow().inner.is_checked(payload));
    let debug = format!("{:?}", rt.shared_component().borrow().inner);
    assert!(probe().contains("<script>"), "attribute must keep payload");
    assert_eq!(probe(), debug);
    let text = doc()
        .query_selector("#hv [data-part=text-probe]")
        .unwrap()
        .unwrap();
    assert_eq!(text.text_content().as_deref(), Some(debug.as_str()));
    assert_eq!(text.child_element_count(), 0);
    assert!(doc().query_selector("#root script").unwrap().is_none());
    assert!(doc().query_selector("#root img").unwrap().is_none());
}
