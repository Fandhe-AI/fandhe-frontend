//! `owned_dom`（イシュー #4377/#4400）の実ブラウザ統合テスト。

#![cfg(target_arch = "wasm32")]

#[path = "support/owned_dom_app.rs"]
mod app;

#[path = "support/owned_app_state_cases.rs"]
mod app_state_cases;

#[path = "support/owned_nested_list_app.rs"]
mod nested;

use app::{empty_page, ssr_page, Act, App, HDR, ROW};
use fandhe_frontend_core::Template;
use fandhe_frontend_interactive::Component;
use fandhe_frontend_wasm_full::owned_dom::{
    is_dangerous_attr, write_op, OwnedRuntime, OwnedView, Region, WriteOp,
};
use fandhe_frontend_wasm_full::DispatchOutcome;
use std::borrow::Cow;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web_sys::{Document, Element, Event, EventInit, HtmlElement, HtmlInputElement};

wasm_bindgen_test_configure!(run_in_browser);

fn doc() -> Document {
    web_sys::window().unwrap().document().unwrap()
}

fn by_id(id: &str) -> Element {
    doc().get_element_by_id(id).unwrap()
}

fn texts(list: &Element) -> Vec<String> {
    (0..list.children().length())
        .map(|i| list.children().item(i).unwrap().text_content().unwrap())
        .collect()
}

fn app_with_rows() -> App {
    App {
        n: 2,
        href: "/h".into(),
        label: "L".into(),
        rows: vec![
            ("a".into(), "A".into()),
            ("b".into(), "!B".into()),
            ("c".into(), "C".into()),
        ],
    }
}

#[wasm_bindgen_test]
fn mount_renders_and_click_updates_only_the_diff() {
    empty_page(&doc());
    let rt = OwnedRuntime::mount("root", app_with_rows()).unwrap();
    let hdr = by_id("hdr");
    let root_el = hdr.first_element_child().unwrap();
    assert_eq!(root_el.get_attribute("class").unwrap(), "n2");
    assert_eq!(
        root_el
            .query_selector("span")
            .unwrap()
            .unwrap()
            .text_content()
            .unwrap(),
        "2"
    );
    assert_eq!(
        root_el
            .query_selector("a")
            .unwrap()
            .unwrap()
            .get_attribute("href")
            .unwrap(),
        "/h"
    );
    let list = by_id("list");
    assert_eq!(texts(&list), ["A", "!B", "C"]);
    assert_eq!(
        list.children()
            .item(1)
            .unwrap()
            .get_attribute("class")
            .unwrap(),
        "hot"
    );
    assert!(!list.children().item(0).unwrap().has_attribute("class"));
    let second = list.children().item(1).unwrap();

    let btn: HtmlElement = root_el
        .query_selector("button")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    btn.click();
    assert_eq!(rt.component().n, 3);
    assert!(hdr
        .first_element_child()
        .unwrap()
        .is_same_node(Some(&root_el)));
    assert_eq!(root_el.get_attribute("class").unwrap(), "n3");
    assert!(list.children().item(1).unwrap().is_same_node(Some(&second)));
}

#[wasm_bindgen_test]
fn input_event_dispatches_and_list_reorders_keeping_nodes() {
    empty_page(&doc());
    let rt = OwnedRuntime::mount("root", app_with_rows()).unwrap();
    let input: HtmlInputElement = by_id("hdr")
        .query_selector("input")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    input.set_value("typed<b>");
    let init = EventInit::new();
    init.set_bubbles(true);
    input
        .dispatch_event(&Event::new_with_event_init_dict("input", &init).unwrap())
        .unwrap();
    assert_eq!(rt.component().label, "typed<b>");
    let a = by_id("hdr").query_selector("a").unwrap().unwrap();
    assert_eq!(a.text_content().unwrap(), "typed<b>");
    assert!(a.query_selector("b").unwrap().is_none());

    let list = by_id("list");
    let first = list.children().item(0).unwrap();
    assert_eq!(
        rt.dispatch_action("reverse", ""),
        Ok(DispatchOutcome::Dispatched)
    );
    assert_eq!(texts(&list), ["C", "!B", "A"]);
    assert!(list
        .last_element_child()
        .unwrap()
        .is_same_node(Some(&first)));
    rt.dispatch_action("push", "d|D").unwrap();
    assert_eq!(texts(&list), ["C", "!B", "A", "D"]);
}

#[wasm_bindgen_test]
fn dispatch_outcomes() {
    empty_page(&doc());
    let rt = OwnedRuntime::mount("root", App::default()).unwrap();
    assert_eq!(
        rt.dispatch_action("nope", ""),
        Ok(DispatchOutcome::UnknownAction)
    );
    assert_eq!(
        rt.dispatch_action("push", "no-separator"),
        Ok(DispatchOutcome::UnknownAction)
    );
    let held = rt.component();
    assert_eq!(
        rt.dispatch_action("inc", ""),
        Ok(DispatchOutcome::Reentrant)
    );
    drop(held);
    assert_eq!(rt.component().n, 0);
    assert_eq!(
        rt.dispatch_action("inc", ""),
        Ok(DispatchOutcome::Dispatched)
    );
    assert_eq!(rt.component().n, 1);
}

#[wasm_bindgen_test]
fn xss_unsafe_url_is_not_written_and_attr_is_removed() {
    empty_page(&doc());
    let rt = OwnedRuntime::mount("root", App::default()).unwrap();
    let a = by_id("hdr").query_selector("a").unwrap().unwrap();
    assert!(!a.has_attribute("href"));
    rt.dispatch_action("href", "/ok").unwrap();
    assert_eq!(a.get_attribute("href").unwrap(), "/ok");
    rt.dispatch_action("href", "javascript:alert(1)").unwrap();
    assert!(!a.has_attribute("href"));
}

#[wasm_bindgen_test]
fn hydrate_adopts_matching_ssr_in_place() {
    let app = app_with_rows();
    ssr_page(&doc(), &app);
    let hdr_root = by_id("hdr").first_element_child().unwrap();
    let rows: Vec<Element> = (0..3)
        .map(|i| by_id("list").children().item(i).unwrap())
        .collect();
    let rt = OwnedRuntime::hydrate("root", app).unwrap();
    assert!(by_id("hdr")
        .first_element_child()
        .unwrap()
        .is_same_node(Some(&hdr_root)));
    for (i, r) in rows.iter().enumerate() {
        assert!(by_id("list")
            .children()
            .item(i as u32)
            .unwrap()
            .is_same_node(Some(r)));
    }
    let btn: HtmlElement = hdr_root
        .query_selector("button")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    btn.click();
    assert_eq!(hdr_root.get_attribute("class").unwrap(), "n3");
    rt.dispatch_action("reverse", "").unwrap();
    assert_eq!(texts(&by_id("list")), ["C", "!B", "A"]);
    assert!(rows[0].is_same_node(Some(&by_id("list").last_element_child().unwrap())));
}

#[wasm_bindgen_test]
fn xss_hydrate_rebuilds_when_injected_or_mismatched() {
    // Single: SSR の後に on* 属性が差し込まれた。
    let app = app_with_rows();
    ssr_page(&doc(), &app);
    let old = by_id("hdr").first_element_child().unwrap();
    old.set_attribute("onclick", "alert(1)").unwrap();
    let _rt = OwnedRuntime::hydrate("root", app_with_rows()).unwrap();
    let now = by_id("hdr").first_element_child().unwrap();
    assert!(!now.is_same_node(Some(&old)));
    assert!(!now.has_attribute("onclick"));
    assert_eq!(now.get_attribute("class").unwrap(), "n2");

    // List: 1 行だけ壊れている。
    ssr_page(&doc(), &app);
    let rows: Vec<Element> = (0..3)
        .map(|i| by_id("list").children().item(i).unwrap())
        .collect();
    rows[1].set_text_content(Some("tampered"));
    let _rt2 = OwnedRuntime::hydrate("root", app_with_rows()).unwrap();
    assert_eq!(texts(&by_id("list")), ["A", "!B", "C"]);
    assert!(!by_id("list")
        .children()
        .item(0)
        .unwrap()
        .is_same_node(Some(&rows[0])));

    // List: 件数が違う。
    ssr_page(&doc(), &app);
    by_id("list").first_element_child().unwrap().remove();
    let _rt3 = OwnedRuntime::hydrate("root", app_with_rows()).unwrap();
    assert_eq!(texts(&by_id("list")), ["A", "!B", "C"]);
}

/// 外部が付けた属性（利用者が意図したものを含む）は、更新でも除去・検知されない。
/// 決定記録: `docs/design/csr-dom-ownership-model.md` 追補 #4432、`docs/policy/attribute-output-policy.md` §1。
#[wasm_bindgen_test]
fn external_attrs_are_not_touched_by_updates() {
    empty_page(&doc());
    let rt = OwnedRuntime::mount("root", app_with_rows()).unwrap();
    let hdr_root = by_id("hdr").first_element_child().unwrap();
    let list = by_id("list");
    let row = list.children().item(0).unwrap();
    for el in [&hdr_root, &list, &row] {
        el.set_attribute("onclick", "keep()").unwrap();
        el.set_attribute("data-keep", "1").unwrap();
    }
    rt.dispatch_action("inc", "").unwrap();
    rt.dispatch_action("push", "z|Z").unwrap();
    for el in [&hdr_root, &list, &row] {
        assert_eq!(el.get_attribute("onclick").as_deref(), Some("keep()"));
        assert_eq!(el.get_attribute("data-keep").as_deref(), Some("1"));
    }
}

struct Bad<const K: u8>;
impl<const K: u8> Component for Bad<K> {
    type Action = ();
    fn update(&mut self, _: ()) {}
    fn view(&self) -> fandhe_frontend_core::Node {
        fandhe_frontend_core::text("")
    }
    fn decode_action(_: &str, _: &str) -> Option<()> {
        None
    }
}
const T: Template = HDR;
impl<const K: u8> OwnedView for Bad<K> {
    const REGIONS: &'static [Region] = match K {
        0 => &[Region::Single {
            container: "missing",
            template: T,
        }],
        1 => &[Region::Single {
            container: "outside",
            template: T,
        }],
        2 => &[
            Region::List {
                container: "list",
                row: ROW,
            },
            Region::Single {
                container: "inner",
                template: T,
            },
        ],
        3 => &[
            Region::Single {
                container: "hdr",
                template: T,
            },
            Region::Single {
                container: "hdr",
                template: T,
            },
        ],
        _ => &[],
    };
    fn value(&self, _: usize, _: usize) -> Option<Cow<'_, str>> {
        None
    }
}

