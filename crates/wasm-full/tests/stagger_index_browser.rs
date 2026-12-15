//! `stagger_index::sync_stagger_index`（イシュー #2397）の実ブラウザ
//! 統合テスト（`wasm-pack test --headless --chrome`）。
//!
//! `keyed_update_browser.rs` と同じ理由（製品コンポーネント
//! `interactive::AppState` では検証したい keyed list 操作を直接誘発
//! できない）で、本ファイル専用の最小 component（[`ListState`]）を使い、
//! `Runtime::apply_update_for_dirty` の keyed list 構造反映（`Insert`/
//! `Move`/`Remove`）経由で各行要素の `--fandhe-motion-stagger-index` が
//! 0 始まりの DOM 順位置へ再同期されることを固定する。

#![cfg(target_arch = "wasm32")]

use fandhe_frontend_core::keyed::keyed_list;
use fandhe_frontend_core::{el, text, Node};
use fandhe_frontend_interactive::{Component, DirtyTracked};
use fandhe_frontend_wasm_client::{BindingSource, BoundValue};
use fandhe_frontend_wasm_full::stagger_index::{STAGGER_AUTO_FIRST_ATTR, STAGGER_INDEX_VAR};
use fandhe_frontend_wasm_full::Runtime;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web_sys::{Document, Element, Event, EventInit, HtmlElement};

wasm_bindgen_test_configure!(run_in_browser);

/// `keyed_update_browser.rs::create_placeholder` と同じ意図。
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

/// `keyed_update_browser.rs::RemoveOnDrop` と同じ意図。
struct RemoveOnDrop(Element);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        self.0.remove();
    }
}

/// `keyed_update_browser.rs::bubbling_click_event` と同じ意図。
fn bubbling_click_event() -> Event {
    let init = EventInit::new();
    init.set_bubbles(true);
    Event::new_with_event_init_dict("click", &init).expect("Event::new must not fail")
}

/// 動的リスト 1 件のみを持つ最小 component（`keyed_update_browser.rs::ListState`
/// と同型。`items` のみが dirty field となる）。
#[derive(Debug, Clone)]
struct ListState {
    /// `(安定キー, 表示内容)` の順序付きリスト。
    items: Vec<(u64, String)>,
    dirty: Vec<&'static str>,
    /// [`STAGGER_AUTO_FIRST_ATTR`] を親要素に付けるか（受け入れ条件
    /// 「オプトインしていないリストは書き換えない」を
    /// `stagger_auto_first_attr_absent_leaves_index_untouched` から検証
    /// するためのフラグ、既定 `true`）。
    auto_first: bool,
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
            auto_first: true,
        }
    }

    /// [`STAGGER_AUTO_FIRST_ATTR`] を付けない構成（オプトアウト検証用）。
    fn new_without_auto_first(initial: &[(u64, &str)]) -> Self {
        Self {
            auto_first: false,
            ..Self::new(initial)
        }
    }
}

/// `ListState::decode_action` が復号する型付きアクション。
enum ListAction {
    /// 末尾へ `(id, content)` を 1 件追加する（`Insert` を誘発）。
    Append { id: u64, content: String },
    /// 先頭と末尾を入れ替える（`Move` を誘発。要素数 2 件以上が前提）。
    SwapFirstLast,
    /// 全行を逆順に並べ替える（`Move` を誘発）。`SwapFirstLast` と異なり
    /// 3 件以上でも全行の DOM 順位置が変わるため、既存 index が書き込み
    /// 済みの状態で発火すると「凍結（巻き戻り防止）が非 presence リスト
    /// へ誤適用されていないか」を検証できる。
    ReverseAll,
    /// `id` の項目を削除する（`Remove` を誘発）。
    Remove { id: u64 },
}

impl Component for ListState {
    type Action = ListAction;

