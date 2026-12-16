//! `Runtime::apply_with_view_transition` と `OwnedRuntime::apply_with_view_transition`
//! （feature `view-transitions`）の実ブラウザ統合テスト（`wasm-pack test --headless --chrome`）。
//!
//! `document.startViewTransition` の記録用スタブ（[`ViewTransitionStub`]）・
//! 機能非対応シャドウ（[`NonFunctionViewTransitionShadow`]）は
//! `nav_browser.rs` の同名ヘルパーと同じ意図の自己完結な複製である
//! （他テストバイナリの private 定義を import できないため複製する）。
//!
//! - 検証 A: 機能検出成功時、`apply_with_view_transition` が
//!   `document.startViewTransition` をちょうど 1 回呼び、update コールバック
//!   （実ブラウザでは非同期になり得るため [`wait_until`] で待つ）実行後に
//!   `root` 配下が現在の状態から再構築されていること。
//! - 検証 B: 機能非対応（`startViewTransition` が非関数）時、呼び出し直後
//!   （同期）に DOM が更新済みであること（graceful degradation）。
//!
//! feature 無効時に `nav.rs` の router 経由 `startViewTransition` が
//! 無条件で動作し続けることの証跡は、コンパイル契約
//! （`cargo check -p fandhe-frontend-wasm-full --no-default-features
//! --features wasm-bindgen-exports --target wasm32-unknown-unknown`）で
//! 別途示す（本ファイルの対象外）。

#![cfg(target_arch = "wasm32")]
#![cfg(feature = "view-transitions")]

use fandhe_frontend_wasm_full::owned_dom::OwnedRuntime;
use js_sys::{Function, Reflect};
use std::cell::Cell;
use std::rc::Rc;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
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

/// `nav_browser.rs::ViewTransitionStub` の複製（doc 参照）。
struct ViewTransitionStub {
    call_count: Rc<Cell<u32>>,
    _closure: Closure<dyn FnMut(JsValue) -> JsValue>,
}