#[wasm_bindgen_test]
fn invalid_regions_fail_before_touching_the_dom() {
    empty_page(&doc());
    let outside = doc().create_element("div").unwrap();
    outside.set_id("outside");
    doc().body().unwrap().append_child(&outside).unwrap();
    let inner = doc().create_element("div").unwrap();
    inner.set_id("inner");
    by_id("list").append_child(&inner).unwrap();
    by_id("hdr").set_inner_html("<i>keep</i>");
    assert!(OwnedRuntime::mount("root", Bad::<0>).is_err());
    assert!(OwnedRuntime::mount("root", Bad::<1>).is_err());
    assert!(OwnedRuntime::mount("root", Bad::<2>).is_err());
    assert!(OwnedRuntime::mount("root", Bad::<3>).is_err());
    assert!(OwnedRuntime::mount("root", Bad::<4>).is_err());
    assert!(OwnedRuntime::mount("absent", App::default()).is_err());
    assert_eq!(by_id("hdr").inner_html(), "<i>keep</i>");
    assert!(by_id("inner").parent_element().is_some());
}

#[wasm_bindgen_test]
fn pure_helpers() {
    use fandhe_frontend_core::BindKind;
    assert_eq!(write_op(BindKind::Text, None), WriteOp::Set(""));
    assert_eq!(write_op(BindKind::Attr("class"), None), WriteOp::Clear);
    assert!(is_dangerous_attr("onload", ""));
}

/// 領域の並びを [List, Single] にした `App`（一覧の失敗が後ろの領域を止めないことの確認用）。
struct ListFirst(App);
impl Component for ListFirst {
    type Action = Act;
    fn update(&mut self, a: Act) {
        self.0.update(a);
    }
    fn view(&self) -> fandhe_frontend_core::Node {
        self.0.view()
    }
    fn decode_action(name: &str, payload: &str) -> Option<Act> {
        App::decode_action(name, payload)
    }
}
impl OwnedView for ListFirst {
    const REGIONS: &'static [Region] = &[
        Region::List {
            container: "list",
            row: ROW,
        },
        Region::Single {
            container: "hdr",
            template: HDR,
        },
    ];
    fn value(&self, r: usize, b: usize) -> Option<Cow<'_, str>> {
        self.0.value(r, b)
    }
    fn row_count(&self, r: usize) -> usize {
        self.0.row_count(r)
    }
    fn row_key(&self, r: usize, row: usize) -> Cow<'_, str> {
        self.0.row_key(r, row)
    }
    fn row_value(&self, r: usize, row: usize, b: usize) -> Option<Cow<'_, str>> {
        self.0.row_value(r, row, b)
    }
}

#[wasm_bindgen_test]
fn list_failure_still_updates_later_regions() {
    empty_page(&doc());
    let rt = OwnedRuntime::mount("root", ListFirst(app_with_rows())).unwrap();
    let hdr_root = by_id("hdr").first_element_child().unwrap();
    // 重複キーで一覧の更新は失敗するが、状態は更新済みで呼び出し側へ Err が返る。
    assert!(rt.dispatch_action("push", "a|dup").is_err());
    assert_eq!(rt.component().0.rows.len(), 4);

    assert!(rt.dispatch_action("inc", "").is_err());
    assert_eq!(hdr_root.get_attribute("class").unwrap(), "n3");
}

#[wasm_bindgen_test]
fn shared_component_changes_are_reflected_by_refresher() {
    empty_page(&doc());
    let rt = OwnedRuntime::mount("root", App::default()).unwrap();
    {
        let shared = rt.shared_component();
        let mut c = shared.borrow_mut();
        c.update(Act::Inc);
        c.update(Act::Push("a".into(), "A".into()));
    }
    assert_eq!(rt.refresher().refresh(), Ok(true));
    let hdr = by_id("hdr").first_element_child().unwrap();
    assert_eq!(hdr.get_attribute("class").unwrap(), "n1");
    assert_eq!(texts(&by_id("list")), ["A"]);
    let row = by_id("list").first_element_child().unwrap();
    rt.shared_component()
        .borrow_mut()
        .update(Act::Push("b".into(), "B".into()));
    assert_eq!(rt.refresher().refresh(), Ok(true));
    assert_eq!(texts(&by_id("list")), ["A", "B"]);
    assert!(by_id("list")
        .first_element_child()
        .unwrap()
        .is_same_node(Some(&row)));
}

#[wasm_bindgen_test]
fn apply_works_while_the_wiring_holds_the_borrow() {
    empty_page(&doc());
    let rt = OwnedRuntime::mount("root", App::default()).unwrap();
    let shared = rt.shared_component();
    let r = rt.refresher();
    let mut state = shared.borrow_mut();
    assert!(fandhe_frontend_interactive::dispatch(
        &mut *state,
        "inc",
        ""
    ));
    assert_eq!(r.apply(&state), Ok(true));
    assert_eq!(
        by_id("hdr")
            .first_element_child()
            .unwrap()
            .get_attribute("class")
            .unwrap(),
        "n1"
    );
    assert!(fandhe_frontend_interactive::dispatch(
        &mut *state,
        "inc",
        ""
    ));
    let mut cb = r.on_update();
    cb(&state, rt.root());
    assert_eq!(
        by_id("hdr")
            .first_element_child()
            .unwrap()
            .get_attribute("class")
            .unwrap(),
        "n2"
    );
}

#[wasm_bindgen_test]
fn refresh_is_skipped_while_the_component_is_borrowed() {
    empty_page(&doc());
    let rt = OwnedRuntime::mount("root", App::default()).unwrap();
    let shared = rt.shared_component();
    let r = rt.refresher();
    {
        let mut held = shared.borrow_mut();
        held.update(Act::Inc);
        assert_eq!(r.refresh(), Ok(false));
        assert_eq!(
            by_id("hdr")
                .first_element_child()
                .unwrap()
                .get_attribute("class")
                .unwrap(),
            "n0"
        );
    }
    assert_eq!(r.refresh(), Ok(true));
    assert_eq!(
        by_id("hdr")
            .first_element_child()
            .unwrap()
            .get_attribute("class")
            .unwrap(),
        "n1"
    );
}

#[wasm_bindgen_test]
fn refresher_dispatch_outcomes() {
    empty_page(&doc());
    let rt = OwnedRuntime::mount("root", App::default()).unwrap();
    let r = rt.refresher();
    assert_eq!(r.dispatch("nope", ""), Ok(DispatchOutcome::UnknownAction));
    assert_eq!(r.dispatch("inc", ""), Ok(DispatchOutcome::Dispatched));
    assert_eq!(rt.component().n, 1);
    let held = rt.shared_component();
    let _g = held.borrow_mut();
    assert_eq!(r.dispatch("inc", ""), Ok(DispatchOutcome::Reentrant));
}

#[wasm_bindgen_test]
fn retained_values_live_until_runtime_drop() {
    empty_page(&doc());
    let mut rt = OwnedRuntime::mount("root", App::default()).unwrap();
    let rc = std::rc::Rc::new(0u8);
    rt.retain(rc.clone());
    assert_eq!(std::rc::Rc::strong_count(&rc), 2);
    drop(rt);
    assert_eq!(std::rc::Rc::strong_count(&rc), 1);
}

#[wasm_bindgen_test]
fn refresher_works_on_a_hydrated_runtime() {
    let app = app_with_rows();
    ssr_page(&doc(), &app);
    let rt = OwnedRuntime::hydrate("root", app).unwrap();
    rt.shared_component().borrow_mut().update(Act::Inc);
    assert_eq!(rt.refresher().refresh(), Ok(true));
    assert_eq!(
        by_id("hdr")
            .first_element_child()
            .unwrap()
            .get_attribute("class")
            .unwrap(),
        "n3"
    );
}

fn rows_of(range: std::ops::Range<usize>, key: &str) -> Vec<(String, String)> {
    range
        .map(|i| (format!("{key}{i}"), format!("R{i}")))
        .collect()
}

#[wasm_bindgen_test]
fn ten_thousand_rows_mount_and_refresh() {
    empty_page(&doc());
    let app = App {
        rows: rows_of(0..10_000, "k"),
        ..App::default()
    };
    let rt = OwnedRuntime::mount("root", app).unwrap();
    let list = by_id("list");
    assert_eq!(list.children().length(), 10_000);
    assert_eq!(
        list.first_element_child().unwrap().text_content().unwrap(),
        "R0"
    );
    assert_eq!(
        list.last_element_child().unwrap().text_content().unwrap(),
        "R9999"
    );

    let first = list.first_element_child().unwrap();
    rt.shared_component().borrow_mut().update(Act::Reverse);
    assert_eq!(rt.refresher().refresh(), Ok(true));
    assert_eq!(list.children().length(), 10_000);
    assert_eq!(
        list.first_element_child().unwrap().text_content().unwrap(),
        "R9999"
    );
    assert!(list
        .last_element_child()
        .unwrap()
        .is_same_node(Some(&first)));

    rt.shared_component().borrow_mut().rows = rows_of(10_000..20_000, "k");
    assert_eq!(rt.refresher().refresh(), Ok(true));
    assert_eq!(list.children().length(), 10_000);
    assert_eq!(
        list.first_element_child().unwrap().text_content().unwrap(),
        "R10000"
    );
    assert_eq!(
        list.last_element_child().unwrap().text_content().unwrap(),
        "R19999"
    );
}

#[wasm_bindgen_test]
fn rows_over_keyed_limit_are_rejected_without_touching_the_dom() {
    empty_page(&doc());
    let rt = OwnedRuntime::mount("root", app_with_rows()).unwrap();
    let before = texts(&by_id("list"));
    rt.shared_component().borrow_mut().rows = (0
        ..=fandhe_frontend_core::keyed::MAX_KEYED_LIST_ITEMS)
        .map(|i| (format!("k{i}"), String::new()))
        .collect();
    assert!(rt.refresher().refresh().is_err());
    assert_eq!(texts(&by_id("list")), before);
}

// --- OwnedRuntime の配線（イシュー #4415）: 各配線を mount で張ったときの代表的な挙動と、hydrate 経由 ---

/// どの action も受理して記録し、領域へは何も出さない最小の状態。
#[derive(Default)]
struct WiringHost {
    seen: Vec<String>,
}
impl Component for WiringHost {
    type Action = String;
    fn update(&mut self, a: String) {
        self.seen.push(a);
    }
    fn view(&self) -> fandhe_frontend_core::Node {
        fandhe_frontend_core::text("")
    }
    fn decode_action(name: &str, _: &str) -> Option<String> {
        Some(name.to_string())
    }
}
impl OwnedView for WiringHost {
    const REGIONS: &'static [Region] = &[Region::Single {
        container: "hdr",
        template: HDR,
    }];
    fn value(&self, _: usize, _: usize) -> Option<Cow<'_, str>> {
        None
    }
}

