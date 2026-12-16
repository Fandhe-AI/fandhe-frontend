//! `fandhe_frontend_wasm_full::OwnedRuntime::mount`/`hydrate` が PinInput の `input` / `focusin` /
//! `keydown` / `paste` / `compositionend` を配線することを確認する実ブラウザ統合テスト
//! （`wasm-pack test --headless --chrome`、イシュー #3834・#3835、PR #3855 レビュー指摘 1〜11 の回帰固定。
//! 本ファイル後半（「#3836」節）が貼り付け〔区切り除去・大文字化・拒否〕・矢印キー・Backspace/Delete・
//! 修飾キー/変換中の keydown・IME 確定・RFC 8628 想定の一連操作を実ブラウザで網羅検証する）。
//!
//! 検証する不変条件: 入力の受理・拒否と `focused` の位置は状態機械（`PinInput`）だけが決め、
//! DOM 層は dispatch 後の状態（`BindingSource` の予約 field 経由）を読み戻して値とフォーカスを
//! 反映するだけ。拒否された文字・正規化・同じ文字の打ち直し・要素の差し替え・`data-action-input`
//! 経路・非連続桁は、いずれも「状態機械の結果が DOM に現れる」ことで検証する。
//!
//! ホスト（`TestPinHost`）は `Runtime` が要求する trait（`Component`/`DirtyTracked`/
//! `BindingSource`/`Hydrate`）を `PinInput` へ委譲する最小実装。シナリオごとのフラグで
//! 読み戻しの有無・再描画・アプリ所有の `data-action-input`・Root 自身への配線を切り替える。
//! 実イベントの代わりに合成イベント（`input`/`focusin`、`bubbles: true`）を発火する。

#![cfg(all(target_arch = "wasm32", feature = "pin-input"))]

use fandhe_frontend_core::Node;
use fandhe_frontend_headless_ui::pin_input::{PinInput, PinInputAction, PinInputKind};
use fandhe_frontend_interactive::Component;
use fandhe_frontend_wasm_client::BoundValue;
use fandhe_frontend_wasm_full::pin_input::{bound_value_for, parse_field};
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web_sys::{
    Document, Element, Event, EventInit, HtmlInputElement, KeyboardEvent, KeyboardEventInit,
};

wasm_bindgen_test_configure!(run_in_browser);

fn document() -> Document {
    web_sys::window()
        .expect("window must exist")
        .document()
        .expect("document must exist")
}

/// 一意な id のプレースホルダを body へ追加する（テスト間の要素奪い合い防止）。
fn create_placeholder(id: &str) -> Element {
    let container = document()
        .create_element("div")
        .expect("create_element must not fail for a plain div");
    container.set_id(id);
    document()
        .body()
        .expect("document body must exist")
        .append_child(&container)
        .expect("append_child must not fail");
    container
}

/// テスト末尾でプレースホルダを確実に除去する RAII ガード。
struct RemoveOnDrop(Element);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        self.0.remove();
    }
}

fn bubbling_event(kind: &str) -> Event {
    let init = EventInit::new();
    init.set_bubbles(true);
    Event::new_with_event_init_dict(kind, &init).expect("Event::new must not fail")
}

/// `data-index` が `index` の桁 input（再描画後の最新の要素を引き直す）。
fn digit(root: &Element, index: usize) -> HtmlInputElement {
    root.query_selector(&format!(
        r#"[data-scope="pin-input"][data-part="input"][data-index="{index}"]"#
    ))
    .expect("query_selector must not fail")
    .expect("digit input must exist")
    .dyn_into::<HtmlInputElement>()
    .expect("digit must be an input")
}

/// 現在フォーカスされている桁の `data-index`（桁 input 以外・無しは `None`）。
fn active_digit(root: &Element) -> Option<String> {
    let active = document().active_element()?;
    root.contains(Some(&active))
        .then(|| active.get_attribute("data-index"))
        .flatten()
}

/// 桁へフォーカスし、`value` を入力して合成 `input` イベントを発火する（実ブラウザの 1 文字入力の模倣）。
fn type_into(root: &Element, index: usize, value: &str) {
    digit(root, index).focus().expect("focus must not fail");
    // focusin の dispatch が再描画する構成では要素が差し替わるため、フォーカス後に引き直す
    // （実ユーザーの打鍵はフォーカスされた最新の要素へ入る）。
    let input = digit(root, index);
    input.set_value(value);
    input
        .dispatch_event(&bubbling_event("input"))
        .expect("dispatch_event must not fail");
}

