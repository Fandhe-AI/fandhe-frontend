//! drag-gesture の keyed list 再同期の実ブラウザ統合テスト
//! （`wasm-pack test --headless --chrome`）。
//!
//! `stagger_index_browser.rs` と同じ理由（製品コンポーネント
//! `interactive::AppState` では検証したい keyed list 操作を直接誘発
//! できない）で、本ファイル専用の最小 component（[`ListState`]）を使い、
//! `Runtime::apply_update_for_dirty` の keyed list 構造反映（`Insert`/
//! `Update`）経由で
//!
//! 1. 新規挿入された `data-fandhe-drag` 要素へ `touch-action: none` が
//!    最初の `pointerdown` より前に先行反映されること
//! 2. 既存行の内容変更（`KeyedOp::Update`）で
//!    `fandhe_frontend_wasm_client::keyed_dom::sync_attrs` が `style`
//!    属性を丸ごと削除した後も、`touch-action: none` と移動済みの
//!    位置（CSS カスタムプロパティ）が復元されること（`controller_for`
//!    が既存コントローラを返すだけでは DOM へ書き戻されない）
//!
//! を固定する（`resync_drag_gesture_attachments`/`DragController::
//! resync_dom` doc 参照）。

#![cfg(target_arch = "wasm32")]
#![cfg(feature = "drag-gesture")]

use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web_sys::{Element, Event, HtmlElement, PointerEvent, PointerEventInit};

wasm_bindgen_test_configure!(run_in_browser);

/// `stagger_index_browser.rs::RemoveOnDrop` と同じ意図。
struct RemoveOnDrop(Element);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        self.0.remove();
    }
}

/// `drag_gesture_browser.rs::pointer_event` と同じ意図・同じ理由で
/// `buttons` を 1（メインボタン押下中）に固定する。
/// `handle_pointermove` は `buttons() == 0` を stale drag の自己解除条件
/// に使うため、`buttons` 未設定（既定 0）のまま `pointermove` を発火
/// すると位置更新前に `release_drag` が呼ばれ、意図した経路
/// （実際に位置が動くこと）を検証できない。
fn pointer_event(kind: &str, pointer_id: i32, client_x: f64, client_y: f64) -> Event {
    let init = PointerEventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_pointer_id(pointer_id);
    init.set_client_x(client_x as i32);
    init.set_client_y(client_y as i32);
    init.set_buttons(1);
    init.set_button(0);
    init.set_is_primary(true);
    PointerEvent::new_with_event_init_dict(kind, &init)
        .expect("PointerEvent::new must not fail")
        .into()
}

/// `element` の CSS カスタムプロパティを px 単位数値として読み取る
/// （`drag_gesture_browser.rs::custom_property_px` と同じ意図）。
fn custom_property_px(element: &Element, name: &str) -> Option<f64> {
    let html = element.dyn_ref::<HtmlElement>()?;
    let raw = html.style().get_property_value(name).ok()?;
    raw.trim_end_matches("px").trim().parse::<f64>().ok()
}

/// `OwnedRuntime` 版（一覧の後段フックからの付け直し）。
mod owned_runtime {
    use super::{custom_property_px, pointer_event, RemoveOnDrop};
    use fandhe_frontend_animation::drag::{DRAG_X_PROPERTY, DRAG_Y_PROPERTY};
    use fandhe_frontend_core::{template, Template};
    use fandhe_frontend_interactive::Component;
    use fandhe_frontend_wasm_full::drag_gesture::{DRAGGING_STATE_ATTR, DRAG_AXIS_ATTR};
    use fandhe_frontend_wasm_full::owned_dom::{OwnedRuntime, OwnedView, Region};
    use std::borrow::Cow;
    use wasm_bindgen::JsCast;
    use wasm_bindgen_test::*;
    use web_sys::{Element, HtmlElement};

    /// style・軸を束縛しない行。
    const PLAIN: Template = template!(
        "li"(
            "data-fandhe-drag" = "",
            "tabindex" = "0",
            "data-testid" = "drag-item"
        )[text]
    );
    /// style・軸を束縛する行（更新で `style` 属性が書き換わる）。
    const STYLED: Template = template!(
        "li"(
            "data-fandhe-drag" = "",
            "tabindex" = "0",
            "data-testid" = "drag-item",
            "style" = bind,
            "data-fandhe-drag-axis" = bind
        )[text]
    );

    struct Item {
        key: String,
        text: String,
        style: String,
        axis: String,
    }

    /// `S` が真なら style・軸を束縛する行を使う。
    struct L<const S: bool> {
        items: Vec<Item>,
    }

