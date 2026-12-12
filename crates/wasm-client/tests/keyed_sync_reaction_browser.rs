//! keyed 適用中に同期的な外部変更（カスタム要素の reaction）が起きた場合の
//! 実ブラウザテスト（イシュー #4287、設計書 `keyed-item-minimal-update-design.md` §6.7）。
//!
//! 持ち越しの監視が `Watch::Clean` のとき、適用の途中の外部変更は最後の
//! `take_changed` まで検知されず、それまでの `Update` は取り違えた行へ書き込まれる。
//! 検知後は `ResyncRequired` を返し、呼び出し元（wasm-full）が同じサイクルで
//! `apply_keyed_list` を呼ぶ。ここではその再同期後にコンテナの中身がモデルと一致することを確かめる。

#![cfg(target_arch = "wasm32")]

use fandhe_frontend_core::keyed::{keyed_list, KEY_ATTR};
use fandhe_frontend_core::{el, text, Node};
use fandhe_frontend_wasm_client::{
    apply_keyed_list, apply_keyed_list_with_previous, KeyedDomState, KeyedListApplyResult,
};
use wasm_bindgen::prelude::*;
use wasm_bindgen_test::*;
use web_sys::{Document, Element};

wasm_bindgen_test_configure!(run_in_browser);

// 固定のテスト用 JS（外部入力は評価しない）。reaction は budget 回だけ動く。
#[wasm_bindgen(inline_js = r#"
export function define_sync_hook() {
  if (!globalThis.__fwSyncHook) {
    globalThis.__fwSyncHook = { budget: 0, fired: 0, action: 'none' };
  }
  if (customElements.get('fw-sync-hook')) return;
  const row = (list, k) => list.querySelector(':scope > [data-key="' + k + '"]');
  const run = (self) => {
    const s = globalThis.__fwSyncHook;
    if (s.budget <= 0) return;
    s.budget -= 1;
    s.fired += 1;
    const list = self.closest('[data-bind-list]');
    if (!list) return;
    const b = row(list, 'b');
    const c = row(list, 'c');
    if (s.action === 'swap-keys' && b && c) {
      b.setAttribute('data-key', 'c');
      c.setAttribute('data-key', 'b');
    } else if (s.action === 'rewrite-key' && b) {
      b.setAttribute('data-key', 'zzz');
    } else if (s.action === 'reorder' && b && c) {
      list.insertBefore(c, b);
    } else if (s.action === 'detach' && b) {
      document.body.appendChild(b);
      list.appendChild(document.createElement('li'));
    }
  };
  customElements.define('fw-sync-hook', class extends HTMLElement {
    static get observedAttributes() { return ['data-trigger']; }
    attributeChangedCallback(_n, old) { if (old !== null) run(this); }
    connectedCallback() { if (this.dataset.onConnect === '1') run(this); }
  });
}
export function arm_sync_hook(action, budget) {
  globalThis.__fwSyncHook = { budget, fired: 0, action };
}
export function sync_hook_fired() { return globalThis.__fwSyncHook.fired; }
"#)]
extern "C" {
    fn define_sync_hook();
    fn arm_sync_hook(action: &str, budget: u32);
    fn sync_hook_fired() -> u32;
}

type Model = Vec<(&'static str, &'static str)>;

fn doc() -> Document {
    web_sys::window().unwrap().document().unwrap()
}

/// `hook_key` の行にだけ `fw-sync-hook` を入れる。`on_connect` は接続時に動かす指定。
fn view(rows: &Model, hook_key: &str, trigger: &str, on_connect: bool) -> Node {
    let items = rows
        .iter()
        .map(|(key, label)| {
            let children = if *key == hook_key {
                let mut attrs = vec![("data-trigger", trigger)];
                if on_connect {
                    attrs.push(("data-on-connect", "1"));
                }
                vec![el("fw-sync-hook", attrs, vec![]), text(*label)]
            } else {
                vec![text(*label)]
            };
            (key.to_string(), el("li", vec![], children))
        })
        .collect();
    keyed_list("ul", vec![], "items", items).expect("valid keyed list")
}

fn empty_view() -> Node {
    keyed_list("ul", vec![], "items", vec![]).expect("valid keyed list")
}

