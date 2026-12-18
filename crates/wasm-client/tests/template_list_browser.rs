//! `TemplateList`（イシュー #4375）の実ブラウザ受け入れテスト。
//!
//! 並べ替えの網羅（順序・キー・行の使い回し）、一覧更新で接続済みノードへ読み出し API を
//! 呼ばないこと、高速経路の DOM 変異数、キー検証の fail-closed、失敗時の全消去回復を確かめる。

#![cfg(target_arch = "wasm32")]

use fandhe_frontend_core::keyed::KeyedListError;
use fandhe_frontend_core::{template, Template};
use fandhe_frontend_wasm_client::{
    ParsedTemplate, TemplateInstance, TemplateList, TemplateListError,
};
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;
use web_sys::{Document, Element, MutationObserver, MutationObserverInit, Node};

wasm_bindgen_test_configure!(run_in_browser);

const ROW: Template = template!("li"("data-k" = bind)[text]);

// 固定のテスト用 JS（外部入力は評価しない）。接続済みノードへの読み出しだけを数える。
#[wasm_bindgen(inline_js = r#"
const GETTERS = {
  node: ['firstChild', 'lastChild', 'nextSibling', 'previousSibling', 'childNodes',
         'parentNode', 'parentElement', 'textContent', 'nodeValue'],
  element: ['children', 'firstElementChild', 'lastElementChild', 'nextElementSibling',
            'previousElementSibling', 'childElementCount'],
};
const METHODS = ['getAttribute', 'hasAttribute', 'querySelector', 'querySelectorAll', 'hasChildNodes'];
export function spy_start() {
  const connected = Object.getOwnPropertyDescriptor(Node.prototype, 'isConnected').get;
  const s = { count: 0, undo: [] };
  const hook = (proto, name) => {
    let p = proto;
    while (p && !Object.getOwnPropertyDescriptor(p, name)) p = Object.getPrototypeOf(p);
    if (!p) return;
    const d = Object.getOwnPropertyDescriptor(p, name);
    if (d.get) {
      Object.defineProperty(p, name, {
        configurable: true,
        get() { if (connected.call(this)) s.count += 1; return d.get.call(this); },
        set: d.set,
      });
    } else if (typeof d.value === 'function') {
      Object.defineProperty(p, name, {
        configurable: true, writable: true,
        value: function (...a) { if (connected.call(this)) s.count += 1; return d.value.apply(this, a); },
      });
    }
    s.undo.push([p, name, d]);
  };
  for (const n of GETTERS.node) hook(Node.prototype, n);
  for (const n of GETTERS.element) hook(Element.prototype, n);
  for (const n of METHODS) hook(Element.prototype, n);
  globalThis.__fwListSpy = s;
}
export function spy_stop() {
  const s = globalThis.__fwListSpy;
  for (const [p, n, d] of s.undo.reverse()) Object.defineProperty(p, n, d);
  return s.count;
}
export function spy_count() { return globalThis.__fwListSpy.count; }
"#)]
extern "C" {
    fn spy_start();
    fn spy_stop() -> u32;
    fn spy_count() -> u32;
}

fn doc() -> Document {
    web_sys::window().unwrap().document().unwrap()
}

fn new_list() -> TemplateList {
    let container = doc().create_element("ul").unwrap();
    doc().body().unwrap().append_child(&container).unwrap();
    let tpl = ParsedTemplate::new(&doc(), ROW).unwrap();
    TemplateList::new(container, tpl)
}

