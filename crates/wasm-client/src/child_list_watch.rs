//! keyed list コンテナの外部変更を `MutationObserver` で検知する監視。
//!
//! [`crate::keyed_children_cache::LiveChildren::scan`] が読む 3 つの入力を覆う。
//! - コンテナ直下の子要素の並び・同一性: `childList`（直下のみ）
//! - 各子の `data-key`: `attributes`（`subtree`、`attributeFilter = ["data-key"]`）
//!
//! subtree の `childList` と `characterData` は監視しない。行の中身だけを書き換える
//! 自前の更新はレコードを残さず、全行照合を省ける。
//!
//! 作成・`observe` が失敗したら `None`（呼び出し側は監視なしの照合経路へ戻る）。
//! drop で `disconnect` する（キューも空になる）。

use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, MutationObserver, MutationObserverInit};

use std::cell::Cell;
use std::rc::Rc;

/// `list_element` の直下の並びと各子の `data-key` の変更を記録する監視。
pub(crate) struct ChildListWatch {
    children: MutationObserver,
    keys: MutationObserver,
    /// コールバックがレコードを配送したとき立つ。配送済みのレコードは
    /// `takeRecords` から消えるため、両方を見ないと検知が漏れる。
    delivered: Rc<Cell<bool>>,
    _callback: Closure<dyn FnMut()>,
}

impl ChildListWatch {
    /// `list_element` の監視を始める。失敗したら `None`（fail-closed）。
    pub(crate) fn new(list_element: &Element) -> Option<Self> {
        let delivered = Rc::new(Cell::new(false));
        let flag = Rc::clone(&delivered);
        let callback = Closure::<dyn FnMut()>::new(move || flag.set(true));
        let function = callback.as_ref().unchecked_ref();
        let children = MutationObserver::new(function).ok()?;
        let keys = MutationObserver::new(function).ok()?;

        let init = MutationObserverInit::new();
        init.set_child_list(true);
        children.observe_with_options(list_element, &init).ok()?;

        let init = MutationObserverInit::new();
        init.set_attributes(true);
        init.set_subtree(true);
        let filter: Box<[JsValue]> =
            Box::new([JsValue::from_str(fandhe_frontend_core::keyed::KEY_ATTR)]);
        init.set_attribute_filter(&JsValue::from(filter));
        if keys.observe_with_options(list_element, &init).is_err() {
            // `Self` 未構築で Drop が走らないため、先に始めた監視を自分で止める。
            children.disconnect();
            return None;
        }

        Some(Self {
            children,
            keys,
            delivered,
            _callback: callback,
        })
    }

    /// 前回の呼び出し以降に変更があったかを返し、記録を空にする。
    /// 自前の書き込みも含む。両方のキューを必ず空にする。
    pub(crate) fn take_changed(&self) -> bool {
        let delivered = self.delivered.replace(false);
        let in_children = self.children.take_records().length() > 0;
        let in_keys = self.keys.take_records().length() > 0;
        delivered || in_children || in_keys
    }
}

impl Drop for ChildListWatch {
    fn drop(&mut self) {
        self.children.disconnect();
        self.keys.disconnect();
    }
}
