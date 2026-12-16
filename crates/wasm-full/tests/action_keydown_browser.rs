//! 汎用 keydown 配線（`OwnedRuntime::mount`/`hydrate` の `Self::wire_keydown`、イシュー #3754）の
//! 実ブラウザ統合テスト（`wasm-pack test --headless --chrome`）。
//!
//! 純粋ロジック（属性解釈・キー照合・IME 除外）は `events.rs` の native テスト（#3753）が検証
//! 済みである。本ファイルは配線層が実 DOM 上で次を満たすことを固定する。
//!
//! 1. 一致したキーが action になり、束縛点・keyed list が差分更新され要素の同一性が保たれる
//! 2. 不一致キー・修飾キー不一致・IME 変換中（`isComposing` / `keyCode == 229`）は action にならない
//! 3. `data-keydown-prevent-default` の opt-in だけが `preventDefault()` を呼ぶ
//! 4. 先に動く部品専用リスナーが `preventDefault` したキーには譲る（優先順位）
//! 5. root 外の要素は解釈しない / hydrate 経路でも同じ配線が成立する / XSS 文字列は文字列のまま
//!
//! `AppState::view()` は keydown 属性を出力しないため、mount/hydrate の後に既存要素へ
//! `set_attribute` で属性を付ける（`closest` はイベント発生時に評価される）。

#![cfg(target_arch = "wasm32")]
#![cfg(feature = "action-keydown")]

use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web_sys::{Document, Element, Event, KeyboardEvent, KeyboardEventInit};

wasm_bindgen_test_configure!(run_in_browser);

fn same(a: &Element, b: Option<Element>) -> bool {
    b.is_some_and(|b| a.is_same_node(Some(&b)))
}

#[derive(Default, Clone, Copy)]
struct Mods {
    ctrl: bool,
    shift: bool,
    composing: bool,
    key_code: u32,
    repeat: bool,
}

/// 合成 keydown を `target` 上で発火し、`defaultPrevented` を返す。`bubbles`/`cancelable` は真。
fn press(target: &Element, key: &str, mods: Mods) -> bool {
    let init = KeyboardEventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_key(key);
    init.set_ctrl_key(mods.ctrl);
    init.set_shift_key(mods.shift);
    init.set_is_composing(mods.composing);
    init.set_key_code(mods.key_code);
    init.set_repeat(mods.repeat);
    let event = KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).expect("event");
    // `dispatch_event` は `preventDefault` されたとき false を返す。
    !target.dispatch_event(&event).expect("dispatch_event")
}

fn plain() -> Mods {
    Mods::default()
}

fn declare(el: &Element, action: &str, keys: &str) {
    el.set_attribute("data-action-keydown", action).unwrap();
    el.set_attribute("data-keys", keys).unwrap();
}

fn repeating() -> Mods {
    Mods {
        repeat: true,
        ..plain()
    }
}

// ---- document/window 部品との排他（イシュー #3768、設計記録 §41.5 方式 2b）----
//
// overlay の Escape・sidebar の Cmd/Ctrl+B と Escape・command の Ctrl/Cmd+K は root の bubble
// より後に動くため、部品が消費する keydown では汎用 action を見送り、部品が単独で処理する。
// 各ケースは「部品だけが動く」と「汎用 action が動かない」を同時に表明し、部品が消費しない
// 状況（閉じた overlay・無効化・dialog なし）では従来どおり汎用 action だけが動くことも固定する。

use fandhe_frontend_wasm_full::overlay::OverlayCloseController;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

fn element_with(document: &Document, tag: &str, attrs: &[(&str, &str)]) -> Element {
    let element = document.create_element(tag).expect("create_element");
    for (name, value) in attrs {
        element.set_attribute(name, value).expect("set_attribute");
    }
    element
}

fn current_document() -> Document {
    web_sys::window().unwrap().document().unwrap()
}

/// `target` へクリック回数を数えるリスナーを付けて回数のセルを返す。
fn count_clicks(target: &Element) -> Rc<Cell<u32>> {
    let count = Rc::new(Cell::new(0));
    let counter = count.clone();
    let closure = Closure::<dyn FnMut(Event)>::new(move |_event: Event| {
        counter.set(counter.get() + 1);
    });
    target
        .add_event_listener_with_callback("click", closure.as_ref().unchecked_ref())
        .unwrap();
    closure.forget();
    count
}

