//! `<template>` 実体化ランタイム（イシュー #4374）の実ブラウザ受け入れテスト。
//!
//! 実パースとの path の一致、複製の独立性、同値スキップ（URL 属性を除く）、
//! 不合格 URL の除去、テキストの escape、path と種別が一致しない束縛の拒否を確かめる。

#![cfg(target_arch = "wasm32")]

use fandhe_frontend_core::{template, Template};
use fandhe_frontend_wasm_client::{ParsedTemplate, TemplateInstance};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;
use web_sys::{Document, MutationObserver, MutationObserverInit};

wasm_bindgen_test_configure!(run_in_browser);

const ROW: Template =
    template!("tr"("class" = bind)[("td"[text])("td"[("a"("href" = bind, "title" = bind)[text])])]);
const ROOT_ATTR: Template = template!("div"("id" = bind)["x"]);
const MULTI: Template = template!("p"[text ("b"[text]) text]);
const IMG: Template = template!("div"[("img"("srcset" = bind)[])]);
const OTHER: Template = template!("span"[text]);

fn doc() -> Document {
    web_sys::window().unwrap().document().unwrap()
}

fn inst(t: Template) -> TemplateInstance {
    ParsedTemplate::new(&doc(), t)
        .unwrap()
        .instantiate()
        .unwrap()
}

/// 観測を始め、`f` 実行後の記録件数を返す。
fn count_records(root: &web_sys::Element, f: impl FnOnce()) -> u32 {
    let cb = wasm_bindgen::closure::Closure::<dyn FnMut(JsValue, JsValue)>::new(|_, _| {});
    let obs = MutationObserver::new(cb.as_ref().unchecked_ref()).unwrap();
    let init = MutationObserverInit::new();
    init.set_character_data(true);
    init.set_attributes(true);
    init.set_subtree(true);
    init.set_child_list(true);
    obs.observe_with_options(root, &init).unwrap();
    f();
    let n = obs.take_records().length();
    obs.disconnect();
    n
}

fn set(i: &mut TemplateInstance, idx: usize, v: &str) -> bool {
    let b = &i.bindings()[idx];
    i.set(b.checked(v).unwrap()).unwrap()
}

#[wasm_bindgen_test]
fn instantiate_resolves_paths_against_real_parse() {
    for t in [ROW, ROOT_ATTR, MULTI, IMG] {
        let i = inst(t);
        assert_eq!(i.root().outer_html(), t.html());
    }
    let mut i = inst(ROW);
    set(&mut i, 1, "A");
    set(&mut i, 4, "B");
    let tds = i.root().query_selector_all("td").unwrap();
    assert_eq!(tds.length(), 2);
    assert_eq!(
        i.root()
            .query_selector("td > a")
            .unwrap()
            .unwrap()
            .text_content()
            .unwrap(),
        "B"
    );
}

#[wasm_bindgen_test]
fn clones_are_independent() {
    let p = ParsedTemplate::new(&doc(), OTHER).unwrap();
    let mut a = p.instantiate().unwrap();
    let b = p.instantiate().unwrap();
    set(&mut a, 0, "left");
    assert_eq!(a.root().text_content().unwrap(), "left");
    assert_eq!(b.root().text_content().unwrap(), " ");
}

#[wasm_bindgen_test]
fn text_and_attr_same_value_is_skipped() {
    let mut i = inst(ROW);
    assert!(set(&mut i, 1, "v"));
    assert!(set(&mut i, 0, "c1"));
    let root = i.root().clone();
    let n = count_records(&root, || {
        assert!(!set(&mut i, 1, "v"));
        assert!(!set(&mut i, 0, "c1"));
    });
    assert_eq!(n, 0);
    let n = count_records(&root, || {
        assert!(set(&mut i, 1, "w"));
        assert!(set(&mut i, 0, "c2"));
    });
    assert_eq!(n, 2);
}

#[wasm_bindgen_test]
fn first_set_always_writes_even_for_placeholder_value() {
    let mut i = inst(OTHER);
    assert!(set(&mut i, 0, " "));
}