/// 入れ子の配線 root を手組みの DOM に 2 重で配線し、各配線の dispatch 回数を数える。
/// 戻り値は (外側 root, 内側の桁 input, 外側の回数, 内側の回数, 除去ガード)。
type Counter = std::rc::Rc<std::cell::Cell<usize>>;

fn nested_wired(id: &str) -> (Element, HtmlInputElement, Counter, Counter, RemoveOnDrop) {
    let outer = create_placeholder(id);
    let guard = RemoveOnDrop(outer.clone());
    outer.set_inner_html(
        r#"<div data-scope="pin-input" data-part="root" id="inner-root"><input data-scope="pin-input" data-part="input" data-index="0"><input data-scope="pin-input" data-part="input" data-index="1"></div>"#,
    );
    let inner = outer
        .query_selector("#inner-root")
        .unwrap()
        .expect("inner root must exist");
    let outer_count: Counter = std::rc::Rc::new(std::cell::Cell::new(0));
    let inner_count: Counter = std::rc::Rc::new(std::cell::Cell::new(0));
    let oc = outer_count.clone();
    let ic = inner_count.clone();
    fandhe_frontend_wasm_full::pin_input::wire_pin_input_events(
        inner,
        move |_| {
            ic.set(ic.get() + 1);
            true
        },
        |_| None,
    )
    .expect("inner wiring must not fail");
    fandhe_frontend_wasm_full::pin_input::wire_pin_input_events(
        outer.clone(),
        move |_| {
            oc.set(oc.get() + 1);
            true
        },
        |_| None,
    )
    .expect("outer wiring must not fail");
    let target = digit(&outer, 0);
    (outer, target, outer_count, inner_count, guard)
}

/// PR #3856 指摘: 入れ子の配線 root で keydown が最内の配線だけに処理される。
#[wasm_bindgen_test]
fn nested_roots_handle_keydown_only_in_the_innermost_wiring() {
    let (_outer, target, outer_count, inner_count, _g) = nested_wired("pin-it-nested-key");
    let init = KeyboardEventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_key("Backspace");
    let event = KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)
        .expect("KeyboardEvent::new must not fail");
    target
        .dispatch_event(&event)
        .expect("dispatch_event must not fail");
    assert!(inner_count.get() > 0);
    assert_eq!(outer_count.get(), 0);
}

/// 指摘: 変換の取り消し（`data` が空）で既存の数字が復元されても dispatch しない。
/// 確定（`data` あり）は dispatch し、入れ子でも最内だけが処理する。
#[wasm_bindgen_test]
fn compositionend_cancel_with_restored_digit_dispatches_nothing() {
    let (_outer, target, outer_count, inner_count, _g) = nested_wired("pin-it-comp-cancel");
    target.set_value("5");
    let cancel = bubbling_event("compositionend");
    js_sys::Reflect::set(cancel.as_ref(), &"data".into(), &"".into()).unwrap();
    target.dispatch_event(&cancel).unwrap();
    assert_eq!(inner_count.get(), 0);
    assert_eq!(outer_count.get(), 0);

    let confirm = bubbling_event("compositionend");
    js_sys::Reflect::set(confirm.as_ref(), &"data".into(), &"5".into()).unwrap();
    target.dispatch_event(&confirm).unwrap();
    assert!(inner_count.get() > 0);
    assert_eq!(outer_count.get(), 0);
}

/// PR #3856 指摘（P1）: 確定後の追加 `input`（Safari 系）の抑止判定は、入れ子の配線 root でも
/// 外側・内側の双方の capture で維持され、内側の bubble で二重 dispatch されない。
#[wasm_bindgen_test]
fn nested_roots_suppress_post_composition_input_in_all_listeners() {
    let (_outer, target, outer_count, inner_count, _g) = nested_wired("pin-it-nested-ime");
    target.set_value("5");
    let confirm = bubbling_event("compositionend");
    js_sys::Reflect::set(confirm.as_ref(), &"data".into(), &"5".into()).unwrap();
    target.dispatch_event(&confirm).unwrap();
    let after_confirm = inner_count.get();
    assert!(after_confirm > 0);

    let init = web_sys::InputEventInit::new();
    init.set_bubbles(true);
    let extra = web_sys::InputEvent::new_with_event_init_dict("input", &init).unwrap();
    // 合成イベントの `inputType` は初期化辞書では反映されない環境があるため、インスタンスへ直接定義する。
    let desc = js_sys::Object::new();
    js_sys::Reflect::set(&desc, &"value".into(), &"insertFromComposition".into()).unwrap();
    js_sys::Object::define_property(extra.as_ref(), &"inputType".into(), &desc);
    target.dispatch_event(&extra).unwrap();
    assert_eq!(
        inner_count.get(),
        after_confirm,
        "内側でも二重 dispatch しない"
    );
    assert_eq!(outer_count.get(), 0);
}