    impl<const S: bool> L<S> {
        fn new(keys: &[&str]) -> Self {
            Self {
                items: keys
                    .iter()
                    .map(|k| Item {
                        key: (*k).to_owned(),
                        text: (*k).to_owned(),
                        style: String::new(),
                        axis: String::new(),
                    })
                    .collect(),
            }
        }
    }

    enum Act {
        Append(String),
        Rename(String, String),
        Style(String, String),
        Axis(String, String),
        Remove(String),
        Reverse,
    }

    impl<const S: bool> Component for L<S> {
        type Action = Act;
        fn update(&mut self, a: Act) {
            let find = |items: &mut Vec<Item>, k: &str| items.iter().position(|i| i.key == k);
            match a {
                Act::Append(k) => self.items.push(Item {
                    text: k.clone(),
                    key: k,
                    style: String::new(),
                    axis: String::new(),
                }),
                Act::Rename(k, v) => {
                    if let Some(p) = find(&mut self.items, &k) {
                        self.items[p].text = v;
                    }
                }
                Act::Style(k, v) => {
                    if let Some(p) = find(&mut self.items, &k) {
                        self.items[p].style = v;
                    }
                }
                Act::Axis(k, v) => {
                    if let Some(p) = find(&mut self.items, &k) {
                        self.items[p].axis = v;
                    }
                }
                Act::Remove(k) => self.items.retain(|i| i.key != k),
                Act::Reverse => self.items.reverse(),
            }
        }
        fn view(&self) -> fandhe_frontend_core::Node {
            fandhe_frontend_core::text("")
        }
        fn decode_action(name: &str, payload: &str) -> Option<Act> {
            let (k, v) = payload.split_once(':').unwrap_or((payload, ""));
            let (k, v) = (k.to_owned(), v.to_owned());
            Some(match name {
                "append" => Act::Append(k),
                "rename" => Act::Rename(k, v),
                "style" => Act::Style(k, v),
                "axis" => Act::Axis(k, v),
                "remove" => Act::Remove(k),
                "reverse" => Act::Reverse,
                _ => return None,
            })
        }
    }

