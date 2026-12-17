//! `TemplateList` の更新が、コンテナ内の退場中のゴースト行と共存できることの実ブラウザテスト。
//!
//! 契約は `TemplateList` の rustdoc（`docs/design/csr-dom-ownership-model.md` の案 i）。
//! ゴーストは、更新で消えた行の根を保持して `append_child` で戻し、`inert`・`aria-hidden`・
//! `data-state=exiting` を付けて模擬する。判定は保持したハンドルの同一性で行い、DOM の目印には頼らない。
//! 除去タイマーは公開 API の `set_timeout_once` で模擬する。

#![cfg(target_arch = "wasm32")]

use fandhe_frontend_core::{template, Template};
use fandhe_frontend_wasm_client::{
    set_timeout_once, ParsedTemplate, TemplateInstance, TemplateList, TemplateListError,
};
use js_sys::Promise;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;
use web_sys::{Document, Element, Node};

wasm_bindgen_test_configure!(run_in_browser);

const ROW: Template = template!("li"("data-k" = bind)[text]);

fn doc() -> Document {
    web_sys::window().unwrap().document().unwrap()
}

fn new_list() -> (Element, TemplateList) {
    let container = doc().create_element("ul").unwrap();
    doc().body().unwrap().append_child(&container).unwrap();
    let tpl = ParsedTemplate::new(&doc(), ROW).unwrap();
    (container.clone(), TemplateList::new(container, tpl))
}

fn keys_of(v: &[u32]) -> Vec<String> {
    v.iter().map(|k| format!("k{k}")).collect()
}

fn fill(keys: Vec<String>) -> impl FnMut(usize, &mut TemplateInstance) -> Result<(), JsValue> {
    move |i, row| {
        let k = keys
            .get(i)
            .ok_or_else(|| JsValue::from_str("index out of range"))?;
        for b in row.bindings() {
            let v = b.checked(k).ok_or_else(|| JsValue::from_str("rejected"))?;
            row.set(v)?;
        }
        Ok(())
    }
}

async fn sleep(delay_ms: i32) {
    let promise = Promise::new(&mut |resolve, _reject| {
        let closure = Closure::once(move || {
            resolve.call0(&JsValue::NULL).ok();
        });
        web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(
                closure.as_ref().unchecked_ref(),
                delay_ms,
            )
            .unwrap();
        closure.forget();
    });
    wasm_bindgen_futures::JsFuture::from(promise).await.unwrap();
}

fn children(container: &Element) -> Vec<Node> {
    let nodes = container.child_nodes();
    (0..nodes.length())
        .map(|i| nodes.item(i).unwrap())
        .collect()
}

fn index_of(container: &Element, node: &Node) -> usize {
    children(container)
        .iter()
        .position(|c| c.is_same_node(Some(node)))
        .expect("node must be a child of the container")
}

fn is_child(container: &Element, node: &Node) -> bool {
    node.parent_node()
        .is_some_and(|p| p.is_same_node(Some(container)))
}

fn in_set(set: &[Element], node: &Node) -> bool {
    set.iter().any(|g| g.is_same_node(Some(node)))
}

/// 更新の前の (キー, 行の根)。
fn snapshot(list: &TemplateList) -> Vec<(String, Element)> {
    list.keys()
        .iter()
        .map(str::to_owned)
        .zip(list.rows().iter().map(|r| r.root().clone()))
        .collect()
}

/// 更新で消えた行の根を、退場中のゴーストとしてコンテナの末尾へ戻す。
fn ghostify(container: &Element, removed: Vec<Element>) -> Vec<Element> {
    for g in &removed {
        g.set_attribute("inert", "").unwrap();
        g.set_attribute("aria-hidden", "true").unwrap();
        g.set_attribute("data-state", "exiting").unwrap();
        g.set_attribute("style", "position:absolute").unwrap();
        container.append_child(g).unwrap();
    }
    removed
}

/// ゴーストを除いた子が、`list` の行と順序・同一性・内容で一致すること。
fn assert_rows(container: &Element, list: &TemplateList, ghosts: &[Element]) {
    let live: Vec<Node> = children(container)
        .into_iter()
        .filter(|c| !in_set(ghosts, c))
        .collect();
    assert_eq!(live.len(), list.len(), "live child count");
    for (i, node) in live.iter().enumerate() {
        assert!(node.is_same_node(Some(list.rows()[i].root())), "row {i}");
        let li: &Element = node.dyn_ref().unwrap();
        assert_eq!(
            li.get_attribute("data-k").unwrap(),
            list.keys().get(i).unwrap()
        );
        assert_eq!(li.text_content().unwrap(), list.keys().get(i).unwrap());
    }
}

