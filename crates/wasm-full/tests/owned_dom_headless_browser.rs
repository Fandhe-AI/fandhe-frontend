//! `OwnedRuntime` 上の headless クリック配線と keynav（イシュー #4417）の実ブラウザ統合テスト。
//!
//! クリックは `owned_dom_headless_app` のテンプレート（束縛点は `data-probe`）で、
//! keynav は領域外 `#extra` へ手組みした DOM で確かめる。
//! 配線依存の確認だけを `headless-wiring` でゲートし、XSS 回帰と readonly guard はどの構成でも走らせる。

#![cfg(target_arch = "wasm32")]

#[path = "support/owned_dom_headless_app.rs"]
mod app;

use app::{empty_page, HeadlessView, Parts};
use fandhe_frontend_headless_ui::RadioGroup;
use fandhe_frontend_wasm_full::owned_dom::OwnedRuntime;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web_sys::{Document, Element, Event, EventInit, HtmlInputElement};

wasm_bindgen_test_configure!(run_in_browser);

fn doc() -> Document {
    web_sys::window().unwrap().document().unwrap()
}

#[cfg(feature = "headless-wiring")]
fn click(el: &Element) {
    let init = EventInit::new();
    init.set_bubbles(true);
    el.dispatch_event(&Event::new_with_event_init_dict("click", &init).unwrap())
        .unwrap();
}

fn cancelable_click() -> Event {
    let init = EventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    Event::new_with_event_init_dict("click", &init).unwrap()
}

fn buttons() -> Vec<Element> {
    let list = doc().query_selector_all("#hv button").unwrap();
    (0..list.length())
        .map(|i| list.get(i).unwrap().dyn_into().unwrap())
        .collect()
}

fn probe() -> String {
    doc()
        .query_selector("#hv [data-part=root]")
        .unwrap()
        .unwrap()
        .get_attribute("data-probe")
        .unwrap()
}

type View<C> = HeadlessView<C>;

fn view<C>(inner: C, scope: &'static str, parts: Parts) -> View<C> {
    HeadlessView {
        inner,
        scope,
        parts,
    }
}

const NONE3: Parts = [("", None), ("", None), ("", None)];

/// headless クリック配線（feature `headless-wiring`）に依存する操作確認。
#[cfg(feature = "headless-wiring")]
mod wiring {
    use super::*;
    use app::ssr_page;
    use fandhe_frontend_headless_ui::data_attrs::Orientation;
    use fandhe_frontend_headless_ui::date::{PlainDate, Weekday};
    use fandhe_frontend_headless_ui::state::SingleSelect;
    use fandhe_frontend_headless_ui::{Calendar, Combobox, Dialog, Menu, Menubar, NavigationMenu};
    use fandhe_frontend_interactive::Component;
    use std::fmt::Debug;

    /// 各ボタンを順にクリックし、そのたびに状態の Debug 表現と DOM の束縛が一致することを返す。
    /// 戻り値は各クリック前後で状態が変わったか。
    fn click_each<C>(rt: &OwnedRuntime<View<C>>) -> Vec<bool>
    where
        C: Component + Debug + Clone + PartialEq + 'static,
    {
        let mut changed = Vec::new();
        for b in buttons() {
            let before = rt.shared_component().borrow().inner.clone();
            click(&b);
            let after = rt.shared_component().borrow().inner.clone();
            assert_eq!(probe(), format!("{after:?}"), "DOM must follow state");
            changed.push(before != after);
        }
        changed
    }

