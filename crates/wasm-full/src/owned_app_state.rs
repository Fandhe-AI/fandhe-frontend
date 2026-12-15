//! 参照コンポーネント [`AppState`] を [`OwnedRuntime`](crate::owned_dom::OwnedRuntime) で動かすための部品。
//!
//! - `impl OwnedView for AppState`: 雛形と値の対応は `fandhe-frontend-interactive` の `owned_*` を使う
//! - [`mount_app_state`]（wasm32）: CSR の骨格（ルートと 2 つのコンテナ）を作ってから `mount` する
//! - [`hydrate_app_state`]（wasm32）: `data-hydrate-*` から状態を復元し、骨格を確かめてから `OwnedRuntime::hydrate` で採用する
//!
//! SSR の出力は `AppState::write_owned_for_hydration`。骨格は定数名・定数値の `set_attribute` だけで
//! 作り、HTML のパースは使わない。

use crate::owned_dom::{OwnedView, Region};
use fandhe_frontend_interactive::{
    AppState, OWNED_CONTROLS, OWNED_CONTROLS_ID, OWNED_ITEMS_ID, OWNED_ITEM_ROW,
};
use std::borrow::Cow;

impl OwnedView for AppState {
    const REGIONS: &'static [Region] = &[
        Region::Single {
            container: OWNED_CONTROLS_ID,
            template: OWNED_CONTROLS,
        },
        Region::List {
            container: OWNED_ITEMS_ID,
            row: OWNED_ITEM_ROW,
        },
    ];

    fn value(&self, region: usize, binding: usize) -> Option<Cow<'_, str>> {
        self.owned_value(region, binding)
    }

    fn row_count(&self, region: usize) -> usize {
        self.owned_row_count(region)
    }

    fn row_key(&self, region: usize, row: usize) -> Cow<'_, str> {
        self.owned_row_key(region, row)
    }

    fn row_value(&self, region: usize, row: usize, binding: usize) -> Option<Cow<'_, str>> {
        self.owned_row_value(region, row, binding)
    }
}

#[cfg(target_arch = "wasm32")]
pub use wiring::{ensure_app_state_skeleton, hydrate_app_state, mount_app_state};

#[cfg(target_arch = "wasm32")]
mod wiring {
    use crate::owned_dom::OwnedRuntime;
    use fandhe_frontend_interactive::{
        AppState, OWNED_CONTROLS_ID, OWNED_ITEMS_ID, OWNED_ITEMS_TESTID, OWNED_ROOT_ID,
    };
    use wasm_bindgen::JsValue;
    use web_sys::{Document, Element};

    /// 属性は `fw gate` の `url_validation_check` が求める 4 種のガードを経由して書き、不合格なら `Err`。
    fn make(document: &Document, tag: &str, attrs: &[(&str, &str)]) -> Result<Element, JsValue> {
        let el = document.create_element(tag)?;
        for (k, v) in attrs {
            if is_attr_rejected(k, v) {
                return Err(JsValue::from_str("owned-app-state: attribute rejected"));
            }
            el.set_attribute(k, v)?;
        }
        Ok(el)
    }

    fn is_attr_rejected(name: &str, value: &str) -> bool {
        fandhe_frontend_core::is_event_handler_attr(name)
            || (fandhe_frontend_core::is_url_attr(name)
                && !fandhe_frontend_core::is_safe_url(value))
            || (name.eq_ignore_ascii_case("srcset") && !fandhe_frontend_core::is_safe_srcset(value))
    }

    fn has_skeleton(root: &Element) -> bool {
        [OWNED_CONTROLS_ID, OWNED_ITEMS_ID].iter().all(|id| {
            root.query_selector(&format!("#{id}"))
                .ok()
                .flatten()
                .is_some()
        })
    }