fn mount(id: &str) -> Element {
    define_sync_hook();
    arm_sync_hook("none", 0);
    let ul = doc().create_element("ul").unwrap();
    ul.set_id(id);
    ul.set_attribute("data-bind-list", "items").unwrap();
    doc().body().unwrap().append_child(&ul).unwrap();
    ul
}

/// コンテナの中身がモデルと一致する（件数・並び・本文・行ルートの属性）。
fn assert_matches(ul: &Element, model: &Model) {
    let rows = ul.children();
    assert_eq!(rows.length() as usize, model.len(), "row count");
    for (i, (key, label)) in model.iter().enumerate() {
        let row = rows.item(i as u32).unwrap();
        assert_eq!(
            row.get_attribute(KEY_ATTR).as_deref(),
            Some(*key),
            "key@{i}"
        );
        assert_eq!(row.text_content().as_deref(), Some(*label), "text@{i}");
        assert_eq!(row.attributes().length(), 1, "row attrs@{i}");
    }
}

fn node_of(result: KeyedListApplyResult) -> Node {
    match result {
        KeyedListApplyResult::Achieved { node, .. } => node,
        other => panic!("expected Achieved, got {other:?}"),
    }
}

/// v1 を適用して reaction を仕込み、v2 の適用結果を返す。
fn apply_v2_with_reaction(
    ul: &Element,
    v1: &Node,
    v2: &Node,
    action: &str,
    state: &mut KeyedDomState,
) -> KeyedListApplyResult {
    let first = apply_keyed_list_with_previous(&doc(), ul, empty_view(), v1.clone(), state);
    let v1 = node_of(first);
    arm_sync_hook(action, 1);
    let result = apply_keyed_list_with_previous(&doc(), ul, v1, v2.clone(), state);
    assert_eq!(sync_hook_fired(), 1, "reaction must fire during apply");
    result
}

/// wasm-full と同じく `ResyncRequired` なら新しい状態で `apply_keyed_list` を呼ぶ。
/// 返り値は再同期後に保持する Node。
fn settle(ul: &Element, v2: &Node, result: KeyedListApplyResult) -> (Node, bool) {
    match result {
        KeyedListApplyResult::Achieved { node, .. } => (node, false),
        KeyedListApplyResult::ResyncRequired { .. } => {
            let mut fresh = KeyedDomState::new();
            let node = node_of(apply_keyed_list(&doc(), ul, v2.clone(), &mut fresh));
            (node, true)
        }
    }
}

fn base() -> Model {
    vec![("a", "A1"), ("b", "B1"), ("c", "C1")]
}

fn updated() -> Model {
    vec![("a", "A1"), ("b", "B2"), ("c", "C2")]
}

/// 再同期の後も、続く更新が DOM をモデルどおりに保つ。
fn assert_converges(ul: &Element, kept: Node) {
    let next: Model = vec![("a", "A3"), ("b", "B3"), ("c", "C3")];
    let v3 = view(&next, "a", "1", false);
    node_of(apply_keyed_list_with_previous(
        &doc(),
        ul,
        kept,
        v3,
        &mut KeyedDomState::new(),
    ));
    assert_matches(ul, &next);
}

#[wasm_bindgen_test]
fn attribute_reaction_swaps_keys_during_update_then_resync_matches_model() {
    let ul = mount("sync-swap");
    let v1 = view(&base(), "a", "0", false);
    let v2 = view(&updated(), "a", "1", false);
    let result = apply_v2_with_reaction(&ul, &v1, &v2, "swap-keys", &mut KeyedDomState::new());
    assert!(
        matches!(result, KeyedListApplyResult::ResyncRequired { .. }),
        "swap must be detected: {result:?}"
    );
    let (kept, resynced) = settle(&ul, &v2, result);
    assert!(resynced);
    assert_matches(&ul, &updated());
    assert_converges(&ul, kept);
}

#[wasm_bindgen_test]
fn attribute_reaction_reorders_during_update_then_resync_matches_model() {
    let ul = mount("sync-reorder");
    let v1 = view(&base(), "a", "0", false);
    let v2 = view(&updated(), "a", "1", false);
    let result = apply_v2_with_reaction(&ul, &v1, &v2, "reorder", &mut KeyedDomState::new());
    let (kept, _) = settle(&ul, &v2, result);
    assert_matches(&ul, &updated());
    assert_converges(&ul, kept);
}