type CloseLog = Rc<RefCell<Vec<usize>>>;

fn overlay_controller(document: &Document) -> (OverlayCloseController, CloseLog) {
    let log: CloseLog = Rc::new(RefCell::new(Vec::new()));
    let sink = log.clone();
    let controller = OverlayCloseController::new(document, move |request| {
        sink.borrow_mut().push(request.index);
    })
    .expect("OverlayCloseController::new");
    (controller, log)
}

fn ctrl() -> Mods {
    Mods {
        ctrl: true,
        ..plain()
    }
}

// ---- OwnedRuntime（イシュー #4420）----

#[path = "support/owned_dom_app.rs"]
mod owned_app;

mod owned {
    use super::owned_app::{empty_page, ssr_page, App};
    use super::{
        count_clicks, ctrl, current_document, declare, element_with, overlay_controller, plain,
        press, repeating, same, Mods,
    };
    use fandhe_frontend_wasm_full::owned_dom::OwnedRuntime;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;
    use wasm_bindgen_test::*;
    use web_sys::{Element, Event};

    struct F {
        root: Element,
        rt: OwnedRuntime<App>,
        input: Element,
    }

    fn finish(root: Element, rt: OwnedRuntime<App>) -> F {
        let input = root.query_selector("#hdr input").unwrap().unwrap();
        F { root, rt, input }
    }

    fn mounted() -> F {
        let root = empty_page(&current_document());
        let rt = OwnedRuntime::mount("root", App::default()).unwrap();
        finish(root, rt)
    }

    fn hydrated() -> F {
        let root = ssr_page(&current_document(), &App::default());
        let rt = OwnedRuntime::hydrate("root", App::default()).unwrap();
        finish(root, rt)
    }

    fn counter(f: &F) -> Element {
        f.root.query_selector("#hdr span").unwrap().unwrap()
    }

    fn count(f: &F) -> u32 {
        f.rt.component().n
    }

    #[wasm_bindgen_test]
    fn matching_key_dispatches_updates_binding_and_keeps_identity() {
        let f = mounted();
        f.rt.dispatch_action("push", "a|A").unwrap();
        let row = f.root.query_selector("#list li").unwrap().unwrap();
        let span = counter(&f);
        declare(&f.input, "inc", "Control+Enter");

        press(&f.input, "Enter", ctrl());

        assert_eq!(count(&f), 1);
        assert_eq!(span.text_content().unwrap(), "1");
        assert!(span.is_same_node(Some(&counter(&f))));
        assert!(same(&row, f.root.query_selector("#list li").unwrap()));
        assert!(same(&f.input, f.root.query_selector("#hdr input").unwrap()));
    }

    #[wasm_bindgen_test]
    fn hydrate_path_wires_keydown() {
        let f = hydrated();
        declare(&f.input, "inc", "Escape");
        press(&f.input, "Escape", plain());
        assert_eq!(count(&f), 1);
        assert_eq!(counter(&f).text_content().unwrap(), "1");
    }

    #[wasm_bindgen_test]
    fn non_matching_ime_and_outside_root_are_ignored() {
        let f = mounted();
        declare(&f.input, "inc", "Escape");
        press(&f.input, "a", plain());
        press(
            &f.input,
            "Escape",
            Mods {
                shift: true,
                ..plain()
            },
        );
        press(
            &f.input,
            "Escape",
            Mods {
                composing: true,
                ..plain()
            },
        );
        press(
            &f.input,
            "Escape",
            Mods {
                key_code: 229,
                ..plain()
            },
        );
        let outside = element_with(&current_document(), "div", &[]);
        current_document()
            .body()
            .unwrap()
            .append_child(&outside)
            .unwrap();
        declare(&outside, "inc", "Escape");
        press(&outside, "Escape", plain());
        outside.remove();
        assert_eq!(count(&f), 0);
        press(&f.input, "Escape", plain());
        assert_eq!(count(&f), 1);
    }

    #[wasm_bindgen_test]
    fn prevent_default_is_opt_in_and_repeat_can_be_ignored() {
        let f = mounted();
        declare(&f.input, "inc", "Enter");
        assert!(!press(&f.input, "Enter", plain()));
        f.input
            .set_attribute("data-keydown-prevent-default", "")
            .unwrap();
        assert!(press(&f.input, "Enter", plain()));
        f.input
            .set_attribute("data-keydown-ignore-repeat", "")
            .unwrap();
        let before = count(&f);
        assert!(press(&f.input, "Enter", repeating()));
        assert_eq!(count(&f), before);
    }