/// 更新して、消えた行をゴーストとして足す。残る行の根が使い回されることも確かめる。
fn step(container: &Element, list: &mut TemplateList, ghosts: &mut Vec<Element>, next: &[u32]) {
    let old = snapshot(list);
    let keys = keys_of(next);
    list.update(&doc(), &keys, fill(keys.clone())).unwrap();
    let mut removed = Vec::new();
    for (k, root) in &old {
        match list.keys().iter().position(|n| n == k) {
            Some(i) => assert!(list.rows()[i].root().is_same_node(Some(root)), "reuse {k}"),
            None => removed.push(root.clone()),
        }
    }
    ghosts.retain(|g| is_child(container, g));
    ghosts.extend(ghostify(container, removed));
    assert_rows(container, list, ghosts);
}

fn setup(initial: &[u32]) -> (Element, TemplateList, Vec<Element>) {
    let (container, mut list) = new_list();
    let mut ghosts = Vec::new();
    step(&container, &mut list, &mut ghosts, initial);
    (container, list, ghosts)
}

#[wasm_bindgen_test]
fn updates_keep_ghost_and_rows_correct() {
    let (c, mut list, mut ghosts) = setup(&[1, 2, 3, 4, 5, 6]);
    step(&c, &mut list, &mut ghosts, &[1, 2, 4, 5, 6]);
    assert_eq!(ghosts.len(), 1);
    let ghost: Node = ghosts[0].clone().into();
    for next in [
        vec![1, 2, 4, 7, 5, 6],
        vec![1, 2, 4, 7, 5, 6, 8],
        vec![9, 1, 2, 4, 7, 5, 6, 8],
        vec![9, 2, 1, 4, 7, 5, 6, 8],
        vec![9, 1, 4, 7, 5, 6, 8, 2],
        vec![9, 4, 7, 6, 8, 2],
        vec![9, 4, 7, 6, 8, 2],
    ] {
        step(&c, &mut list, &mut ghosts, &next);
        assert!(is_child(&c, &ghost), "ghost stays connected");
    }
}

#[wasm_bindgen_test]
fn append_with_no_anchor_lands_after_ghost() {
    let (c, mut list, mut ghosts) = setup(&[1, 2, 3]);
    step(&c, &mut list, &mut ghosts, &[1, 3]);
    let ghost: Node = ghosts[0].clone().into();
    step(&c, &mut list, &mut ghosts, &[1, 3, 4]);
    let added = list.rows()[2].root().clone();
    assert!(index_of(&c, &added) > index_of(&c, &ghost));
}

#[wasm_bindgen_test]
async fn same_key_returning_during_exit_is_a_new_row() {
    let (c, mut list, mut ghosts) = setup(&[1, 2, 3]);
    step(&c, &mut list, &mut ghosts, &[1, 2]);
    let ghost = ghosts[0].clone();
    let g = ghost.clone();
    set_timeout_once("ghost-same-key", 20, move || g.remove()).unwrap();
    step(&c, &mut list, &mut ghosts, &[1, 2, 3]);
    assert!(!list.rows()[2].root().is_same_node(Some(&ghost)));
    assert!(is_child(&c, &ghost));
    sleep(80).await;
    assert!(!is_child(&c, &ghost));
    ghosts.clear();
    assert_rows(&c, &list, &ghosts);
    assert_eq!(children(&c).len(), 3);
}

#[wasm_bindgen_test]
async fn bulk_clear_removes_ghosts_and_stale_timers_are_harmless() {
    // (a) N 件から 0 件
    let (c, mut list, mut ghosts) = setup(&[1, 2, 3]);
    step(&c, &mut list, &mut ghosts, &[1, 3]);
    let ghost = ghosts[0].clone();
    let g = ghost.clone();
    set_timeout_once("ghost-bulk-a", 20, move || g.remove()).unwrap();
    let old = snapshot(&list);
    list.update(&doc(), &keys_of(&[]), fill(vec![])).unwrap();
    assert!(!is_child(&c, &ghost));
    assert_eq!(children(&c).len(), 0);
    // 0 件にした更新で消えた行をゴーストへ戻し、0 件から作り直す。
    let mut ghosts = ghostify(&c, old.into_iter().map(|(_, r)| r).collect());
    let keys = keys_of(&[5, 6, 7]);
    list.update(&doc(), &keys, fill(keys.clone())).unwrap();
    assert!(ghosts.iter().all(|g| is_child(&c, g)));
    assert_rows(&c, &list, &ghosts);
    let first_row: Node = list.rows()[0].root().clone().into();
    for g in &ghosts {
        assert!(index_of(&c, g) < index_of(&c, &first_row));
    }
    sleep(60).await;
    assert_rows(&c, &list, &ghosts);
    ghosts.clear();

    // (b) 前回のキーが 1 つも残らない全置換
    let (c, mut list, mut ghosts) = setup(&[1, 2, 3]);
    step(&c, &mut list, &mut ghosts, &[1, 2]);
    let ghost = ghosts[0].clone();
    let keys = keys_of(&[7, 8]);
    list.update(&doc(), &keys, fill(keys.clone())).unwrap();
    assert!(!is_child(&c, &ghost));
    assert_eq!(children(&c).len(), 2);
    assert_rows(&c, &list, &[]);

    // (c) clear()
    let (c, mut list, mut ghosts) = setup(&[1, 2, 3]);
    step(&c, &mut list, &mut ghosts, &[1, 2]);
    let ghost = ghosts[0].clone();
    list.clear();
    assert!(!is_child(&c, &ghost));
    assert_eq!(children(&c).len(), 0);
    assert!(list.is_empty());
    let mut none = Vec::new();
    step(&c, &mut list, &mut none, &[1]);
}