    impl<const S: bool> OwnedView for L<S> {
        const REGIONS: &'static [Region] = &[Region::List {
            container: "list",
            row: if S { STYLED } else { PLAIN },
        }];
        fn value(&self, _: usize, _: usize) -> Option<Cow<'_, str>> {
            None
        }
        fn row_count(&self, _: usize) -> usize {
            self.items.len()
        }
        fn row_key(&self, _: usize, row: usize) -> Cow<'_, str> {
            Cow::Borrowed(self.items[row].key.as_str())
        }
        fn row_value(&self, _: usize, row: usize, b: usize) -> Option<Cow<'_, str>> {
            let it = &self.items[row];
            let opt = |s: &str| (!s.is_empty()).then(|| Cow::Owned(s.to_owned()));
            if S {
                match b {
                    0 => opt(&it.style),
                    1 => opt(&it.axis),
                    _ => Some(Cow::Borrowed(it.text.as_str())),
                }
            } else {
                Some(Cow::Borrowed(it.text.as_str()))
            }
        }
    }

    fn page(id: &str) -> (Element, RemoveOnDrop) {
        let document = web_sys::window().unwrap().document().unwrap();
        let root = document.create_element("div").unwrap();
        root.set_id(id);
        let list = document.create_element("ul").unwrap();
        list.set_id("list");
        root.append_child(&list).unwrap();
        document.body().unwrap().append_child(&root).unwrap();
        (root.clone(), RemoveOnDrop(root))
    }

    fn items(root: &Element) -> Vec<Element> {
        let l = root
            .query_selector_all("[data-testid='drag-item']")
            .unwrap();
        (0..l.length())
            .map(|i| l.get(i).unwrap().dyn_into().unwrap())
            .collect()
    }

    fn touch_action(el: &Element) -> String {
        el.dyn_ref::<HtmlElement>()
            .unwrap()
            .style()
            .get_property_value("touch-action")
            .unwrap()
    }

    fn drag(root: &Element, el: &Element, id: i32, to: f64) {
        el.dispatch_event(&pointer_event("pointerdown", id, 0.0, 0.0))
            .unwrap();
        root.dispatch_event(&pointer_event("pointermove", id, to, to))
            .unwrap();
        root.dispatch_event(&pointer_event("pointerup", id, to, to))
            .unwrap();
    }

    fn pos(el: &Element) -> (f64, f64) {
        (
            custom_property_px(el, DRAG_X_PROPERTY).unwrap_or(0.0),
            custom_property_px(el, DRAG_Y_PROPERTY).unwrap_or(0.0),
        )
    }

    #[wasm_bindgen_test]
    fn insert_prewires_touch_action_before_pointerdown() {
        let (root, _g) = page("owned-drag-1");
        let rt = OwnedRuntime::mount("owned-drag-1", L::<false>::new(&["a"])).unwrap();
        rt.dispatch_action("append", "b").unwrap();
        let its = items(&root);
        assert_eq!(its.len(), 2);
        assert_eq!(touch_action(&its[1]), "none");
        // 一度もドラッグしていない行はカスタムプロパティが未設定のまま。
        assert!(custom_property_px(&its[0], DRAG_X_PROPERTY).is_none());
        assert!(custom_property_px(&its[1], DRAG_X_PROPERTY).is_none());
    }

    #[wasm_bindgen_test]
    fn text_only_update_keeps_node_touch_action_and_position() {
        let (root, _g) = page("owned-drag-2");
        let rt = OwnedRuntime::mount("owned-drag-2", L::<false>::new(&["a"])).unwrap();
        let before = items(&root)[0].clone();
        drag(&root, &before, 1, 10.0);
        rt.dispatch_action("rename", "a:renamed").unwrap();
        let after = items(&root)[0].clone();
        assert!(after.is_same_node(Some(&before)));
        assert_eq!(touch_action(&after), "none");
        assert_eq!(pos(&after), (10.0, 10.0));
    }

    #[wasm_bindgen_test]
    fn style_update_restores_touch_action_and_position() {
        let (root, _g) = page("owned-drag-3");
        let rt = OwnedRuntime::mount("owned-drag-3", L::<true>::new(&["a"])).unwrap();
        let before = items(&root)[0].clone();
        assert_eq!(touch_action(&before), "none");
        drag(&root, &before, 1, 10.0);
        rt.dispatch_action("style", "a:color: red").unwrap();
        rt.dispatch_action("style", "a:color: blue").unwrap();
        let after = items(&root)[0].clone();
        assert!(after.is_same_node(Some(&before)));
        assert!(after.get_attribute("style").is_some());
        assert_eq!(touch_action(&after), "none");
        assert_eq!(pos(&after), (10.0, 10.0));
    }

    #[wasm_bindgen_test]
    fn axis_update_applies_to_subsequent_drag() {
        let (root, _g) = page("owned-drag-4");
        let rt = OwnedRuntime::mount("owned-drag-4", L::<true>::new(&["a"])).unwrap();
        let el = items(&root)[0].clone();
        drag(&root, &el, 1, 5.0);
        rt.dispatch_action("axis", "a:y").unwrap();
        let el2 = items(&root)[0].clone();
        assert!(el2.is_same_node(Some(&el)));
        assert_eq!(el2.get_attribute(DRAG_AXIS_ATTR).as_deref(), Some("y"));
        drag(&root, &el2, 2, 20.0);
        assert_eq!(pos(&el2), (5.0, 25.0));
    }

    #[wasm_bindgen_test]
    fn update_during_drag_keeps_dragging_attribute() {
        let (root, _g) = page("owned-drag-5");
        let rt = OwnedRuntime::mount("owned-drag-5", L::<true>::new(&["a"])).unwrap();
        let el = items(&root)[0].clone();
        el.dispatch_event(&pointer_event("pointerdown", 1, 0.0, 0.0))
            .unwrap();
        root.dispatch_event(&pointer_event("pointermove", 1, 5.0, 5.0))
            .unwrap();
        assert!(el.has_attribute(DRAGGING_STATE_ATTR));
        rt.dispatch_action("style", "a:color: red").unwrap();
        let after = items(&root)[0].clone();
        assert!(after.is_same_node(Some(&el)));
        assert!(after.has_attribute(DRAGGING_STATE_ATTR));
    }

    #[wasm_bindgen_test]
    fn remove_and_reorder_keep_remaining_rows_draggable() {
        let (root, _g) = page("owned-drag-6");
        let rt = OwnedRuntime::mount("owned-drag-6", L::<true>::new(&["a", "b", "c"])).unwrap();
        rt.dispatch_action("remove", "a").unwrap();
        rt.dispatch_action("reverse", "").unwrap();
        let its = items(&root);
        assert_eq!(its.len(), 2);
        for el in &its {
            assert_eq!(touch_action(el), "none");
        }
        drag(&root, &its[0], 1, 7.0);
        assert_eq!(pos(&its[0]), (7.0, 7.0));
        assert_eq!(pos(&its[1]), (0.0, 0.0));
    }
}