    #[wasm_bindgen_test]
    fn earlier_listener_that_prevented_default_takes_priority() {
        let f = mounted();
        declare(&f.input, "inc", "Escape");
        let closure = Closure::<dyn FnMut(Event)>::new(|event: Event| event.prevent_default());
        f.input
            .add_event_listener_with_callback("keydown", closure.as_ref().unchecked_ref())
            .unwrap();
        press(&f.input, "Escape", plain());
        assert_eq!(count(&f), 0);
    }

    #[wasm_bindgen_test]
    fn script_like_payload_stays_text() {
        let f = mounted();
        let p = "k|<script>alert(1)</script>";
        declare(&f.input, "push", "Enter");
        f.input.set_attribute("data-payload", p).unwrap();
        press(&f.input, "Enter", plain());
        let row = f.root.query_selector("#list li").unwrap().unwrap();
        assert_eq!(row.text_content().unwrap(), "<script>alert(1)</script>");
        assert!(f.root.query_selector("script").unwrap().is_none());
    }

    /// data-payload なしでキー名そのものがペイロードになる経路。
    /// 束縛先（`a` のテキスト）へ文字列として入り、要素にならないことを確かめる。
    #[wasm_bindgen_test]
    fn script_like_key_name_stays_text() {
        let f = mounted();
        let key = "<script>alert(1)</script>";
        declare(&f.input, "label", key);

        press(&f.input, key, plain());

        assert_eq!(f.rt.component().label, key);
        let target = f.root.query_selector("#hdr a").unwrap().unwrap();
        assert_eq!(target.text_content().unwrap(), key);
        assert_eq!(target.children().length(), 0);
        assert!(target.inner_html().contains("&lt;script&gt;"));
        assert!(f.root.query_selector("script").unwrap().is_none());
    }

    #[wasm_bindgen_test]
    fn overlay_escape_is_exclusive_with_generic_action() {
        let f = mounted();
        declare(&f.input, "inc", "Escape");
        let document = current_document();
        let (controller, log) = overlay_controller(&document);
        let content = element_with(&document, "div", &[("data-scope", "dialog")]);
        f.root.append_child(&content).unwrap();
        let index = controller
            .push_overlay(&content, None)
            .expect("known scope");

        press(&f.input, "Escape", plain());
        assert_eq!(log.borrow().as_slice(), &[0]);
        assert_eq!(count(&f), 0, "generic action is skipped");

        controller.remove_overlay(index);
        press(&f.input, "Escape", plain());
        assert_eq!(count(&f), 1, "generic takes over");

        let content2 = element_with(
            &document,
            "div",
            &[("data-scope", "dialog"), ("data-close-on-escape", "false")],
        );
        f.root.append_child(&content2).unwrap();
        controller
            .push_overlay(&content2, None)
            .expect("known scope");
        press(&f.input, "Escape", plain());
        assert_eq!(count(&f), 2, "opt-out overlay leaves Escape to generic");
        drop(controller);
        press(&f.input, "Escape", plain());
        assert_eq!(count(&f), 3, "dropped controller no longer claims");
    }

    fn sidebar_in(f: &F, query: &str, trigger_disabled: bool) -> (Element, Rc<Cell<u32>>) {
        let document = current_document();
        let provider = element_with(
            &document,
            "div",
            &[
                ("data-scope", "sidebar"),
                ("data-part", "provider"),
                ("data-state", "collapsed"),
            ],
        );
        let trigger = element_with(
            &document,
            "button",
            &[("data-scope", "sidebar"), ("data-part", "trigger")],
        );
        if trigger_disabled {
            trigger.set_attribute("data-disabled", "").unwrap();
        }
        provider.append_child(&trigger).unwrap();
        f.root.append_child(&provider).unwrap();
        let clicks = count_clicks(&trigger);
        fandhe_frontend_wasm_full::sidebar::wire_sidebar_events_with_query(f.root.clone(), query)
            .expect("wire_sidebar_events_with_query");
        (provider, clicks)
    }