#[wasm_bindgen_test]
async fn failure_after_validation_clears_ghosts_and_recovers() {
    let (c, mut list, mut ghosts) = setup(&[1, 2, 3]);
    step(&c, &mut list, &mut ghosts, &[1, 2]);
    let ghost = ghosts[0].clone();
    let g = ghost.clone();
    set_timeout_once("ghost-fail", 20, move || g.remove()).unwrap();
    let keys = keys_of(&[1, 2]);
    let r = list.update(&doc(), &keys, |_, _| Err(JsValue::from_str("boom")));
    assert!(matches!(r, Err(TemplateListError::Dom(_))));
    assert_eq!(children(&c).len(), 0);
    assert!(list.is_empty());
    assert!(!is_child(&c, &ghost));
    sleep(60).await;
    let mut none = Vec::new();
    step(&c, &mut list, &mut none, &[1, 2, 3]);
    assert_eq!(children(&c).len(), 3);
}

#[wasm_bindgen_test]
fn key_validation_failure_leaves_dom_and_ghost_untouched() {
    let (c, mut list, mut ghosts) = setup(&[1, 2, 3]);
    step(&c, &mut list, &mut ghosts, &[1, 3]);
    let before = children(&c);
    let keys_before = list.keys().to_vec();
    for bad in [vec!["k1", "k1"], vec![""]] {
        let r = list.update(&doc(), &bad, fill(vec![]));
        assert!(matches!(r, Err(TemplateListError::Key(_))));
        let after = children(&c);
        assert_eq!(after.len(), before.len());
        for (a, b) in after.iter().zip(&before) {
            assert!(a.is_same_node(Some(b)));
        }
        assert_eq!(list.keys(), keys_before.as_slice());
    }
    assert_rows(&c, &list, &ghosts);
}

#[wasm_bindgen_test]
async fn exit_timers_remove_only_ghosts() {
    let (c, mut list, mut ghosts) = setup(&[1, 2, 3, 4]);
    step(&c, &mut list, &mut ghosts, &[1, 2, 4]);
    let g1 = ghosts[0].clone();
    let g = g1.clone();
    set_timeout_once("ghost-timer-1", 20, move || g.remove()).unwrap();
    step(&c, &mut list, &mut ghosts, &[1, 5, 4]);
    let g2 = ghosts
        .iter()
        .find(|g| !g.is_same_node(Some(&g1)))
        .unwrap()
        .clone();
    let g = g2.clone();
    set_timeout_once("ghost-timer-2", 20, move || g.remove()).unwrap();
    step(&c, &mut list, &mut ghosts, &[4, 1, 5, 6]);
    assert!(is_child(&c, &g1) && is_child(&c, &g2));
    sleep(80).await;
    assert!(!is_child(&c, &g1) && !is_child(&c, &g2));
    ghosts.clear();
    assert_rows(&c, &list, &ghosts);
    assert_eq!(children(&c).len(), list.len());
    step(&c, &mut list, &mut ghosts, &[6, 4]);
    assert_eq!(children(&c).len(), 2 + ghosts.len());
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[wasm_bindgen_test]
fn random_transitions_with_ghosts() {
    let (c, mut list) = new_list();
    let mut ghosts: Vec<Element> = Vec::new();
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut cur: Vec<u32> = Vec::new();
    for _ in 0..300 {
        let mut next: Vec<u32> = if rng.next().is_multiple_of(3) {
            (0..10u32)
                .filter(|_| rng.next().is_multiple_of(2))
                .collect()
        } else {
            cur.iter()
                .copied()
                .filter(|_| !rng.next().is_multiple_of(4))
                .collect()
        };
        for _ in 0..(rng.next() % 3) {
            let v = (rng.next() % 12) as u32;
            if !next.contains(&v) {
                let at = (rng.next() as usize) % (next.len() + 1);
                next.insert(at, v);
            }
        }
        for i in (1..next.len()).rev() {
            if rng.next().is_multiple_of(5) {
                next.swap(i, (rng.next() as usize) % (i + 1));
            }
        }
        let bulk = !cur.is_empty() && cur.iter().all(|k| !next.contains(k));
        let prior = ghosts.clone();
        step(&c, &mut list, &mut ghosts, &next);
        // 消えた行から作られた新しいゴーストを除き、前から居たゴーストの生死を確かめる。
        for g in &prior {
            assert_eq!(is_child(&c, g), !bulk, "bulk={bulk}");
        }
        while ghosts.len() > 8 {
            ghosts.remove(0).remove();
        }
        assert_rows(&c, &list, &ghosts);
        cur = next;
    }
}