fn container(list: &TemplateList) -> Element {
    list.rows()[0].root().parent_element().unwrap()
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

fn update(list: &mut TemplateList, keys: &[String]) -> Result<(), TemplateListError> {
    list.update(&doc(), keys, fill(keys.to_vec()))
}

fn keys_of(v: &[u32]) -> Vec<String> {
    v.iter().map(|k| format!("k{k}")).collect()
}

/// コンテナ直下の `data-k` を順に読む（計測区間の外で使う）。
fn dom_keys(el: &Element) -> Vec<String> {
    let nodes = el.child_nodes();
    (0..nodes.length())
        .map(|i| {
            let li: Element = nodes.item(i).unwrap().dyn_into().unwrap();
            assert_eq!(
                li.text_content().unwrap(),
                li.get_attribute("data-k").unwrap()
            );
            li.get_attribute("data-k").unwrap()
        })
        .collect()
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

fn observe(
    el: &Element,
    attrs: bool,
) -> (
    MutationObserver,
    wasm_bindgen::closure::Closure<dyn FnMut(JsValue, JsValue)>,
) {
    let cb = wasm_bindgen::closure::Closure::<dyn FnMut(JsValue, JsValue)>::new(|_, _| {});
    let obs = MutationObserver::new(cb.as_ref().unchecked_ref()).unwrap();
    let init = MutationObserverInit::new();
    init.set_child_list(true);
    if attrs {
        init.set_attributes(true);
        init.set_character_data(true);
        init.set_subtree(true);
    }
    obs.observe_with_options(el, &init).unwrap();
    (obs, cb)
}

/// `f` 実行中の記録件数。
fn records(el: &Element, attrs: bool, f: impl FnOnce()) -> u32 {
    let (obs, _cb) = observe(el, attrs);
    f();
    let n = obs.take_records().length();
    obs.disconnect();
    n
}

#[wasm_bindgen_test]
fn random_transitions_match_expected_order_and_reuse_rows() {
    let mut list = new_list();
    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    update(&mut list, &keys_of(&[0])).unwrap();
    let el = container(&list);
    for step in 0..400 {
        let n = (rng.next() % 30) as usize;
        let mut pool: Vec<u32> = (0..40).collect();
        let mut next = Vec::new();
        for _ in 0..n {
            let at = (rng.next() % pool.len() as u64) as usize;
            next.push(pool.swap_remove(at));
        }
        let next = keys_of(&next);
        let before: Vec<(String, Element)> = list
            .keys()
            .iter()
            .map(str::to_owned)
            .zip(list.rows().iter().map(|r| r.root().clone()))
            .collect();
        update(&mut list, &next).unwrap();
        assert_eq!(list.keys(), next.as_slice(), "step {step}");
        assert_eq!(list.len(), next.len());
        if !next.is_empty() {
            assert_eq!(container(&list), el);
        }
        assert_eq!(dom_keys(&el), next, "step {step}");
        for (i, k) in next.iter().enumerate() {
            if let Some((_, prev)) = before.iter().find(|(bk, _)| bk == k) {
                let node: &Node = list.rows()[i].root().as_ref();
                assert!(
                    node.is_same_node(Some(prev.as_ref())),
                    "step {step} key {k}"
                );
            }
        }
    }
}

#[wasm_bindgen_test]
fn update_paths_do_not_read_connected_nodes() {
    let mut list = new_list();
    let base: Vec<u32> = (0..50).collect();

    spy_start();
    update(&mut list, &keys_of(&base)).unwrap(); // 空から作成
    let mut swapped = base.clone();
    swapped.swap(1, 48);
    update(&mut list, &keys_of(&swapped)).unwrap(); // swap
    update(&mut list, &keys_of(&swapped)).unwrap(); // 同順の値更新
    let mut removed = swapped.clone();
    removed.remove(10);
    update(&mut list, &keys_of(&removed)).unwrap(); // remove
    let mut appended = removed.clone();
    appended.push(100);
    appended.insert(0, 101);
    update(&mut list, &keys_of(&appended)).unwrap(); // 先頭・末尾追加
    let reversed: Vec<u32> = appended.iter().rev().copied().collect();
    update(&mut list, &keys_of(&reversed)).unwrap(); // 逆順
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for _ in 0..50 {
        let mut v: Vec<u32> = (0..60).filter(|_| !rng.next().is_multiple_of(3)).collect();
        for i in (1..v.len()).rev() {
            v.swap(i, (rng.next() % (i as u64 + 1)) as usize);
        }
        update(&mut list, &keys_of(&v)).unwrap(); // ランダム
    }
    update(&mut list, &keys_of(&[200, 201, 202])).unwrap(); // 全置換
    let reads = spy_stop();
    assert_eq!(reads, 0);

    // 計測が働くことの確認（読めば数えられる）。
    spy_start();
    let el = container(&list);
    let _ = el.first_child();
    assert!(spy_count() >= 1);
    spy_stop();

    spy_start();
    list.clear();
    assert_eq!(spy_stop(), 0);
}

#[wasm_bindgen_test]
fn fast_paths_have_expected_mutation_counts() {
    let mut list = new_list();
    let base: Vec<u32> = (0..100).collect();
    update(&mut list, &keys_of(&[0])).unwrap();
    let el = container(&list);

    // 空から N 件は fragment 挿入 1 回（既存 1 件は消えるので 2 回目から数える）。
    list.clear();
    let n = records(&el, false, || update(&mut list, &keys_of(&base)).unwrap());
    assert_eq!(n, 1);

    let mut appended = base.clone();
    appended.extend(1000..1010);
    assert_eq!(
        records(&el, false, || update(&mut list, &keys_of(&appended))
            .unwrap()),
        1
    );

    let mut swapped = appended.clone();
    swapped.swap(3, 90);
    // 1 回の移動は取り外しと挿入の 2 記録。swap は移動 2 回。
    assert_eq!(
        records(&el, false, || update(&mut list, &keys_of(&swapped))
            .unwrap()),
        4
    );

    // 同順の値更新は構造も属性・テキストも変えない。
    assert_eq!(
        records(&el, true, || update(&mut list, &keys_of(&swapped)).unwrap()),
        0
    );

    let mut removed = swapped.clone();
    removed.remove(5);
    assert_eq!(
        records(&el, false, || update(&mut list, &keys_of(&removed))
            .unwrap()),
        1
    );

    assert_eq!(records(&el, false, || list.clear()), 1);
    assert!(list.is_empty());
}

#[wasm_bindgen_test]
fn invalid_keys_leave_dom_and_state_untouched() {
    let mut list = new_list();
    update(&mut list, &keys_of(&[1, 2, 3])).unwrap();
    let el = container(&list);
    let before = dom_keys(&el);

    let dup = vec!["a".to_string(), "b".to_string(), "a".to_string()];
    match update(&mut list, &dup) {
        Err(TemplateListError::Key(KeyedListError::DuplicateKey {
            first_index: 0,
            duplicate_index: 2,
        })) => {}
        other => panic!("unexpected: {other:?}"),
    }
    let empty = vec!["a".to_string(), String::new()];
    assert!(matches!(
        update(&mut list, &empty),
        Err(TemplateListError::Key(KeyedListError::EmptyKey {
            index: 1
        }))
    ));
    assert_eq!(dom_keys(&el), before);
    assert_eq!(list.keys(), keys_of(&[1, 2, 3]).as_slice());
    update(&mut list, &keys_of(&[3, 2, 1])).unwrap();
    assert_eq!(dom_keys(&el), keys_of(&[3, 2, 1]));
}

#[wasm_bindgen_test]
fn fill_failure_clears_container_and_recovers() {
    let mut list = new_list();
    update(&mut list, &keys_of(&[1, 2, 3])).unwrap();
    let el = container(&list);

    let next = keys_of(&[3, 4, 1, 5]);
    let mut inner = fill(next.clone());
    let result = list.update(&doc(), &next, |i, row| {
        if next.get(i).map(String::as_str) == Some("k4") {
            Err(JsValue::from_str("boom"))
        } else {
            inner(i, row)
        }
    });
    assert!(matches!(result, Err(TemplateListError::Dom(_))));
    assert_eq!(el.child_nodes().length(), 0);
    assert!(list.keys().is_empty() && list.is_empty());

    update(&mut list, &keys_of(&[7, 8])).unwrap();
    assert_eq!(dom_keys(&el), keys_of(&[7, 8]));
}

#[wasm_bindgen_test]
fn values_are_written_only_through_bound_values() {
    let mut list = new_list();
    update(&mut list, &keys_of(&[1])).unwrap();
    let el = container(&list);
    // `<` を含む値はテキストとして書かれ、要素にならない。
    let keys = vec!["<b>x</b>".to_string()];
    update(&mut list, &keys).unwrap();
    assert_eq!(el.child_nodes().length(), 1);
    let li: Element = el.first_child().unwrap().dyn_into().unwrap();
    assert_eq!(li.child_element_count(), 0);
    assert_eq!(li.text_content().unwrap(), "<b>x</b>");
}

#[wasm_bindgen_test]
fn same_key_update_keeps_rows_and_fill_runs_once_per_row() {
    let mut list = new_list();
    let keys = keys_of(&[1, 2, 3]);
    update(&mut list, &keys).unwrap();
    let el = container(&list);
    let roots: Vec<Node> = list
        .rows()
        .iter()
        .map(|r| r.root().clone().into())
        .collect();

    let mut calls = 0;
    let mut inner = fill(keys.clone());
    list.update(&doc(), &keys, |i, row| {
        calls += 1;
        inner(i, row)
    })
    .unwrap();
    assert_eq!(calls, 3);
    assert_eq!(list.keys(), keys.as_slice());
    for (row, root) in list.rows().iter().zip(&roots) {
        assert!(row.root().is_same_node(Some(root)));
    }
    assert_eq!(dom_keys(&el), keys);
}

#[wasm_bindgen_test]
fn same_key_update_after_fail_closed_rebuilds() {
    let mut list = new_list();
    let keys = keys_of(&[1, 2]);
    update(&mut list, &keys).unwrap();
    let el = container(&list);
    let result = list.update(&doc(), &keys, |_, _| Err(JsValue::from_str("boom")));
    assert!(matches!(result, Err(TemplateListError::Dom(_))));
    assert!(list.keys().is_empty());
    update(&mut list, &keys).unwrap();
    assert_eq!(dom_keys(&el), keys);
    assert_eq!(list.keys(), keys.as_slice());
}

#[wasm_bindgen_test]
fn empty_key_update_succeeds_and_empty_string_key_is_rejected() {
    let mut list = new_list();
    let none: Vec<String> = Vec::new();
    update(&mut list, &none).unwrap();
    update(&mut list, &none).unwrap();
    assert!(list.keys().is_empty());
    assert!(list.rows().is_empty());

    let empty = vec![String::new()];
    assert!(matches!(
        update(&mut list, &empty),
        Err(TemplateListError::Key(KeyedListError::EmptyKey {
            index: 0
        }))
    ));
    assert!(list.keys().is_empty());
    assert!(list.rows().is_empty());
}

#[wasm_bindgen_test]
fn create_with_varying_value_lengths_keeps_content_and_prev_values() {
    let mut list = new_list();
    let keys: Vec<String> = [3usize, 60, 5, 5000, 2, 80, 9000, 1]
        .iter()
        .enumerate()
        .map(|(i, n)| format!("{i}{}", "x".repeat(*n)))
        .collect();
    update(&mut list, &keys).unwrap();
    let el = container(&list);
    assert_eq!(dom_keys(&el), keys);

    // 前回値が保持されていれば、同じ値での更新は DOM を書き換えない。
    let n = records(&el, true, || update(&mut list, &keys).unwrap());
    assert_eq!(n, 0);
    assert_eq!(dom_keys(&el), keys);
}