#[wasm_bindgen_test]
fn url_attr_is_rewritten_even_when_unchanged() {
    let mut i = inst(ROW);
    assert!(set(&mut i, 2, "/ok"));
    let root = i.root().clone();
    let n = count_records(&root, || {
        assert!(set(&mut i, 2, "/ok"));
        assert!(set(&mut i, 2, "/ok"));
    });
    assert_eq!(n, 2);

    let mut s = inst(IMG);
    assert!(set(&mut s, 0, "/a.png 1x"));
    let root = s.root().clone();
    let n = count_records(&root, || {
        assert!(set(&mut s, 0, "/a.png 1x"));
    });
    assert_eq!(n, 1);
}

#[wasm_bindgen_test]
fn xss_rejected_url_is_cleared_and_next_set_writes() {
    let mut i = inst(ROW);
    set(&mut i, 2, "/ok");
    let b = i.bindings()[2];
    assert!(b.checked("javascript:alert(1)").is_none());
    i.clear(&b).unwrap();
    let a = i.root().query_selector("a").unwrap().unwrap();
    assert!(!a.has_attribute("href"));
    assert!(set(&mut i, 2, "/ok"));
    assert_eq!(a.get_attribute("href").unwrap(), "/ok");
}

#[wasm_bindgen_test]
fn escape_text_payload_stays_text() {
    let mut i = inst(MULTI);
    let before = i.root().child_nodes().length();
    set(&mut i, 0, "<img src=x onerror=alert(1)>");
    set(&mut i, 1, "<script>alert(1)</script>");
    assert_eq!(i.root().child_nodes().length(), before);
    assert!(i.root().query_selector("img, script").unwrap().is_none());
    assert!(i
        .root()
        .text_content()
        .unwrap()
        .contains("<script>alert(1)</script>"));
}

#[wasm_bindgen_test]
fn foreign_binding_is_rejected_without_dom_change() {
    let mut i = inst(ROW);
    let before = i.root().outer_html();
    let foreign = &OTHER.bindings()[0];
    assert!(i.set(foreign.checked("zzz").unwrap()).is_err());
    assert_eq!(i.root().outer_html(), before);
}

#[wasm_bindgen_test]
fn set_at_rejects_foreign_binding_without_dom_change() {
    let mut i = inst(ROW);
    let before = i.root().outer_html();
    let foreign = &OTHER.bindings()[0];
    for hint in 0..=ROW.bindings().len() {
        assert!(i.set_at(hint, foreign.checked("zzz").unwrap()).is_err());
    }
    assert_eq!(i.root().outer_html(), before);
}

#[wasm_bindgen_test]
fn set_at_with_correct_index_matches_set() {
    let mut i = inst(ROW);
    let b = i.bindings()[0];
    assert!(i.set_at(0, b.checked("x").unwrap()).unwrap());
    let root = i.root().clone();
    let n = count_records(&root, || {
        assert!(!i.set_at(0, b.checked("x").unwrap()).unwrap());
    });
    assert_eq!(n, 0);
}

#[wasm_bindgen_test]
fn set_at_with_wrong_index_writes_the_matching_slot() {
    let len = ROW.bindings().len();
    for hint in 0..=len + 1 {
        let mut a = inst(ROW);
        let mut b = inst(ROW);
        assert!(set(&mut a, 1, "v"));
        let bind = b.bindings()[1];
        assert!(b.set_at(hint, bind.checked("v").unwrap()).unwrap());
        assert_eq!(a.root().outer_html(), b.root().outer_html());
    }
}

const FIELD: Template = template!("div"[("input"("value" = bind)[])]);

fn input_of(i: &TemplateInstance) -> web_sys::HtmlInputElement {
    i.root()
        .first_element_child()
        .unwrap()
        .dyn_into::<web_sys::HtmlInputElement>()
        .unwrap()
}

