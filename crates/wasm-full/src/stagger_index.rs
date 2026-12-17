//! keyed list の挿入・並べ替え後、各行要素へ stagger index を CSSOM で
//! 書き込む配線（イシュー #2397）。
//!
//! # 背景・責務境界
//!
//! `fandhe-frontend-pre-styled-ui::recipe::STAGGER_INDEX_VAR`（`motion`
//! feature 配下、#2384）と同一のカスタムプロパティ名を書く。SSR/初期描画
//! 時の書き出しは呼び出し側アプリ/pre-styled-ui の責務
//! （`recipe::stagger_index_style`）であり、本モジュールは**動的更新**
//! （`OwnedRuntime` の一覧の後段）にのみ
//! 関与する。`content_height.rs` と同型の 2 層構成: 純粋層
//! （[`stagger_index_value`]）は native `cargo test` で検証可能、配線層
//! （`wiring::sync_stagger_index_rows`）のみ `#[cfg(target_arch = "wasm32")]`。
//!
//! index は「起点からの距離」の `First` 相当（0 始まりの DOM 順位置）の
//! みを書く。`Center`/`Last` 起点や `fandhe_animation::timeline::Stagger`
//! の遅延計算そのものはアプリ/pre-styled-ui 側の責務
//! （`recipe.rs` rustdoc「`fandhe-animation` の `Stagger` との対応」節
//! 参照）であり、本モジュールは書き換えない。
//!
//! # 対象リストの明示的オプトイン
//!
//! 上記の責務境界を DOM 上でも守るため、`wiring::sync_stagger_index_rows` は
//! [`STAGGER_AUTO_FIRST_ATTR`] を持つ keyed list にのみ適用する。この属性
//! を持たないリスト（`Center`/`Last` 起点をアプリ側が計算して
//! `stagger_index_style` を直接書いているリスト）は、キー無関係の
//! keyed list 更新のたびに DOM 順位置で無条件上書きされることがない。
//! `First` 起点の自動追随を使いたい呼び出し側は、`keyed_list` の親属性
//! （`attrs` 引数）へ `(STAGGER_AUTO_FIRST_ATTR, "")` を明示的に加える。
//!
//! # 走査方法についての注記（性能上の既知の落とし穴を踏襲回避）
//!
//! `Element::children()`（`HtmlCollection`）+ `item(index)` によるランダム
//! アクセス走査は使わない。`HTMLCollection` は live collection であり
//! `item(index)` の計算量は仕様上保証されないため、繰り返し呼ぶと退行し
//! 得る。本モジュールは `first_element_child`/`next_element_sibling` による
//! sibling 走査（1 パス O(n)）を採用する。
//!
//! # セキュリティ不変条件（REQ-1・security.md A03）
//!
//! CSS へ流れる文字列は [`stagger_index_value`] の出力（`usize` の 10 進
//! 表記のみ）であり、利用者・攻撃者制御の文字列は混ざらない。

/// `--fandhe-motion-stagger-index` の custom property 名。
///
/// `fandhe-frontend-pre-styled-ui::recipe::STAGGER_INDEX_VAR` と同一
/// リテラルを保つ契約（ドリフト検知は
/// `crates/pre-styled-ui/tests/stagger_index_var_drift.rs`）。
pub const STAGGER_INDEX_VAR: &str = "--fandhe-motion-stagger-index";

/// keyed list の親要素に付け、`wiring::sync_stagger_index_rows` による
/// `First` 起点（DOM 順位置）自動同期の対象であることを明示する
/// オプトイン属性名。
///
/// `Center`/`Last` 起点で `index` をアプリ側が計算・管理するリストは
/// この属性を付けない（付けなければ本モジュールは一切書き込まない）。
/// 値は不問（存在のみを見る）。
pub const STAGGER_AUTO_FIRST_ATTR: &str = "data-fandhe-stagger-auto-first";