    /// 2 つのコンテナが `root` の配下に無いとき、`root` の子をすべて消して骨格を作る。
    ///
    /// `root` の id が `interactive-root` ならその直下に、そうでなければ `div#interactive-root` を挟む。
    pub fn ensure_app_state_skeleton(document: &Document, root: &Element) -> Result<(), JsValue> {
        if has_skeleton(root) {
            return Ok(());
        }
        root.set_text_content(Some(""));
        let parent = if root.id() == OWNED_ROOT_ID {
            root.clone()
        } else {
            let inner = make(
                document,
                "div",
                &[("id", OWNED_ROOT_ID), ("data-testid", OWNED_ROOT_ID)],
            )?;
            root.append_child(&inner)?;
            inner
        };
        let controls = make(document, "div", &[("id", OWNED_CONTROLS_ID)])?;
        let list = make(
            document,
            "ul",
            &[("id", OWNED_ITEMS_ID), ("data-testid", OWNED_ITEMS_TESTID)],
        )?;
        parent.append_child(&controls)?;
        parent.append_child(&list)?;
        Ok(())
    }

    /// `root_id` の要素へ骨格を作り、`state` を `OwnedRuntime::mount` で描画する。
    pub fn mount_app_state(
        root_id: &str,
        state: AppState,
    ) -> Result<OwnedRuntime<AppState>, JsValue> {
        let document = web_sys::window()
            .and_then(|w| w.document())
            .ok_or_else(|| JsValue::from_str("owned-app-state: no document"))?;
        let root = document
            .get_element_by_id(root_id)
            .ok_or_else(|| JsValue::from_str("owned-app-state: root not found"))?;
        ensure_app_state_skeleton(&document, &root)?;
        OwnedRuntime::mount(root_id, state)
    }

    /// `data-hydrate-*` から状態を復元して `OwnedRuntime::hydrate` で採用する。
    ///
    /// - 属性は `root` 自身、無ければ配下の `#interactive-root` から読む（骨格の生成より前に読む）
    /// - 復元に失敗したときは `fallback` を使う（改ざん入力は信頼しない）
    /// - DOM と状態が一致しない領域は `OwnedRuntime` が作り直す
    pub fn hydrate_app_state(
        root_id: &str,
        fallback: AppState,
    ) -> Result<OwnedRuntime<AppState>, JsValue> {
        let document = web_sys::window()
            .and_then(|w| w.document())
            .ok_or_else(|| JsValue::from_str("owned-app-state: no document"))?;
        let root = document
            .get_element_by_id(root_id)
            .ok_or_else(|| JsValue::from_str("owned-app-state: root not found"))?;
        let mut attrs = crate::hydration::read_hydration_attrs(&root);
        if attrs.is_empty() {
            if let Ok(Some(inner)) = root.query_selector(&format!("#{OWNED_ROOT_ID}")) {
                attrs = crate::hydration::read_hydration_attrs(&inner);
            }
        }
        let state = crate::hydration::restore_state::<AppState>(&attrs).unwrap_or(fallback);
        ensure_app_state_skeleton(&document, &root)?;
        OwnedRuntime::hydrate(root_id, state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_interactive::{Action, Component, REGION_CONTROLS, REGION_ITEMS};

    #[test]
    fn regions_match_interactive_constants() {
        assert_eq!(AppState::REGIONS.len(), 2);
        match (AppState::REGIONS[0], AppState::REGIONS[1]) {
            (Region::Single { container: a, .. }, Region::List { container: b, .. }) => {
                assert_eq!(a, OWNED_CONTROLS_ID);
                assert_eq!(b, OWNED_ITEMS_ID);
            }
            _ => panic!("unexpected region kinds"),
        }
    }

    #[test]
    fn every_binding_can_be_read_without_panic() {
        let mut s = AppState::new();
        s.update(Action::SetDraft("d".into()));
        for b in 0..OWNED_CONTROLS.bindings().len() {
            assert!(s.value(REGION_CONTROLS, b).is_some());
        }
        for r in 0..s.row_count(REGION_ITEMS) {
            for b in 0..OWNED_ITEM_ROW.bindings().len() {
                assert!(s.row_value(REGION_ITEMS, r, b).is_some());
            }
        }
        assert_eq!(s.row_count(REGION_ITEMS), 1);
        assert_eq!(s.row_key(REGION_ITEMS, 0), "0");
        assert_eq!(s.row_count(REGION_CONTROLS), 0);
    }
}