#[wasm_bindgen_test]
fn input_value_binding_resets_live_value_and_clear_empties_it() {
    let mut i = inst(FIELD);
    let input = input_of(&i);
    set(&mut i, 0, "a");
    input.set_value("abc");
    assert!(set(&mut i, 0, ""));
    assert_eq!(input.value(), "");
    input.set_value("typed");
    let b = i.bindings()[0];
    set(&mut i, 0, "z");
    input.set_value("typed");
    i.clear(&b).unwrap();
    assert_eq!(input.value(), "");
    assert!(input.get_attribute("value").is_none());
}

#[wasm_bindgen_test]
fn input_value_binding_keeps_caret_when_value_is_unchanged() {
    let mut i = inst(FIELD);
    let input = input_of(&i);
    doc().body().unwrap().append_child(i.root()).unwrap();
    set(&mut i, 0, "abcd");
    input.set_value("abcd");
    input.set_selection_range(2, 2).unwrap();
    set(&mut i, 0, "abcd");
    assert_eq!(input.selection_start().unwrap(), Some(2));
    // 前回値と異なるが DOM の値と同じ値を書いても、キャレットは動かない。
    set(&mut i, 0, "abc");
    input.set_value("aXbc");
    input.set_selection_range(2, 2).unwrap();
    set(&mut i, 0, "aXbc");
    assert_eq!(input.value(), "aXbc");
    assert_eq!(input.selection_start().unwrap(), Some(2));
    i.root().remove();
}

const FILE_FIELD: Template = template!("div"[("input"("type" = "file", "value" = bind)[])]);

#[wasm_bindgen_test]
fn file_input_value_binding_does_not_touch_live_value() {
    let mut i = inst(FILE_FIELD);
    let input = input_of(&i);
    // file 入力へ非空の値を代入すると例外になるため、属性だけを書いて live value には触れない。
    assert!(set(&mut i, 0, "c:/fake/path.txt"));
    assert_eq!(
        input.get_attribute("value").as_deref(),
        Some("c:/fake/path.txt")
    );
    assert_eq!(input.value(), "");
    let b = i.bindings()[0];
    i.clear(&b).unwrap();
    assert!(input.get_attribute("value").is_none());
}

#[wasm_bindgen_test]
fn middle_binding_resize_keeps_neighbours_and_same_value_skip() {
    let mut i = inst(MULTI);
    for (idx, v) in [(0, "a"), (1, "日本語"), (2, "z")] {
        assert!(set(&mut i, idx, v));
    }
    assert!(set(&mut i, 1, "😀😀 longer value"));
    assert!(set(&mut i, 1, "s"));
    assert_eq!(i.root().text_content().unwrap(), "asz");
    assert!(!set(&mut i, 0, "a"));
    assert!(!set(&mut i, 1, "s"));
    assert!(!set(&mut i, 2, "z"));
    assert!(set(&mut i, 0, "aaa"));
    assert!(!set(&mut i, 2, "z"));
    assert_eq!(i.root().text_content().unwrap(), "aaasz");
}

#[wasm_bindgen_test]
fn text_clear_then_set_writes_and_empty_set_is_skipped_after_clear() {
    let mut i = inst(MULTI);
    set(&mut i, 0, "a");
    set(&mut i, 1, "bb");
    set(&mut i, 2, "c");
    let b = i.bindings()[0];
    i.clear(&b).unwrap();
    assert!(!set(&mut i, 0, ""));
    assert_eq!(i.root().text_content().unwrap(), "bbc");
    assert!(set(&mut i, 0, "a"));
    assert!(!set(&mut i, 1, "bb"));
    assert!(!set(&mut i, 2, "c"));
    assert_eq!(i.root().text_content().unwrap(), "abbc");
}

#[wasm_bindgen_test]
fn attr_clear_then_set_writes() {
    let mut i = inst(ROW);
    set(&mut i, 0, "c1");
    set(&mut i, 1, "t");
    let b = i.bindings()[0];
    i.clear(&b).unwrap();
    assert!(!i.root().has_attribute("class"));
    assert!(set(&mut i, 0, "c1"));
    assert!(!set(&mut i, 1, "t"));
    assert_eq!(i.root().get_attribute("class").as_deref(), Some("c1"));
}