/// 空のページの `#root` へ `html` の部品を足し、`WiringHost` を mount する。部品の入れ物も返す。
fn mount_with(html: &str) -> (OwnedRuntime<WiringHost>, Element) {
    let root = empty_page(&doc());
    let host = doc().create_element("div").unwrap();
    host.set_inner_html(html);
    root.append_child(&host).unwrap();
    let rt = OwnedRuntime::mount("root", WiringHost::default()).unwrap();
    (rt, host)
}

/// `WiringHost` の SSR 相当の出力と `html` の部品を置いたページを hydrate する。
/// 領域を作り直さず採用したことも確かめる。
#[cfg(any(feature = "avatar", feature = "gesture"))]
fn hydrate_with(html: &str) -> (OwnedRuntime<WiringHost>, Element) {
    let ssr =
        fandhe_frontend_core::render_template(&HDR, &vec![None; HDR.bindings().len()]).unwrap();
    let root = empty_page(&doc());
    by_id("hdr").set_inner_html(&ssr);
    let ssr_root = by_id("hdr").first_element_child().unwrap();
    let host = doc().create_element("div").unwrap();
    host.set_inner_html(html);
    root.append_child(&host).unwrap();
    let rt = OwnedRuntime::hydrate("root", WiringHost::default()).unwrap();
    assert!(by_id("hdr")
        .first_element_child()
        .unwrap()
        .is_same_node(Some(&ssr_root)));
    (rt, host)
}

fn find(host: &Element, selector: &str) -> Element {
    host.query_selector(selector).unwrap().unwrap()
}

/// readonly RadioGroup のネイティブ radio への click は `OwnedRuntime` が feature に関わらず張る
/// `wire_readonly_click_guard` で打ち消され、readonly でない項目への click は打ち消されないこと。
/// cfg を付けないので、`headless-wiring` などを外した縮小構成でも同じ確認が走る。
#[wasm_bindgen_test]
fn readonly_radio_click_is_prevented_in_every_feature_configuration() {
    let (rt, host) = mount_with(
        r#"<div data-scope="radio-group" data-part="root" role="radiogroup">
        <label data-scope="radio-group" data-part="item" data-value="ro" data-readonly=""><input data-scope="radio-group" data-part="item-hidden-input" type="radio" name="rg" value="ro" data-action="pick"></label>
        <label data-scope="radio-group" data-part="item" data-value="rw"><input data-scope="radio-group" data-part="item-hidden-input" type="radio" name="rg" value="rw"></label>
        </div>"#,
    );
    let cancelable_click = || {
        let init = EventInit::new();
        init.set_bubbles(true);
        init.set_cancelable(true);
        Event::new_with_event_init_dict("click", &init).unwrap()
    };
    let ro = find(&host, "input[value=ro]");
    assert!(!ro.dispatch_event(&cancelable_click()).unwrap());
    assert!(!ro.dyn_into::<HtmlInputElement>().unwrap().checked());
    assert!(
        rt.component().seen.is_empty(),
        "readonly item の data-action は dispatch されないこと"
    );
    assert!(find(&host, "input[value=rw]")
        .dispatch_event(&cancelable_click())
        .unwrap());
}

#[cfg(any(
    feature = "focus-visible",
    feature = "clipboard",
    feature = "chart-range",
    feature = "scroll-driver",
    feature = "confetti",
    feature = "add-to-basket",
    feature = "magnetic"
))]
fn html_el(el: &Element) -> HtmlElement {
    el.clone().unchecked_into()
}

/// `condition` が真になるまで、次の描画（rAF）か 50ms の早い方を最大 200 回待つ。
#[cfg(any(
    feature = "clipboard",
    feature = "in-view",
    feature = "scroll-driver",
    feature = "hold-to-confirm",
    feature = "text-animation",
    feature = "count-up"
))]
#[must_use]
async fn wait_for(mut condition: impl FnMut() -> bool) -> bool {
    use wasm_bindgen::closure::Closure;
    for _ in 0..200 {
        if condition() {
            return true;
        }
        let promise = js_sys::Promise::new(&mut |resolve, _| {
            let window = web_sys::window().unwrap();
            let on_frame = resolve.clone();
            let raf = Closure::once(move |_: f64| {
                let _ = on_frame.call0(&wasm_bindgen::JsValue::NULL);
            });
            window
                .request_animation_frame(raf.as_ref().unchecked_ref())
                .unwrap();
            raf.forget();
            let timeout = Closure::once(move || {
                let _ = resolve.call0(&wasm_bindgen::JsValue::NULL);
            });
            window
                .set_timeout_with_callback_and_timeout_and_arguments_0(
                    timeout.as_ref().unchecked_ref(),
                    50,
                )
                .unwrap();
            timeout.forget();
        });
        wasm_bindgen_futures::JsFuture::from(promise).await.unwrap();
    }
    condition()
}

#[cfg(any(feature = "gesture", feature = "magnetic", feature = "cursor"))]
fn dispatch_pointer(target: &Element, kind: &str, x: i32, y: i32) {
    let init = web_sys::PointerEventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_pointer_type("mouse");
    init.set_client_x(x);
    init.set_client_y(y);
    let event = web_sys::PointerEvent::new_with_event_init_dict(kind, &init).unwrap();
    target.dispatch_event(&event).unwrap();
}

/// 要素への合成 `click` を `cancelable` で送り、既定動作が打ち消されたかを返す。
fn cancelable_click(target: &Element) -> bool {
    let init = EventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    !target
        .dispatch_event(&Event::new_with_event_init_dict("click", &init).unwrap())
        .unwrap()
}

#[wasm_bindgen_test]
fn mount_wires_readonly_click_guard() {
    let (rt, host) = mount_with(
        "<div data-scope=\"radio-group\" data-part=\"root\">\
         <label data-scope=\"radio-group\" data-part=\"item\" data-readonly \
         data-action=\"select\" data-payload=\"b\">\
         <span data-scope=\"radio-group\" data-part=\"item-control\"></span>\
         <input type=\"radio\" data-scope=\"radio-group\" data-part=\"item-hidden-input\">\
         </label></div>",
    );
    let control = find(&host, "[data-part='item-control']");
    assert!(cancelable_click(&control));
    let input: HtmlInputElement = find(&host, "input").unchecked_into();
    assert!(!input.checked());
    assert!(rt.component().seen.is_empty());
}

#[cfg(all(feature = "keynav", feature = "tabs"))]
#[wasm_bindgen_test]
fn mount_wires_keynav() {
    let (_rt, host) = mount_with(
        "<div data-scope=\"tabs\" data-part=\"root\">\
         <div data-scope=\"tabs\" data-part=\"list\" role=\"tablist\" data-orientation=\"horizontal\" \
         data-activation-mode=\"manual\" data-loop-focus=\"true\">\
         <button type=\"button\" id=\"ow-tab-a\" data-scope=\"tabs\" data-part=\"trigger\" role=\"tab\" \
         aria-selected=\"true\" data-state=\"active\" tabindex=\"0\">A</button>\
         <button type=\"button\" id=\"ow-tab-b\" data-scope=\"tabs\" data-part=\"trigger\" role=\"tab\" \
         aria-selected=\"false\" data-state=\"inactive\" tabindex=\"-1\">B</button>\
         </div></div>",
    );
    let a = find(&host, "#ow-tab-a");
    let init = web_sys::KeyboardEventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_key("ArrowRight");
    let key = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
    a.dispatch_event(&key).unwrap();
    assert_eq!(a.get_attribute("tabindex").as_deref(), Some("-1"));
    assert_eq!(
        find(&host, "#ow-tab-b")
            .get_attribute("tabindex")
            .as_deref(),
        Some("0")
    );
    assert_eq!(
        doc().active_element().map(|e| e.id()).as_deref(),
        Some("ow-tab-b")
    );
}

#[cfg(feature = "focus-visible")]
#[wasm_bindgen_test]
fn mount_wires_focus_visible() {
    let (_rt, host) = mount_with(
        "<label data-scope=\"switch\" data-part=\"root\">\
         <span data-scope=\"switch\" data-part=\"control\"></span>\
         <input type=\"checkbox\" data-scope=\"switch\" data-part=\"hidden-input\"></label>",
    );
    let switch_root = find(&host, "[data-part='root']");
    let input = html_el(&find(&host, "input"));
    input.focus().unwrap();
    assert!(switch_root.has_attribute("data-focus-visible"));
    input.blur().unwrap();
    assert!(!switch_root.has_attribute("data-focus-visible"));
}

#[cfg(feature = "avatar")]
fn non_bubbling(kind: &str) -> Event {
    let init = EventInit::new();
    init.set_bubbles(false);
    Event::new_with_event_init_dict(kind, &init).unwrap()
}

#[cfg(feature = "avatar")]
const AVATAR: &str = "<span data-scope=\"avatar\" data-part=\"root\">\
     <img data-scope=\"avatar\" data-part=\"image\" data-state=\"hidden\" hidden>\
     <span data-scope=\"avatar\" data-part=\"fallback\" data-state=\"visible\">NM</span></span>";

/// avatar の load/error が dispatch され、反映後の可視性が DOM へ書かれることを確かめる。
/// `src` の無い画像は配線時点で決着済み（`complete` かつ幅 0）なので、先頭に `error` が入る。
#[cfg(feature = "avatar")]
fn assert_avatar_reflects(rt: &OwnedRuntime<WiringHost>, host: &Element) {
    let img = find(host, "[data-part='image']");
    img.dispatch_event(&non_bubbling("load")).unwrap();
    assert_eq!(img.get_attribute("data-state").as_deref(), Some("visible"));
    assert!(!img.has_attribute("hidden"));
    img.dispatch_event(&non_bubbling("error")).unwrap();
    assert_eq!(img.get_attribute("data-state").as_deref(), Some("hidden"));
    assert_eq!(rt.component().seen, ["error", "loaded", "error"]);
}

#[cfg(feature = "avatar")]
#[wasm_bindgen_test]
fn mount_wires_avatar_and_reflects_dispatched_state() {
    let (rt, host) = mount_with(AVATAR);
    assert_avatar_reflects(&rt, &host);
}

