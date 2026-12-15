//! `AppState` を `OwnedRuntime` で動かす実ブラウザテスト（mount・hydrate・XSS・IME）。

use fandhe_frontend_core::HtmlWriter;
use fandhe_frontend_interactive::{Action, AppState, Component};
use fandhe_frontend_wasm_full::hydration::{read_hydration_attrs, restore_state};
use fandhe_frontend_wasm_full::owned_app_state::mount_app_state;
use fandhe_frontend_wasm_full::owned_dom::OwnedRuntime;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web_sys::{Document, Element, Event, EventInit, HtmlElement, HtmlInputElement};

fn doc() -> Document {
    web_sys::window().unwrap().document().unwrap()
}

fn q(root: &Element, testid: &str) -> Element {
    root.query_selector(&format!("[data-testid=\"{testid}\"]"))
        .unwrap()
        .unwrap()
}

fn click(root: &Element, testid: &str) {
    q(root, testid).dyn_into::<HtmlElement>().unwrap().click();
}

/// 空の `div#app` を作り直して返す。
fn fresh(id: &str) -> Element {
    for old in ["app", "host", "interactive-root"] {
        if let Some(e) = doc().get_element_by_id(old) {
            e.remove();
        }
    }
    let e = doc().create_element("div").unwrap();
    e.set_id(id);
    doc().body().unwrap().append_child(&e).unwrap();
    e
}

fn ssr_into_host(state: &AppState) -> Element {
    let host = fresh("host");
    let mut w = HtmlWriter::new();
    state.write_owned_for_hydration(&mut w).unwrap();
    host.set_inner_html(&w.finish());
    host
}

fn items(root: &Element) -> Vec<Element> {
    let list = q(root, "item-list").children();
    (0..list.length()).map(|i| list.item(i).unwrap()).collect()
}

fn input_event(el: &Element) {
    let init = EventInit::new();
    init.set_bubbles(true);
    el.dispatch_event(&Event::new_with_event_init_dict("input", &init).unwrap())
        .unwrap();
}

fn sample() -> AppState {
    let mut s = AppState::new();
    s.update(Action::SetDraft("二つ目".into()));
    s.update(Action::AddItem);
    s.update(Action::SetDraft("下書き".into()));
    s
}

#[wasm_bindgen_test]
fn mount_builds_skeleton_and_updates_only_the_diff() {
    fresh("app");
    let rt = mount_app_state("app", AppState::new()).unwrap();
    let root = doc().get_element_by_id("interactive-root").unwrap();
    assert!(root.get_attribute("data-testid").is_some());
    assert_eq!(q(&root, "counter-value").text_content().unwrap(), "0");
    assert_eq!(items(&root).len(), 1);
    let tpl_root = doc()
        .get_element_by_id("interactive-controls")
        .unwrap()
        .first_element_child()
        .unwrap();
    click(&root, "inc-btn");
    assert_eq!(rt.component().counter, 1);
    assert_eq!(q(&root, "counter-value").text_content().unwrap(), "1");
    assert!(doc()
        .get_element_by_id("interactive-controls")
        .unwrap()
        .first_element_child()
        .unwrap()
        .is_same_node(Some(&tpl_root)));
}

#[wasm_bindgen_test]
fn form_and_list_work_and_input_value_is_reset() {
    fresh("app");
    let rt = mount_app_state("app", AppState::new()).unwrap();
    let root = doc().get_element_by_id("interactive-root").unwrap();
    let input: HtmlInputElement = q(&root, "draft-input").dyn_into().unwrap();
    input.set_value("追加分");
    input_event(&input);
    assert_eq!(rt.component().draft, "追加分");
    let first = items(&root)[0].clone();
    click(&root, "add-btn");
    assert_eq!(input.value(), "");
    let rows = items(&root);
    assert_eq!(rows.len(), 2);
    assert!(rows[0].is_same_node(Some(&first)));
    assert_eq!(rows[1].text_content().unwrap(), "追加分削除");
    let second = rows[1].clone();
    click(&first, "remove-btn");
    let rows = items(&root);
    assert_eq!(rows.len(), 1);
    assert!(rows[0].is_same_node(Some(&second)));
}

