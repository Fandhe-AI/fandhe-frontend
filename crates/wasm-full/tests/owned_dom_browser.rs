//! `owned_dom`（feature `owned-dom`、既定 on、イシュー #4377/#4400）の実ブラウザ統合テスト。

#![cfg(all(target_arch = "wasm32", feature = "owned-dom"))]

#[path = "support/owned_dom_app.rs"]
mod app;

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

#[wasm_bindgen_test]
fn xss_external_dangerous_attrs_are_stripped_on_next_update() {
    empty_page(&doc());
    let rt = OwnedRuntime::mount("root", app_with_rows()).unwrap();
    let hdr_root = by_id("hdr").first_element_child().unwrap();
    let list = by_id("list");
    let row = list.children().item(0).unwrap();
    for el in [&hdr_root, &list, &row] {
        el.set_attribute("onclick", "alert(1)").unwrap();
        el.set_attribute("href", "javascript:alert(1)").unwrap();
        el.set_attribute("data-keep", "1").unwrap();
    }
    rt.dispatch_action("inc", "").unwrap();
    for el in [&hdr_root, &list, &row] {
        assert!(!el.has_attribute("onclick"));
        assert!(!el.has_attribute("href"));
        assert!(el.has_attribute("data-keep"));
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
fn xss_list_failure_still_updates_later_regions_and_strips_attrs() {
    empty_page(&doc());
    let rt = OwnedRuntime::mount("root", ListFirst(app_with_rows())).unwrap();
    let hdr_root = by_id("hdr").first_element_child().unwrap();
    let list = by_id("list");
    for el in [&hdr_root, &list] {
        el.set_attribute("onclick", "alert(1)").unwrap();
    }
    // 重複キーで一覧の更新は失敗するが、状態は更新済みで呼び出し側へ Err が返る。
    assert!(rt.dispatch_action("push", "a|dup").is_err());
    assert_eq!(rt.component().0.rows.len(), 4);
    assert!(!hdr_root.has_attribute("onclick"));
    assert!(!list.has_attribute("onclick"));

    hdr_root.set_attribute("onclick", "alert(1)").unwrap();
    assert!(rt.dispatch_action("inc", "").is_err());
    assert_eq!(hdr_root.get_attribute("class").unwrap(), "n3");
    assert!(!hdr_root.has_attribute("onclick"));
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

/// avatar・clipboard の action だけを受理して記録し、領域へは何も出さない最小の状態。
#[cfg(any(feature = "avatar", feature = "clipboard"))]
#[derive(Default)]
struct ActionHost {
    seen: Vec<String>,
}
#[cfg(any(feature = "avatar", feature = "clipboard"))]
impl Component for ActionHost {
    type Action = String;
    fn update(&mut self, a: String) {
        self.seen.push(a);
    }
    fn view(&self) -> fandhe_frontend_core::Node {
        fandhe_frontend_core::text("")
    }
    fn decode_action(name: &str, _: &str) -> Option<String> {
        matches!(
            name,
            "loaded" | "error" | "reset" | "clipboard:copy" | "clipboard:reset"
        )
        .then(|| name.to_string())
    }
}
#[cfg(any(feature = "avatar", feature = "clipboard"))]
impl OwnedView for ActionHost {
    const REGIONS: &'static [Region] = &[Region::Single {
        container: "hdr",
        template: HDR,
    }];
    fn value(&self, _: usize, _: usize) -> Option<Cow<'_, str>> {
        None
    }
}

#[cfg(feature = "avatar")]
fn non_bubbling(kind: &str) -> Event {
    let init = EventInit::new();
    init.set_bubbles(false);
    Event::new_with_event_init_dict(kind, &init).unwrap()
}

#[cfg(feature = "avatar")]
#[wasm_bindgen_test]
fn mount_wires_avatar_and_reflects_dispatched_state() {
    let root = empty_page(&doc());
    let host = doc().create_element("div").unwrap();
    host.set_inner_html(
        "<span data-scope=\"avatar\" data-part=\"root\">\
         <img data-scope=\"avatar\" data-part=\"image\" data-state=\"hidden\" hidden>\
         <span data-scope=\"avatar\" data-part=\"fallback\" data-state=\"visible\">NM</span></span>",
    );
    root.append_child(&host).unwrap();
    let rt = OwnedRuntime::mount("root", ActionHost::default()).unwrap();
    let img = host.query_selector("[data-part='image']").unwrap().unwrap();
    img.dispatch_event(&non_bubbling("load")).unwrap();
    assert_eq!(img.get_attribute("data-state").as_deref(), Some("visible"));
    assert!(!img.has_attribute("hidden"));
    img.dispatch_event(&non_bubbling("error")).unwrap();
    assert_eq!(img.get_attribute("data-state").as_deref(), Some("hidden"));
    assert_eq!(rt.component().seen, ["loaded", "error"]);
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

/// `condition` が真になるまで 10ms 間隔で最大 300 回待つ。
#[cfg(feature = "clipboard")]
async fn wait_for(mut condition: impl FnMut() -> bool) {
    for _ in 0..300 {
        if condition() {
            return;
        }
        let promise = js_sys::Promise::new(&mut |resolve, _| {
            web_sys::window()
                .unwrap()
                .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 10)
                .unwrap();
        });
        wasm_bindgen_futures::JsFuture::from(promise).await.unwrap();
    }
}

#[cfg(feature = "clipboard")]
#[wasm_bindgen_test]
async fn mount_wires_clipboard_and_reflects_dispatched_state() {
    let root = empty_page(&doc());
    let host = doc().create_element("div").unwrap();
    host.set_inner_html(
        "<div data-scope=\"clipboard\" data-part=\"root\" data-value=\"v\">\
         <button data-scope=\"clipboard\" data-part=\"trigger\">Copy</button></div>",
    );
    root.append_child(&host).unwrap();
    let _stub = ClipboardStub::install();
    let rt = OwnedRuntime::mount("root", ActionHost::default()).unwrap();
    let clip_root = host.query_selector("[data-part='root']").unwrap().unwrap();
    let trigger: HtmlElement = host
        .query_selector("[data-part='trigger']")
        .unwrap()
        .unwrap()
        .unchecked_into();
    trigger.click();
    wait_for(|| clip_root.has_attribute("data-copied")).await;
    assert!(clip_root.has_attribute("data-copied"));
    assert_eq!(rt.component().seen, ["clipboard:copy"]);
}
