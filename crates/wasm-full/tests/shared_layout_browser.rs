//! `crate::shared_layout`（イシュー #2536、feature `layout-animation`）の
//! `data-*` 配線を実ブラウザ上で駆動する統合テスト（`wasm-pack test
//! --headless --chrome`）。`layout_flip_browser.rs`（同一要素の並べ替え）
//! とは対象が異なり、本ファイルは「別要素が同じ役割を引き継ぐ」ケース
//! （`Runtime::rerender`/`apply_with_view_transition` が `root` サブツリー
//! を丸ごと再構築し、`data-fandhe-layout-id` の値が同じ新要素が旧要素とは
//! 別の DOM インスタンスになる）を検証する。
//!
//! `document.startViewTransition` の記録用スタブ・機能非対応シャドウは
//! `runtime_view_transition_browser.rs` と同じ意図の自己完結な複製
//! （同ファイル doc 参照）。

#![cfg(target_arch = "wasm32")]
// `Runtime::apply_with_view_transition`（feature `view-transitions`）経由で
// 共有レイアウト遷移を駆動するため、`layout-animation` 単体構成（CI の
// wasm-full feature matrix `-wiring` ジョブ、イシュー #2578）では
// `apply_with_view_transition` 自体が存在せずコンパイルできない。両
// feature を要求する。
#![cfg(all(feature = "layout-animation", feature = "view-transitions"))]

use fandhe_frontend_core::{el, Node};
use fandhe_frontend_interactive::{Component, DirtyTracked};
use fandhe_frontend_wasm_client::{BindingSource, BoundValue};
use fandhe_frontend_wasm_full::shared_layout::LAYOUT_ID_ATTR;
use fandhe_frontend_wasm_full::Runtime;
use js_sys::{Function, Reflect};
use std::cell::Cell;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use wasm_bindgen_test::*;
use web_sys::{Document, Element};

wasm_bindgen_test_configure!(run_in_browser);

/// `runtime_view_transition_browser.rs::create_placeholder` と同じ意図。
fn create_placeholder(document: &Document, id: &str) -> Element {
    let container = document
        .create_element("div")
        .expect("create_element must not fail for a plain div");
    container.set_id(id);
    document
        .body()
        .expect("document body must exist in browser test environment")
        .append_child(&container)
        .expect("append_child must not fail for a detached div");
    container
}

struct RemoveOnDrop(Element);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        self.0.remove();
    }
}

fn document_as_value(document: &Document) -> JsValue {
    JsValue::from(document.clone())
}

fn document_as_object(document: &Document) -> js_sys::Object {
    document.clone().unchecked_into::<js_sys::Object>()
}

/// `runtime_view_transition_browser.rs::ViewTransitionStub` の複製。
struct ViewTransitionStub {
    _closure: Closure<dyn FnMut(JsValue) -> JsValue>,
}