#[cfg(feature = "avatar")]
#[wasm_bindgen_test]
fn hydrate_wires_avatar_and_reflects_dispatched_state() {
    let (rt, host) = hydrate_with(AVATAR);
    assert_avatar_reflects(&rt, &host);
}

/// `navigator.clipboard` を resolve する `writeText` のスタブで覆い、`Drop` で外す。
#[cfg(feature = "clipboard")]
struct ClipboardStub {
    _write_text:
        wasm_bindgen::closure::Closure<dyn FnMut(wasm_bindgen::JsValue) -> wasm_bindgen::JsValue>,
}
#[cfg(feature = "clipboard")]
impl ClipboardStub {
    fn install() -> Self {
        use js_sys::{Object, Promise, Reflect};
        use wasm_bindgen::JsValue;
        let write_text = wasm_bindgen::closure::Closure::wrap(Box::new(|_: JsValue| -> JsValue {
            Promise::new(&mut |resolve, _| {
                let _ = resolve.call0(&JsValue::UNDEFINED);
            })
            .into()
        })
            as Box<dyn FnMut(JsValue) -> JsValue>);
        let clipboard = Object::new();
        Reflect::set(&clipboard, &"writeText".into(), write_text.as_ref()).unwrap();
        // getter だけの prototype のアクセサを避けるため、インスタンスへ直接定義する。
        let descriptor = Object::new();
        Reflect::set(&descriptor, &"value".into(), &clipboard).unwrap();
        Reflect::set(&descriptor, &"configurable".into(), &JsValue::TRUE).unwrap();
        Object::define_property(&Self::navigator(), &"clipboard".into(), &descriptor);
        Self {
            _write_text: write_text,
        }
    }
    fn navigator() -> js_sys::Object {
        web_sys::window().unwrap().navigator().unchecked_into()
    }
}
#[cfg(feature = "clipboard")]
impl Drop for ClipboardStub {
    fn drop(&mut self) {
        let _ = js_sys::Reflect::delete_property(&Self::navigator(), &"clipboard".into());
    }
}

#[cfg(feature = "clipboard")]
#[wasm_bindgen_test]
async fn mount_wires_clipboard_and_reflects_dispatched_state() {
    let _stub = ClipboardStub::install();
    let (rt, host) = mount_with(
        "<div data-scope=\"clipboard\" data-part=\"root\" data-value=\"v\">\
         <button data-scope=\"clipboard\" data-part=\"trigger\">Copy</button></div>",
    );
    let clip_root = find(&host, "[data-part='root']");
    html_el(&find(&host, "[data-part='trigger']")).click();
    assert!(wait_for(|| clip_root.has_attribute("data-copied")).await);
    assert_eq!(rt.component().seen, ["clipboard:copy"]);
}

#[cfg(feature = "sidebar")]
#[wasm_bindgen_test]
fn mount_wires_sidebar() {
    use std::cell::Cell;
    use std::rc::Rc;
    let (_rt, host) = mount_with(
        "<div data-scope=\"sidebar\" data-part=\"provider\" data-state=\"expanded\">\
         <button type=\"button\" data-scope=\"sidebar\" data-part=\"trigger\">T</button>\
         <div data-scope=\"sidebar\" data-part=\"root\" data-state=\"expanded\"></div></div>",
    );
    let clicks = Rc::new(Cell::new(0));
    let counter = clicks.clone();
    let on_click = wasm_bindgen::closure::Closure::<dyn FnMut(Event)>::new(move |_: Event| {
        counter.set(counter.get() + 1);
    });
    find(&host, "[data-part='trigger']")
        .add_event_listener_with_callback("click", on_click.as_ref().unchecked_ref())
        .unwrap();
    on_click.forget();
    let init = web_sys::KeyboardEventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_key("b");
    init.set_ctrl_key(true);
    let key = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
    let not_prevented = doc().dispatch_event(&key).unwrap();
    assert!(!not_prevented);
    assert_eq!(clicks.get(), 1);
    // 後続のテストの keydown が、取り外した後のこの trigger を見つけないようにする。
    host.set_inner_html("");
}

#[cfg(feature = "chart")]
#[wasm_bindgen_test]
fn mount_wires_chart() {
    let (_rt, host) = mount_with(
        "<div data-scope=\"chart\" data-part=\"frame\"><svg role=\"img\">\
         <rect data-scope=\"bar-chart\" data-part=\"bar\" data-index=\"0\" data-series=\"v\" data-active=\"\"></rect>\
         <rect data-scope=\"chart\" data-part=\"hit-area\" data-index=\"0\" fill=\"none\" pointer-events=\"none\" tabindex=\"-1\"></rect>\
         <rect data-scope=\"chart\" data-part=\"hit-area\" data-index=\"1\" fill=\"none\" pointer-events=\"none\" tabindex=\"-1\"></rect>\
         </svg><div data-scope=\"chart\" data-part=\"tooltip-layer\" aria-hidden=\"true\">\
         <div data-scope=\"chart\" data-part=\"tooltip\" data-index=\"0\" hidden></div>\
         <div data-scope=\"chart\" data-part=\"tooltip\" data-index=\"1\" hidden></div></div></div>",
    );
    let hit0 = find(&host, "[data-part='hit-area'][data-index='0']");
    let hit1 = find(&host, "[data-part='hit-area'][data-index='1']");
    assert_eq!(hit0.get_attribute("pointer-events").as_deref(), Some("all"));
    assert_eq!(hit1.get_attribute("pointer-events").as_deref(), Some("all"));
    assert_eq!(hit0.get_attribute("tabindex").as_deref(), Some("0"));
    assert_eq!(hit1.get_attribute("tabindex").as_deref(), Some("-1"));
}

#[cfg(feature = "chart-range")]
#[wasm_bindgen_test]
fn mount_wires_chart_range() {
    let (_rt, host) = mount_with(
        "<div><svg data-part=\"root\" id=\"ow-chart-range-root\">\
         <path data-scope=\"line-chart\" data-part=\"series-line\" data-series=\"a\" d=\"M0,0L1,1\"></path></svg>\
         <button data-scope=\"chart-legend\" data-part=\"trigger\" data-series=\"a\" aria-pressed=\"true\" \
         aria-controls=\"ow-chart-range-root\"></button></div>",
    );
    let line = find(&host, "[data-part='series-line']");
    assert!(!line.has_attribute("data-hidden"));
    html_el(&find(&host, "[data-scope='chart-legend']")).click();
    assert!(line.has_attribute("data-hidden"));
}

#[cfg(feature = "in-view")]
#[wasm_bindgen_test]
async fn mount_wires_in_view() {
    let (_rt, host) = mount_with(
        "<div id=\"ow-in-view-scroll\" style=\"height:100px;overflow-y:auto\">\
         <div style=\"height:300px\"></div>\
         <div id=\"ow-in-view-target\" data-in-view style=\"height:20px\"></div>\
         <div style=\"height:300px\"></div></div>",
    );
    let target = find(&host, "#ow-in-view-target");
    assert!(wait_for(|| !target.has_attribute("data-in-view")).await);
    find(&host, "#ow-in-view-scroll").set_scroll_top(300);
    assert!(wait_for(|| target.has_attribute("data-in-view")).await);
}

#[cfg(feature = "gesture")]
const GESTURE: &str =
    "<button data-fandhe-gesture-hover data-fandhe-gesture-press id=\"ow-gesture\">G</button>";

#[cfg(feature = "gesture")]
fn assert_gesture_hover(host: &Element) {
    let button = find(host, "#ow-gesture");
    dispatch_pointer(&button, "pointerover", 0, 0);
    assert!(button.has_attribute("data-fandhe-hover"));
    dispatch_pointer(&button, "pointerout", 0, 0);
    assert!(!button.has_attribute("data-fandhe-hover"));
}

#[cfg(feature = "gesture")]
#[wasm_bindgen_test]
fn mount_wires_gesture() {
    let (_rt, host) = mount_with(GESTURE);
    assert_gesture_hover(&host);
}

#[cfg(feature = "gesture")]
#[wasm_bindgen_test]
fn hydrate_wires_gesture() {
    let (_rt, host) = hydrate_with(GESTURE);
    assert_gesture_hover(&host);
}

/// ネイティブの scroll-driven animation に対応するブラウザでは何も書かず、
/// 非対応なら JS のフォールバックが進捗を書く（reduced-motion なら静止値 `1`）。
#[cfg(feature = "scroll-driver")]
#[wasm_bindgen_test]
async fn mount_wires_scroll_driver() {
    use fandhe_frontend_animation::scroll_driver::{Env, SCROLL_PROGRESS_PROPERTY};
    let (_rt, host) = mount_with(
        "<div style=\"height:3000px\"></div>\
         <div id=\"ow-scroll-target\" data-fandhe-scroll-progress style=\"height:200px\"></div>",
    );
    let target = html_el(&find(&host, "#ow-scroll-target"));
    let progress = || {
        target
            .style()
            .get_property_value(SCROLL_PROGRESS_PROPERTY)
            .unwrap()
    };
    let env = Env::detect();
    if env.reduced_motion {
        assert!(wait_for(|| progress() == "1").await);
    } else if env.scroll_timeline_supported {
        // 数フレーム待っても書かれないことを確かめる。
        let mut frames = 0;
        let _ = wait_for(|| {
            frames += 1;
            frames > 15 || !progress().is_empty()
        })
        .await;
        assert!(progress().is_empty());
    } else {
        assert!(wait_for(|| !progress().is_empty()).await);
    }
}

#[cfg(feature = "confetti")]
#[wasm_bindgen_test]
fn mount_wires_confetti() {
    let (_rt, host) = mount_with(
        "<button data-fandhe-confetti-trigger=\"ow-confetti-canvas\">C</button>\
         <canvas id=\"ow-confetti-canvas\" data-fandhe-confetti-canvas style=\"width:80px;height:60px\"></canvas>",
    );
    let canvas = find(&host, "canvas");
    assert_eq!(canvas.get_attribute("width"), None);
    html_el(&find(&host, "button")).click();
    assert_eq!(canvas.get_attribute("width").as_deref(), Some("80"));
    assert_eq!(canvas.get_attribute("height").as_deref(), Some("60"));
}

#[cfg(feature = "svg-path")]
#[wasm_bindgen_test]
fn mount_wires_svg_path() {
    let (_rt, host) =
        mount_with("<svg><path d=\"M0,0 L100,0\" data-fandhe-svg-path-draw></path></svg>");
    let path = find(&host, "path");
    let offset = web_sys::window()
        .unwrap()
        .get_computed_style(&path)
        .unwrap()
        .unwrap()
        .get_property_value("stroke-dashoffset")
        .unwrap();
    assert!(offset.ends_with("px") && offset != "0px", "{offset}");
}

