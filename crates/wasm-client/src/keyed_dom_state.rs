//! keyed list の適用間で持ち越す DOM 側の状態（children ハンドルキャッシュ）。
//!
//! 呼び出し元が field ごとに 1 つ保持し、[`crate::apply_keyed_list_with_previous`] 等へ
//! `&mut` で渡す。状態を信用する条件は適用側が毎回検証し、外部の DOM 変更を
//! 検知したら捨てて実 DOM から作り直す（fail-closed）。
//!
//! - 契約: 適用が `Achieved` で終わったときだけ書き戻され、`ResyncRequired`・
//!   親タグ置換・cache-miss フォールバックでは関数の戻り時点で必ず空になる。
//! - native ではハンドルを作らないため常に空。

use crate::keyed_children_cache::Carried;
use web_sys::Element;

/// 前回の適用結果から持ち越す children ハンドルキャッシュ（不透明な型）。
#[derive(Default)]
pub struct KeyedDomState {
    inner: Option<(Element, Carried<Element>)>,
}

impl KeyedDomState {
    /// 空の状態を作る（初回・破棄後）。
    pub const fn new() -> Self {
        Self { inner: None }
    }

    /// 状態を取り出して空にする。
    pub(crate) fn take(&mut self) -> Option<(Element, Carried<Element>)> {
        self.inner.take()
    }

    /// 持ち越す状態が無いか（テスト用）。
    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.inner.is_none()
    }

    /// 適用が `Achieved` で終わった時点の状態を書き戻す。
    pub(crate) fn set(&mut self, list_element: Element, carried: Carried<Element>) {
        self.inner = Some((list_element, carried));
    }
}

impl std::fmt::Debug for KeyedDomState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.inner {
            Some((_, c)) => write!(f, "KeyedDomState(warm, elements={})", c.element_count),
            None => f.write_str("KeyedDomState(empty)"),
        }
    }
}