fn with_x() -> Model {
    vec![("a", "A1"), ("x", "X1"), ("b", "B2"), ("c", "C2")]
}

#[wasm_bindgen_test]
fn connect_reaction_on_insert_rewrites_key_then_resync_matches_model() {
    let ul = mount("sync-connect-rewrite");
    let v1 = view(&base(), "x", "0", true);
    let v2 = view(&with_x(), "x", "0", true);
    let result = apply_v2_with_reaction(&ul, &v1, &v2, "rewrite-key", &mut KeyedDomState::new());
    assert!(
        matches!(result, KeyedListApplyResult::ResyncRequired { .. }),
        "key rewrite must be detected: {result:?}"
    );
    let _ = settle(&ul, &v2, result);
    assert_matches(&ul, &with_x());
}

#[wasm_bindgen_test]
fn connect_reaction_on_insert_reorders_then_resync_matches_model() {
    let ul = mount("sync-connect-reorder");
    let v1 = view(&base(), "x", "0", true);
    let v2 = view(&with_x(), "x", "0", true);
    let result = apply_v2_with_reaction(&ul, &v1, &v2, "reorder", &mut KeyedDomState::new());
    let _ = settle(&ul, &v2, result);
    assert_matches(&ul, &with_x());
}

#[wasm_bindgen_test]
fn reaction_detaches_victim_row_then_resync_restores_list() {
    let ul = mount("sync-detach");
    let v1 = view(&base(), "a", "0", false);
    let v2 = view(&updated(), "a", "1", false);
    let result = apply_v2_with_reaction(&ul, &v1, &v2, "detach", &mut KeyedDomState::new());
    let _ = settle(&ul, &v2, result);
    // reaction が足した data-key の無い要素は外部の DOM で、再同期は消さない。
    let foreign = ul
        .query_selector(":scope > li:not([data-key])")
        .unwrap()
        .expect("foreign element added by the reaction must survive resync");
    foreign.remove();
    assert_matches(&ul, &updated());
    // 持ち出された行は再同期の対象外。後始末だけ行い内容は検証しない。
    if let Some(stray) = doc().body().unwrap().last_element_child() {
        if stray.get_attribute(KEY_ATTR).as_deref() == Some("b") {
            stray.remove();
        }
    }
}

#[wasm_bindgen_test]
fn escape_preserved_after_reaction_resync() {
    let ul = mount("sync-escape");
    let payload = "<img src=x onerror=alert(1)>";
    let model_base: Model = vec![("a", "A1"), ("b", "B1"), ("c", "C1")];
    let model_new: Model = vec![("a", "A1"), ("b", payload), ("c", payload)];
    let v1 = view(&model_base, "a", "0", false);
    let v2 = view(&model_new, "a", "1", false);
    let result = apply_v2_with_reaction(&ul, &v1, &v2, "swap-keys", &mut KeyedDomState::new());
    let _ = settle(&ul, &v2, result);
    assert_matches(&ul, &model_new);
    assert!(ul.query_selector("img").unwrap().is_none());
}

/// 再同期の途中で reaction が再発火しても panic せず、エスケープも保たれる。
/// 再同期は行の子を作り直すので、接続時に動く要素（`on_connect`）で再発火させる。
#[wasm_bindgen_test]
fn escape_preserved_when_reaction_refires_during_resync() {
    let ul = mount("sync-refire");
    let payload = "<img src=x onerror=alert(1)>";
    let model_new: Model = vec![("a", "A1"), ("b", payload), ("c", payload)];
    let v1 = view(&base(), "a", "0", true);
    let v2 = view(&model_new, "a", "1", true);
    let mut state = KeyedDomState::new();
    let first = apply_keyed_list_with_previous(&doc(), &ul, empty_view(), v1, &mut state);
    let v1 = node_of(first);
    arm_sync_hook("swap-keys", 3);
    let result = apply_keyed_list_with_previous(&doc(), &ul, v1, v2.clone(), &mut state);
    assert!(matches!(
        result,
        KeyedListApplyResult::ResyncRequired { .. }
    ));
    let _ = settle(&ul, &v2, result);
    assert!(
        sync_hook_fired() >= 2,
        "reaction must re-fire during resync"
    );
    assert!(ul.query_selector("img").unwrap().is_none());
}