/// 保持の確定で合成される click が `data-action` の委譲まで届くことも確かめる。
#[cfg(feature = "hold-to-confirm")]
#[wasm_bindgen_test]
async fn mount_wires_hold_to_confirm() {
    let (rt, host) = mount_with(
        "<button type=\"button\" data-fandhe-hold-to-confirm data-fandhe-hold-duration-ms=\"80\" \
         data-action=\"hold:confirm\">H</button>",
    );
    let button = find(&host, "button");
    let init = web_sys::PointerEventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    let down = web_sys::PointerEvent::new_with_event_init_dict("pointerdown", &init).unwrap();
    button.dispatch_event(&down).unwrap();
    assert!(wait_for(|| button.get_attribute("data-state").as_deref() == Some("confirmed")).await);
    assert_eq!(rt.component().seen, ["hold:confirm"]);
}

#[cfg(feature = "add-to-basket")]
#[wasm_bindgen_test]
fn mount_wires_add_to_basket() {
    let (_rt, host) = mount_with("<button type=\"button\" data-fandhe-add-to-basket>B</button>");
    let button = find(&host, "button");
    assert_eq!(button.get_attribute("data-state"), None);
    html_el(&button).click();
    assert_eq!(
        button.get_attribute("data-state").as_deref(),
        Some("adding")
    );
}

#[cfg(feature = "magnetic")]
#[wasm_bindgen_test]
fn mount_wires_magnetic() {
    let (_rt, host) = mount_with(
        "<button data-fandhe-magnetic \
         style=\"position:absolute;left:0px;top:0px;width:40px;height:40px\">M</button>",
    );
    let button = find(&host, "button");
    let reduced_motion = fandhe_frontend_animation::magnetic::detect_reduced_motion();
    dispatch_pointer(&button, "pointermove", 30, 20);
    let x = html_el(&button)
        .style()
        .get_property_value("--fandhe-motion-magnetic-x")
        .unwrap();
    if reduced_motion {
        assert!(x.is_empty() || x == "0px", "{x}");
    } else {
        assert!(!x.is_empty() && x != "0px", "{x}");
    }
}

#[cfg(feature = "ticker")]
#[wasm_bindgen_test]
fn mount_wires_ticker() {
    let (_rt, host) = mount_with(
        "<div data-fandhe-ticker style=\"display:block;width:200px;height:40px\">\
         <div data-part=\"content\" style=\"display:block;width:400px;height:40px\">T</div></div>",
    );
    let ticker = find(&host, "[data-fandhe-ticker]");
    let reduced_motion = fandhe_frontend_animation::magnetic::detect_reduced_motion();
    assert_eq!(
        ticker.has_attribute("data-fandhe-ticker-active"),
        !reduced_motion
    );
}

/// ループを runtime が保持していれば、全文が一度消えてから全文へ戻る。
#[cfg(feature = "text-animation")]
#[wasm_bindgen_test]
async fn mount_wires_text_animation_and_keeps_the_loop() {
    let (_rt, host) = mount_with(
        "<span data-fandhe-typewriter=\"600\"><span class=\"fd-text-reveal__display\">hello</span></span>",
    );
    if fandhe_frontend_animation::reduced_motion::prefers_reduced_motion() {
        return;
    }
    let display = find(&host, ".fd-text-reveal__display");
    let text = || display.text_content().unwrap_or_default();
    assert!(wait_for(|| text() != "hello").await);
    assert!(wait_for(|| text() == "hello").await);
}

#[cfg(feature = "cursor")]
#[wasm_bindgen_test]
fn mount_wires_cursor() {
    let (_rt, host) = mount_with(
        "<div data-fandhe-cursor></div>\
         <button data-fandhe-cursor-target=\"ring\" data-fandhe-cursor-target-label=\"View\" \
         style=\"position:absolute;left:0px;top:0px;width:40px;height:40px\">X</button>",
    );
    let cursor = find(&host, "[data-fandhe-cursor]");
    let disabled = fandhe_frontend_animation::reduced_motion::prefers_reduced_motion()
        || web_sys::window()
            .unwrap()
            .match_media("(pointer: coarse)")
            .ok()
            .flatten()
            .is_none_or(|list| list.matches());
    dispatch_pointer(&find(&host, "button"), "pointermove", 30, 20);
    if disabled {
        assert_eq!(cursor.get_attribute("data-fandhe-cursor-state"), None);
    } else {
        assert_eq!(
            cursor.get_attribute("data-fandhe-cursor-state").as_deref(),
            Some("hover")
        );
        assert_eq!(
            cursor
                .get_attribute("data-fandhe-cursor-variant")
                .as_deref(),
            Some("ring")
        );
    }
}

/// 配線時に開始値を同期で書き、最終値（元の文字列）へ収束する。
#[cfg(feature = "count-up")]
#[wasm_bindgen_test]
async fn mount_wires_count_up() {
    let (_rt, host) =
        mount_with("<dd data-fandhe-count-up data-fandhe-count-up-duration-ms=\"80\">1,000</dd>");
    let dd = find(&host, "dd");
    if fandhe_frontend_animation::reduced_motion::prefers_reduced_motion() {
        assert_eq!(dd.text_content().as_deref(), Some("1,000"));
        return;
    }
    assert_ne!(dd.text_content().as_deref(), Some("1,000"));
    assert!(wait_for(|| dd.text_content().as_deref() == Some("1,000")).await);
}

/// 配線時点で開いている positioner を配置する。
#[cfg(feature = "position")]
#[wasm_bindgen_test]
fn mount_wires_position() {
    let (_rt, host) = mount_with(
        "<div data-scope=\"popover\" data-part=\"root\" data-state=\"open\">\
         <button type=\"button\" data-scope=\"popover\" data-part=\"trigger\">T</button>\
         <div data-scope=\"popover\" data-part=\"positioner\" data-state=\"open\" \
         data-side=\"bottom\" data-align=\"center\">\
         <div data-scope=\"popover\" data-part=\"content\" data-state=\"open\">C</div></div></div>",
    );
    let positioner = find(&host, "[data-part='positioner']");
    assert!(positioner.has_attribute("data-positioned"));
    assert!(positioner
        .get_attribute("style")
        .unwrap_or_default()
        .contains("--fandhe-x:"));
}

/// 既存配線（timer・number-input）が `OwnedRuntime` の mount・hydrate で働くこと。
/// 反映は `Refresher` 経由で、配線自身が束縛点を書かないことも確かめる。
#[cfg(any(feature = "timer", feature = "number-input"))]
mod wired {
    use super::*;
    use fandhe_frontend_core::template;

    fn page(root_id: &str, container: &str) -> (Element, Element) {
        for id in [root_id, container] {
            if let Some(old) = doc().get_element_by_id(id) {
                old.remove();
            }
        }
        let root = doc().create_element("div").unwrap();
        root.set_id(root_id);
        let c = doc().create_element("div").unwrap();
        c.set_id(container);
        root.append_child(&c).unwrap();
        doc().body().unwrap().append_child(&root).unwrap();
        (root, c)
    }

    #[cfg(feature = "number-input")]
    mod number_input {
        use super::*;
        use fandhe_frontend_headless_ui::number_input::NumberInput;

        const NUM: Template = template!("div"("data-scope" = "number-input", "data-part" = "root")[
            ("input"("data-scope" = "number-input", "data-part" = "input", "aria-valuenow" = bind)[])
            ("button"("data-scope" = "number-input", "data-part" = "increment-trigger")["+"])
        ]);

        struct Host(NumberInput);

        impl Component for Host {
            type Action = <NumberInput as Component>::Action;
            fn update(&mut self, a: Self::Action) {
                self.0.update(a);
            }
            fn view(&self) -> fandhe_frontend_core::Node {
                fandhe_frontend_core::text("")
            }
            fn decode_action(name: &str, payload: &str) -> Option<Self::Action> {
                NumberInput::decode_action(name, payload)
            }
        }

        impl OwnedView for Host {
            const REGIONS: &'static [Region] = &[Region::Single {
                container: "ni-c",
                template: NUM,
            }];
            fn value(&self, _region: usize, _binding: usize) -> Option<Cow<'_, str>> {
                Some(Cow::Owned(self.0.formatted_value()))
            }
        }

        fn keydown(key: &str) -> web_sys::KeyboardEvent {
            let init = web_sys::KeyboardEventInit::new();
            init.set_bubbles(true);
            init.set_cancelable(true);
            init.set_key(key);
            web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap()
        }

        fn check(hydrate: bool, id: &str) {
            let (_root, c) = page(id, "ni-c");
            let host = Host(NumberInput::new(Some(5.0), 0.0, 10.0, 1.0));
            let rt = if hydrate {
                OwnedRuntime::hydrate(id, host).unwrap()
            } else {
                OwnedRuntime::mount(id, host).unwrap()
            };
            let input = c.query_selector(r#"[data-part="input"]"#).unwrap().unwrap();
            assert_eq!(input.get_attribute("aria-valuenow").as_deref(), Some("5"));
            input.dispatch_event(&keydown("ArrowUp")).unwrap();
            assert_eq!(rt.component().0.value(), Some(6.0));
            assert_eq!(input.get_attribute("aria-valuenow").as_deref(), Some("6"));
            let plus: HtmlElement = c
                .query_selector(r#"[data-part="increment-trigger"]"#)
                .unwrap()
                .unwrap()
                .dyn_into()
                .unwrap();
            plus.click();
            assert_eq!(rt.component().0.value(), Some(7.0));
            assert_eq!(input.get_attribute("aria-valuenow").as_deref(), Some("7"));
        }

        #[wasm_bindgen_test]
        fn mount_wires_number_input() {
            check(false, "ni-mount");
        }

        #[wasm_bindgen_test]
        fn hydrate_wires_number_input() {
            check(true, "ni-hydrate");
        }
    }

    #[cfg(feature = "timer")]
    mod timer {
        use super::*;

        const BODY: Template = template!(
            "div"[("button"(
                "data-scope" = "timer",
                "data-part" = "action-trigger",
                "data-action" = "start"
            )["Start"])(
                "button"(
                    "data-scope" = "timer",
                    "data-part" = "action-trigger",
                    "data-action" = "pause"
                )["Pause"]
            )("span"[text])]
        );

        #[derive(Default)]
        struct Host {
            seen: Vec<String>,
        }

        impl Component for Host {
            type Action = String;
            fn update(&mut self, a: String) {
                self.seen.push(a);
            }
            fn view(&self) -> fandhe_frontend_core::Node {
                fandhe_frontend_core::text("")
            }
            fn decode_action(name: &str, _payload: &str) -> Option<String> {
                name.starts_with("timer:").then(|| name.to_owned())
            }
        }

        impl OwnedView for Host {
            const REGIONS: &'static [Region] = &[Region::Single {
                container: "tm-c",
                template: BODY,
            }];
            fn value(&self, _region: usize, _binding: usize) -> Option<Cow<'_, str>> {
                Some(Cow::Owned(self.seen.join(",")))
            }
        }

        fn check(hydrate: bool, id: &str) {
            let (root, c) = page(id, "tm-c");
            for (k, v) in [
                ("data-scope", "timer"),
                ("data-part", "root"),
                ("data-state", "idle"),
                ("data-elapsed", "0"),
                ("data-start-ms", "0"),
                ("data-target-ms", "0"),
                ("data-interval", "1000"),
            ] {
                root.set_attribute(k, v).unwrap();
            }
            let host = Host::default();
            let rt = if hydrate {
                OwnedRuntime::hydrate(id, host).unwrap()
            } else {
                OwnedRuntime::mount(id, host).unwrap()
            };
            let click = |action: &str| {
                let b: HtmlElement = c
                    .query_selector(&format!(r#"[data-action="{action}"]"#))
                    .unwrap()
                    .unwrap()
                    .dyn_into()
                    .unwrap();
                b.click();
            };
            click("start");
            assert_eq!(root.get_attribute("data-state").as_deref(), Some("running"));
            assert_eq!(rt.component().seen, ["timer:start"]);
            assert_eq!(
                c.query_selector("span")
                    .unwrap()
                    .unwrap()
                    .text_content()
                    .as_deref(),
                Some("timer:start")
            );
            click("pause");
            assert_eq!(root.get_attribute("data-state").as_deref(), Some("paused"));
            assert_eq!(rt.component().seen, ["timer:start", "timer:pause"]);
        }

        #[wasm_bindgen_test]
        fn mount_wires_timer() {
            check(false, "tm-mount");
        }

        #[wasm_bindgen_test]
        fn hydrate_wires_timer() {
            check(true, "tm-hydrate");
        }
    }
}