#[wasm_bindgen_test]
fn hydrate_keeps_ssr_nodes() {
    let state = sample();
    let host = ssr_into_host(&state);
    let root = doc().get_element_by_id("interactive-root").unwrap();
    let attrs = read_hydration_attrs(&root);
    let restored: AppState = restore_state(&attrs).unwrap();
    assert_eq!(restored, state);
    let ctrl_root = doc()
        .get_element_by_id("interactive-controls")
        .unwrap()
        .first_element_child()
        .unwrap();
    let rows = items(&root);
    let rt = OwnedRuntime::hydrate("interactive-root", restored).unwrap();
    assert!(doc()
        .get_element_by_id("interactive-controls")
        .unwrap()
        .first_element_child()
        .unwrap()
        .is_same_node(Some(&ctrl_root)));
    for (a, b) in rows.iter().zip(items(&root)) {
        assert!(a.is_same_node(Some(&b)));
    }
    assert_eq!(items(&root).len(), 2);
    click(&root, "inc-btn");
    assert_eq!(q(&root, "counter-value").text_content().unwrap(), "1");
    click(&items(&root)[0], "remove-btn");
    assert_eq!(items(&root).len(), 1);
    assert_eq!(rt.component().items, ["二つ目"]);
    host.remove();
}

#[wasm_bindgen_test]
fn mount_and_hydrate_produce_equal_containers() {
    let state = sample();
    let app = fresh("app");
    let _rt = mount_app_state("app", state.clone()).unwrap();
    let ids = ["interactive-controls", "interactive-items"];
    let mounted: Vec<Element> = ids
        .iter()
        .map(|id| {
            doc()
                .get_element_by_id(id)
                .unwrap()
                .clone_node_with_deep(true)
                .unwrap()
                .dyn_into()
                .unwrap()
        })
        .collect();
    app.remove();
    let host = ssr_into_host(&state);
    let _rt = OwnedRuntime::hydrate("interactive-root", state).unwrap();
    for (id, before) in ids.iter().zip(&mounted) {
        let after = doc().get_element_by_id(id).unwrap();
        assert!(before.is_equal_node(Some(&after)), "{id}");
    }
    host.remove();
}

const PAYLOADS: [&str; 3] = [
    "<img src=x onerror=alert(1)>",
    "\"><script>alert(1)</script>",
    "'\" onfocus=alert(1) x=\"",
];

fn no_injected(root: &Element) {
    assert!(root.query_selector("img, script").unwrap().is_none());
    let all = root.query_selector_all("*").unwrap();
    for i in 0..all.length() {
        let el: Element = all.item(i).unwrap().dyn_into().unwrap();
        for n in el.get_attribute_names().iter() {
            let n = n.as_string().unwrap();
            assert!(!n.starts_with("on"), "{n}");
        }
    }
}

#[wasm_bindgen_test]
fn payloads_stay_text_for_mount_and_hydrate() {
    for p in PAYLOADS {
        let mut s = AppState::new();
        s.items = vec![p.to_string()];
        s.draft = p.to_string();
        fresh("app");
        let _rt = mount_app_state("app", s.clone()).unwrap();
        let root = doc().get_element_by_id("interactive-root").unwrap();
        no_injected(&root);
        assert_eq!(items(&root)[0].text_content().unwrap(), format!("{p}削除"));
        let input: HtmlInputElement = q(&root, "draft-input").dyn_into().unwrap();
        assert_eq!(input.value(), p);

        let host = ssr_into_host(&s);
        let root = doc().get_element_by_id("interactive-root").unwrap();
        no_injected(&root);
        let restored: AppState = restore_state(&read_hydration_attrs(&root)).unwrap();
        assert_eq!(restored, s);
        let _rt = OwnedRuntime::hydrate("interactive-root", restored).unwrap();
        no_injected(&root);
        assert_eq!(items(&root)[0].text_content().unwrap(), format!("{p}削除"));
        host.remove();
    }
}

#[wasm_bindgen_test]
fn tampered_template_root_is_rebuilt() {
    let state = AppState::new();
    let host = ssr_into_host(&state);
    let controls = doc().get_element_by_id("interactive-controls").unwrap();
    let before = controls.first_element_child().unwrap();
    before.set_attribute("onclick", "alert(1)").unwrap();
    let _rt = OwnedRuntime::hydrate("interactive-root", state).unwrap();
    let after = controls.first_element_child().unwrap();
    assert!(!after.is_same_node(Some(&before)));
    assert!(!after.has_attribute("onclick"));
    host.remove();
}

#[wasm_bindgen_test]
fn tampered_item_ids_fall_back_and_rebuild_the_list() {
    let mut state = sample();
    state.update(Action::RemoveItem(0));
    let host = ssr_into_host(&state);
    let root = doc().get_element_by_id("interactive-root").unwrap();
    root.set_attribute("data-hydrate-item-ids", "garbage")
        .unwrap();
    let before = items(&root)[0].clone();
    let restored: AppState = restore_state(&read_hydration_attrs(&root)).unwrap();
    assert_eq!(restored.item_ids, [0]);
    let _rt = OwnedRuntime::hydrate("interactive-root", restored).unwrap();
    let rows = items(&root);
    assert_eq!(rows.len(), 1);
    assert!(!rows[0].is_same_node(Some(&before)));
    assert_eq!(
        q(&rows[0], "remove-btn")
            .get_attribute("data-payload")
            .unwrap(),
        "0"
    );
    assert_eq!(rows[0].text_content().unwrap(), "二つ目削除");
    host.remove();
}

