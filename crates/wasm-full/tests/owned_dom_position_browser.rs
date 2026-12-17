//! `OwnedRuntime` の position 配線（イシュー #4462 の指摘）の実ブラウザ統合テスト。
//!
//! `OwnedRuntime::wire` は個別の position 配線を持たず、`headless::wire_headless_component`
//! 内の position 処理（配線時の配置・global controller の設置・dispatch 後の再配置）に任せる。
//! その結果を `OwnedRuntime` 経由で観測する。観測方法は `position_browser.rs` と同じ
//! （`style` の `--fandhe-x` と `data-positioned`、合成 `resize` イベント）。
//!
//! positioner は領域外 `#extra` に手組みする。global controller は private な thread_local
//! のため、`window` への合成 `resize` で positioner が再計算されることで設置を確かめる
//! （このファイルで controller を作る経路は `OwnedRuntime` の配線だけ）。

#![cfg(all(
    target_arch = "wasm32",
    feature = "position",
    feature = "headless-wiring"
))]

#[path = "support/owned_dom_headless_app.rs"]
mod app;

use app::{empty_page, ssr_page, HeadlessView, Parts};
use fandhe_frontend_headless_ui::popover::Popover;
use fandhe_frontend_wasm_full::owned_dom::OwnedRuntime;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web_sys::{Document, Element, Event, EventInit};

wasm_bindgen_test_configure!(run_in_browser);

const PARTS: Parts = [("trigger", None), ("close-trigger", None), ("", None)];

fn doc() -> Document {
    web_sys::window().unwrap().document().unwrap()
}

fn view() -> HeadlessView<Popover> {
    HeadlessView {
        inner: Popover::default(),
        scope: "popover",
        parts: PARTS,
    }
}

fn anchor_style(left: u32) -> String {
    format!("position: fixed; left: {left}px; top: 50px; width: 10px; height: 10px;")
}

/// 開いた positioner と anchor を持つ Popover を `#extra` へ入れる。`open` が false なら閉じた状態。
fn insert_popover(open: bool) {
    let state = if open { "open" } else { "closed" };
    let extra = doc().get_element_by_id("extra").unwrap();
    extra.set_inner_html(&format!(
        "<div data-scope=\"popover\" data-part=\"root\">\
         <div id=\"pos-anchor\" data-scope=\"popover\" data-part=\"anchor\" style=\"{}\"></div>\
         <div id=\"pos-positioner\" data-scope=\"popover\" data-part=\"positioner\" \
         data-state=\"{state}\" style=\"width: 100px; height: 50px;\"></div></div>",
        anchor_style(5)
    ));
}

fn positioner() -> Element {
    doc().get_element_by_id("pos-positioner").unwrap()
}

fn fandhe_x(el: &Element) -> f64 {
    let style = el.get_attribute("style").expect("style must be written");
    let rest = style
        .split("--fandhe-x:")
        .nth(1)
        .expect("--fandhe-x must exist");
    rest.split(['p', ';'])
        .next()
        .unwrap()
        .trim()
        .parse()
        .expect("--fandhe-x must be numeric")
}

fn click(el: &Element) {
    let init = EventInit::new();
    init.set_bubbles(true);
    el.dispatch_event(&Event::new_with_event_init_dict("click", &init).unwrap())
        .unwrap();
}

fn trigger() -> Element {
    let list = doc().query_selector_all("#hv button").unwrap();
    list.get(0).unwrap().dyn_into().unwrap()
}

fn resize() {
    let w = web_sys::window().unwrap();
    w.dispatch_event(&Event::new("resize").unwrap()).unwrap();
}

fn assert_positioned_near_5px(p: &Element) {
    assert_eq!(p.get_attribute("data-positioned").as_deref(), Some(""));
    assert!(
        fandhe_x(p) < 100.0,
        "anchor は left: 5px のはず: {:?}",
        p.get_attribute("style")
    );
}

#[wasm_bindgen_test]
fn mount_positions_open_positioner() {
    empty_page(&doc());
    insert_popover(true);
    assert!(positioner().get_attribute("data-positioned").is_none());
    let _rt = OwnedRuntime::mount("root", view()).unwrap();
    assert_positioned_near_5px(&positioner());
}

#[wasm_bindgen_test]
fn hydrate_positions_open_positioner() {
    ssr_page(&doc(), &view());
    insert_popover(true);
    assert!(positioner().get_attribute("data-positioned").is_none());
    let _rt = OwnedRuntime::hydrate("root", view()).unwrap();
    assert_positioned_near_5px(&positioner());
}

#[wasm_bindgen_test]
fn headless_click_dispatch_repositions_open_positioner() {
    empty_page(&doc());
    insert_popover(false);
    let rt = OwnedRuntime::mount("root", view()).unwrap();
    // 閉じた positioner は配線時に配置されない。
    assert!(positioner().get_attribute("data-positioned").is_none());
    // 配線の外（利用者側の描画）で開いたものを、dispatch 後の再配置が拾う。
    positioner().set_attribute("data-state", "open").unwrap();
    assert!(positioner().get_attribute("data-positioned").is_none());
    click(&trigger());
    assert!(rt.shared_component().borrow().inner.is_open());
    assert_positioned_near_5px(&positioner());
}

#[wasm_bindgen_test]
fn mount_installs_global_controller_that_follows_resize() {
    empty_page(&doc());
    insert_popover(true);
    let _rt = OwnedRuntime::mount("root", view()).unwrap();
    let before = fandhe_x(&positioner());
    assert!(before < 100.0);
    doc()
        .get_element_by_id("pos-anchor")
        .unwrap()
        .set_attribute("style", &anchor_style(400))
        .unwrap();
    resize();
    assert!(
        fandhe_x(&positioner()) > 300.0,
        "resize で global controller が再配置するはず"
    );
}