/// angle-slider・splitter の配線を `OwnedRuntime` の mount・hydrate の両経路で確かめる
/// 共通の部品（イシュー #4420）。
#[cfg(any(feature = "angle-slider", feature = "splitter"))]
mod slider_wiring {
    use super::doc;
    use fandhe_frontend_core::{render_template, Template};
    use wasm_bindgen::JsCast;
    use web_sys::{Element, Event, HtmlElement, KeyboardEvent, KeyboardEventInit};

    /// `#wroot > #wslot` の骨格を作る。`ssr` があれば `#wslot` へ流し込む（hydrate 用）。
    pub fn page(ssr: Option<&str>) -> Element {
        let document = doc();
        if let Some(old) = document.get_element_by_id("wroot") {
            old.remove();
        }
        let root = document.create_element("div").unwrap();
        root.set_id("wroot");
        let slot = document.create_element("div").unwrap();
        slot.set_id("wslot");
        if let Some(html) = ssr {
            slot.set_inner_html(html);
        }
        root.append_child(&slot).unwrap();
        document.body().unwrap().append_child(&root).unwrap();
        root
    }

    /// `render_template` の出力（束縛点の値は `Binding::checked` を通す）。
    pub fn ssr(t: &Template, vals: &[&str]) -> String {
        let bv: Vec<_> = t
            .bindings()
            .iter()
            .zip(vals)
            .map(|(b, v)| b.checked(v))
            .collect();
        render_template(t, &bv).unwrap()
    }

    pub fn keydown(key: &str) -> Event {
        let init = KeyboardEventInit::new();
        init.set_bubbles(true);
        init.set_cancelable(true);
        init.set_key(key);
        KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)
            .unwrap()
            .dyn_into::<Event>()
            .unwrap()
    }

    pub fn part(root: &Element, scope: &str, part: &str) -> Element {
        root.query_selector(&format!("[data-scope='{scope}'][data-part='{part}']"))
            .unwrap()
            .unwrap()
    }

    pub fn is_focused(el: &Element) -> bool {
        doc()
            .active_element()
            .is_some_and(|a| a.is_same_node(Some(el)))
    }

    pub fn focus(el: &Element) {
        el.clone()
            .dyn_into::<HtmlElement>()
            .unwrap()
            .focus()
            .unwrap();
    }
}

#[cfg(feature = "angle-slider")]
mod angle_slider_owned {
    use super::slider_wiring::{focus, is_focused, keydown, page, part, ssr};
    use fandhe_frontend_core::{template, Template};
    use fandhe_frontend_interactive::Component;
    use fandhe_frontend_wasm_full::owned_dom::{OwnedRuntime, OwnedView, Region};
    use std::borrow::Cow;
    use wasm_bindgen_test::*;
    use web_sys::{Element, PointerEvent, PointerEventInit};

    const SLIDER: Template = template!("div"("data-scope" = "angle-slider", "data-part" = "root")[
        ("div"("data-scope" = "angle-slider", "data-part" = "control")[
            ("div"("data-scope" = "angle-slider", "data-part" = "thumb", "tabindex" = "0", "aria-valuenow" = bind)[])
        ])
        ("span"[text])
    ]);

    struct Host(u16);

    enum Act {
        Set(u16),
        Step(i32),
    }

    impl Component for Host {
        type Action = Act;
        fn update(&mut self, a: Act) {
            match a {
                Act::Set(v) => self.0 = v,
                Act::Step(d) => self.0 = (i32::from(self.0) + d).clamp(0, 360) as u16,
            }
        }
        fn view(&self) -> fandhe_frontend_core::Node {
            fandhe_frontend_core::text("")
        }
        fn decode_action(name: &str, payload: &str) -> Option<Act> {
            match name {
                "set" => payload
                    .parse::<u16>()
                    .ok()
                    .filter(|v| *v <= 360)
                    .map(Act::Set),
                "increment" => Some(Act::Step(1)),
                "decrement" => Some(Act::Step(-1)),
                _ => None,
            }
        }
    }

    impl OwnedView for Host {
        const REGIONS: &'static [Region] = &[Region::Single {
            container: "wslot",
            template: SLIDER,
        }];
        fn value(&self, _region: usize, _binding: usize) -> Option<Cow<'_, str>> {
            Some(Cow::Owned(self.0.to_string()))
        }
    }

    fn pointer(target: &Element, kind: &str, x: f64, y: f64, buttons: u16) {
        let init = PointerEventInit::new();
        init.set_bubbles(true);
        init.set_cancelable(true);
        init.set_pointer_id(1);
        init.set_client_x(x.round() as i32);
        init.set_client_y(y.round() as i32);
        init.set_buttons(buttons);
        let ev = PointerEvent::new_with_event_init_dict(kind, &init).unwrap();
        target.dispatch_event(&ev).unwrap();
    }

    fn pointerdown(target: &Element, x: f64, y: f64) {
        pointer(target, "pointerdown", x, y, 1);
    }

    fn mounted() -> (Element, OwnedRuntime<Host>) {
        let root = page(None);
        let rt = OwnedRuntime::mount("wroot", Host(10)).unwrap();
        (root, rt)
    }

    fn hydrated() -> (Element, OwnedRuntime<Host>) {
        let root = page(Some(&ssr(&SLIDER, &["10", "10"])));
        let rt = OwnedRuntime::hydrate("wroot", Host(10)).unwrap();
        (root, rt)
    }

    fn check_keydown(root: &Element, rt: &OwnedRuntime<Host>) {
        let thumb = part(root, "angle-slider", "thumb");
        focus(&thumb);
        let ev = keydown("ArrowRight");
        thumb.dispatch_event(&ev).unwrap();
        assert!(ev.default_prevented());
        assert_eq!(rt.component().0, 11);
        assert_eq!(thumb.get_attribute("aria-valuenow").unwrap(), "11");
        assert!(thumb.is_same_node(Some(&part(root, "angle-slider", "thumb"))));
        assert!(is_focused(&thumb));
    }

    #[wasm_bindgen_test]
    fn mount_wires_arrow_keydown_and_keeps_node_and_focus() {
        let (root, rt) = mounted();
        check_keydown(&root, &rt);
    }

    #[wasm_bindgen_test]
    fn hydrate_wires_arrow_keydown_and_keeps_node_and_focus() {
        let (root, rt) = hydrated();
        check_keydown(&root, &rt);
    }

    #[wasm_bindgen_test]
    fn control_pointerdown_dispatches_set() {
        let (root, rt) = mounted();
        let control = part(&root, "angle-slider", "control");
        control
            .set_attribute("style", "display:block;width:100px;height:100px")
            .unwrap();
        let rect = control.get_bounding_client_rect();
        // 中心の真右は 90 度。
        pointerdown(
            &control,
            rect.left() + rect.width() / 2.0 + 30.0,
            rect.top() + rect.height() / 2.0,
        );
        assert_eq!(rt.component().0, 90);
        assert_eq!(
            part(&root, "angle-slider", "thumb")
                .get_attribute("aria-valuenow")
                .unwrap(),
            "90"
        );
    }

    /// pointerup を取り逃した追跡は、`buttons == 0` の pointermove で解除される。
    /// 解除後は buttons を戻した pointermove でも値が動かない。
    #[wasm_bindgen_test]
    fn released_button_pointermove_drops_drag_tracking() {
        let (root, rt) = mounted();
        let control = part(&root, "angle-slider", "control");
        control
            .set_attribute("style", "display:block;width:100px;height:100px")
            .unwrap();
        // 追跡（DragState）は id で Control を再解決できるときだけ記録される。
        control.set_id("wcontrol");
        let rect = control.get_bounding_client_rect();
        let (cx, cy) = (
            rect.left() + rect.width() / 2.0,
            rect.top() + rect.height() / 2.0,
        );
        pointerdown(&control, cx + 30.0, cy);
        assert_eq!(rt.component().0, 90, "pointerdown (right = 90)");
        // 対照: 追跡中の buttons=1 の移動は値を動かす。
        pointer(&root, "pointermove", cx, cy + 30.0, 1);
        assert_eq!(rt.component().0, 180, "tracked move (down = 180)");
        // buttons=0 の移動は無視される。
        pointer(&root, "pointermove", cx - 30.0, cy, 0);
        assert_eq!(rt.component().0, 180, "buttons=0 move must be ignored");
        // 追跡は解除済みなので、buttons=1 でも動かない。
        pointer(&root, "pointermove", cx - 30.0, cy, 1);
        assert_eq!(rt.component().0, 180, "tracking must be released");
        assert_eq!(
            part(&root, "angle-slider", "thumb")
                .get_attribute("aria-valuenow")
                .unwrap(),
            "180"
        );
    }

    #[wasm_bindgen_test]
    fn disabled_slider_is_a_noop() {
        let (root, rt) = mounted();
        part(&root, "angle-slider", "root")
            .set_attribute("data-disabled", "")
            .unwrap();
        let thumb = part(&root, "angle-slider", "thumb");
        thumb.dispatch_event(&keydown("ArrowRight")).unwrap();
        assert_eq!(rt.component().0, 10);
        assert_eq!(thumb.get_attribute("aria-valuenow").unwrap(), "10");
    }

    #[wasm_bindgen_test]
    fn out_of_range_set_is_rejected_by_decode_action() {
        let (_root, rt) = mounted();
        assert!(rt.dispatch_action("set", "361").is_ok());
        assert_eq!(rt.component().0, 10);
    }
}

