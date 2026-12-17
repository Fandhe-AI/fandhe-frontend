//! 状態の読み戻し値（`OwnedView::read_back` の戻り値）。

/// 状態フィールドの現在値。
///
/// `fandhe-frontend-wasm-full` の `OwnedView::read_back` が予約 field（`pin_input` の
/// `pin-input.<n>.*` 等）の値を返すときに使う。DOM へ書く値の検証は持たないため、
/// 呼び出し側は `set_text_content`/`value` など文字列として解釈しない sink にだけ渡す。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoundValue {
    /// 文字列値。
    Text(String),
    /// 真偽値。
    Flag(bool),
}
