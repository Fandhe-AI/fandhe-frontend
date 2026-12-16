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

use fandhe_frontend_wasm_full::stagger_index::{STAGGER_AUTO_FIRST_ATTR, STAGGER_INDEX_VAR};
use wasm_bindgen_test::*;
use web_sys::Element;

wasm_bindgen_test_configure!(run_in_browser);

/// `keyed_update_browser.rs::RemoveOnDrop` と同じ意図。
struct RemoveOnDrop(Element);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        self.0.remove();
    }
}

/// `OwnedRuntime` の一覧の後段（初回と構造の変化の後）が書く添字の検証。
#[cfg(feature = "stagger")]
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