/// [`crate::list_presence::PRESENCE_AUTO_ATTR`]（イシュー #2544）と同一
/// リテラルの属性名。「既存行の delay 更新方針」（`sync_stagger_index_rows` の doc）の巻き戻り防止凍結を、退場ゴースト
/// 演出（`pre-styled-ui::list_motion` の `animation-fill-mode: both` 前提）
/// が実際に存在するリストへ限定するために使う。
///
/// `list_presence` モジュールを直接参照しない（モジュール参照ではなく
/// リテラル複製にする）理由: `list_presence` は feature `"presence"`
/// 配下（既定 on だが無効化可能）であり、本モジュールを利用する
/// feature `"stagger"` は独立した別枠 feature のため、`"presence"` を
/// 無効化した構成でも本モジュールが単独でコンパイルできる必要がある
/// （`pre-styled-ui::list_motion::PRESENCE_AUTO_ATTR` が同じ理由で
/// リテラル複製している契約と同型、ドリフト検知は
/// `presence_auto_attr_sync_matches_list_presence_literal`）。
#[allow(dead_code)]
pub(crate) const PRESENCE_AUTO_ATTR: &str = "data-fandhe-presence-auto";

/// `index` から CSS へ書き込む値文字列（10 進数のみ）を組み立てる純粋関数。
#[must_use]
pub fn stagger_index_value(index: usize) -> String {
    index.to_string()
}

/// 位置 `index` を書くか。`freeze_on_increase` のときは既存値が数値で `index` がそれより
/// 大きい場合だけ書かない（値が増える方向の上書きを止める）。
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn should_write_index(existing: &str, index: usize, freeze_on_increase: bool) -> bool {
    if !freeze_on_increase {
        return true;
    }
    existing
        .trim()
        .parse::<usize>()
        .ok()
        .is_none_or(|value| index <= value)
}

#[cfg(target_arch = "wasm32")]
mod wiring {
    use super::{should_write_index, stagger_index_value, STAGGER_INDEX_VAR};
    use wasm_bindgen::JsCast;
    use web_sys::{Element, HtmlElement};

    fn write_index(html: &HtmlElement, index: usize, freeze_on_increase: bool) {
        let style = html.style();
        let existing = if freeze_on_increase {
            style
                .get_property_value(STAGGER_INDEX_VAR)
                .unwrap_or_default()
        } else {
            String::new()
        };
        if should_write_index(&existing, index, freeze_on_increase) {
            let _ = style.set_property(STAGGER_INDEX_VAR, &stagger_index_value(index));
        }
    }

    /// 行の根を並び順に受け、位置（0 始まり）を [`STAGGER_INDEX_VAR`] へ書く。
    /// `OwnedRuntime` の一覧の後段から呼ぶ。`HtmlElement` でない行は書かず、位置だけ進める。
    ///
    /// `freeze_on_increase` は [`PRESENCE_AUTO_ATTR`] を持つリストで true にする。`animation-delay` を
    /// 伸ばすと `animation-fill-mode: both` の再生済み行が `opacity: 0` へ巻き戻るため、既存値より
    /// 大きい位置は書かない（縮める・変えない更新だけ追随する）。それ以外のリストは常に上書きする。
    pub fn sync_stagger_index_rows<'a>(
        rows: impl IntoIterator<Item = &'a Element>,
        freeze_on_increase: bool,
    ) {
        for (index, el) in rows.into_iter().enumerate() {
            if let Some(html) = el.dyn_ref::<HtmlElement>() {
                write_index(html, index, freeze_on_increase);
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use wiring::sync_stagger_index_rows;

#[cfg(test)]
mod tests {
    #[cfg(feature = "presence")]
    use super::PRESENCE_AUTO_ATTR;
    use super::{should_write_index, stagger_index_value};

    /// `feature = "presence"` が有効な構成でのみ、`list_presence` 側の
    /// 定義とのドリフトを直接比較できる（無効構成では
    /// [`PRESENCE_AUTO_ATTR`] のリテラル複製理由〔モジュール doc
    /// 参照〕により本テスト自体が対象外になる）。
    #[cfg(feature = "presence")]
    #[test]
    fn presence_auto_attr_matches_list_presence_literal() {
        assert_eq!(PRESENCE_AUTO_ATTR, crate::list_presence::PRESENCE_AUTO_ATTR);
    }

    #[test]
    fn stagger_index_value_is_plain_decimal() {
        assert_eq!(stagger_index_value(0), "0");
        assert_eq!(stagger_index_value(1), "1");
        assert_eq!(stagger_index_value(41), "41");
    }

    #[test]
    fn should_write_index_freeze_rules() {
        assert!(should_write_index("5", 9, false));
        assert!(should_write_index("", 3, true));
        assert!(should_write_index("x", 3, true));
        assert!(should_write_index(" 3 ", 3, true));
        assert!(should_write_index("3", 2, true));
        assert!(!should_write_index("3", 4, true));
    }
}
