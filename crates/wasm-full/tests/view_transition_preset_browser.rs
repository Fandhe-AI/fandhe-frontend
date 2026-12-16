//! `Runtime::apply_with_view_transition_named`（イシュー #2516）と
//! `OwnedRuntime::apply_with_view_transition_named`（feature
//! `view-transition-preset`）の実ブラウザ統合テスト（`wasm-pack test
//! --headless --chrome`）。
//!
//! `document.startViewTransition` の記録用スタブ・機能非対応シャドウは
//! `runtime_view_transition_browser.rs` の同名ヘルパーと同じ意図の
//! 自己完結な複製である（テスト実行単位の制約上、他テストバイナリの
//! private 定義を import できないため、本リポジトリの既存流儀どおり
//! 複製する）。
//!
//! - 検証 A: `apply_with_view_transition_named(Slide)` 呼び出し後、
//!   `document.documentElement` の `data-fandhe-view-transition` 属性が
//!   `"slide"` になること。
//! - 検証 B: その後 `apply_with_view_transition()`（unnamed）を呼ぶと
//!   属性が除去される（named/unnamed 混在時の是正、`Self::
//!   apply_with_view_transition` 冒頭の属性除去が効くこと）。
//! - 検証 C: 機能非対応（`startViewTransition` が非関数）でも、呼び出し
//!   直後（同期）に属性が設定され DOM が更新済みであること
//!   （graceful degradation）。

#![cfg(target_arch = "wasm32")]
#![cfg(feature = "view-transition-preset")]

use fandhe_frontend_wasm_full::owned_dom::OwnedRuntime;
use fandhe_frontend_wasm_full::view_transition_preset::{
    ViewTransitionPreset, VIEW_TRANSITION_PRESET_ATTR,
};
use js_sys::{Function, Reflect};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;
use web_sys::Document;

wasm_bindgen_test_configure!(run_in_browser);

#[path = "support/owned_dom_app.rs"]
mod app;

fn document_as_value(document: &Document) -> JsValue {
    JsValue::from(document.clone())
}

fn document_as_object(document: &Document) -> js_sys::Object {
    document.clone().unchecked_into::<js_sys::Object>()
}

/// `runtime_view_transition_browser.rs::ViewTransitionStub` の複製
/// （doc 参照。呼び出し回数の記録は本テストでは不要なため省く）。
/// update コールバックを同期的に即実行する（本テストは遅延・競合の
/// 検証を対象としないため）。
struct ViewTransitionStub {
    _closure: Closure<dyn FnMut(JsValue) -> JsValue>,
}

impl ViewTransitionStub {
    fn install(document: &Document) -> Self {
        let closure = Closure::wrap(Box::new(move |update: JsValue| -> JsValue {
            if let Some(update_fn) = update.dyn_ref::<Function>() {
                let _ = update_fn.call0(&JsValue::NULL);
            }
            JsValue::UNDEFINED
        }) as Box<dyn FnMut(JsValue) -> JsValue>);
        Reflect::set(
            &document_as_value(document),
            &JsValue::from_str("startViewTransition"),
            closure.as_ref().unchecked_ref(),
        )
        .expect("Reflect::set must not fail when shadowing a plain instance property");
        Self { _closure: closure }
    }
}

impl Drop for ViewTransitionStub {
    fn drop(&mut self) {
        let document = web_sys::window()
            .and_then(|w| w.document())
            .expect("document must exist");
        let _ = Reflect::delete_property(
            &document_as_object(&document),
            &JsValue::from_str("startViewTransition"),
        );
    }
}

/// `runtime_view_transition_browser.rs::NonFunctionViewTransitionShadow`
/// の複製（doc 参照）。
struct NonFunctionViewTransitionShadow;

impl NonFunctionViewTransitionShadow {
    fn install(document: &Document) -> Self {
        Reflect::set(
            &document_as_value(document),
            &JsValue::from_str("startViewTransition"),
            &JsValue::from_str("not-a-function"),
        )
        .expect("Reflect::set must not fail when shadowing a plain instance property");
        Self
    }
}

impl Drop for NonFunctionViewTransitionShadow {
    fn drop(&mut self) {
        let document = web_sys::window()
            .and_then(|w| w.document())
            .expect("document must exist");
        let _ = Reflect::delete_property(
            &document_as_object(&document),
            &JsValue::from_str("startViewTransition"),
        );
    }
}

fn document_element_attr(document: &Document) -> Option<String> {
    document
        .document_element()
        .and_then(|el| el.get_attribute(VIEW_TRANSITION_PRESET_ATTR))
}

fn owned_mount(document: &Document) -> OwnedRuntime<app::App> {
    app::empty_page(document);
    OwnedRuntime::mount("root", app::App::default()).expect("mount must succeed")
}

/// `OwnedRuntime` 版の検証 A: named で属性が設定される（拡張プリセットも）。
#[wasm_bindgen_test]
fn owned_named_preset_sets_attr() {
    let document = web_sys::window().unwrap().document().unwrap();
    let _stub = ViewTransitionStub::install(&document);
    let rt = owned_mount(&document);

    rt.apply_with_view_transition_named(ViewTransitionPreset::Slide);
    assert_eq!(document_element_attr(&document).as_deref(), Some("slide"));
    rt.apply_with_view_transition_named(ViewTransitionPreset::Iris);
    assert_eq!(document_element_attr(&document).as_deref(), Some("iris"));
    rt.apply_with_view_transition_named(ViewTransitionPreset::MaskRadial);
    assert_eq!(
        document_element_attr(&document).as_deref(),
        Some("mask-radial")
    );
}

/// `OwnedRuntime` 版の検証 B: named の後に unnamed を呼ぶと属性が除去される。
#[cfg(feature = "view-transitions")]
#[wasm_bindgen_test]
fn owned_unnamed_call_clears_named_preset_attr() {
    let document = web_sys::window().unwrap().document().unwrap();
    let _stub = ViewTransitionStub::install(&document);
    let rt = owned_mount(&document);

    rt.apply_with_view_transition_named(ViewTransitionPreset::Slide);
    assert_eq!(document_element_attr(&document).as_deref(), Some("slide"));
    rt.apply_with_view_transition();
    assert_eq!(document_element_attr(&document), None);
}

/// `OwnedRuntime` 版の検証 C: 非対応でも同期で属性が設定され、DOM が反映される。
#[wasm_bindgen_test]
fn owned_named_preset_falls_back_synchronously_when_unsupported() {
    let document = web_sys::window().unwrap().document().unwrap();
    let _shadow = NonFunctionViewTransitionShadow::install(&document);
    let rt = owned_mount(&document);

    rt.shared_component().borrow_mut().n = 8;
    rt.apply_with_view_transition_named(ViewTransitionPreset::Wipe);

    assert_eq!(document_element_attr(&document).as_deref(), Some("wipe"));
    let span = document.query_selector("#hdr span").unwrap().unwrap();
    assert_eq!(span.text_content().as_deref(), Some("8"));
}