impl ViewTransitionStub {
    fn install(document: &Document) -> Self {
        let closure = Closure::wrap(Box::new(move |update: JsValue| -> JsValue {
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

/// `runtime_view_transition_browser.rs::NonFunctionViewTransitionShadow` の複製。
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

/// `runtime_view_transition_browser.rs::next_animation_frame` の複製。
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

/// `runtime_view_transition_browser.rs::wait_until` の複製。
async fn wait_until<F: Fn() -> bool>(condition: F, max_frames: u32) -> bool {
    for _ in 0..max_frames {
        if condition() {
            return true;
        }
        next_animation_frame().await;
    }
    condition()
}

/// テスト専用の最小 component。`state`（`Before`/`After`）に応じて、
/// [`LAYOUT_ID_ATTR`]="indicator" を持つ要素の位置・サイズ（絶対配置の
/// inline `style`）を変える。`view()` は毎回 `data-testid` を持つ**新規
/// ノード**を構築する（束縛点・keyed list を使わないため、`Runtime::
/// rerender`/`apply_with_view_transition` の全再描画経路でのみ更新が
/// 反映される。`shared_layout`（別要素引き継ぎ）の対象範囲を検証する
/// ための最小構成）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Position {
    Before,
    After,
}

struct IndicatorState {
    position: Cell<Position>,
    dirty: Vec<&'static str>,
}

impl IndicatorState {
    fn new() -> Self {
        Self {
            position: Cell::new(Position::Before),
            dirty: Vec::new(),
        }
    }
}

impl Component for IndicatorState {
    type Action = ();

    fn update(&mut self, _action: Self::Action) {}

    fn view(&self) -> Node {
        let style = match self.position.get() {
            Position::Before => "position:absolute;left:0px;top:0px;width:50px;height:50px",
            Position::After => "position:absolute;left:150px;top:80px;width:80px;height:80px",
        };
        el(
            "div",
            vec![("data-testid", "indicator-root")],
            vec![el(
                "span",
                vec![
                    ("data-testid", "indicator"),
                    (LAYOUT_ID_ATTR, "indicator"),
                    ("style", style),
                ],
                vec![],
            )],
        )
    }

    fn decode_action(_name: &str, _payload: &str) -> Option<Self::Action> {
        None
    }
}

impl DirtyTracked for IndicatorState {
    fn dirty_fields(&self) -> &[&'static str] {
        &self.dirty
    }
}

impl BindingSource for IndicatorState {
    fn bound_value(&self, _field: &str) -> Option<BoundValue> {
        None
    }
}

fn indicator_transform(placeholder: &Element) -> String {
    placeholder
        .query_selector("[data-testid='indicator']")
        .expect("query_selector must not fail")
        .expect("indicator must exist")
        .dyn_ref::<web_sys::HtmlElement>()
        .expect("indicator must be an HtmlElement")
        .style()
        .get_property_value("transform")
        .expect("get_property_value must not fail")
}

/// dispatch/rerender 経路（VT を介さない）は常に共有レイアウト遷移を
/// 起動する: `rerender()` 直後は補正 `transform` が書き込まれており、
/// 十分な時間待てば解除される。
#[wasm_bindgen_test]
async fn rerender_path_applies_shared_flip_between_differing_elements() {
    let window = web_sys::window().expect("window must exist");
    let document = window.document().expect("document must exist");
    let placeholder = create_placeholder(&document, "shared-layout-rerender-root");
    let _cleanup = RemoveOnDrop(placeholder.clone());

    let runtime = Runtime::mount("shared-layout-rerender-root", IndicatorState::new())
        .expect("mount must succeed");
    assert!(
        indicator_transform(&placeholder).is_empty(),
        "初期表示には補正 transform がないはず"
    );

    runtime.component().position.set(Position::After);
    runtime.rerender();

    let transform_after_rerender = indicator_transform(&placeholder);
    assert!(
        !transform_after_rerender.is_empty(),
        "rerender 直後は別要素間の共有レイアウト遷移が補正 transform を \
         書き込んでいるはず"
    );

    assert!(
        wait_until(|| indicator_transform(&placeholder).is_empty(), 240).await,
        "十分な時間待てば FLIP が収束し transform が解除されているはず"
    );
}

/// View Transitions が使える場合は UA 側の同名要素 morph に委譲し、
/// 共有レイアウト遷移（本モジュール）は起動しない（実装計画「VT 委譲
/// 判定」）。
#[wasm_bindgen_test]
async fn view_transition_supported_delegates_and_writes_no_transform() {
    let window = web_sys::window().expect("window must exist");
    let document = window.document().expect("document must exist");
    let placeholder = create_placeholder(&document, "shared-layout-vt-supported-root");
    let _cleanup = RemoveOnDrop(placeholder.clone());
    let _stub = ViewTransitionStub::install(&document);

    let runtime = Runtime::mount("shared-layout-vt-supported-root", IndicatorState::new())
        .expect("mount must succeed");

    runtime.component().position.set(Position::After);
    runtime.apply_with_view_transition();

    // `style` 属性の**リテラル文字列**ではなく CSSOM 経由の
    // `get_property_value("left")` で判定する: `assign_transition_names`
    // （`shared_flip == false` 経路、UA 委譲時に本テストが起動する）が
    // 同じ要素へ `style().set_property("view-transition-name", ...)` を
    // 書き込むと、ブラウザは `style` 属性全体を CSSOM の正規シリアライズ
    // （コロン後に半角スペースを挿入）で書き戻すため、`el()` 構築時の
    // リテラル `"left:150px"`（スペースなし）との部分文字列一致が壊れる
    // （実装の不具合ではなく本アサーション側の脆さ）。
    assert!(
        wait_until(
            || {
                placeholder
                    .query_selector("[data-testid='indicator']")
                    .ok()
                    .flatten()
                    .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok())
                    .is_some_and(|el| {
                        el.style().get_property_value("left").ok().as_deref() == Some("150px")
                    })
            },
            60,
        )
        .await,
        "update コールバック実行後、after の位置へ再構築されていること"
    );
    assert!(
        indicator_transform(&placeholder).is_empty(),
        "VT 対応時は共有レイアウト遷移を起動しないため transform は書き \
         込まれないはず"
    );
}

/// View Transitions が非対応（機能検出失敗、同期フォールバック）の場合は
/// 共有レイアウト遷移を起動する。
#[wasm_bindgen_test]
fn view_transition_unsupported_falls_back_to_shared_flip() {
    let window = web_sys::window().expect("window must exist");
    let document = window.document().expect("document must exist");
    let placeholder = create_placeholder(&document, "shared-layout-vt-unsupported-root");
    let _cleanup = RemoveOnDrop(placeholder.clone());
    let _shadow = NonFunctionViewTransitionShadow::install(&document);

    let runtime = Runtime::mount("shared-layout-vt-unsupported-root", IndicatorState::new())
        .expect("mount must succeed");

    runtime.component().position.set(Position::After);
    runtime.apply_with_view_transition();

    assert!(
        !indicator_transform(&placeholder).is_empty(),
        "非対応ブラウザ相当の同期フォールバック経路では共有レイアウト \
         遷移が起動し、呼び出し直後に補正 transform が書き込まれている \
         はず"
    );
}

/// [`LAYOUT_ID_ATTR`] を持たない要素は共有レイアウト遷移の対象外であり、
/// `rerender` を経ても transform は一切書き込まれない。
struct PlainState {
    dirty: Vec<&'static str>,
}

impl Component for PlainState {
    type Action = ();

    fn update(&mut self, _action: Self::Action) {}

    fn view(&self) -> Node {
        el(
            "div",
            vec![("data-testid", "plain-root")],
            vec![el(
                "span",
                vec![("data-testid", "plain"), ("style", "position:absolute")],
                vec![],
            )],
        )
    }

    fn decode_action(_name: &str, _payload: &str) -> Option<Self::Action> {
        None
    }
}

impl DirtyTracked for PlainState {
    fn dirty_fields(&self) -> &[&'static str] {
        &self.dirty
    }
}

impl BindingSource for PlainState {
    fn bound_value(&self, _field: &str) -> Option<BoundValue> {
        None
    }
}

#[wasm_bindgen_test]
fn element_without_attr_is_untouched() {
    let window = web_sys::window().expect("window must exist");
    let document = window.document().expect("document must exist");
    let placeholder = create_placeholder(&document, "shared-layout-plain-root");
    let _cleanup = RemoveOnDrop(placeholder.clone());

    let runtime = Runtime::mount("shared-layout-plain-root", PlainState { dirty: Vec::new() })
        .expect("mount must succeed");
    runtime.rerender();

    let transform = placeholder
        .query_selector("[data-testid='plain']")
        .expect("query_selector must not fail")
        .expect("plain must exist")
        .dyn_ref::<web_sys::HtmlElement>()
        .expect("plain must be an HtmlElement")
        .style()
        .get_property_value("transform")
        .expect("get_property_value must not fail");
    assert!(
        transform.is_empty(),
        "data-fandhe-layout-id を持たない要素には共有レイアウト遷移が \
         適用されないはず"
    );
}

/// `OwnedRuntime`（所有権モデル）版。id を持つ要素が別の要素へ移る構成は、一覧の行の入れ替え
/// （旧い行が DOM から外れ、新しい行が同じ `data-fandhe-layout-id` を持つ）で表す。
/// 旧要素が接続されたままの付け替えは、突合が曖昧として対象にしない。
#[cfg(feature = "owned-dom")]
mod owned {
    use super::{
        create_placeholder, wait_until, NonFunctionViewTransitionShadow, RemoveOnDrop,
        ViewTransitionStub,
    };
    use fandhe_frontend_core::{template, Template};
    use fandhe_frontend_interactive::Component;
    use fandhe_frontend_wasm_full::owned_dom::{OwnedRuntime, OwnedView, Region};
    use std::borrow::Cow;
    use wasm_bindgen::JsCast;
    use wasm_bindgen_test::*;
    use web_sys::{Element, HtmlElement};

    const MARK: Template =
        template!("span"("data-fandhe-layout-id" = "indicator", "style" = bind)[]);
    const TWO: Template = template!("div"[
        ("span"(
            "data-testid" = "s1",
            "data-fandhe-layout-id" = bind,
            "style" = "position:absolute;left:0px;top:0px;width:50px;height:50px"
        )[])
        ("span"(
            "data-testid" = "s2",
            "data-fandhe-layout-id" = bind,
            "style" = "position:absolute;left:150px;top:80px;width:80px;height:80px"
        )[])
    ]);
    const STACKED: Template = template!("div"(
        "data-k" = bind,
        "data-fandhe-layout-id" = bind,
        "style" = "width:50px;height:50px"
    )[]);
    const PLAIN: Template =
        template!("div"[("span"("data-testid" = "p", "style" = "position:absolute")[])]);

    macro_rules! component {
        ($t:ty) => {
            impl Component for $t {
                type Action = ();
                fn update(&mut self, _: ()) {}
                fn view(&self) -> fandhe_frontend_core::Node {
                    fandhe_frontend_core::text("")
                }
                fn decode_action(_: &str, _: &str) -> Option<()> {
                    None
                }
            }
        };
    }

    /// 一覧の唯一の行 `key` が id `indicator` を持つ。キー `a` と `b` で位置が違う。
    struct Marker {
        key: &'static str,
    }

    /// `owner` が 1 なら `s1`、2 なら `s2` が id `indicator` を持つ（Single 領域）。
    struct Indicator {
        owner: u8,
    }

    struct Plain;

    /// 行は静的な `style` で縦に積まれ、キー `a`・`b` の行だけが id `indicator` を持つ。
    struct Stack {
        keys: &'static [&'static str],
    }

    component!(Marker);
    component!(Indicator);
    component!(Plain);
    component!(Stack);

    impl OwnedView for Marker {
        const REGIONS: &'static [Region] = &[Region::List {
            container: "os-slot",
            row: MARK,
        }];
        fn value(&self, _: usize, _: usize) -> Option<Cow<'_, str>> {
            None
        }
        fn row_count(&self, _: usize) -> usize {
            1
        }
        fn row_key(&self, _: usize, _: usize) -> Cow<'_, str> {
            Cow::Borrowed(self.key)
        }
        fn row_value(&self, _: usize, _: usize, _: usize) -> Option<Cow<'_, str>> {
            Some(Cow::Borrowed(if self.key == "a" {
                "position:absolute;left:0px;top:0px;width:50px;height:50px"
            } else {
                "position:absolute;left:150px;top:80px;width:80px;height:80px"
            }))
        }
    }

    impl OwnedView for Indicator {
        const REGIONS: &'static [Region] = &[Region::Single {
            container: "os-slot",
            template: TWO,
        }];
        fn value(&self, _: usize, b: usize) -> Option<Cow<'_, str>> {
            (usize::from(self.owner) == b + 1).then_some(Cow::Borrowed("indicator"))
        }
    }

    impl OwnedView for Stack {
        const REGIONS: &'static [Region] = &[Region::List {
            container: "os-slot",
            row: STACKED,
        }];
        fn value(&self, _: usize, _: usize) -> Option<Cow<'_, str>> {
            None
        }
        fn row_count(&self, _: usize) -> usize {
            self.keys.len()
        }
        fn row_key(&self, _: usize, row: usize) -> Cow<'_, str> {
            Cow::Borrowed(self.keys[row])
        }
        fn row_value(&self, _: usize, row: usize, binding: usize) -> Option<Cow<'_, str>> {
            let key = self.keys[row];
            match binding {
                0 => Some(Cow::Borrowed(key)),
                _ => (key != "x").then_some(Cow::Borrowed("indicator")),
            }
        }
    }

    impl OwnedView for Plain {
        const REGIONS: &'static [Region] = &[Region::Single {
            container: "os-slot",
            template: PLAIN,
        }];
        fn value(&self, _: usize, _: usize) -> Option<Cow<'_, str>> {
            None
        }
    }

    fn page(id: &str) -> (Element, RemoveOnDrop) {
        let document = web_sys::window().unwrap().document().unwrap();
        let root = create_placeholder(&document, id);
        let slot = document.create_element("div").unwrap();
        slot.set_id("os-slot");
        root.append_child(&slot).unwrap();
        (root.clone(), RemoveOnDrop(root))
    }

    fn marker(root: &Element) -> HtmlElement {
        root.query_selector("[data-fandhe-layout-id]")
            .unwrap()
            .unwrap()
            .unchecked_into()
    }

    fn span(root: &Element, testid: &str) -> HtmlElement {
        root.query_selector(&format!("[data-testid='{testid}']"))
            .unwrap()
            .unwrap()
            .unchecked_into()
    }

    fn transform(el: &HtmlElement) -> String {
        el.style().get_property_value("transform").unwrap()
    }

    #[wasm_bindgen_test]
    async fn owned_refresh_applies_shared_flip_between_differing_elements() {
        let (root, _g) = page("os-root-1");
        let rt = OwnedRuntime::mount("os-root-1", Marker { key: "a" }).unwrap();
        assert!(transform(&marker(&root)).is_empty());
        rt.shared_component().borrow_mut().key = "b";
        assert!(rt.refresher().refresh().unwrap());
        assert!(
            !transform(&marker(&root)).is_empty(),
            "新しい行に補正 transform が書かれる"
        );
        assert!(
            wait_until(|| transform(&marker(&root)).is_empty(), 240).await,
            "収束後は解除される"
        );
    }

    #[wasm_bindgen_test]
    async fn owned_view_transition_supported_delegates_and_writes_no_transform() {
        let (root, _g) = page("os-root-2");
        let document = web_sys::window().unwrap().document().unwrap();
        let _stub = ViewTransitionStub::install(&document);
        let rt = OwnedRuntime::mount("os-root-2", Marker { key: "a" }).unwrap();
        rt.shared_component().borrow_mut().key = "b";
        rt.apply_with_view_transition();
        assert!(
            wait_until(
                || marker(&root)
                    .get_attribute("style")
                    .is_some_and(|s| s.contains("150px")),
                60
            )
            .await,
            "update コールバックで新しい行へ反映される"
        );
        let new_row = marker(&root);
        assert!(
            transform(&new_row).is_empty(),
            "UA に任せる反映では JS の補正を書かない"
        );
        let name = new_row
            .style()
            .get_property_value("view-transition-name")
            .unwrap();
        assert!(
            name.starts_with("fandhe-shared-") && name.ends_with("-indicator"),
            "新要素側に名前が付く: {name}"
        );
    }

    #[wasm_bindgen_test]
    fn owned_view_transition_unsupported_falls_back_to_shared_flip() {
        let (root, _g) = page("os-root-3");
        let document = web_sys::window().unwrap().document().unwrap();
        let _shadow = NonFunctionViewTransitionShadow::install(&document);
        let rt = OwnedRuntime::mount("os-root-3", Marker { key: "a" }).unwrap();
        rt.shared_component().borrow_mut().key = "b";
        rt.apply_with_view_transition();
        assert!(
            !transform(&marker(&root)).is_empty(),
            "同期フォールバックでは JS の shared が動く"
        );
    }

    /// Single 領域で束縛した id が別の要素へ移ると、`view-transition-name` も移る
    /// （旧要素の名前は消える）。
    #[wasm_bindgen_test]
    async fn owned_single_region_moves_view_transition_name_with_the_id() {
        let (root, _g) = page("os-root-5");
        let document = web_sys::window().unwrap().document().unwrap();
        let _stub = ViewTransitionStub::install(&document);
        let rt = OwnedRuntime::mount("os-root-5", Indicator { owner: 1 }).unwrap();
        rt.shared_component().borrow_mut().owner = 2;
        rt.apply_with_view_transition();
        assert!(
            wait_until(
                || span(&root, "s2").has_attribute("data-fandhe-layout-id"),
                60
            )
            .await
        );
        let name = |t: &str| {
            span(&root, t)
                .style()
                .get_property_value("view-transition-name")
                .unwrap()
        };
        assert!(name("s2").starts_with("fandhe-shared-"));
        assert_eq!(name("s1"), "");
        assert!(transform(&span(&root, "s2")).is_empty());
    }

    /// UA に任せる反映の前に、静的な `style` の行で進行中の shared を止める
    /// （束縛した `style` を持たない領域でも、補正途中の状態を UA に取り込ませない）。
    #[wasm_bindgen_test]
    async fn owned_view_transition_stops_in_progress_shared_with_static_style() {
        let (root, _g) = page("os-root-6");
        let rt = OwnedRuntime::mount("os-root-6", Stack { keys: &["a"] }).unwrap();
        rt.shared_component().borrow_mut().keys = &["x", "b"];
        assert!(rt.refresher().refresh().unwrap());
        let b = marker(&root);
        assert_eq!(b.get_attribute("data-k").as_deref(), Some("b"));
        assert!(!transform(&b).is_empty(), "前提: 行 b で shared が進行中");
        let document = web_sys::window().unwrap().document().unwrap();
        let _stub = ViewTransitionStub::install(&document);
        rt.shared_component().borrow_mut().keys = &["b"];
        rt.apply_with_view_transition();
        assert!(
            wait_until(
                || root.query_selector("[data-k='x']").unwrap().is_none(),
                60
            )
            .await,
            "update コールバックで反映される"
        );
        assert!(
            transform(&b).is_empty(),
            "UA に任せる反映では進行中の shared を止めて補正を外す"
        );
    }

    #[wasm_bindgen_test]
    fn owned_element_without_attr_is_untouched() {
        let (root, _g) = page("os-root-4");
        let rt = OwnedRuntime::mount("os-root-4", Plain).unwrap();
        assert!(rt.refresher().refresh().unwrap());
        assert!(transform(&span(&root, "p")).is_empty());
    }
}
