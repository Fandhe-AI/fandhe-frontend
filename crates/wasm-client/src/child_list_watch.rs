//! keyed list コンテナの外部変更を `MutationObserver` で検知する監視。
//!
//! [`crate::keyed_children_cache::LiveChildren::scan`] が読む 3 つの入力を覆う。
//! - コンテナ直下の子要素の並び・同一性: `childList`（直下のみ）
//! - 各子の `data-key`: `attributes`（`subtree`、`attributeFilter = ["data-key"]`）
//!
//! subtree の `childList` と `characterData` は監視しない。行の中身だけを書き換える
//! 自前の更新はレコードを残さず、全行照合を省ける。自前の挿入が残す `childList` の件数は
//! 確定できるため、観測件数が一致すれば適用後の全行照合も省ける（`OwnChildList`）。
//!
//! 作成・`observe` が失敗したら `None`（呼び出し側は監視なしの照合経路へ戻る）。
//! コールバックは `Array.prototype.fill` を長さ 1 の sink に束縛した関数で、配送のたびに
//! sink を直近 1 バッチで上書きする（`Closure` を使わず glue の増加を避ける。保持は常に
//! 1 バッチで、適用の間に外部変更が続いても増えない）。options は定数 JSON から作る。
//! drop で `disconnect` する（キューも空になる）。

use crate::keyed_children_cache::Observed;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::js_sys::{Array, Function, JSON};
use web_sys::{Element, MutationObserver, MutationObserverInit};

/// 直下の `childList` のみ。
const CHILDREN_INIT: &str = r#"{"childList":true}"#;
/// `data-key` 属性の変更（`subtree`）のみ。`attributeFilter` を指定すると `attributes` は
/// 暗黙に有効になる。`data-key` は `KEY_ATTR`（テストで一致を固定）。
const KEYS_INIT: &str = r#"{"subtree":true,"attributeFilter":["data-key"]}"#;

/// 定数 JSON から `observe` の options を作る。
fn parse_init(json: &str) -> Option<MutationObserverInit> {
    JSON::parse(json).ok().map(JsCast::unchecked_into)
}

/// `list_element` の直下の並びと各子の `data-key` の変更を記録する監視。
pub(crate) struct ChildListWatch {
    children: MutationObserver,
    keys: MutationObserver,
    /// 長さ 1。未配送は `null`、配送後は直近のレコード配列（`fill` を束縛した関数が上書き）。
    /// 配送済みのレコードは `takeRecords` から消えるため、両方を見ないと検知が漏れる。
    delivered: Array,
}

#[wasm_bindgen]
extern "C" {
    /// `Array.prototype.fill`（束縛した関数を配送コールバックにする）。
    #[wasm_bindgen(thread_local_v2, js_namespace = ["Array", "prototype"], js_name = fill)]
    static ARRAY_FILL: Function;
}

impl ChildListWatch {
    /// `list_element` の監視を始める。失敗したら `None`（fail-closed）。
    pub(crate) fn new(list_element: &Element) -> Option<Self> {
        let delivered = Array::of1(&JsValue::NULL);
        // 配送は `fill(records, observer)` になり、`observer` は start へ渡る。オブジェクトの
        // `ToNumber` は NaN で start は 0 になるため、長さ 1 の全体を `records` で上書きする。
        let function = ARRAY_FILL.with(|fill| fill.bind0(&delivered));
        let children = MutationObserver::new(&function).ok()?;
        let keys = MutationObserver::new(&function).ok()?;

        let children_init = parse_init(CHILDREN_INIT)?;
        let keys_init = parse_init(KEYS_INIT)?;
        children
            .observe_with_options(list_element, &children_init)
            .ok()?;

        if keys.observe_with_options(list_element, &keys_init).is_err() {
            // `Self` 未構築で Drop が走らないため、先に始めた監視を自分で止める。
            children.disconnect();
            return None;
        }

        Some(Self {
            children,
            keys,
            delivered,
        })
    }

    /// 前回の呼び出し以降の観測を返し、記録を空にする（両方のキューと sink を必ず空にする）。
    /// 自前の書き込みも含む。レコードは数えるだけで走査しない。
    pub(crate) fn take(&self) -> Observed {
        let delivered = !self.delivered.get(0).is_null();
        self.delivered.fill(&JsValue::NULL, 0, 1);
        Observed {
            delivered,
            child_list: self.children.take_records().length(),
            keys: self.keys.take_records().length(),
        }
    }
}

impl Drop for ChildListWatch {
    fn drop(&mut self) {
        self.children.disconnect();
        self.keys.disconnect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_init_names_the_key_attribute() {
        let expected = format!(r#"["{}"]"#, fandhe_frontend_core::keyed::KEY_ATTR);
        assert!(KEYS_INIT.contains(&expected));
    }
}