#[wasm_bindgen_test]
fn composing_input_is_not_dispatched_until_compositionend() {
    fresh("app");
    let rt = mount_app_state("app", AppState::new()).unwrap();
    let root = doc().get_element_by_id("interactive-root").unwrap();
    let input: HtmlInputElement = q(&root, "draft-input").dyn_into().unwrap();
    input.set_value("にほ");
    let init = web_sys::InputEventInit::new();
    init.set_bubbles(true);
    init.set_is_composing(true);
    input
        .dispatch_event(&web_sys::InputEvent::new_with_event_init_dict("input", &init).unwrap())
        .unwrap();
    assert_eq!(rt.component().draft, "");
    assert_eq!(input.value(), "にほ");
    input.set_value("日本");
    let end = EventInit::new();
    end.set_bubbles(true);
    input
        .dispatch_event(&Event::new_with_event_init_dict("compositionend", &end).unwrap())
        .unwrap();
    assert_eq!(rt.component().draft, "日本");
    assert_eq!(input.value(), "日本");
}

#[cfg(feature = "wasm-bindgen-exports")]
mod entry_owned {
    use super::*;
    use fandhe_frontend_wasm_full::entry;

    #[wasm_bindgen_test]
    fn entry_mount_builds_skeleton_and_updates() {
        fresh("app");
        entry::mount("app").unwrap();
        let root = doc().get_element_by_id("interactive-root").unwrap();
        assert_eq!(q(&root, "counter-value").text_content().unwrap(), "0");
        click(&root, "inc-btn");
        assert_eq!(q(&root, "counter-value").text_content().unwrap(), "1");
    }

    #[wasm_bindgen_test]
    fn entry_hydrate_restores_state_and_keeps_nodes_for_wrapper_root() {
        let state = sample();
        let app = fresh("app");
        let mut w = HtmlWriter::new();
        state.write_owned_for_hydration(&mut w).unwrap();
        app.set_inner_html(&w.finish());
        let root = doc().get_element_by_id("interactive-root").unwrap();
        let rows = items(&root);
        entry::hydrate("app").unwrap();
        for (a, b) in rows.iter().zip(items(&root)) {
            assert!(a.is_same_node(Some(&b)));
        }
        assert_eq!(items(&root).len(), 2);
        click(&root, "inc-btn");
        assert_eq!(q(&root, "counter-value").text_content().unwrap(), "1");
        // 復元した draft（"下書き"）が状態に入っていれば、追加で 3 行目になる。
        click(&root, "add-btn");
        let rows = items(&root);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[2].text_content().unwrap(), "下書き削除");
    }

    #[wasm_bindgen_test]
    fn entry_hydrate_accepts_interactive_root_itself() {
        let state = sample();
        let host = ssr_into_host(&state);
        let root = doc().get_element_by_id("interactive-root").unwrap();
        let before = items(&root)[0].clone();
        entry::hydrate("interactive-root").unwrap();
        assert!(items(&root)[0].is_same_node(Some(&before)));
        assert_eq!(items(&root).len(), 2);
        host.remove();
    }

    #[wasm_bindgen_test]
    fn entry_hydrate_with_tampered_attrs_falls_back_without_injection() {
        // 初期状態と違う状態で SSR し、fallback（初期状態）へ戻ることを確かめる。
        let mut state = sample();
        state.update(Action::Increment);
        state.update(Action::Increment);
        let host = ssr_into_host(&state);
        let root = doc().get_element_by_id("interactive-root").unwrap();
        assert_eq!(q(&root, "counter-value").text_content().unwrap(), "2");
        for (name, _) in read_hydration_attrs(&root) {
            root.set_attribute(&name, PAYLOADS[0]).unwrap();
        }
        entry::hydrate("interactive-root").unwrap();
        no_injected(&root);
        assert_eq!(q(&root, "counter-value").text_content().unwrap(), "0");
        let rows = items(&root);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].text_content().unwrap(), "最初の項目削除");
        host.remove();
    }

    #[wasm_bindgen_test]
    fn entry_hydrate_without_skeleton_builds_it() {
        fresh("app");
        entry::hydrate("app").unwrap();
        let root = doc().get_element_by_id("interactive-root").unwrap();
        click(&root, "inc-btn");
        assert_eq!(q(&root, "counter-value").text_content().unwrap(), "1");
    }
}
