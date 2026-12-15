//! `list_presence::capture_before`/`play_exit_after`（イシュー #2544）の
//! 実ブラウザ統合テスト（`wasm-pack test --headless --chrome`）。
//!
//! `stagger_index_browser.rs` と同型の最小 component（[`ListState`]）を
//! 使い、`Runtime::apply_update_for_dirty` の keyed list `Remove` 経由で
//! ゴースト（`data-state="exiting"`）が list 末尾へ現れ、フレームワーク
//! 属性を持たず、keyed 行数から除外されることを固定する。

#![cfg(all(target_arch = "wasm32", feature = "presence"))]

use fandhe_frontend_core::keyed::{keyed_list, KEY_ATTR};
use fandhe_frontend_core::{el, text, Node};
use fandhe_frontend_interactive::{Component, DirtyTracked};
use fandhe_frontend_wasm_client::{BindingSource, BoundValue};
use fandhe_frontend_wasm_full::list_presence::PRESENCE_AUTO_ATTR;
use fandhe_frontend_wasm_full::Runtime;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web_sys::{Document, Element, Event, EventInit, HtmlElement};

wasm_bindgen_test_configure!(run_in_browser);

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

/// ゴーストへ実測可能な `animation-duration` を与える `<style>` を
/// `document.head` へ 1 回だけ挿入する（`position_browser.rs::
/// ensure_fixed_floating_size_stylesheet` と同じ「一度だけ挿入」方針）。
///
/// `fandhe_frontend_animation::presence::remove_when_settled` は
/// computed `animation-duration`/`animation-delay` の合計が 0ms なら
/// ゴーストを**同一呼び出し内で同期的に**除去する（フェイルセーフ、
/// `presence.rs` doc 参照）。本テストファイルは CSS を一切読み込まない
/// ため、このスタイルシートを注入しないと `play_exit_after` の呼び出し
/// 直後（`dispatch_action` から戻った時点）には既にゴーストが除去済み
/// になり、`remove_leaves_exiting_ghost_without_framework_attrs` の
/// 属性検証（`data-state`/`aria-hidden`/剥離済みフレームワーク属性）が
/// 対象を見失う。
fn ensure_exit_animation_stylesheet(document: &Document) {
    const STYLE_ID: &str = "fandhe-test-presence-exit-style";
    if document.get_element_by_id(STYLE_ID).is_some() {
        return;
    }
    let style = document
        .create_element("style")
        .expect("create_element must not fail for a plain style element");
    style.set_id(STYLE_ID);
    style.set_text_content(Some(
        "[data-state='exiting']{animation:fandhe-test-presence-exit 50ms linear;}\
         @keyframes fandhe-test-presence-exit{from{opacity:1;}to{opacity:0;}}",
    ));
    document
        .head()
        .expect("document head must exist in browser test environment")
        .append_child(&style)
        .expect("append_child must not fail for a detached style element");
}

struct RemoveOnDrop(Element);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        self.0.remove();
    }
}

fn bubbling_click_event() -> Event {
    let init = EventInit::new();
    init.set_bubbles(true);
    Event::new_with_event_init_dict("click", &init).expect("Event::new must not fail")
}

/// 動的リスト 1 件のみを持つ最小 component（`stagger_index_browser.rs::
/// ListState` と同型。`presence_auto` フラグでオプトインの有無を切替）。
#[derive(Debug, Clone)]
struct ListState {
    items: Vec<(u64, String)>,
    dirty: Vec<&'static str>,
    presence_auto: bool,
}

impl ListState {
    const FIELD_ITEMS: &'static str = "items";

    fn new(initial: &[(u64, &str)]) -> Self {
        Self {
            items: initial
                .iter()
                .map(|(id, text)| (*id, text.to_string()))
                .collect(),
            dirty: Vec::new(),
            presence_auto: true,
        }
    }

    fn new_without_presence_auto(initial: &[(u64, &str)]) -> Self {
        Self {
            presence_auto: false,
            ..Self::new(initial)
        }
    }
}

