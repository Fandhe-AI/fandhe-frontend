//! `sync_attrs` の URL 属性（`href`）が同値スキップの対象外であることの実ブラウザ回帰テスト
//! （イシュー #1382、REQ-1）。
//!
//! 外部コードがライブ DOM の `href` を `javascript:` へ書き換えても、キャッシュと新 view の
//! `href` が同値のまま `KeyedOp::Update` が走れば、同じ適用の中で安全値へ戻ることを確かめる。

#![cfg(target_arch = "wasm32")]

use fandhe_frontend_core::keyed::keyed_list;
use fandhe_frontend_core::{el, text, Node};
use fandhe_frontend_wasm_client::{
    apply_keyed_list_with_previous, KeyedDomState, KeyedListApplyResult,
};
use wasm_bindgen_test::*;
use web_sys::Document;

wasm_bindgen_test_configure!(run_in_browser);

fn view(label: &str) -> Node {
    let item = el(
        "li",
        vec![("data-testid", "drift-item"), ("href", "/safe")],
        vec![text(label)],
    );
    keyed_list("ul", vec![], "items", vec![("1".to_string(), item)]).expect("valid keyed list")
}

fn empty_view() -> Node {
    keyed_list("ul", vec![], "items", vec![]).expect("valid keyed list")
}

fn achieved(result: KeyedListApplyResult) -> Node {
    match result {
        KeyedListApplyResult::Achieved { node, .. } => node,
        other => panic!("expected Achieved, got {other:?}"),
    }
}

#[wasm_bindgen_test]
fn external_href_drift_to_javascript_scheme_is_healed_within_same_update() {
    let document: Document = web_sys::window().unwrap().document().unwrap();
    let ul = document.create_element("ul").unwrap();
    ul.set_attribute("data-bind-list", "items").unwrap();
    document.body().unwrap().append_child(&ul).unwrap();

    let mut state = KeyedDomState::new();
    let first =
        apply_keyed_list_with_previous(&document, &ul, empty_view(), view("old"), &mut state);
    let previous = achieved(first);

    let item = ul
        .query_selector("[data-testid='drift-item']")
        .unwrap()
        .expect("item must exist after first apply");
    assert_eq!(item.get_attribute("href").as_deref(), Some("/safe"));

    // 外部スクリプトによるライブ値だけのドリフト（キャッシュ・新 view の href は /safe のまま）。
    item.set_attribute("href", "javascript:alert(1)").unwrap();

    let second = apply_keyed_list_with_previous(&document, &ul, previous, view("new"), &mut state);
    achieved(second);

    let after = ul
        .query_selector("[data-testid='drift-item']")
        .unwrap()
        .expect("item must still exist after update");
    assert_eq!(after.text_content().as_deref(), Some("new"));
    assert_eq!(
        after.get_attribute("href").as_deref(),
        Some("/safe"),
        "drifted dangerous href must be restored in the same update"
    );
    ul.remove();
}