#[cfg(feature = "splitter")]
mod splitter_owned {
    use super::slider_wiring::{focus, is_focused, keydown, page, part, ssr};
    use fandhe_frontend_core::{template, Template};
    use fandhe_frontend_interactive::Component;
    use fandhe_frontend_wasm_full::owned_dom::{OwnedRuntime, OwnedView, Region};
    use std::borrow::Cow;
    use wasm_bindgen_test::*;
    use web_sys::Element;

    const SPLIT: Template = template!("div"("data-scope" = "splitter", "data-part" = "root")[
        ("div"("data-scope" = "splitter", "data-part" = "panel")[])
        ("div"("data-scope" = "splitter", "data-part" = "resize-trigger", "tabindex" = "0", "aria-valuenow" = bind)[])
        ("div"("data-scope" = "splitter", "data-part" = "panel")[])
        ("span"[text])
    ]);

    struct Host(u16);

    enum Act {
        Step(i32),
    }

    impl Component for Host {
        type Action = Act;
        fn update(&mut self, a: Act) {
            let Act::Step(d) = a;
            self.0 = (i32::from(self.0) + d).clamp(0, 100) as u16;
        }
        fn view(&self) -> fandhe_frontend_core::Node {
            fandhe_frontend_core::text("")
        }
        fn decode_action(name: &str, payload: &str) -> Option<Act> {
            // trigger index は配線が組み立てた 10 進数。0 以外は存在しない。
            if payload != "0" {
                return None;
            }
            match name {
                "increment" => Some(Act::Step(1)),
                "decrement" => Some(Act::Step(-1)),
                _ => None,
            }
        }
    }

    impl OwnedView for Host {
        const REGIONS: &'static [Region] = &[Region::Single {
            container: "wslot",
            template: SPLIT,
        }];
        fn value(&self, _region: usize, _binding: usize) -> Option<Cow<'_, str>> {
            Some(Cow::Owned(self.0.to_string()))
        }
    }

    fn check_keydown(root: &Element, rt: &OwnedRuntime<Host>) {
        let trigger = part(root, "splitter", "resize-trigger");
        focus(&trigger);
        let ev = keydown("ArrowRight");
        trigger.dispatch_event(&ev).unwrap();
        assert!(ev.default_prevented());
        assert_eq!(rt.component().0, 51);
        assert_eq!(trigger.get_attribute("aria-valuenow").unwrap(), "51");
        assert_eq!(
            root.query_selector("span")
                .unwrap()
                .unwrap()
                .text_content()
                .unwrap(),
            "51"
        );
        assert!(trigger.is_same_node(Some(&part(root, "splitter", "resize-trigger"))));
        assert!(is_focused(&trigger));
    }

    #[wasm_bindgen_test]
    fn mount_wires_arrow_keydown_and_keeps_node_and_focus() {
        let root = page(None);
        let rt = OwnedRuntime::mount("wroot", Host(50)).unwrap();
        check_keydown(&root, &rt);
    }

    #[wasm_bindgen_test]
    fn hydrate_wires_arrow_keydown_and_keeps_node_and_focus() {
        let root = page(Some(&ssr(&SPLIT, &["50", "50"])));
        let rt = OwnedRuntime::hydrate("wroot", Host(50)).unwrap();
        check_keydown(&root, &rt);
    }

    #[wasm_bindgen_test]
    fn disabled_splitter_is_a_noop() {
        let root = page(None);
        let rt = OwnedRuntime::mount("wroot", Host(50)).unwrap();
        part(&root, "splitter", "root")
            .set_attribute("data-disabled", "")
            .unwrap();
        let trigger = part(&root, "splitter", "resize-trigger");
        trigger.dispatch_event(&keydown("ArrowRight")).unwrap();
        assert_eq!(rt.component().0, 50);
        assert_eq!(trigger.get_attribute("aria-valuenow").unwrap(), "50");
    }
}

/// signature-pad の配線（`OwnedRuntime::wire`、mount / hydrate 共通）。
#[cfg(feature = "signature-pad")]
mod signature_pad_wiring {
    use super::{by_id, doc};
    use fandhe_frontend_core::{render, template, Template};
    use fandhe_frontend_headless_ui::signature_pad::{SignaturePad, SignaturePadAction};
    use fandhe_frontend_interactive::Component;
    use fandhe_frontend_wasm_full::owned_dom::{OwnedRuntime, OwnedView, Region};
    use std::borrow::Cow;
    use wasm_bindgen_test::*;
    use web_sys::Element;

    const COUNT: Template = template!("p"[text]);

    struct Pad(SignaturePad);

    impl Component for Pad {
        type Action = SignaturePadAction;
        fn update(&mut self, a: Self::Action) {
            self.0.update(a);
        }
        fn view(&self) -> fandhe_frontend_core::Node {
            fandhe_frontend_core::text("")
        }
        fn decode_action(name: &str, payload: &str) -> Option<Self::Action> {
            SignaturePad::decode_action(name, payload)
        }
    }

    impl OwnedView for Pad {
        const REGIONS: &'static [Region] = &[Region::Single {
            container: "osp-status",
            template: COUNT,
        }];
        fn value(&self, _: usize, _: usize) -> Option<Cow<'_, str>> {
            Some(Cow::Owned(self.0.strokes().len().to_string()))
        }
    }

    fn pointer(kind: &str, x: f64, y: f64, buttons: u16) -> web_sys::PointerEvent {
        let init = web_sys::PointerEventInit::new();
        init.set_bubbles(true);
        init.set_pointer_id(1);
        init.set_client_x(x as i32);
        init.set_client_y(y as i32);
        init.set_buttons(buttons);
        web_sys::PointerEvent::new_with_event_init_dict(kind, &init).unwrap()
    }

    fn page(id: &str) -> Element {
        let root = doc().create_element("div").unwrap();
        root.set_id(id);
        root.set_inner_html(&format!(
            "<div id=\"osp-status\"></div>{}",
            render(&SignaturePad::new(Vec::new(), false, false).view())
        ));
        doc().body().unwrap().append_child(&root).unwrap();
        root
    }

    fn draw_and_check(root: &Element, rt: &OwnedRuntime<Pad>) {
        let q = |part: &str| {
            root.query_selector(&format!(
                r#"[data-scope="signature-pad"][data-part="{part}"]"#
            ))
            .unwrap()
            .unwrap()
        };
        let rect = q("segment").get_bounding_client_rect();
        let (l, t) = (rect.left(), rect.top());
        let control = q("control");
        control
            .dispatch_event(&pointer("pointerdown", l + 10.0, t + 10.0, 1))
            .unwrap();
        control
            .dispatch_event(&pointer("pointermove", l + 20.0, t + 20.0, 1))
            .unwrap();
        control
            .dispatch_event(&pointer("pointermove", l + 30.0, t + 30.0, 1))
            .unwrap();
        control
            .dispatch_event(&pointer("pointerup", l + 30.0, t + 30.0, 0))
            .unwrap();
        // 1 回の操作で 1 ストローク（二重配線なら 2）。
        assert_eq!(rt.component().0.strokes().len(), 1);
        assert_eq!(by_id("osp-status").text_content().unwrap(), "1");
    }

    #[wasm_bindgen_test]
    fn mount_wires_signature_pad() {
        let root = page("osp-mount");
        let rt = OwnedRuntime::mount(
            "osp-mount",
            Pad(SignaturePad::new(Vec::new(), false, false)),
        )
        .unwrap();
        draw_and_check(&root, &rt);
        root.remove();
    }

    #[wasm_bindgen_test]
    fn hydrate_wires_signature_pad() {
        let root = page("osp-hydrate");
        let rt = OwnedRuntime::hydrate(
            "osp-hydrate",
            Pad(SignaturePad::new(Vec::new(), false, false)),
        )
        .unwrap();
        draw_and_check(&root, &rt);
        root.remove();
    }

    /// ClearTrigger のクリックは headless のクリック配線が `clear` を dispatch し、領域へ反映する。
    #[wasm_bindgen_test]
    fn clear_trigger_clears_strokes_via_headless_wiring() {
        let root = page("osp-clear");
        let rt = OwnedRuntime::mount(
            "osp-clear",
            Pad(SignaturePad::new(Vec::new(), false, false)),
        )
        .unwrap();
        draw_and_check(&root, &rt);
        let init = web_sys::EventInit::new();
        init.set_bubbles(true);
        root.query_selector(r#"[data-scope="signature-pad"][data-part="clear-trigger"]"#)
            .unwrap()
            .unwrap()
            .dispatch_event(&web_sys::Event::new_with_event_init_dict("click", &init).unwrap())
            .unwrap();
        assert!(rt.component().0.strokes().is_empty());
        assert_eq!(by_id("osp-status").text_content().unwrap(), "0");
        root.remove();
    }
}

// ---- 入れ子の一覧（Region::NestedList、イシュー #4434） ----

fn nested_state() -> nested::Groups {
    use nested::{group, item, Groups};
    Groups {
        title: "T".into(),
        groups: vec![
            group("g1", "G1", vec![item("a", "A", "/a"), item("b", "B", "/b")]),
            group("g2", "G2", vec![item("c", "C", "/c")]),
        ],
    }
}

fn group_li(i: u32) -> Element {
    by_id("ngroups").children().item(i).unwrap()
}

fn group_label(i: u32) -> String {
    group_li(i)
        .query_selector("span")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap()
}