enum ListAction {
    Remove { id: u64 },
}

impl Component for ListState {
    type Action = ListAction;

    fn update(&mut self, action: Self::Action) {
        self.dirty.clear();
        match action {
            ListAction::Remove { id } => {
                let before = self.items.len();
                self.items.retain(|(existing, _)| *existing != id);
                if self.items.len() != before {
                    self.dirty.push(Self::FIELD_ITEMS);
                }
            }
        }
    }

    fn view(&self) -> Node {
        let items: Vec<(String, Node)> = self
            .items
            .iter()
            .map(|(id, content)| {
                (
                    id.to_string(),
                    el(
                        "li",
                        vec![("data-testid", "presence-item")],
                        vec![text(content)],
                    ),
                )
            })
            .collect();
        let mut parent_attrs = vec![("id", "presence-list")];
        if self.presence_auto {
            parent_attrs.push((PRESENCE_AUTO_ATTR, ""));
        }
        let list = keyed_list("ul", parent_attrs, "items", items)
            .expect("test fixture keyed items must be valid");
        el("div", vec![("id", "presence-root")], vec![list])
    }

    fn decode_action(name: &str, payload: &str) -> Option<Self::Action> {
        match name {
            "remove" => Some(ListAction::Remove {
                id: payload.parse::<u64>().ok()?,
            }),
            _ => None,
        }
    }
}

impl DirtyTracked for ListState {
    fn dirty_fields(&self) -> &[&'static str] {
        &self.dirty
    }
}

impl BindingSource for ListState {
    fn bound_value(&self, _field: &str) -> Option<BoundValue> {
        None
    }
}

fn dispatch_action(document: &Document, root: &Element, action: &str, payload: &str) {
    let trigger = document
        .create_element("button")
        .expect("create_element must not fail for a plain button");
    trigger
        .set_attribute("data-action", action)
        .expect("set_attribute must not fail");
    trigger
        .set_attribute("data-payload", payload)
        .expect("set_attribute must not fail");
    root.append_child(&trigger)
        .expect("append_child must not fail for a detached button");
    trigger
        .dispatch_event(&bubbling_click_event())
        .expect("dispatch_event must not fail");
    trigger.remove();
}

fn keyed_row_count(list: &Element) -> usize {
    list.query_selector_all(&format!("[{KEY_ATTR}]"))
        .expect("query_selector_all must not fail")
        .length() as usize
}

/// 受け入れ条件: [`PRESENCE_AUTO_ATTR`] 付きリストで `Remove` すると、
/// list 末尾にゴースト（`data-state="exiting"`）が現れ、`data-key` を
/// 持たない（keyed 行数から除外される）。
#[wasm_bindgen_test]
fn remove_leaves_exiting_ghost_without_framework_attrs() {
    let document = web_sys::window().unwrap().document().unwrap();
    ensure_exit_animation_stylesheet(&document);
    let placeholder = create_placeholder(&document, "presence-root-container-1");
    let _guard = RemoveOnDrop(placeholder.clone());

    let state = ListState::new(&[(1, "a"), (2, "b"), (3, "c")]);
    let runtime = Runtime::mount("presence-root-container-1", state).expect("mount must succeed");
    let root = runtime.root();
    let list = root
        .query_selector("#presence-list")
        .expect("query_selector must not fail")
        .expect("presence-list must exist");

    assert_eq!(keyed_row_count(&list), 3, "削除前は 3 keyed 行");

    dispatch_action(&document, root, "remove", "2");

    assert_eq!(
        keyed_row_count(&list),
        2,
        "削除後は keyed 行が 2 件（ゴーストは data-key を持たないため \
         数えられない）"
    );

    let ghosts = list
        .query_selector_all("[data-state='exiting']")
        .expect("query_selector_all must not fail");
    assert_eq!(ghosts.length(), 1, "ゴーストが 1 件生成されること");

    let ghost = ghosts
        .get(0)
        .expect("index 0 must exist")
        .dyn_into::<HtmlElement>()
        .expect("ghost must be an HtmlElement");
    assert!(
        !ghost.has_attribute(KEY_ATTR),
        "ゴーストは data-key を剥がされていること"
    );
    assert!(
        !ghost.has_attribute("data-action"),
        "ゴーストは data-action を剥がされていること"
    );
    assert_eq!(ghost.get_attribute("aria-hidden").as_deref(), Some("true"));
}