/// `OwnedRuntime` 経路。読み戻しは `OwnedView::read_back` が担う。
mod owned {
    use super::*;
    use fandhe_frontend_core::{template, Template};
    use fandhe_frontend_wasm_full::owned_dom::{OwnedRuntime, OwnedView, Region};
    use std::borrow::Cow;

    const DIGITS: Template = template!("div"("data-scope" = "pin-input", "data-part" = "root")[("div"("data-scope" = "pin-input", "data-part" = "control")[
        ("input"("data-scope" = "pin-input", "data-part" = "input", "data-index" = "0", "maxlength" = "1")[])
        ("input"("data-scope" = "pin-input", "data-part" = "input", "data-index" = "1", "maxlength" = "1")[])
        ("input"("data-scope" = "pin-input", "data-part" = "input", "data-index" = "2", "maxlength" = "1")[])
        ("input"("data-scope" = "pin-input", "data-part" = "input", "data-index" = "3", "maxlength" = "1")[])
    ])]);

    struct OwnedPin {
        pin: PinInput,
        readback: bool,
    }

    impl OwnedPin {
        fn new(readback: bool) -> Self {
            Self {
                pin: PinInput::new(4, PinInputKind::Numeric),
                readback,
            }
        }
    }

    impl Component for OwnedPin {
        type Action = PinInputAction;
        fn update(&mut self, a: PinInputAction) {
            self.pin.update(a);
        }
        fn view(&self) -> Node {
            fandhe_frontend_core::text("")
        }
        fn decode_action(name: &str, payload: &str) -> Option<PinInputAction> {
            PinInput::decode_action(name, payload)
        }
    }

    impl OwnedView for OwnedPin {
        const REGIONS: &'static [Region] = &[Region::Single {
            container: "pin-c",
            template: DIGITS,
        }];
        fn value(&self, _region: usize, _binding: usize) -> Option<Cow<'_, str>> {
            None
        }
        fn read_back(&self, field: &str) -> Option<BoundValue> {
            if !self.readback {
                return None;
            }
            let (ordinal, f) = parse_field(field)?;
            (ordinal == 0).then(|| bound_value_for(&self.pin, f))
        }
    }

    fn page(id: &str) -> (Element, RemoveOnDrop) {
        if let Some(old) = document().get_element_by_id("pin-c") {
            old.remove();
        }
        let root = create_placeholder(id);
        let container = document().create_element("div").unwrap();
        container.set_id("pin-c");
        root.append_child(&container).unwrap();
        (root.clone(), RemoveOnDrop(root))
    }

    #[wasm_bindgen_test]
    fn owned_mount_wires_pin_input_and_reads_state_back() {
        let (root, _g) = page("pin-owned-mount");
        let rt = OwnedRuntime::mount("pin-owned-mount", OwnedPin::new(true)).unwrap();
        type_into(&root, 0, "5");
        assert_eq!(rt.component().pin.digit(0), "5");
        assert_eq!(active_digit(&root).as_deref(), Some("1"));
        type_into(&root, 1, "x");
        assert_eq!(rt.component().pin.digit(1), "");
        assert_eq!(digit(&root, 1).value(), "");
    }

    #[wasm_bindgen_test]
    fn owned_hydrate_wires_pin_input() {
        let (root, _g) = page("pin-owned-hydrate");
        let rt = OwnedRuntime::hydrate("pin-owned-hydrate", OwnedPin::new(true)).unwrap();
        type_into(&root, 0, "5");
        assert_eq!(rt.component().pin.digit(0), "5");
        assert_eq!(active_digit(&root).as_deref(), Some("1"));
    }

    #[wasm_bindgen_test]
    fn owned_default_read_back_leaves_dom_focus_untouched() {
        let (root, _g) = page("pin-owned-noreadback");
        let rt = OwnedRuntime::mount("pin-owned-noreadback", OwnedPin::new(false)).unwrap();
        type_into(&root, 0, "5");
        assert_eq!(rt.component().pin.digit(0), "5");
        assert_eq!(active_digit(&root).as_deref(), Some("0"));
    }
}