    fn update(&mut self, action: Self::Action) {
        self.dirty.clear();
        match action {
            ListAction::Append { id, content } => {
                self.items.push((id, content));
                self.dirty.push(Self::FIELD_ITEMS);
            }
            ListAction::SwapFirstLast => {
                let len = self.items.len();
                if len >= 2 {
                    self.items.swap(0, len - 1);
                    self.dirty.push(Self::FIELD_ITEMS);
                }
            }
            ListAction::ReverseAll => {
                self.items.reverse();
                self.dirty.push(Self::FIELD_ITEMS);
            }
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
                        vec![("data-testid", "stagger-item")],
                        vec![text(content)],
                    ),
                )
            })
            .collect();
        let mut parent_attrs = vec![("id", "stagger-list")];
        if self.auto_first {
            parent_attrs.push((STAGGER_AUTO_FIRST_ATTR, ""));
        }
        let list = keyed_list("ul", parent_attrs, "items", items)
            .expect("test fixture keyed items must be valid");
        el("div", vec![("id", "stagger-root")], vec![list])
    }

    fn decode_action(name: &str, payload: &str) -> Option<Self::Action> {
        match name {
            // payload 形式: "<id>:<content>"。
            "append" => {
                let (id_str, content) = payload.split_once(':')?;
                Some(ListAction::Append {
                    id: id_str.parse::<u64>().ok()?,
                    content: content.to_string(),
                })
            }
            "swap_first_last" => Some(ListAction::SwapFirstLast),
            "reverse_all" => Some(ListAction::ReverseAll),
            // payload 形式: "<id>"。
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

/// keyed list 内容はテキストノードのみで束縛点を使わないため常に `None`
/// （`keyed_update_browser.rs::ListState` の `BindingSource` 実装と同じ
/// 意図）。
impl BindingSource for ListState {
    fn bound_value(&self, _field: &str) -> Option<BoundValue> {
        None
    }
}

/// `root` へ合成クリックターゲットを追加してクリックし、`data-action`
/// dispatch を発火する（`keyed_update_browser.rs::dispatch_action` と
/// 同じ手法）。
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

/// `root` 配下の `[data-testid='stagger-item']` 各要素の
/// `--fandhe-motion-stagger-index` を DOM 順に読み取る。
fn read_stagger_indices(root: &Element) -> Vec<String> {
    let nodes = root
        .query_selector_all("[data-testid='stagger-item']")
        .expect("query_selector_all must not fail");
    let mut out = Vec::with_capacity(nodes.length() as usize);
    for i in 0..nodes.length() {
        let node = nodes.get(i).expect("index within length must exist");
        let html = node
            .dyn_ref::<HtmlElement>()
            .expect("keyed list item must be an HtmlElement");
        out.push(
            html.style()
                .get_property_value(STAGGER_INDEX_VAR)
                .expect("get_property_value must not fail"),
        );
    }
    out
}

/// 受け入れ条件（挿入位置）: 初期 3 件から末尾へ 1 件 `Insert` すると、
/// 4 行すべてが `"0".."3"` の連番になる。
#[wasm_bindgen_test]
fn insert_renumbers_all_rows_as_contiguous_sequence() {
    let document = web_sys::window().unwrap().document().unwrap();
    let placeholder = create_placeholder(&document, "stagger-root-container-1");
    let _guard = RemoveOnDrop(placeholder.clone());

    let state = ListState::new(&[(1, "a"), (2, "b"), (3, "c")]);
    let runtime = Runtime::mount("stagger-root-container-1", state).expect("mount must succeed");
    let root = runtime.root();

    dispatch_action(&document, root, "append", "4:d");

    assert_eq!(
        read_stagger_indices(root),
        vec!["0", "1", "2", "3"],
        "挿入後は全 4 行が DOM 順の連番になること"
    );
}

/// 受け入れ条件（並べ替え）: 先頭・末尾を `Move` した後も、既存行の
/// index が新しい DOM 順へ追随する。
#[wasm_bindgen_test]
fn move_renumbers_rows_to_new_dom_order() {
    let document = web_sys::window().unwrap().document().unwrap();
    let placeholder = create_placeholder(&document, "stagger-root-container-2");
    let _guard = RemoveOnDrop(placeholder.clone());

    let state = ListState::new(&[(1, "a"), (2, "b"), (3, "c")]);
    let runtime = Runtime::mount("stagger-root-container-2", state).expect("mount must succeed");
    let root = runtime.root();

    dispatch_action(&document, root, "swap_first_last", "");

    assert_eq!(
        read_stagger_indices(root),
        vec!["0", "1", "2"],
        "並べ替え後も連番 0..N-1 が維持されること"
    );
    assert_eq!(
        runtime
            .component()
            .items
            .iter()
            .map(|(id, _)| *id)
            .collect::<Vec<_>>(),
        vec![3, 2, 1],
        "先頭・末尾の入れ替えが状態へ反映されていること"
    );
}

/// 受け入れ条件（削除）: 1 件 `Remove` した後、残り行の index が
/// 詰め直され欠番が残らない。
#[wasm_bindgen_test]
fn remove_renumbers_remaining_rows_without_gaps() {
    let document = web_sys::window().unwrap().document().unwrap();
    let placeholder = create_placeholder(&document, "stagger-root-container-3");
    let _guard = RemoveOnDrop(placeholder.clone());

    let state = ListState::new(&[(1, "a"), (2, "b"), (3, "c")]);
    let runtime = Runtime::mount("stagger-root-container-3", state).expect("mount must succeed");
    let root = runtime.root();

    dispatch_action(&document, root, "remove", "2");

    assert_eq!(
        read_stagger_indices(root),
        vec!["0", "1"],
        "削除後は残り 2 行が欠番なしの連番になること"
    );
}

/// 受け入れ条件（オプトアウト）:
/// [`STAGGER_AUTO_FIRST_ATTR`] を持たないリストは、構造変化（`Insert`）
/// 後も `--fandhe-motion-stagger-index` を一切書き込まれない（アプリが
/// `Center`/`Last` 起点で管理する値を無条件上書きしないことの固定）。
#[wasm_bindgen_test]
fn stagger_auto_first_attr_absent_leaves_index_untouched() {
    let document = web_sys::window().unwrap().document().unwrap();
    let placeholder = create_placeholder(&document, "stagger-root-container-4");
    let _guard = RemoveOnDrop(placeholder.clone());

    let state = ListState::new_without_auto_first(&[(1, "a"), (2, "b"), (3, "c")]);
    let runtime = Runtime::mount("stagger-root-container-4", state).expect("mount must succeed");
    let root = runtime.root();

    dispatch_action(&document, root, "append", "4:d");

    assert_eq!(
        read_stagger_indices(root),
        vec!["", "", "", ""],
        "オプトイン属性が無いリストは index を一切書き込まれないこと"
    );
}

/// 受け入れ条件:
/// `list_presence::PRESENCE_AUTO_ATTR` を持たない（stagger 単独利用の）
/// リストは、既存行の index が書き込み済みの状態で全行を逆順に並べ
/// 替えても、巻き戻り防止の凍結（`PRESENCE_AUTO_ATTR` 併用リスト専用）
/// を誤って適用されず DOM 順位置へ完全に追随する。1 回目の並べ替えで
/// 初回 sync（0,1,2 の書き込み）を確定させたうえで 2 回目の全反転を
/// 発火し、退行時の症状（一部の行が凍結され `0,1,0` のような重複値が
/// 残る）が起きないことを固定する。
#[wasm_bindgen_test]
fn reverse_after_initial_sync_renumbers_without_freezing_when_presence_absent() {
    let document = web_sys::window().unwrap().document().unwrap();
    let placeholder = create_placeholder(&document, "stagger-root-container-5");
    let _guard = RemoveOnDrop(placeholder.clone());

    let state = ListState::new(&[(1, "a"), (2, "b"), (3, "c")]);
    let runtime = Runtime::mount("stagger-root-container-5", state).expect("mount must succeed");
    let root = runtime.root();

    // 1 回目: 全行反転で初回 sync を確定させる（各行の style は初期状態
    // で未設定のため、この時点では凍結条件に触れない）。
    dispatch_action(&document, root, "reverse_all", "");
    assert_eq!(
        read_stagger_indices(root),
        vec!["0", "1", "2"],
        "初回 sync は DOM 順の連番になること"
    );

    // 2 回目: 既存 index が書き込み済みの状態で再度全行反転する。
    // 退行時（凍結が非 presence リストへ誤適用される）は先頭行の index
    // が凍結され `["0", "1", "0"]` のような重複値になる。
    dispatch_action(&document, root, "reverse_all", "");
    assert_eq!(
        read_stagger_indices(root),
        vec!["0", "1", "2"],
        "2 回目の全反転後も凍結されず DOM 順の連番へ追随すること"
    );
}

/// `OwnedRuntime` の一覧の後段（初回と構造の変化の後）が書く添字の検証。
#[cfg(all(feature = "owned-dom", feature = "stagger"))]
mod owned {
    use super::{RemoveOnDrop, STAGGER_AUTO_FIRST_ATTR, STAGGER_INDEX_VAR};
    use fandhe_frontend_core::{template, Template};
    use fandhe_frontend_interactive::Component;
    use fandhe_frontend_wasm_full::owned_dom::{OwnedRuntime, OwnedView, Region};
    use std::borrow::Cow;
    use wasm_bindgen::JsCast;
    use wasm_bindgen_test::*;
    use web_sys::{Element, HtmlElement};

    const LIST_ID: &str = "owned-stagger-list";
    const PRESENCE_AUTO: &str = "data-fandhe-presence-auto";
    const ROW: Template = template!("li"[text]);

    #[derive(Default)]
    struct App {
        rows: Vec<String>,
    }

    impl Component for App {
        type Action = ();
        fn update(&mut self, _: ()) {}
        fn view(&self) -> fandhe_frontend_core::Node {
            fandhe_frontend_core::text("")
        }
        fn decode_action(_: &str, _: &str) -> Option<()> {
            None
        }
    }

    impl OwnedView for App {
        const REGIONS: &'static [Region] = &[Region::List {
            container: LIST_ID,
            row: ROW,
        }];
        fn value(&self, _: usize, _: usize) -> Option<Cow<'_, str>> {
            None
        }
        fn row_count(&self, _: usize) -> usize {
            self.rows.len()
        }
        fn row_key(&self, _: usize, row: usize) -> Cow<'_, str> {
            Cow::Borrowed(self.rows[row].as_str())
        }
        fn row_value(&self, _: usize, row: usize, _: usize) -> Option<Cow<'_, str>> {
            Some(Cow::Borrowed(self.rows[row].as_str()))
        }
    }

    fn keys(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| (*s).to_owned()).collect()
    }

    /// opt-in 属性は mount の前にコンテナへ付ける（要否は mount 時に 1 回だけ読むため）。
    fn page(root_id: &str, attrs: &[&str], ssr_rows: &[&str]) -> RemoveOnDrop {
        let d = web_sys::window().unwrap().document().unwrap();
        let root = d.create_element("div").unwrap();
        root.set_id(root_id);
        let ul = d.create_element("ul").unwrap();
        ul.set_id(LIST_ID);
        for a in attrs {
            ul.toggle_attribute_with_force(a, true).unwrap();
        }
        for r in ssr_rows {
            let li = d.create_element("li").unwrap();
            li.set_text_content(Some(r));
            ul.append_child(&li).unwrap();
        }
        root.append_child(&ul).unwrap();
        d.body().unwrap().append_child(&root).unwrap();
        RemoveOnDrop(root)
    }

    fn mount(root_id: &str, rows: &[&str]) -> OwnedRuntime<App> {
        OwnedRuntime::mount(root_id, App { rows: keys(rows) }).unwrap()
    }

    fn set(rt: &OwnedRuntime<App>, rows: &[&str]) {
        rt.shared_component().borrow_mut().rows = keys(rows);
        rt.refresher().refresh().unwrap();
    }

    fn list(root: &RemoveOnDrop) -> Element {
        root.0
            .query_selector(&format!("#{LIST_ID}"))
            .unwrap()
            .unwrap()
    }

    fn indices(root: &RemoveOnDrop) -> Vec<String> {
        let ul = list(root);
        let mut out = Vec::new();
        let mut cur = ul.first_element_child();
        while let Some(el) = cur {
            let html = el.dyn_ref::<HtmlElement>().unwrap();
            out.push(html.style().get_property_value(STAGGER_INDEX_VAR).unwrap());
            cur = el.next_element_sibling();
        }
        out
    }

    #[wasm_bindgen_test]
    fn owned_stagger_mount_writes_initial_indices() {
        let root = page("owned-stagger-1", &[STAGGER_AUTO_FIRST_ATTR], &[]);
        let _rt = mount("owned-stagger-1", &["a", "b", "c"]);
        assert_eq!(indices(&root), ["0", "1", "2"]);
    }

    #[wasm_bindgen_test]
    fn owned_stagger_insert_renumbers_all_rows() {
        let root = page("owned-stagger-2", &[STAGGER_AUTO_FIRST_ATTR], &[]);
        let rt = mount("owned-stagger-2", &["a", "b", "c"]);
        set(&rt, &["a", "b", "c", "d"]);
        assert_eq!(indices(&root), ["0", "1", "2", "3"]);
    }

    #[wasm_bindgen_test]
    fn owned_stagger_move_renumbers_rows() {
        let root = page("owned-stagger-3", &[STAGGER_AUTO_FIRST_ATTR], &[]);
        let rt = mount("owned-stagger-3", &["a", "b", "c"]);
        let first = list(&root).first_element_child().unwrap();
        set(&rt, &["c", "b", "a"]);
        assert_eq!(indices(&root), ["0", "1", "2"]);
        assert!(list(&root)
            .last_element_child()
            .unwrap()
            .is_same_node(Some(&first)));
    }

    #[wasm_bindgen_test]
    fn owned_stagger_remove_renumbers_without_gaps() {
        let root = page("owned-stagger-4", &[STAGGER_AUTO_FIRST_ATTR], &[]);
        let rt = mount("owned-stagger-4", &["a", "b", "c"]);
        set(&rt, &["a", "c"]);
        assert_eq!(indices(&root), ["0", "1"]);
    }

    #[wasm_bindgen_test]
    fn owned_stagger_absent_opt_in_leaves_index_untouched() {
        let root = page("owned-stagger-5", &[], &[]);
        let rt = mount("owned-stagger-5", &["a", "b"]);
        assert_eq!(indices(&root), ["", ""]);
        set(&rt, &["a", "b", "c"]);
        assert_eq!(indices(&root), ["", "", ""]);
    }

    #[wasm_bindgen_test]
    fn owned_stagger_reverse_twice_without_presence_does_not_freeze() {
        let root = page("owned-stagger-6", &[STAGGER_AUTO_FIRST_ATTR], &[]);
        let rt = mount("owned-stagger-6", &["a", "b", "c"]);
        set(&rt, &["c", "b", "a"]);
        set(&rt, &["a", "b", "c"]);
        assert_eq!(indices(&root), ["0", "1", "2"]);
    }

    #[wasm_bindgen_test]
    fn owned_stagger_freezes_increase_with_presence_auto() {
        let root = page(
            "owned-stagger-7",
            &[STAGGER_AUTO_FIRST_ATTR, PRESENCE_AUTO],
            &[],
        );
        let rt = mount("owned-stagger-7", &["a", "b", "c"]);
        assert_eq!(indices(&root), ["0", "1", "2"]);
        set(&rt, &["n", "a", "b", "c"]);
        assert_eq!(indices(&root), ["0", "0", "1", "2"]);
        set(&rt, &["a", "b", "c"]);
        assert_eq!(indices(&root), ["0", "1", "2"]);
    }

    #[wasm_bindgen_test]
    fn owned_stagger_hydrate_writes_indices_on_first_pass() {
        let root = page(
            "owned-stagger-8",
            &[STAGGER_AUTO_FIRST_ATTR],
            &["a", "b", "c"],
        );
        let _rt = OwnedRuntime::hydrate(
            "owned-stagger-8",
            App {
                rows: keys(&["a", "b", "c"]),
            },
        )
        .unwrap();
        assert_eq!(indices(&root), ["0", "1", "2"]);
    }
}