/// 受け入れ条件（オプトアウト）: [`PRESENCE_AUTO_ATTR`] を持たないリスト
/// は `Remove` してもゴーストを生成しない（既存の即時 `remove_child`
/// のまま）。
#[wasm_bindgen_test]
fn remove_without_presence_auto_attr_does_not_create_ghost() {
    let document = web_sys::window().unwrap().document().unwrap();
    let placeholder = create_placeholder(&document, "presence-root-container-2");
    let _guard = RemoveOnDrop(placeholder.clone());

    let state = ListState::new_without_presence_auto(&[(1, "a"), (2, "b"), (3, "c")]);
    let runtime = Runtime::mount("presence-root-container-2", state).expect("mount must succeed");
    let root = runtime.root();
    let list = root
        .query_selector("#presence-list")
        .expect("query_selector must not fail")
        .expect("presence-list must exist");

    dispatch_action(&document, root, "remove", "2");

    assert_eq!(keyed_row_count(&list), 2, "削除後は keyed 行が 2 件");
    let ghosts = list
        .query_selector_all("[data-state='exiting']")
        .expect("query_selector_all must not fail");
    assert_eq!(
        ghosts.length(),
        0,
        "オプトインしていないリストはゴーストを生成しないこと"
    );
}

/// 受け入れ条件（後続更新の回帰）: ゴースト存在中に別の keyed 更新
/// （さらなる `Remove`）を行っても keyed 行数が壊れない。
#[wasm_bindgen_test]
fn subsequent_update_while_ghost_present_keeps_keyed_rows_consistent() {
    let document = web_sys::window().unwrap().document().unwrap();
    let placeholder = create_placeholder(&document, "presence-root-container-3");
    let _guard = RemoveOnDrop(placeholder.clone());

    let state = ListState::new(&[(1, "a"), (2, "b"), (3, "c")]);
    let runtime = Runtime::mount("presence-root-container-3", state).expect("mount must succeed");
    let root = runtime.root();
    let list = root
        .query_selector("#presence-list")
        .expect("query_selector must not fail")
        .expect("presence-list must exist");

    dispatch_action(&document, root, "remove", "2");
    assert_eq!(keyed_row_count(&list), 2);

    dispatch_action(&document, root, "remove", "1");
    assert_eq!(
        keyed_row_count(&list),
        1,
        "ゴースト存在中の追加削除でも keyed 行数は正しく詰まること"
    );
}

/// `OwnedRuntime` の一覧フックから呼ぶ presence。行は `data-key` を持たないので、
/// 生きている行は `data-state='exiting'` でない子で数える。
#[cfg(feature = "owned-dom")]
mod owned {
    use super::{create_placeholder, ensure_exit_animation_stylesheet, RemoveOnDrop};
    use fandhe_frontend_core::{render_template, template, Template};
    use fandhe_frontend_interactive::Component;
    use fandhe_frontend_wasm_full::list_presence::PRESENCE_AUTO_ATTR;
    use fandhe_frontend_wasm_full::owned_dom::{OwnedRuntime, OwnedView, Region};
    use std::borrow::Cow;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use wasm_bindgen_test::*;
    use web_sys::{Document, Element};

    const ROW: Template = template!(
        "li" [
            ("span" [ text ])
            ("button" ("data-action" = "remove", "data-action-keydown" = "k") [ "x" ])
            ("input" ("type" = "radio", "name" = "g", "data-action-input" = "i", "data-action-change" = "c") [])
        ]
    );

    struct V {
        keys: Vec<String>,
    }