    #[wasm_bindgen_test]
    fn sidebar_keys_are_exclusive_with_generic_action() {
        let f = mounted();
        declare(&f.input, "inc", "Control+b");
        let (_p, clicks) = sidebar_in(&f, "(max-width: 0px)", false);
        press(&f.input, "b", ctrl());
        assert_eq!(clicks.get(), 1);
        assert_eq!(count(&f), 0, "generic action is skipped");

        let g = mounted();
        declare(&g.input, "inc", "Control+b");
        let (_p, clicks) = sidebar_in(&g, "(max-width: 0px)", true);
        press(&g.input, "b", ctrl());
        assert_eq!(clicks.get(), 0);
        assert_eq!(count(&g), 1, "disabled trigger falls back to generic");
    }

    #[wasm_bindgen_test]
    fn sidebar_escape_on_open_drawer_is_exclusive_but_closed_is_not() {
        let f = mounted();
        declare(&f.input, "inc", "Escape");
        let (provider, clicks) = sidebar_in(&f, "(min-width: 1px)", false);
        provider.set_attribute("data-mobile", "").unwrap();
        provider.set_attribute("data-state", "expanded").unwrap();
        press(&f.input, "Escape", plain());
        assert_eq!(clicks.get(), 1);
        assert_eq!(count(&f), 0);
        provider.set_attribute("data-state", "collapsed").unwrap();
        press(&f.input, "Escape", plain());
        assert_eq!(clicks.get(), 1);
        assert_eq!(count(&f), 1);
    }

    fn command_in(f: &F, disabled: bool, with_dialog: bool) -> Rc<RefCell<Vec<String>>> {
        let document = current_document();
        let command_root = element_with(
            &document,
            "div",
            &[("data-scope", "command"), ("data-part", "root")],
        );
        if disabled {
            command_root.set_attribute("data-disabled", "").unwrap();
        }
        if with_dialog {
            let dialog = element_with(
                &document,
                "div",
                &[("data-scope", "command"), ("data-part", "dialog")],
            );
            command_root.append_child(&dialog).unwrap();
        }
        f.root.append_child(&command_root).unwrap();
        let log = Rc::new(RefCell::new(Vec::new()));
        let sink = log.clone();
        fandhe_frontend_wasm_full::command::wire_command_events(f.root.clone(), move |a| {
            sink.borrow_mut().push(a.action);
        })
        .expect("wire_command_events");
        log
    }

    #[wasm_bindgen_test]
    fn command_ctrl_k_is_exclusive_unless_unavailable() {
        let f = mounted();
        declare(&f.input, "inc", "Control+k");
        let log = command_in(&f, false, true);
        press(&f.input, "k", ctrl());
        assert_eq!(log.borrow().as_slice(), ["toggle"]);
        assert_eq!(count(&f), 0, "generic action is skipped");

        for (disabled, dialog) in [(false, false), (true, true)] {
            let g = mounted();
            declare(&g.input, "inc", "Control+k");
            let log = command_in(&g, disabled, dialog);
            press(&g.input, "k", ctrl());
            assert!(log.borrow().is_empty());
            assert_eq!(count(&g), 1, "falls back to generic");
        }
    }

    #[wasm_bindgen_test]
    fn stop_propagation_before_generic_keydown_runs_generic_action() {
        let document = current_document();
        let root = empty_page(&document);
        let stopper = Closure::<dyn FnMut(Event)>::new(|event: Event| event.stop_propagation());
        root.add_event_listener_with_callback("keydown", stopper.as_ref().unchecked_ref())
            .unwrap();
        let rt = OwnedRuntime::mount("root", App::default()).unwrap();
        let f = finish(root, rt);
        declare(&f.input, "inc", "Control+k");
        let log = command_in(&f, false, true);
        press(&f.input, "k", ctrl());
        assert!(log.borrow().is_empty());
        assert_eq!(count(&f), 1);
    }

    #[wasm_bindgen_test]
    fn unclaimed_keys_reach_generic_action_with_components_wired() {
        let f = mounted();
        declare(&f.input, "inc", "Control+j Escape");
        let (_controller, log) = overlay_controller(&current_document());
        let log_cmd = command_in(&f, false, true);
        let (_p, clicks) = sidebar_in(&f, "(max-width: 0px)", false);
        press(&f.input, "j", ctrl());
        press(&f.input, "Escape", plain());
        assert_eq!(count(&f), 2);
        assert!(log.borrow().is_empty() && log_cmd.borrow().is_empty());
        assert_eq!(clicks.get(), 0);
    }
}