fn child_texts(i: u32) -> Vec<String> {
    let ul = group_li(i).query_selector("ul").unwrap().unwrap();
    texts(&ul)
}

#[wasm_bindgen_test]
fn nested_mount_renders_and_simultaneous_changes_converge() {
    nested::empty_page(&doc());
    let rt = OwnedRuntime::mount("root", nested_state()).unwrap();
    assert_eq!(by_id("ntitle").text_content().unwrap(), "T");
    assert_eq!(group_label(0), "G1");
    assert_eq!(child_texts(0), ["A", "B"]);
    assert_eq!(child_texts(1), ["C"]);
    // ラベル変更と子の追加を同じ dispatch で行っても、子は重複せず状態どおりに収束する。
    assert_eq!(
        rt.dispatch_action("both", "g1|G1x|d|D|/d"),
        Ok(DispatchOutcome::Dispatched)
    );
    assert_eq!(group_label(0), "G1x");
    assert_eq!(child_texts(0), ["A", "B", "D"]);
    rt.dispatch_action("rm", "g1|a").unwrap();
    assert_eq!(child_texts(0), ["B", "D"]);
    assert_eq!(child_texts(1), ["C"]);
}

#[wasm_bindgen_test]
fn nested_group_reorder_keeps_child_nodes() {
    nested::empty_page(&doc());
    let rt = OwnedRuntime::mount("root", nested_state()).unwrap();
    let g1 = group_li(0);
    let first_child = g1.query_selector("ul > li").unwrap().unwrap();
    rt.dispatch_action("reverse", "").unwrap();
    assert!(group_li(1).is_same_node(Some(&g1)));
    assert!(group_li(1)
        .query_selector("ul > li")
        .unwrap()
        .unwrap()
        .is_same_node(Some(&first_child)));
    assert_eq!(child_texts(0), ["C"]);
    assert_eq!(child_texts(1), ["A", "B"]);
    rt.dispatch_action("add", "g1|z|Z|/z").unwrap();
    assert_eq!(child_texts(1), ["A", "B", "Z"]);
}

#[wasm_bindgen_test]
fn nested_hydrate_adopts_and_rebuilds_when_tampered() {
    let s = nested_state();
    nested::ssr_page(&doc(), &s, |h| h);
    let g1 = group_li(0);
    let child = g1.query_selector("ul > li").unwrap().unwrap();
    let rt = OwnedRuntime::hydrate("root", s).unwrap();
    assert!(group_li(0).is_same_node(Some(&g1)));
    assert!(group_li(0)
        .query_selector("ul > li")
        .unwrap()
        .unwrap()
        .is_same_node(Some(&child)));
    rt.dispatch_action("add", "g2|d|D|/d").unwrap();
    assert_eq!(child_texts(1), ["C", "D"]);
    assert!(group_li(0)
        .query_selector("ul > li")
        .unwrap()
        .unwrap()
        .is_same_node(Some(&child)));
    drop(rt);

    // 子の行の改ざん（追加属性・内容）は一覧全体を作り直し、状態どおりの DOM になる。
    for tamper in [
        |h: String| h.replacen("<li><a", "<li onclick=\"x()\"><a", 1),
        |h: String| h.replacen(">A<", ">EVIL<", 1),
        |h: String| {
            // 置き場ごと子一覧が消えた SSR（置き場を辿れない）。
            let start = h.find("<ul>").unwrap();
            let end = h.find("</ul>").unwrap() + "</ul>".len();
            format!("{}{}", &h[..start], &h[end..])
        },
        |h: String| h.replacen("<li><a href=\"/c\">C</a></li>", "", 1),
    ] {
        let s = nested_state();
        nested::ssr_page(&doc(), &s, tamper);
        let before = group_li(0);
        let _rt = OwnedRuntime::hydrate("root", s).unwrap();
        assert!(!group_li(0).is_same_node(Some(&before)));
        assert_eq!(child_texts(0), ["A", "B"]);
        assert_eq!(child_texts(1), ["C"]);
        assert!(by_id("ngroups")
            .query_selector("[onclick]")
            .unwrap()
            .is_none());
    }
}

#[wasm_bindgen_test]
fn nested_invalid_keys_and_limits_leave_the_dom_unchanged() {
    use fandhe_frontend_core::keyed::{MAX_KEYED_LIST_ITEMS, MAX_KEYED_LIST_KEY_BYTES};
    use nested::{group, item};
    nested::empty_page(&doc());
    let rt = OwnedRuntime::mount("root", nested_state()).unwrap();
    // 子のキー重複は DOM に触れる前に弾かれ、DOM は変わらない。
    assert!(rt.dispatch_action("add", "g1|a|dup|/x").is_err());
    assert_eq!(child_texts(0), ["A", "B"]);
    drop(rt);
    // 上の dispatch は状態を変えたので作り直し、総行数の上限超過で確かめる。
    nested::empty_page(&doc());
    let half = MAX_KEYED_LIST_ITEMS / 2 + 1;
    let many = |g: &str| {
        group(
            g,
            g,
            (0..half)
                .map(|i| item(&format!("k{i}"), "t", "/x"))
                .collect(),
        )
    };
    let big = nested::Groups {
        title: "T".into(),
        groups: vec![many("g1"), many("g2")],
    };
    assert!(OwnedRuntime::mount("root", big).is_err());
    assert_eq!(by_id("ngroups").children().length(), 0);
    // 子のキーの総バイト数は親をまたいで数え、上限超過は DOM に触れる前に弾く。
    nested::empty_page(&doc());
    let long = "k".repeat(MAX_KEYED_LIST_KEY_BYTES / 2 + 1);
    let wide = nested::Groups {
        title: "T".into(),
        groups: vec![
            group("g1", "g1", vec![item(&long, "t", "/x")]),
            group("g2", "g2", vec![item(&long, "t", "/x")]),
        ],
    };
    assert!(OwnedRuntime::mount("root", wide).is_err());
    assert_eq!(by_id("ngroups").children().length(), 0);
}

/// FLIP に opt-in した NestedList でも、上限超過の入力は値を読む（所有化する）前に弾く。
#[cfg(feature = "layout-animation")]
#[wasm_bindgen_test]
fn nested_limits_reject_before_layout_snapshot() {
    use fandhe_frontend_core::keyed::MAX_KEYED_LIST_KEY_BYTES;
    use nested::{group, item};
    use std::cell::Cell;
    use std::rc::Rc;
    struct Counting {
        inner: nested::Groups,
        reads: Rc<Cell<usize>>,
    }
    impl Component for Counting {
        type Action = nested::Act;
        fn update(&mut self, a: nested::Act) {
            self.inner.update(a)
        }
        fn view(&self) -> fandhe_frontend_core::Node {
            self.inner.view()
        }
        fn decode_action(n: &str, p: &str) -> Option<nested::Act> {
            nested::Groups::decode_action(n, p)
        }
    }
    impl OwnedView for Counting {
        const REGIONS: &'static [Region] = nested::Groups::REGIONS;
        fn value(&self, r: usize, b: usize) -> Option<Cow<'_, str>> {
            self.inner.value(r, b)
        }
        fn row_count(&self, r: usize) -> usize {
            self.inner.row_count(r)
        }
        fn row_key(&self, r: usize, row: usize) -> Cow<'_, str> {
            self.inner.row_key(r, row)
        }
        fn row_value(&self, r: usize, row: usize, b: usize) -> Option<Cow<'_, str>> {
            self.reads.set(self.reads.get() + 1);
            self.inner.row_value(r, row, b)
        }
        fn child_row_count(&self, r: usize, row: usize) -> usize {
            self.inner.child_row_count(r, row)
        }
        fn child_row_key(&self, r: usize, row: usize, c: usize) -> Cow<'_, str> {
            self.inner.child_row_key(r, row, c)
        }
        fn child_row_value(
            &self,
            r: usize,
            row: usize,
            c: usize,
            b: usize,
        ) -> Option<Cow<'_, str>> {
            self.reads.set(self.reads.get() + 1);
            self.inner.child_row_value(r, row, c, b)
        }
    }
    nested::empty_page(&doc());
    by_id("ngroups")
        .set_attribute("data-fandhe-flip-auto", "")
        .unwrap();
    let long = "k".repeat(MAX_KEYED_LIST_KEY_BYTES / 2 + 1);
    let reads = Rc::new(Cell::new(0));
    let wide = Counting {
        inner: nested::Groups {
            title: "T".into(),
            groups: vec![
                group("g1", "g1", vec![item(&long, "t", "/x")]),
                group("g2", "g2", vec![item(&long, "t", "/x")]),
            ],
        },
        reads: reads.clone(),
    };
    assert!(OwnedRuntime::mount("root", wide).is_err());
    assert_eq!(by_id("ngroups").children().length(), 0);
    assert_eq!(reads.get(), 0);
}

#[wasm_bindgen_test]
fn nested_invalid_template_pair_fails_before_touching_the_dom() {
    use fandhe_frontend_core::template;
    struct Bad;
    impl Component for Bad {
        type Action = ();
        fn update(&mut self, _: ()) {}
        fn view(&self) -> fandhe_frontend_core::Node {
            fandhe_frontend_core::text("")
        }
        fn decode_action(_: &str, _: &str) -> Option<()> {
            None
        }
    }
    impl OwnedView for Bad {
        const REGIONS: &'static [Region] = &[Region::NestedList {
            container: "ngroups",
            row: template!("li"[("ul"[rows])]),
            child: template!("li"[("ul"[rows])]),
        }];
        fn value(&self, _: usize, _: usize) -> Option<Cow<'_, str>> {
            None
        }
    }
    nested::empty_page(&doc());
    by_id("ngroups").set_inner_html("<li>keep</li>");
    assert!(OwnedRuntime::mount("root", Bad).is_err());
    assert_eq!(by_id("ngroups").inner_html(), "<li>keep</li>");
}

#[wasm_bindgen_test]
fn nested_xss_child_text_and_url() {
    nested::empty_page(&doc());
    let mut s = nested_state();
    s.groups[0].items.push(nested::item(
        "x",
        "<img src=x onerror=alert(1)>",
        "javascript:alert(1)",
    ));
    let _rt = OwnedRuntime::mount("root", s).unwrap();
    let ngroups = by_id("ngroups");
    assert!(ngroups.query_selector("img").unwrap().is_none());
    let links = ngroups.query_selector_all("a").unwrap();
    let last = links.item(2).unwrap().dyn_into::<Element>().unwrap();
    assert!(!last.has_attribute("href"));
    assert!(!app::has_dangerous_attr(&ngroups));
}