    impl Component for V {
        type Action = ();
        fn update(&mut self, _: ()) {}
        fn view(&self) -> fandhe_frontend_core::Node {
            fandhe_frontend_core::text("")
        }
        fn decode_action(_: &str, _: &str) -> Option<()> {
            None
        }
    }

    impl OwnedView for V {
        const REGIONS: &'static [Region] = &[Region::List {
            container: "list",
            row: ROW,
        }];
        fn value(&self, _: usize, _: usize) -> Option<Cow<'_, str>> {
            None
        }
        fn row_count(&self, _: usize) -> usize {
            self.keys.len()
        }
        fn row_key(&self, _: usize, row: usize) -> Cow<'_, str> {
            Cow::Borrowed(&self.keys[row])
        }
        fn row_value(&self, _: usize, row: usize, _: usize) -> Option<Cow<'_, str>> {
            Some(Cow::Borrowed(&self.keys[row]))
        }
    }

    fn view(keys: &[&str]) -> V {
        V {
            keys: keys.iter().map(|k| (*k).to_owned()).collect(),
        }
    }

    /// `ssr` が真なら採用対象の SSR 出力を入れる。opt-in は mount の前に付ける。
    fn page(document: &Document, id: &str, opt_in: bool, ssr: &[&str]) -> (Element, RemoveOnDrop) {
        let root = create_placeholder(document, id);
        let list = document.create_element("ul").unwrap();
        list.set_id("list");
        if opt_in {
            list.set_attribute(PRESENCE_AUTO_ATTR, "").unwrap();
        }
        let html: String = ssr
            .iter()
            .map(|k| {
                let bv: Vec<_> = ROW.bindings().iter().map(|b| b.checked(k)).collect();
                render_template(&ROW, &bv).unwrap()
            })
            .collect();
        list.set_inner_html(&html);
        root.append_child(&list).unwrap();
        (root.clone(), RemoveOnDrop(root))
    }

    fn set(rt: &OwnedRuntime<V>, keys: &[&str]) -> Result<bool, JsValue> {
        *rt.shared_component().borrow_mut() = view(keys);
        rt.refresher().refresh()
    }

    fn live(list: &Element) -> Vec<Element> {
        let rows = list
            .query_selector_all(":scope > li:not([data-state='exiting'])")
            .unwrap();
        (0..rows.length())
            .map(|i| rows.get(i).unwrap().dyn_into().unwrap())
            .collect()
    }

    fn texts(rows: &[Element]) -> Vec<String> {
        rows.iter()
            .map(|r| r.text_content().unwrap_or_default().replace('x', ""))
            .collect()
    }

    fn ghosts(list: &Element) -> Vec<Element> {
        let g = list
            .query_selector_all(":scope > [data-state='exiting']")
            .unwrap();
        (0..g.length())
            .map(|i| g.get(i).unwrap().dyn_into().unwrap())
            .collect()
    }

    fn doc() -> Document {
        web_sys::window().unwrap().document().unwrap()
    }

    fn mounted(id: &str, opt_in: bool, keys: &[&str]) -> (OwnedRuntime<V>, Element, RemoveOnDrop) {
        let document = doc();
        ensure_exit_animation_stylesheet(&document);
        let (root, guard) = page(&document, id, opt_in, &[]);
        let rt = OwnedRuntime::mount(id, view(keys)).expect("mount must succeed");
        let list = root.query_selector("#list").unwrap().unwrap();
        (rt, list, guard)
    }

    async fn sleep_ms(ms: i32) {
        let promise = js_sys::Promise::new(&mut |resolve, _| {
            web_sys::window()
                .unwrap()
                .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms)
                .unwrap();
        });
        JsFuture::from(promise).await.unwrap();
    }

    #[wasm_bindgen_test]
    fn owned_presence_remove_leaves_exiting_ghost_at_container_end() {
        let (rt, list, _g) = mounted("owned-presence-1", true, &["a", "b", "c"]);
        let before = live(&list);
        assert_eq!(before.len(), 3);

        set(&rt, &["a", "c"]).unwrap();

        let rows = live(&list);
        assert_eq!(texts(&rows), ["a", "c"]);
        let ghosts = ghosts(&list);
        assert_eq!(ghosts.len(), 1);
        let ghost = &ghosts[0];
        assert!(ghost.is_same_node(Some(&before[1])), "削除前の行そのもの");
        assert!(list.last_element_child().unwrap().is_same_node(Some(ghost)));
        assert!(ghost.has_attribute("inert"));
        assert_eq!(ghost.get_attribute("aria-hidden").as_deref(), Some("true"));
        for attr in [
            "data-action",
            "data-action-keydown",
            "data-action-input",
            "data-action-change",
        ] {
            let sel = format!("[{attr}]");
            assert!(!ghost.has_attribute(attr), "{attr}");
            assert!(ghost.query_selector(&sel).unwrap().is_none(), "{attr}");
        }
        let html: web_sys::HtmlElement = list.clone().dyn_into().unwrap();
        assert_eq!(
            html.style().get_property_value("position").unwrap(),
            "relative"
        );
    }

    #[wasm_bindgen_test]
    fn owned_presence_without_opt_in_creates_no_ghost() {
        let (rt, list, _g) = mounted("owned-presence-2", false, &["a", "b", "c"]);
        set(&rt, &["a", "c"]).unwrap();
        assert_eq!(texts(&live(&list)), ["a", "c"]);
        assert!(ghosts(&list).is_empty());
    }

    #[wasm_bindgen_test]
    fn owned_presence_update_while_ghost_present_keeps_rows_consistent() {
        let (rt, list, _g) = mounted("owned-presence-3", true, &["a", "b", "c", "d"]);
        set(&rt, &["a", "c", "d"]).unwrap();
        assert_eq!(ghosts(&list).len(), 1);

        set(&rt, &["a", "d"]).unwrap();
        assert_eq!(texts(&live(&list)), ["a", "d"]);
        assert_eq!(ghosts(&list).len(), 2);

        set(&rt, &["a", "d", "e"]).unwrap();
        assert_eq!(texts(&live(&list)), ["a", "d", "e"]);
        assert_eq!(ghosts(&list).len(), 2);
    }

    #[wasm_bindgen_test]
    fn owned_presence_insert_and_move_create_no_ghost() {
        let (rt, list, _g) = mounted("owned-presence-4", true, &["a", "b"]);
        set(&rt, &["a", "n", "b"]).unwrap();
        set(&rt, &["b", "n", "a"]).unwrap();
        assert_eq!(texts(&live(&list)), ["b", "n", "a"]);
        assert!(ghosts(&list).is_empty());
    }

    #[wasm_bindgen_test]
    fn owned_presence_clear_ghosts_every_removed_row() {
        let (rt, list, _g) = mounted("owned-presence-5", true, &["a", "b", "c"]);
        set(&rt, &[]).unwrap();
        assert!(live(&list).is_empty());
        assert_eq!(ghosts(&list).len(), 3);
    }

    #[wasm_bindgen_test]
    fn owned_presence_key_validation_failure_creates_no_ghost() {
        let (rt, list, _g) = mounted("owned-presence-6", true, &["a", "b", "c"]);
        let before = live(&list);
        assert!(set(&rt, &["a", "a"]).is_err());
        let after = live(&list);
        assert_eq!(after.len(), 3);
        for (b, a) in before.iter().zip(&after) {
            assert!(b.is_same_node(Some(a)));
        }
        assert!(ghosts(&list).is_empty());
    }

    #[wasm_bindgen_test]
    async fn owned_presence_ghost_is_removed_after_animation() {
        let (rt, list, _g) = mounted("owned-presence-7", true, &["a", "b"]);
        set(&rt, &["a"]).unwrap();
        assert_eq!(ghosts(&list).len(), 1);
        sleep_ms(300).await;
        assert!(ghosts(&list).is_empty());
        assert_eq!(texts(&live(&list)), ["a"]);
    }

    #[wasm_bindgen_test]
    fn owned_presence_hydrate_first_pass_creates_no_ghost_then_remove_does() {
        let document = doc();
        ensure_exit_animation_stylesheet(&document);
        let (root, _g) = page(&document, "owned-presence-8", true, &["a", "b"]);
        let rt = OwnedRuntime::hydrate("owned-presence-8", view(&["a", "b"])).unwrap();
        let list = root.query_selector("#list").unwrap().unwrap();
        assert!(ghosts(&list).is_empty());
        assert_eq!(live(&list).len(), 2);
        set(&rt, &["b"]).unwrap();
        assert_eq!(texts(&live(&list)), ["b"]);
        assert_eq!(ghosts(&list).len(), 1);
    }

    const DRAFT_ROW: Template = template!(
        "li" [
            ("span" [ text ])
            ("input" ("type" = "text", "id" = "draft-input") [])
        ]
    );

    /// 行にレガシー経路の `id="draft-input"` を持つ一覧。`set_draft` の回数を数える。
    struct D {
        keys: Vec<String>,
        drafts: usize,
    }

    impl Component for D {
        type Action = ();
        fn update(&mut self, _: ()) {
            self.drafts += 1;
        }
        fn view(&self) -> fandhe_frontend_core::Node {
            fandhe_frontend_core::text("")
        }
        fn decode_action(name: &str, _: &str) -> Option<()> {
            (name == "set_draft").then_some(())
        }
    }

    impl OwnedView for D {
        const REGIONS: &'static [Region] = &[Region::List {
            container: "list",
            row: DRAFT_ROW,
        }];
        fn value(&self, _: usize, _: usize) -> Option<Cow<'_, str>> {
            None
        }
        fn row_count(&self, _: usize) -> usize {
            self.keys.len()
        }
        fn row_key(&self, _: usize, row: usize) -> Cow<'_, str> {
            Cow::Borrowed(&self.keys[row])
        }
        fn row_value(&self, _: usize, row: usize, _: usize) -> Option<Cow<'_, str>> {
            Some(Cow::Borrowed(&self.keys[row]))
        }
    }

    fn dispatch_input(el: &Element) {
        let ev = web_sys::Event::new_with_event_init_dict("input", &{
            let init = web_sys::EventInit::new();
            init.set_bubbles(true);
            init
        })
        .unwrap();
        el.dispatch_event(&ev).unwrap();
    }

    #[wasm_bindgen_test]
    fn owned_presence_ghost_does_not_dispatch_legacy_draft_input() {
        let document = doc();
        ensure_exit_animation_stylesheet(&document);
        let root = create_placeholder(&document, "owned-presence-9");
        let _g = RemoveOnDrop(root.clone());
        let list = document.create_element("ul").unwrap();
        list.set_id("list");
        list.set_attribute(PRESENCE_AUTO_ATTR, "").unwrap();
        root.append_child(&list).unwrap();
        let start = D {
            keys: vec!["a".into(), "b".into()],
            drafts: 0,
        };
        let rt = OwnedRuntime::mount("owned-presence-9", start).expect("mount must succeed");
        let removed = list.query_selector_all("li").unwrap().get(1).unwrap();
        let removed: Element = removed.dyn_into().unwrap();

        // 生きている行ではレガシー経路が働くこと（以降の検査の前提）。
        dispatch_input(&live(&list)[0].query_selector("input").unwrap().unwrap());
        assert_eq!(rt.shared_component().borrow().drafts, 1);

        rt.shared_component().borrow_mut().keys = vec!["a".into()];
        rt.refresher().refresh().unwrap();
        let ghosts = ghosts(&list);
        assert_eq!(ghosts.len(), 1);
        assert!(ghosts[0].is_same_node(Some(&removed)));
        let ghost_input = ghosts[0].query_selector("#draft-input").unwrap().unwrap();

        dispatch_input(&ghost_input);
        assert_eq!(
            rt.shared_component().borrow().drafts,
            1,
            "退場ゴーストからの input は set_draft を発火しないこと"
        );
    }
}