impl ViewTransitionStub {
    fn install(document: &Document) -> Self {
        let call_count = Rc::new(Cell::new(0u32));
        let counter = call_count.clone();
        let closure = Closure::wrap(Box::new(move |update: JsValue| -> JsValue {
            counter.set(counter.get() + 1);
            if let Some(update_fn) = update.dyn_ref::<Function>() {
                let update_fn = update_fn.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    let _ = update_fn.call0(&JsValue::NULL);
                });
            }
            JsValue::UNDEFINED
        }) as Box<dyn FnMut(JsValue) -> JsValue>);
        Reflect::set(
            &document_as_value(document),
            &JsValue::from_str("startViewTransition"),
            closure.as_ref().unchecked_ref(),
        )
        .expect("Reflect::set must not fail when shadowing a plain instance property");
        Self {
            call_count,
            _closure: closure,
        }
    }

    fn calls(&self) -> u32 {
        self.call_count.get()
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

/// `nav_browser.rs::NonFunctionViewTransitionShadow` の複製（doc 参照）。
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

const FRAME_FALLBACK_TIMEOUT_MS: i32 = 100;

/// `nav_browser.rs::next_animation_frame` の複製（doc 参照。壁時計
/// フォールバック付きの 1 フレーム待機）。
async fn next_animation_frame() {
    let promise = js_sys::Promise::new(&mut |resolve, _reject| {
        let window = web_sys::window().expect("window must exist");

        let raf_resolve = resolve.clone();
        let raf_callback = Closure::once_into_js(move || {
            let _ = raf_resolve.call0(&JsValue::NULL);
        });
        window
            .request_animation_frame(raf_callback.unchecked_ref())
            .expect("requestAnimationFrame must not fail in test environment");

        let timeout_callback = Closure::once_into_js(move || {
            let _ = resolve.call0(&JsValue::NULL);
        });
        window
            .set_timeout_with_callback_and_timeout_and_arguments_0(
                timeout_callback.unchecked_ref(),
                FRAME_FALLBACK_TIMEOUT_MS,
            )
            .expect("setTimeout must not fail in test environment");
    });
    JsFuture::from(promise)
        .await
        .expect("requestAnimationFrame/setTimeout promise must not reject");
}

/// `nav_browser.rs::wait_until` の複製（doc 参照）。
async fn wait_until<F: Fn() -> bool>(condition: F, max_frames: u32) -> bool {
    for _ in 0..max_frames {
        if condition() {
            return true;
        }
        next_animation_frame().await;
    }
    condition()
}

fn hdr_text(document: &Document) -> Option<String> {
    document
        .query_selector("#hdr span")
        .ok()
        .flatten()
        .and_then(|el| el.text_content())
}

fn set_n(rt: &OwnedRuntime<app::App>, n: u32) {
    rt.shared_component().borrow_mut().n = n;
}

/// `OwnedRuntime` 版の検証 A: スタブが 1 回呼ばれ、コールバック後に差分反映され、
/// ルート要素は作り直されない。
#[wasm_bindgen_test]
async fn owned_apply_with_view_transition_diffs_in_callback() {
    let document = web_sys::window().unwrap().document().unwrap();
    app::empty_page(&document);
    let stub = ViewTransitionStub::install(&document);
    let rt = OwnedRuntime::mount("root", app::App::default()).expect("mount must succeed");
    let hdr_before = document
        .get_element_by_id("hdr")
        .unwrap()
        .first_element_child();

    set_n(&rt, 7);
    rt.apply_with_view_transition();

    assert_eq!(stub.calls(), 1);
    assert!(
        wait_until(|| hdr_text(&document).as_deref() == Some("7"), 60).await,
        "コールバック後に新しい状態へ反映されること"
    );
    let hdr_after = document
        .get_element_by_id("hdr")
        .unwrap()
        .first_element_child();
    assert!(
        hdr_before.unwrap().is_same_node(hdr_after.as_deref()),
        "差分反映のため既存ノードが保たれること"
    );
}

/// `OwnedRuntime` 版の検証 B: 非対応（`startViewTransition` が非関数）なら同期で反映する。
#[wasm_bindgen_test]
fn owned_apply_with_view_transition_falls_back_synchronously_when_unsupported() {
    let document = web_sys::window().unwrap().document().unwrap();
    app::empty_page(&document);
    let _shadow = NonFunctionViewTransitionShadow::install(&document);
    let rt = OwnedRuntime::mount("root", app::App::default()).expect("mount must succeed");

    set_n(&rt, 3);
    rt.apply_with_view_transition();

    assert_eq!(hdr_text(&document).as_deref(), Some("3"));
}

/// `OwnedRuntime` 版の検証 C: コールバックが遅れる間に状態が変わっても最新を反映する。
#[wasm_bindgen_test]
async fn owned_apply_with_view_transition_reflects_latest_state_when_callback_is_delayed() {
    let document = web_sys::window().unwrap().document().unwrap();
    app::empty_page(&document);
    let _stub = ViewTransitionStub::install(&document);
    let rt = OwnedRuntime::mount("root", app::App::default()).expect("mount must succeed");

    set_n(&rt, 5);
    rt.apply_with_view_transition();
    set_n(&rt, 9);

    assert!(
        wait_until(|| hdr_text(&document).as_deref() == Some("9"), 60).await,
        "遅延したコールバック後も最新の状態（9）が反映されること"
    );
}

/// `Refresher` の clone からも View Transition 付きで反映できる。
#[wasm_bindgen_test]
async fn owned_refresher_apply_with_view_transition() {
    let document = web_sys::window().unwrap().document().unwrap();
    app::empty_page(&document);
    let _stub = ViewTransitionStub::install(&document);
    let rt = OwnedRuntime::mount("root", app::App::default()).expect("mount must succeed");
    let refresher = rt.refresher().clone();

    set_n(&rt, 4);
    refresher.apply_with_view_transition();

    assert!(wait_until(|| hdr_text(&document).as_deref() == Some("4"), 60).await);
}