    fn mount_clicks<C>(inner: C, scope: &'static str, parts: Parts) -> Vec<bool>
    where
        C: Component + Debug + Clone + PartialEq + 'static,
    {
        empty_page(&doc());
        let rt = OwnedRuntime::mount("root", view(inner, scope, parts)).unwrap();
        // 要素が作り直されていないこと。
        let first = buttons()[0].clone();
        let out = click_each(&rt);
        assert!(first.is_same_node(Some(&buttons()[0])));
        out
    }

    #[wasm_bindgen_test]
    fn collapsible_trigger_toggles_and_reflects() {
        let parts = [("trigger", None), ("trigger", None), ("", None)];
        let ch = mount_clicks(
            fandhe_frontend_headless_ui::collapsible::Collapsible::default(),
            "collapsible",
            parts,
        );
        assert_eq!(ch, [true, true, false]);
    }

    #[wasm_bindgen_test]
    fn dialog_trigger_and_close_trigger() {
        let parts = [("trigger", None), ("close-trigger", None), ("", None)];
        let ch = mount_clicks(Dialog::default(), "dialog", parts);
        assert_eq!(ch, [true, true, false]);
    }

    #[wasm_bindgen_test]
    fn popover_trigger_and_close_trigger() {
        let parts = [("trigger", None), ("close-trigger", None), ("", None)];
        let ch = mount_clicks(
            fandhe_frontend_headless_ui::popover::Popover::default(),
            "popover",
            parts,
        );
        assert_eq!(ch, [true, true, false]);
    }

    #[wasm_bindgen_test]
    fn tooltip_trigger_toggles() {
        let parts = [("trigger", None), ("", None), ("", None)];
        let ch = mount_clicks(
            fandhe_frontend_headless_ui::tooltip::Tooltip::default(),
            "tooltip",
            parts,
        );
        assert!(ch[0]);
    }

    #[wasm_bindgen_test]
    fn menu_trigger_toggles() {
        let parts = [("trigger", None), ("", None), ("", None)];
        let ch = mount_clicks(Menu::default(), "menu", parts);
        assert!(ch[0]);
    }

    #[wasm_bindgen_test]
    fn tabs_trigger_selects_value() {
        let parts = [("trigger", Some("a")), ("trigger", Some("b")), ("", None)];
        let ch = mount_clicks(SingleSelect::default(), "tabs", parts);
        assert_eq!(ch, [true, true, false]);
    }

    #[wasm_bindgen_test]
    fn radio_group_item_selects_value() {
        let parts = [("item", Some("red")), ("item", Some("blue")), ("", None)];
        empty_page(&doc());
        let rt =
            OwnedRuntime::mount("root", view(RadioGroup::default(), "radio-group", parts)).unwrap();
        let bs = buttons();
        click(&bs[0]);
        assert!(rt.shared_component().borrow().inner.is_checked("red"));
        click(&bs[1]);
        let c = rt.shared_component();
        assert!(c.borrow().inner.is_checked("blue"));
        assert!(!c.borrow().inner.is_checked("red"));
    }

    #[wasm_bindgen_test]
    fn select_trigger_item_and_clear() {
        let parts = [
            ("trigger", None),
            ("item", Some("a")),
            ("clear-trigger", None),
        ];
        let ch = mount_clicks(
            fandhe_frontend_headless_ui::select::Select::default(),
            "select",
            parts,
        );
        assert_eq!(ch, [true, true, true]);
    }

    #[wasm_bindgen_test]
    fn combobox_trigger_item_and_clear() {
        let parts = [
            ("trigger", None),
            ("item", Some("a")),
            ("clear-trigger", None),
        ];
        let ch = mount_clicks(Combobox::default(), "combobox", parts);
        assert!(ch[0]);
    }

    #[wasm_bindgen_test]
    fn toggle_group_item_toggles() {
        let parts = [("item", Some("a")), ("item", Some("a")), ("", None)];
        let ch = mount_clicks(
            fandhe_frontend_headless_ui::toggle_group::ToggleGroup::default(),
            "toggle-group",
            parts,
        );
        assert_eq!(ch, [true, true, false]);
    }

    #[wasm_bindgen_test]
    fn accordion_item_trigger_toggles() {
        let parts = [
            ("item-trigger", Some("a")),
            ("item-trigger", Some("a")),
            ("", None),
        ];
        let ch = mount_clicks(
            fandhe_frontend_headless_ui::accordion::Accordion::default(),
            "accordion",
            parts,
        );
        assert_eq!(ch, [true, true, false]);
    }

    #[wasm_bindgen_test]
    fn navigation_menu_trigger_toggles() {
        let parts = [("trigger", Some("a")), ("trigger", Some("a")), ("", None)];
        let ch = mount_clicks(NavigationMenu::default(), "navigation-menu", parts);
        assert_eq!(ch, [true, true, false]);
    }

    #[wasm_bindgen_test]
    fn menubar_trigger_toggles() {
        let parts = [("trigger", Some("0")), ("trigger", Some("0")), ("", None)];
        let inner = Menubar::new(0, 3, None, false, Orientation::Horizontal);
        let ch = mount_clicks(inner, "menubar", parts);
        assert_eq!(ch, [true, true, false]);
    }

    #[wasm_bindgen_test]
    fn tree_view_branch_and_item() {
        let parts = [("branch", Some("b")), ("item", Some("i")), ("", None)];
        let ch = mount_clicks(
            fandhe_frontend_headless_ui::tree_view::TreeView::default(),
            "tree-view",
            parts,
        );
        assert_eq!(ch, [true, true, false]);
    }

    #[wasm_bindgen_test]
    fn calendar_prev_next_and_day() {
        let today = PlainDate::new(2026, 3, 15).unwrap();
        let inner = Calendar::new(2026, 3, today, None, None, None, Weekday::Sunday).unwrap();
        let parts = [
            ("next-trigger", None),
            ("prev-trigger", None),
            ("day-trigger", Some("2026-03-05")),
        ];
        let ch = mount_clicks(inner, "calendar", parts);
        assert_eq!(ch, [true, true, true]);
    }

    #[wasm_bindgen_test]
    fn hydrate_wires_headless_clicks() {
        let parts = [("trigger", None), ("", None), ("", None)];
        let v = view(
            fandhe_frontend_headless_ui::collapsible::Collapsible::default(),
            "collapsible",
            parts,
        );
        ssr_page(&doc(), &v);
        let ssr_probe = probe();
        let rt = OwnedRuntime::hydrate(
            "root",
            view(
                fandhe_frontend_headless_ui::collapsible::Collapsible::default(),
                "collapsible",
                parts,
            ),
        )
        .unwrap();
        let ssr_button = buttons()[0].clone();
        click(&ssr_button);
        assert!(rt.shared_component().borrow().inner.is_open());
        assert_ne!(probe(), ssr_probe);
        assert!(ssr_button.is_same_node(Some(&buttons()[0])));
    }
}

/// 属性（`data-value`・`data-probe`）とテキストの束縛点を通るペイロードが、文字どおりの
/// 値として入り、要素として解釈されないこと。cfg を付けず、配線が無い構成では click の代わりに
/// `dispatch_action` で同じ select を当てる。
#[wasm_bindgen_test]
fn xss_payload_stays_literal_in_attribute_and_text_bindings() {
    let payload = "<script>window.__x=1</script><img src=x onerror=\"window.__x=1\">";
    let parts = [("item", Some(payload)), ("", None), ("", None)];
    empty_page(&doc());
    let rt =
        OwnedRuntime::mount("root", view(RadioGroup::default(), "radio-group", parts)).unwrap();
    let item = buttons()[0].clone();
    assert_eq!(item.get_attribute("data-value").as_deref(), Some(payload));
    #[cfg(feature = "headless-wiring")]
    click(&item);
    #[cfg(not(feature = "headless-wiring"))]
    assert!(matches!(
        rt.dispatch_action("select", payload).unwrap(),
        fandhe_frontend_wasm_full::DispatchOutcome::Dispatched
    ));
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

/// readonly RadioGroup のネイティブ radio への click は `OwnedRuntime` の配線
/// （`wire_readonly_click_guard`、feature に依存しない常時配線）で打ち消され、headless の select も
/// 走らないこと。readonly でない項目への click は打ち消されないこと。
#[wasm_bindgen_test]
fn readonly_radio_click_is_prevented() {
    empty_page(&doc());
    let rt =
        OwnedRuntime::mount("root", view(RadioGroup::default(), "radio-group", NONE3)).unwrap();
    extra(
        r#"<div data-scope="radio-group" data-part="root" role="radiogroup">
        <label data-scope="radio-group" data-part="item" data-value="ro" data-readonly=""><input data-scope="radio-group" data-part="item-hidden-input" type="radio" name="rg" value="ro" id="rg-ro"></label>
        <label data-scope="radio-group" data-part="item" data-value="rw"><input data-scope="radio-group" data-part="item-hidden-input" type="radio" name="rg" value="rw" id="rg-rw"></label>
        </div>"#,
    );
    let ro = by("rg-ro");
    assert!(!ro.dispatch_event(&cancelable_click()).unwrap());
    assert!(!ro.dyn_into::<HtmlInputElement>().unwrap().checked());
    assert!(!rt.shared_component().borrow().inner.is_checked("ro"));
    assert!(by("rg-rw").dispatch_event(&cancelable_click()).unwrap());
}

fn extra(html: &str) -> Element {
    let e = doc().get_element_by_id("extra").unwrap();
    e.set_inner_html(html);
    e
}

fn by(id: &str) -> Element {
    doc().get_element_by_id(id).unwrap()
}

/// keynav（feature `keynav`）の検査。keynav の対象 scope の feature は `headless-wiring` を含意するため、
/// 両方が有効な構成だけで走らせる。
#[cfg(all(feature = "keynav", feature = "headless-wiring"))]
mod keynav {
    use super::*;
    use fandhe_frontend_headless_ui::state::SingleSelect;
    use web_sys::{HtmlElement, KeyboardEvent, KeyboardEventInit};

    fn keydown(el: &Element, key: &str) {
        let init = KeyboardEventInit::new();
        init.set_bubbles(true);
        init.set_cancelable(true);
        init.set_key(key);
        let e = KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
        el.dispatch_event(&e).unwrap();
    }

    #[wasm_bindgen_test]
    fn keynav_listbox_moves_highlight() {
        empty_page(&doc());
        let _rt =
            OwnedRuntime::mount("root", view(SingleSelect::default(), "tabs", NONE3)).unwrap();
        extra(
            r#"<div data-scope="listbox" data-part="content" role="listbox" tabindex="0" id="lb">
            <div data-scope="listbox" data-part="item" data-value="a" id="lb-a" role="option">A</div>
            <div data-scope="listbox" data-part="item" data-value="b" id="lb-b" role="option">B</div>
            </div>"#,
        );
        let lb = by("lb");
        keydown(&lb, "ArrowDown");
        assert_eq!(
            lb.get_attribute("aria-activedescendant").as_deref(),
            Some("lb-a")
        );
        keydown(&lb, "ArrowDown");
        assert_eq!(
            lb.get_attribute("aria-activedescendant").as_deref(),
            Some("lb-b")
        );
        assert!(by("lb-b").has_attribute("data-highlighted"));
    }

    #[wasm_bindgen_test]
    fn keynav_accordion_moves_focus() {
        empty_page(&doc());
        let _rt =
            OwnedRuntime::mount("root", view(SingleSelect::default(), "tabs", NONE3)).unwrap();
        extra(
            r#"<div data-scope="accordion" data-part="root">
            <div data-scope="accordion" data-part="item"><button data-scope="accordion" data-part="item-trigger" id="ac1">one</button></div>
            <div data-scope="accordion" data-part="item"><button data-scope="accordion" data-part="item-trigger" id="ac2">two</button></div>
            </div>"#,
        );
        by("ac1")
            .dyn_into::<HtmlElement>()
            .unwrap()
            .focus()
            .unwrap();
        keydown(&by("ac1"), "ArrowDown");
        assert_eq!(doc().active_element().unwrap().id(), "ac2");
    }

    /// manual 活性化: keynav がフォーカスだけ動かし、click が headless 配線から `Refresher` で反映されること。
    #[wasm_bindgen_test]
    fn keynav_tabs_manual_arrow_then_click_selects_and_reflects() {
        let parts = [("", None), ("", None), ("", None)];
        empty_page(&doc());
        let rt = OwnedRuntime::mount("root", view(SingleSelect::default(), "tabs", parts)).unwrap();
        extra(
            r#"<div data-scope="tabs" data-part="root">
            <div data-scope="tabs" data-part="list" role="tablist" data-orientation="horizontal" data-activation-mode="manual" data-loop-focus="true">
            <button data-scope="tabs" data-part="trigger" data-value="a" id="t-a" role="tab" tabindex="0">A</button>
            <button data-scope="tabs" data-part="trigger" data-value="b" id="t-b" role="tab" tabindex="-1">B</button>
            </div></div>"#,
        );
        by("t-a")
            .dyn_into::<HtmlElement>()
            .unwrap()
            .focus()
            .unwrap();
        keydown(&by("t-a"), "ArrowRight");
        assert_eq!(doc().active_element().unwrap().id(), "t-b");
        assert!(!rt.shared_component().borrow().inner.is_selected("b"));
        click(&by("t-b"));
        assert!(rt.shared_component().borrow().inner.is_selected("b"));
        assert_eq!(
            probe(),
            format!("{:?}", rt.shared_component().borrow().inner)
        );
    }
}
