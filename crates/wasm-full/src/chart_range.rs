//! charts の期間切替コントロール・凡例系列トグルを DOM 属性へ配線する。
//!
//! 静的マークアップの契約は `crates/pre-styled-ui/src/charts/legend.rs`（凡例 trigger の
//! `aria-pressed`/`aria-controls`）と `crates/pre-styled-ui/src/charts/mod.rs`「凡例トグルの SSR 構造」
//! （チャート root の `data-range`、描画要素の値なし属性 `data-hidden`）。凡例クリックで `aria-pressed` を
//! 反転し、期間 item クリックで `data-range` を更新し、描画要素・hit-area・tooltip-item の `data-hidden` を
//! DOM から導出して冪等に同期する（`wiring::sync_chart`。判定源は `aria-pressed`・`data-range`・
//! `data-range-from`/`data-range-to` のみで内部状態を持たない）。
//!
//! - スケール: 全チャート種別で hide-only（軸・domain は再計算しない。REQ-11、`docs/design/wasm-full-architecture.md` §27）。
//! - 配線: 純粋ロジック（[`parse_range_bound`] 等）は web-sys 非依存、`wiring` だけ wasm32 ゲート。
//!   属性専用で `dispatch` を持たず、`preventDefault`/`stopPropagation` は呼ばない。headless 側の
//!   `stop_propagation()` 後も click を受けるよう **capture フェーズ**で登録する。
//! - ロケータ（fail-closed、A03）: 凡例 trigger → チャート root は `aria-controls`（無し・未解決は
//!   `aria-pressed` の反転のみ）。期間 item は静的セレクタ `closest` で特定し、`data-range-from`/
//!   `data-range-to`（10 進の非負整数、既定 `0`/カテゴリ数）で index へ写す。欠落のみ既定値、
//!   **パース不能は範囲全体を無効化**、`to <= from` も非表示なし。`data-disabled` と select item の
//!   `data-readonly` は拒否。列挙は静的 `[data-index]`、利用者由来文字列は `query_selector` へ補間しない。
//! - 再描画: `wire_rerender_observer` の `MutationObserver`（`childList`/`subtree` のみ、`attributes` は
//!   監視せず自己発火を避ける）が `wiring::sync_all` を再適用する。データ再取得は #2134 のスコープ外でアプリ責務。

/// `data-range-from`/`data-range-to` の値をパースする（10 進の非負整数の
/// み許容。負数・非数値・空文字列は `None`）。`str::parse::<usize>` は
/// 先頭 `-` を含む文字列を構造的に拒否するため、追加の符号チェックを
/// 要しない。
#[must_use]
pub fn parse_range_bound(value: &str) -> Option<usize> {
    value.parse::<usize>().ok()
}

/// `from`/`to`（欠落時は `from=0`/`to=total`）から有効な半開区間
/// `[from, to)` を解決する。`to <= from`（`to` 欠落かつ `total == 0` を
/// 含む）は無効な宣言として `None`（fail-closed、範囲による非表示を
/// 行わない）。
#[must_use]
pub fn resolve_range(
    from: Option<usize>,
    to: Option<usize>,
    total: usize,
) -> Option<(usize, usize)> {
    let from = from.unwrap_or(0);
    let to = to.unwrap_or(total);
    if to > from {
        Some((from, to))
    } else {
        None
    }
}

/// `index` が `range`（`[from, to)`、[`resolve_range`] の戻り値）の外に
/// あるかどうか。`range` が `None`（範囲宣言なし・パース失敗・不正な
/// 区間）のときは常に `false`（範囲による非表示なし）。
#[must_use]
pub fn category_hidden_by_range(index: usize, range: Option<(usize, usize)>) -> bool {
    match range {
        Some((from, to)) => index < from || index >= to,
        None => false,
    }
}

/// `data-index`/`data-series` を持つ描画要素・hit-area 1 件が、凡例トグル
/// （`hidden_categories`/`hidden_series`、`aria-pressed="false"` の trigger から合成した集合）
/// または期間範囲（`range`）のいずれかにより非表示になるべきかを判定する純粋関数
/// （web-sys 非依存）。[`is_indexed_element_hidden`] への入力をまとめる
/// （clippy `too_many_arguments` 回避を兼ねる）。
///
/// `category_governed`/`series_governed` は、この要素のカテゴリ（`index`）/系列（`series`）を
/// 対象とする凡例 trigger が（押下状態を問わず）1 件でも存在するかを表す。**凡例が管理して
/// いない次元**は、`hidden_categories`/`hidden_series`（凡例が無ければ空集合）ではなく
/// `declared_category_hidden`/`declared_series_hidden`（[`decompose_declared_hidden`] が
/// SSR/直近の再描画から次元別に分解した宣言済み非表示状態）をフォールバックに使う。
/// `RadialChartProps { hidden_categories: &[1], .. }` に系列凡例だけを併設する構成のように
/// **片方の次元だけ凡例が管理する**場合でも、管理外の次元の非表示設定を維持するための契約。
/// 期間範囲（`range`）は凡例の有無に関わらず常に優先して非表示化する
/// （period コントロールは凡例と独立に機能する）。
pub struct IndexedElementVisibility<'a> {
    /// `data-index` の値。
    pub index: usize,
    /// `data-series` の値（無い要素は `None`）。
    pub series: Option<&'a str>,
    /// 凡例（category_legend）から合成した非表示カテゴリ集合。
    pub hidden_categories: &'a [usize],
    /// `index` を対象とする category_legend trigger が存在するか。
    pub category_governed: bool,
    /// 凡例（legend）から合成した非表示系列集合。
    pub hidden_series: &'a [String],
    /// `series` を対象とする legend trigger が存在するか。
    pub series_governed: bool,
    /// SSR/直近の再描画が宣言したカテゴリ次元の非表示状態
    /// （[`decompose_declared_hidden`] が算出、`category_governed`
    /// が `false` のときのみ参照する）。
    pub declared_category_hidden: bool,
    /// SSR/直近の再描画が宣言した系列次元の非表示状態
    /// （[`decompose_declared_hidden`] が算出、`series_governed`
    /// が `false` のときのみ参照する）。
    pub declared_series_hidden: bool,
    /// 期間切替コントロールが解決した表示範囲。
    pub range: Option<(usize, usize)>,
}

#[must_use]
pub fn is_indexed_element_hidden(input: IndexedElementVisibility<'_>) -> bool {
    if category_hidden_by_range(input.index, input.range) {
        return true;
    }
    let category_hidden = if input.category_governed {
        input.hidden_categories.contains(&input.index)
    } else {
        input.declared_category_hidden
    };
    if category_hidden {
        return true;
    }
    if let Some(series) = input.series {
        let series_hidden = if input.series_governed {
            input.hidden_series.iter().any(|hidden| hidden == series)
        } else {
            input.declared_series_hidden
        };
        if series_hidden {
            return true;
        }
    }
    false
}

/// [`is_indexed_element_hidden`] の `declared_category_hidden`/
/// `declared_series_hidden` を、要素 1 件分の SSR マーカーから分解する
/// 純粋関数（web-sys 非依存）。
///
/// SSR が出力する `data-hidden` は「カテゴリ非表示（`hidden_categories`）または系列非表示
/// （`hidden_series`）」の融合済み論理和である。両次元が同一要素で効き得るのは
/// `crates/pre-styled-ui/src/radial_chart.rs` の `bar`（`category_hidden ||
/// hidden_series.contains(series)`）のみで、bar は融合とは別に値なし属性
/// `data-hidden-category`/`data-hidden-series` を出力する（`crates/pre-styled-ui/src/charts/mod.rs`
/// 「凡例トグルの SSR 構造」参照）。donut はカテゴリのみ・pie は排他選択・bar/line は系列のみ
/// のため、それ以外の要素は融合済み `data-hidden`（`declared_combined`）がそのまま単一次元の
/// 宣言値になる。
///
/// - `has_category_marker`/`has_series_marker`: 要素自身の `data-hidden-category`/
///   `data-hidden-series`（radial `bar` のみ）。
/// - `has_series_attr`: 要素が `data-series` を持つか。無い要素（donut の `segment`・
///   radial の `track`/`label` 等）はカテゴリのみに依存するため `declared_combined` を使う。
/// - `declared_combined`: 要素自身の `data-hidden`（凡例・期間切替を通す前の宣言値）。
///
/// 戻り値は `(declared_category_hidden, declared_series_hidden)`。
#[must_use]
pub fn decompose_declared_hidden(
    has_category_marker: bool,
    has_series_marker: bool,
    has_series_attr: bool,
    declared_combined: bool,
) -> (bool, bool) {
    let category = has_category_marker || (!has_series_attr && declared_combined);
    let series = if !has_series_attr {
        // `data-series` を持たない要素（donut の `segment`・radial の
        // `track`/`label` 等）は系列概念自体が無い。
        false
    } else if has_series_marker {
        true
    } else if has_category_marker {
        // radial の `bar`: カテゴリ側の寄与は明示されているが系列側のマーカーが無い
        // ＝系列は非表示ではない（融合済み値を系列の宣言値にすると誤って非表示扱いになる）。
        false
    } else {
        // マーカーが無い要素（bar/line・radial でカテゴリが可視だった
        // bar・series-only 要素）は、融合済み値がそのまま系列の宣言値。
        declared_combined
    };
    (category, series)
}

#[cfg(target_arch = "wasm32")]
pub(crate) mod wiring {
    use crate::chart::wiring::{event_target_element, query_all, set_dom_attribute};
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::{JsCast, JsValue};
    use web_sys::{Element, Event, MutationObserver, MutationObserverInit};

    use super::{
        category_hidden_by_range, decompose_declared_hidden, is_indexed_element_hidden,
        parse_range_bound, resolve_range, IndexedElementVisibility,
    };

    /// 凡例 trigger を列挙する静的セレクタ（`legend`/`category_legend`
    /// 共通、`crates/pre-styled-ui/src/charts/legend.rs` 参照）。
    const LEGEND_TRIGGER_SELECTOR: &str = "[data-scope=\"chart-legend\"][data-part=\"trigger\"]";
    /// 期間切替コントロールの item を列挙する静的セレクタ（toggle-group/
    /// select の双方に対応、モジュール doc のロケータ項目）。
    const RANGE_ITEM_SELECTOR: &str =
        "[data-scope=\"toggle-group\"][data-part=\"item\"], [data-scope=\"select\"][data-part=\"item\"]";
    /// `data-index` を持つ描画要素・hit-area を列挙する静的セレクタ
    /// （`chart.rs::INDEXED_SELECTOR` と同一語彙）。
    const INDEXED_SELECTOR: &str = "[data-index]";
    /// hit-area を列挙する静的セレクタ（`chart.rs::HIT_AREA_SELECTOR` と
    /// 同一語彙）。
    const HIT_AREA_SELECTOR: &str = "[data-scope=\"chart\"][data-part=\"hit-area\"]";
    /// tooltip 本体（カテゴリ単位、`data-index` を持つ）を列挙する静的
    /// セレクタ。
    const TOOLTIP_SELECTOR: &str = "[data-scope=\"chart\"][data-part=\"tooltip\"]";
    /// ツールチップ内の系列単位行を列挙する静的セレクタ。
    const TOOLTIP_ITEM_SELECTOR: &str = "[data-scope=\"chart\"][data-part=\"tooltip-item\"]";
    /// `data-series` のみを持ち `data-index` を持たない描画要素（line/area
    /// チャートの `series-line`/`series-area` 等、系列単位で 1 本の
    /// path/要素として出力され個々のカテゴリに紐づかない要素）を列挙する
    /// 静的セレクタ（`[data-index]` のみだと [`sync_chart`] が、これらの要素を
    /// 凡例トグル・期間切替の同期対象から取りこぼすため）。
    const SERIES_ONLY_SELECTOR: &str = "[data-series]:not([data-index])";
    /// 非表示の値なし属性（`crates/pre-styled-ui` 側の recipe が
    /// `[data-hidden] { display: none }` を持つ、モジュール doc参照）。
    const HIDDEN_ATTR: &str = "data-hidden";
    /// SSR/直近の再描画が宣言した非表示状態を一度だけ記録する内部
    /// bookkeeping 属性（`"true"`/`"false"` の 2 値のみ、利用者由来
    /// 文字列は書き込まない、`security.md` A03）。凡例に管理されていない
    /// 系列/カテゴリの非表示状態を [`sync_chart`] の複数回の同期を跨いで
    /// 保持するために使う（[`super::decompose_declared_hidden`] の
    /// `declared_combined` 引数 rustdoc 参照）。再描画で要素が
    /// 再生成されるたびに、その時点のフレッシュな SSR 出力から再度
    /// 記録される（本モジュールは内部にミュータブルな状態を持たない設計
    /// のため、DOM 上のこの属性が唯一の永続化先）。
    const DECLARED_HIDDEN_ATTR: &str = "data-declared-hidden";
    /// radial `bar` のみが持つ、カテゴリ次元単独の宣言済み非表示マーカー
    /// （`crates/pre-styled-ui/src/radial_chart.rs` の `bar` 描画・
    /// `crates/pre-styled-ui/src/charts/mod.rs` モジュール doc「凡例
    /// トグルの SSR 構造」節参照）。[`super::decompose_declared_hidden`]
    /// の `has_category_marker` 引数として渡す。
    const DECLARED_HIDDEN_CATEGORY_ATTR: &str = "data-hidden-category";
    /// radial `bar` のみが持つ、系列次元単独の宣言済み非表示マーカー
    /// （同上）。[`super::decompose_declared_hidden`] の
    /// `has_series_marker` 引数として渡す。
    const DECLARED_HIDDEN_SERIES_ATTR: &str = "data-hidden-series";

    /// `element` の `data-index` を `usize` として読む（無い・パース
    /// 不能な要素は `None`、fail-closed で対象から除外する）。
    fn indexed(element: &Element) -> Option<usize> {
        element
            .get_attribute("data-index")
            .and_then(|value| value.parse::<usize>().ok())
    }

    /// [`DECLARED_HIDDEN_ATTR`] が未記録なら、現在の [`HIDDEN_ATTR`] の
    /// 有無を一度だけ記録する（既に記録済みなら触らない、冪等）。この
    /// 呼び出しは `sync_chart` が `element` の [`HIDDEN_ATTR`] を書き換える
    /// **前** に行う必要がある（記録後に読む [`declared_hidden`] が
    /// 「凡例・期間切替を通す前の宣言状態」を返す契約のため）。
    fn ensure_declared_hidden_marker(element: &Element) {
        if !element.has_attribute(DECLARED_HIDDEN_ATTR) {
            let declared = element.has_attribute(HIDDEN_ATTR);
            set_dom_attribute(
                element,
                DECLARED_HIDDEN_ATTR,
                if declared { "true" } else { "false" },
            );
        }
    }

    /// [`ensure_declared_hidden_marker`] が記録した、融合済みの宣言済み
    /// 非表示状態を読む（未記録なら `false`、fail-closed）。
    /// [`super::decompose_declared_hidden`] へ渡して次元別に分解する。
    fn declared_hidden(element: &Element) -> bool {
        element.get_attribute(DECLARED_HIDDEN_ATTR).as_deref() == Some("true")
    }

    /// `element` の [`super::decompose_declared_hidden`] 入力を DOM から
    /// 組み立てて呼び出す（`ensure_declared_hidden_marker` を先に呼んで
    /// おく必要がある、[`declared_hidden`] rustdoc 参照）。
    fn declared_dims(element: &Element) -> (bool, bool) {
        decompose_declared_hidden(
            element.has_attribute(DECLARED_HIDDEN_CATEGORY_ATTR),
            element.has_attribute(DECLARED_HIDDEN_SERIES_ATTR),
            element.has_attribute("data-series"),
            declared_hidden(element),
        )
    }

    /// 凡例トグルから合成した非表示集合と、その系列/カテゴリが凡例に
    /// 「管理されている」かどうかの判定材料（[`is_indexed_element_hidden`]
    /// の `category_governed`/`series_governed` 引数 rustdoc 参照）。
    struct LegendState {
        hidden_series: Vec<String>,
        hidden_categories: Vec<usize>,
        governed_series: Vec<String>,
        governed_categories: Vec<usize>,
    }

    impl LegendState {
        fn category_governed(&self, index: usize) -> bool {
            self.governed_categories.contains(&index)
        }

        fn series_governed(&self, series: &str) -> bool {
            self.governed_series.iter().any(|s| s == series)
        }
    }

    /// `root` 配下で `chart_root` を `aria-controls` の解決先とする凡例
    /// trigger を集め、[`LegendState`] を合成する。`governed_series`/
    /// `governed_categories` は trigger の押下状態を問わず、対象の
    /// 系列/カテゴリを指す trigger が 1 件でも存在するかどうかを表す
    /// （押下状態からは `hidden_series`/`hidden_categories` のみを導出
    /// する）。
    fn legend_hidden_sets(root: &Element, chart_root: &Element) -> LegendState {
        let chart_id = chart_root.id();
        let mut state = LegendState {
            hidden_series: Vec::new(),
            hidden_categories: Vec::new(),
            governed_series: Vec::new(),
            governed_categories: Vec::new(),
        };
        if chart_id.is_empty() {
            return state;
        }
        for trigger in query_all(root, LEGEND_TRIGGER_SELECTOR) {
            if trigger.get_attribute("aria-controls").as_deref() != Some(chart_id.as_str()) {
                continue;
            }
            let pressed = trigger.get_attribute("aria-pressed").as_deref() == Some("true");
            if let Some(series) = trigger.get_attribute("data-series") {
                if !state.governed_series.contains(&series) {
                    state.governed_series.push(series.clone());
                }
                if !pressed {
                    state.hidden_series.push(series);
                }
            } else if let Some(index) = trigger
                .get_attribute("data-index")
                .and_then(|value| value.parse::<usize>().ok())
            {
                if !state.governed_categories.contains(&index) {
                    state.governed_categories.push(index);
                }
                if !pressed {
                    state.hidden_categories.push(index);
                }
            }
        }
        state
    }

    /// `data-range-from`/`data-range-to` の一方の属性値をパースする。
    /// 属性が存在しなければ [`resolve_range`] の既定値を使うために
    /// `Ok(None)`、**存在するがパース不能**なら `Err(())`
    /// （呼び出し元は両者を区別し、パース不能なら範囲全体を無効化して `None` を返す。
    /// 区別しないとパース失敗時にも既定値が適用されてしまう）。
    fn parse_bound_attr(item: &Element, name: &str) -> Result<Option<usize>, ()> {
        match item.get_attribute(name) {
            None => Ok(None),
            Some(value) => parse_range_bound(&value).map(Some).ok_or(()),
        }
    }

    /// `root` 配下で `chart_root` を対象とする期間切替コントロール item の
    /// うち、`chart_root` の現在の `data-range` 値と `data-value` が一致
    /// する item を探し、`(from, to)` を解決する（モジュール doc の
    /// ロケータ項目）。`chart_root` が `data-range` を持たない、
    /// 一致する item が無い、境界属性のいずれかが存在するのにパース
    /// 不能なときは `None`（fail-closed、範囲による非表示を一切行わない。
    /// 属性が単に欠落しているだけなら [`resolve_range`] の既定値を使う）。
    fn resolve_chart_range(
        root: &Element,
        chart_root: &Element,
        total: usize,
    ) -> Option<(usize, usize)> {
        let range_value = chart_root.get_attribute("data-range")?;
        for item in query_all(root, RANGE_ITEM_SELECTOR) {
            let Ok(Some(anchor)) = item.closest("[aria-controls]") else {
                continue;
            };
            if anchor.get_attribute("aria-controls").as_deref() != Some(chart_root.id().as_str()) {
                continue;
            }
            if item.get_attribute("data-value").as_deref() != Some(range_value.as_str()) {
                continue;
            }
            if !item.has_attribute("data-range-from") && !item.has_attribute("data-range-to") {
                return None;
            }
            let (Ok(from), Ok(to)) = (
                parse_bound_attr(&item, "data-range-from"),
                parse_bound_attr(&item, "data-range-to"),
            ) else {
                return None;
            };
            return resolve_range(from, to, total);
        }
        None
    }

    /// `chart_root` の実 `<svg>` ノードを返す。`resolve_chart_root` が解決する `chart_root` は
    /// BarChart では `<svg data-part="root">` 自身だが、LineChart/AreaChart では
    /// `<div data-part="root">`（`data-range` と `id` を持つ）で、`<svg data-part="plot">` は
    /// その子孫になる（`crates/pre-styled-ui/src/line_chart.rs` の root 構造参照）。
    /// `chart_root` 自身が `<svg>` ならそれを、そうでなければ子孫の
    /// `<svg>`（静的タグセレクタのみ、利用者由来文字列は補間しない
    /// `security.md` A03）を返す。
    fn svg_of(chart_root: &Element) -> Option<Element> {
        if chart_root.tag_name().eq_ignore_ascii_case("svg") {
            Some(chart_root.clone())
        } else {
            chart_root.query_selector("svg").ok().flatten()
        }
    }

    /// `chart_root` の tooltip-layer を返す（`chart.rs::wiring::layer_of`
    /// と同じロケータ契約: [`svg_of`] が解決する `<svg>` の
    /// `next_element_sibling()` が `[data-scope="chart"]
    /// [data-part="tooltip-layer"]` であるものだけを返す。`charts/
    /// tooltip.rs` の SSR 出力契約により tooltip/tooltip-item は `<svg>`
    /// の子孫ではなく、`<svg>` の直後の兄弟 `tooltip-layer` の子孫として
    /// 出力されるため、`query_all(chart_root, ..)` では到達できない。
    /// BarChart の `chart_root` は `<svg>` 自身なのでその直後の兄弟、
    /// LineChart/AreaChart の `chart_root` は `<svg>` の親（div root）
    /// なので `<svg>` の直後の兄弟（= div root の子）を見る
    /// （[`svg_of`] rustdoc 参照）。show_tooltip: false で出力された
    /// チャート・未知構造は `None`（no-op、モジュール doc のロケータ項目）。
    fn tooltip_layer_of(chart_root: &Element) -> Option<Element> {
        let svg = svg_of(chart_root)?;
        let sibling = svg.next_element_sibling()?;
        if sibling.get_attribute("data-scope").as_deref() == Some("chart")
            && sibling.get_attribute("data-part").as_deref() == Some("tooltip-layer")
        {
            Some(sibling)
        } else {
            None
        }
    }

    /// `chart_root` 配下の総カテゴリ数（`data-index` の最大値 + 1）を
    /// 推定する。[`HIT_AREA_SELECTOR`] だけを数えると `show_tooltip: false`
    /// （hit-area が出力されない）構成で常に `0` になり、`data-range-to` 省略時の既定値
    /// （カテゴリ数）が壊れて絞り込みが無効化される。そのため hit-area に限らず bar/point/
    /// value-label 等の `data-index` を持つ描画要素（`range.is_some()` のとき常に出力される、
    /// `series_extra_attrs`/`identify_bars` rustdoc 参照）を [`INDEXED_SELECTOR`] で数える。
    /// 該当要素が無ければ `0`（[`resolve_range`] が `to <= from` で無効化し、範囲による
    /// 非表示は行われない）。
    fn total_categories(chart_root: &Element) -> usize {
        query_all(chart_root, INDEXED_SELECTOR)
            .into_iter()
            .filter_map(|element| indexed(&element))
            .max()
            .map_or(0, |max| max + 1)
    }

    /// hit-area の可視/非可視に応じて roving tabindex（`chart.rs::enhance`
    /// と同じ「可視集合の先頭が `0`、他は `-1`」規則）を再適用する。
    /// 既に可視集合内に `tabindex="0"` を持つ要素があれば触らない
    /// （キーボード操作で移動済みの状態を巻き戻さないため、
    /// `chart.rs::enhance` と同じ配慮）。
    fn reapply_hit_area_tabindex(hit_areas: &[Element]) {
        let visible: Vec<&Element> = hit_areas
            .iter()
            .filter(|element| !element.has_attribute(HIDDEN_ATTR))
            .collect();
        let has_visible_roving = visible
            .iter()
            .any(|element| element.get_attribute("tabindex").as_deref() == Some("0"));
        if let Some(first) = visible.first() {
            if !has_visible_roving {
                set_dom_attribute(first, "tabindex", "0");
            }
        }
        for element in hit_areas {
            if element.has_attribute(HIDDEN_ATTR) {
                set_dom_attribute(element, "tabindex", "-1");
            }
        }
    }

    /// `chart_root` 1 件の表示状態を DOM から導出して同期する
    /// （モジュール doc の同期の項目）。`root` は凡例 trigger・期間切替
    /// item を探す走査範囲（`wire_chart_range_events` に渡された
    /// マウント root）。
    pub(crate) fn sync_chart(root: &Element, chart_root: &Element) {
        let legend = legend_hidden_sets(root, chart_root);
        let total = total_categories(chart_root);
        let range = resolve_chart_range(root, chart_root, total);

        for element in query_all(chart_root, INDEXED_SELECTOR) {
            let Some(index) = indexed(&element) else {
                continue;
            };
            // `ensure_declared_hidden_marker` は `HIDDEN_ATTR` を書き換える
            // 前に必ず呼ぶ（rustdoc「同期を跨いだ宣言状態の保持」契約）。
            ensure_declared_hidden_marker(&element);
            let series = element.get_attribute("data-series");
            let (declared_category_hidden, declared_series_hidden) = declared_dims(&element);
            let hidden = is_indexed_element_hidden(IndexedElementVisibility {
                index,
                series: series.as_deref(),
                hidden_categories: &legend.hidden_categories,
                category_governed: legend.category_governed(index),
                hidden_series: &legend.hidden_series,
                series_governed: series.as_deref().is_some_and(|s| legend.series_governed(s)),
                declared_category_hidden,
                declared_series_hidden,
                range,
            });
            if hidden {
                set_dom_attribute(&element, HIDDEN_ATTR, "");
            } else {
                let _ = element.remove_attribute(HIDDEN_ATTR);
            }
            let is_hit_area = element.get_attribute("data-scope").as_deref() == Some("chart")
                && element.get_attribute("data-part").as_deref() == Some("hit-area");
            if is_hit_area {
                if hidden {
                    set_dom_attribute(&element, "display", "none");
                } else {
                    let _ = element.remove_attribute("display");
                }
            }
        }

        // `data-series` のみを持ち `data-index` を持たない描画要素
        // （line/area チャートの `series-line`/`series-area` 等）は範囲による非表示の対象外
        // （1 本の path が全カテゴリに跨るため、カテゴリ単位の hide-only は意味を持たない）。
        // 凡例トグル（`hidden_series`）のみを同期する。
        for element in query_all(chart_root, SERIES_ONLY_SELECTOR) {
            ensure_declared_hidden_marker(&element);
            let Some(series) = element.get_attribute("data-series") else {
                continue;
            };
            let governed = legend.series_governed(&series);
            let hidden = if governed {
                legend.hidden_series.iter().any(|hidden| hidden == &series)
            } else {
                declared_dims(&element).1
            };
            if hidden {
                set_dom_attribute(&element, HIDDEN_ATTR, "");
            } else {
                let _ = element.remove_attribute(HIDDEN_ATTR);
            }
        }
        reapply_hit_area_tabindex(&query_all(chart_root, HIT_AREA_SELECTOR));

        // ツールチップ本体（カテゴリ単位）は、既に非表示化した hit-area が
        // 二度と hover/focus セッションを開始しないため通常は自然と表示
        // されないが、範囲変更前に開いていたセッションを確実に閉じる
        // ための多層防御として `hidden` を強制する（`chart.rs::wiring` が
        // 使う `hidden` 属性と同じ語彙、native boolean attribute）。
        //
        // tooltip/tooltip-item は `chart_root`（`<svg>`）の子孫ではなく
        // その直後の兄弟 `tooltip-layer` の子孫（`tooltip_layer_of`
        // rustdoc 参照）のため、`chart_root` ではなく layer を走査基点に
        // する。layer が無い（`show_tooltip: false` で出力されたチャート）
        // 場合は no-op。
        if let Some(layer) = tooltip_layer_of(chart_root) {
            for tooltip in query_all(&layer, TOOLTIP_SELECTOR) {
                if let Some(index) = indexed(&tooltip) {
                    let hidden = legend.hidden_categories.contains(&index)
                        || category_hidden_by_range(index, range);
                    if hidden {
                        set_dom_attribute(&tooltip, "hidden", "");
                    }
                }
            }
            for item in query_all(&layer, TOOLTIP_ITEM_SELECTOR) {
                let hidden = item
                    .get_attribute("data-series")
                    .is_some_and(|series| legend.hidden_series.contains(&series));
                if hidden {
                    set_dom_attribute(&item, HIDDEN_ATTR, "");
                } else {
                    let _ = item.remove_attribute(HIDDEN_ATTR);
                }
            }
        }
    }

    /// `id` を `document.get_element_by_id` で解決し、`root` 配下に
    /// 収まっている場合のみ返す（モジュール doc のロケータ項目、
    /// `security.md` A03: `query_selector` へ利用者由来文字列を補間
    /// しないための `get_element_by_id` + Rust 側の包含確認）。
    fn resolve_chart_root(root: &Element, id: &str) -> Option<Element> {
        if id.is_empty() {
            return None;
        }
        let document = root.owner_document()?;
        let found = document.get_element_by_id(id)?;
        root.contains(Some(&found)).then_some(found)
    }

    /// `root` 配下の凡例 trigger・期間切替 item が参照するチャート root を
    /// すべて集めて [`sync_chart`] を適用する（初期同期・再描画後の
    /// 再同期の双方から呼ぶ）。
    pub(crate) fn sync_all(root: &Element) {
        let mut ids: Vec<String> = Vec::new();
        for trigger in query_all(root, LEGEND_TRIGGER_SELECTOR) {
            if let Some(id) = trigger.get_attribute("aria-controls") {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
        for item in query_all(root, RANGE_ITEM_SELECTOR) {
            let Ok(Some(anchor)) = item.closest("[aria-controls]") else {
                continue;
            };
            if let Some(id) = anchor.get_attribute("aria-controls") {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
        for id in ids {
            if let Some(chart_root) = resolve_chart_root(root, &id) {
                sync_chart(root, &chart_root);
            }
        }
    }

    /// 凡例 trigger クリック（`aria-pressed` の反転 + 同期）を処理する。
    /// 一致しなければ `false` を返す（`handle_range_item_click` との
    /// 排他判定用）。
    fn handle_legend_trigger_click(root: &Element, target: &Element) -> bool {
        let Ok(Some(trigger)) = target.closest(LEGEND_TRIGGER_SELECTOR) else {
            return false;
        };
        if !root.contains(Some(&trigger)) {
            return false;
        }
        let pressed = trigger.get_attribute("aria-pressed").as_deref() == Some("true");
        set_dom_attribute(
            &trigger,
            "aria-pressed",
            if pressed { "false" } else { "true" },
        );
        if let Some(id) = trigger.get_attribute("aria-controls") {
            if let Some(chart_root) = resolve_chart_root(root, &id) {
                sync_chart(root, &chart_root);
            }
        }
        true
    }

    /// `item` から見て「最も近い同 scope の root」までの範囲内に
    /// `data-readonly` を持つ祖先（`item` 自身を含む）があるかどうかを
    /// 判定する（`crate::headless::instance_is_readonly` と同じ同一
    /// インスタンス内判定契約）。
    ///
    /// `[data-scope="select"][data-part="item"]` は
    /// `headless_ui::select::item` が `data-readonly` を持たない（readonly
    /// は `root`/`trigger`/`label`/`content` のみに付与される設計、
    /// `SelectProps::readonly` rustdoc 参照）ため、`item` 自身の属性だけを
    /// 見ても readonly な Select を検知できない。祖先方向へ辿りつつ
    /// `data-scope` が `item` と一致する要素だけを候補にすることで、
    /// ネストした無関係な別インスタンスの readonly が越境して伝播しない
    /// ようにし、`data-part="root"` に到達した時点で探索を打ち切る
    /// （`instance_is_readonly` と同じ境界規則。`toggle-group` は readonly
    /// 概念を持たないため常に `false` で返る）。
    fn item_is_readonly(item: &Element) -> bool {
        let Some(scope) = crate::form_safe::get_attribute(item, "data-scope") else {
            return false;
        };
        let mut current = Some(item.clone());
        while let Some(element) = current {
            if crate::form_safe::get_attribute(&element, "data-scope").as_deref()
                == Some(scope.as_str())
            {
                if crate::form_safe::has_attribute(&element, "data-readonly") {
                    return true;
                }
                if crate::form_safe::get_attribute(&element, "data-part").as_deref() == Some("root")
                {
                    break;
                }
            }
            current = crate::form_safe::parent_element(&element);
        }
        false
    }

    /// 期間切替コントロール item クリック（`data-value` の
    /// チャート root `data-range` への転記 + 同期）を処理する。
    fn handle_range_item_click(root: &Element, target: &Element) {
        let Ok(Some(item)) = target.closest(RANGE_ITEM_SELECTOR) else {
            return;
        };
        if !root.contains(Some(&item)) {
            return;
        }
        // `item` 自身または祖先に `data-disabled` があれば拒否する
        // （`crate::headless::PartRef::disabled` と同じ「コンポーネント丸ごと不活性化」契約。
        // headless dispatch の item クリックも `data-disabled` で拒否するため揃える）。
        if item.closest("[data-disabled]").ok().flatten().is_some() {
            return;
        }
        // `SelectProps::readonly` による `data-readonly` も拒否する（`data-disabled` だけでは
        // readonly な Select の item クリックで `data-range` が書き換わる。判定は
        // `crate::headless::instance_is_readonly` と同じ同一インスタンス内、
        // `item_is_readonly` rustdoc 参照）。
        if item_is_readonly(&item) {
            return;
        }
        let Ok(Some(anchor)) = item.closest("[aria-controls]") else {
            return;
        };
        let Some(id) = anchor.get_attribute("aria-controls") else {
            return;
        };
        let Some(chart_root) = resolve_chart_root(root, &id) else {
            return;
        };
        if let Some(value) = item.get_attribute("data-value") {
            set_dom_attribute(&chart_root, "data-range", &value);
        }
        sync_chart(root, &chart_root);
    }

    /// `root` 配下の click イベントを凡例 trigger・期間切替 item の
    /// 双方へ振り分ける（`preventDefault`/`stopPropagation` は呼ばない、
    /// モジュール doc の配線の項目）。
    fn handle_click(root: &Element, event: &Event) {
        let Some(target) = event_target_element(event) else {
            return;
        };
        if handle_legend_trigger_click(root, &target) {
            return;
        }
        handle_range_item_click(root, &target);
    }

    /// `root` 配下の構造変化（一覧行の挿入・削除、アプリによる DOM の
    /// 置き換え等）を検知して [`sync_all`] を再適用する（`chart.rs::
    /// wiring::wire_rerender_observer` と同型。`attributes` は監視せず
    /// `childList`/`subtree` のみのため、本モジュール自身の属性書き込みが
    /// 再度自分自身を呼び出す自己発火ループは起きない）。
    fn wire_rerender_observer(root: Element) -> Result<(), JsValue> {
        let target = root.clone();
        let closure = Closure::wrap(Box::new(
            move |_records: js_sys::Array, _observer: MutationObserver| {
                sync_all(&target);
            },
        ) as Box<dyn FnMut(js_sys::Array, MutationObserver)>);
        let observer = MutationObserver::new(closure.as_ref().unchecked_ref())?;
        let init = MutationObserverInit::new();
        init.set_child_list(true);
        init.set_subtree(true);
        observer.observe_with_options(&root, &init)?;
        closure.forget();
        Ok(())
    }

    /// charts の期間切替・凡例系列トグルを `root` へ配線する
    /// エントリポイント（`chart_range::wire_chart_range_events` から
    /// `Self::wire_chart` の直後に呼ばれる）。
    ///
    /// click リスナーは capture フェーズで登録する（`use_capture: true`。
    /// `command.rs::wiring::wire_command_events` の capture-phase フォーカス記録と同じ手段）。
    /// 期間切替コントロール（toggle-group/select）・凡例 trigger の item は
    /// `crate::headless::wiring::wire_headless_events`（または `wire_headless_component`）でも
    /// 配線され得て、その click ハンドラは二重解決防止のため `event.stop_propagation()` を
    /// 呼ぶ（`headless.rs` 該当 rustdoc 参照）。bubble フェーズで `root` に登録すると、先に
    /// `stop_propagation()` された click は `root` まで届かず `handle_click` が呼ばれない。
    /// capturing フェーズは全 target の bubbling リスナーより先に完了するため、
    /// `stop_propagation()` の有無に関わらず `handle_click` を確実に実行できる。
    ///
    /// # Errors
    ///
    /// `add_event_listener_with_callback_and_bool`/`MutationObserver::new`
    /// の失敗を伝播する。
    pub fn wire_chart_range_events(root: Element) -> Result<(), JsValue> {
        let listener_root = root.clone();
        let closure = Closure::wrap(Box::new(move |event: Event| {
            handle_click(&listener_root, &event);
        }) as Box<dyn FnMut(Event)>);
        root.add_event_listener_with_callback_and_bool(
            "click",
            closure.as_ref().unchecked_ref(),
            true,
        )?;
        closure.forget();

        // マウント直後に 1 回同期する（SSR は `data-range` の初期値を
        // 出力するのみで範囲→カテゴリの写像・非表示化は行わないため、
        // 期間切替コントロールが既定で絞り込み状態を宣言している場合に
        // 初期表示から反映させる必要がある、モジュール doc の同期の項目）。
        sync_all(&root);

        wire_rerender_observer(root)
    }
}

/// `chart.rs::wire_chart_events` と同型の再エクスポート。`wiring` 自体は
/// `pub(crate)` のため、ブラウザ回帰テスト（`tests/chart_range_browser.rs`）
/// から `fandhe_frontend_wasm_full::chart_range::wire_chart_range_events`
/// として到達できるよう配線エントリポイントのみ crate 外へ公開する。
#[cfg(target_arch = "wasm32")]
pub use wiring::wire_chart_range_events;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_range_bound_accepts_non_negative_integers() {
        assert_eq!(parse_range_bound("0"), Some(0));
        assert_eq!(parse_range_bound("12"), Some(12));
    }

    #[test]
    fn parse_range_bound_rejects_negative_and_non_numeric() {
        assert_eq!(parse_range_bound("-1"), None);
        assert_eq!(parse_range_bound("abc"), None);
        assert_eq!(parse_range_bound(""), None);
        assert_eq!(parse_range_bound("1.5"), None);
    }

    #[test]
    fn resolve_range_uses_defaults_when_bounds_missing() {
        assert_eq!(resolve_range(None, None, 5), Some((0, 5)));
        assert_eq!(resolve_range(Some(2), None, 5), Some((2, 5)));
        assert_eq!(resolve_range(None, Some(3), 5), Some((0, 3)));
    }

    #[test]
    fn resolve_range_rejects_to_not_greater_than_from() {
        assert_eq!(resolve_range(Some(3), Some(1), 5), None);
        assert_eq!(resolve_range(Some(3), Some(3), 5), None);
        assert_eq!(resolve_range(None, None, 0), None);
    }

    #[test]
    fn category_hidden_by_range_marks_indices_outside_half_open_interval() {
        let range = Some((1, 3));
        assert!(category_hidden_by_range(0, range));
        assert!(!category_hidden_by_range(1, range));
        assert!(!category_hidden_by_range(2, range));
        assert!(category_hidden_by_range(3, range));
    }

    #[test]
    fn category_hidden_by_range_none_hides_nothing() {
        assert!(!category_hidden_by_range(0, None));
        assert!(!category_hidden_by_range(100, None));
    }

    #[test]
    fn is_indexed_element_hidden_combines_range_and_legend_sets() {
        let hidden_categories = vec![5_usize];
        let hidden_series = vec!["b".to_string()];
        // カテゴリ 0: 系列 a は可視（category/series いずれも凡例で管理）。
        assert!(!is_indexed_element_hidden(IndexedElementVisibility {
            index: 0,
            series: Some("a"),
            hidden_categories: &hidden_categories,
            category_governed: true,
            hidden_series: &hidden_series,
            series_governed: true,
            declared_category_hidden: false,
            declared_series_hidden: false,
            range: None,
        }));
        // 系列 b は凡例で非表示。
        assert!(is_indexed_element_hidden(IndexedElementVisibility {
            index: 0,
            series: Some("b"),
            hidden_categories: &hidden_categories,
            category_governed: true,
            hidden_series: &hidden_series,
            series_governed: true,
            declared_category_hidden: false,
            declared_series_hidden: false,
            range: None,
        }));
        // カテゴリ 5 は category_legend で非表示。
        assert!(is_indexed_element_hidden(IndexedElementVisibility {
            index: 5,
            series: Some("a"),
            hidden_categories: &hidden_categories,
            category_governed: true,
            hidden_series: &hidden_series,
            series_governed: true,
            declared_category_hidden: false,
            declared_series_hidden: false,
            range: None,
        }));
        // 範囲外カテゴリ。
        assert!(is_indexed_element_hidden(IndexedElementVisibility {
            index: 9,
            series: Some("a"),
            hidden_categories: &hidden_categories,
            category_governed: true,
            hidden_series: &hidden_series,
            series_governed: true,
            declared_category_hidden: false,
            declared_series_hidden: false,
            range: Some((0, 3)),
        }));
        // hit-area は series を持たない場合がある（None）。
        assert!(!is_indexed_element_hidden(IndexedElementVisibility {
            index: 1,
            series: None,
            hidden_categories: &hidden_categories,
            category_governed: true,
            hidden_series: &hidden_series,
            series_governed: true,
            declared_category_hidden: false,
            declared_series_hidden: false,
            range: Some((0, 3)),
        }));
    }

    #[test]
    fn is_indexed_element_hidden_falls_back_to_declared_state_when_ungoverned() {
        // 凡例が一切無い（category/series いずれも `governed = false`）
        // 構成: `hidden_categories`/`hidden_series` は常に空集合になる
        // ため、凡例が誤って「全件表示」を宣言したものとして扱わず、
        // SSR/直近の再描画が宣言した declared 状態を維持する。
        assert!(is_indexed_element_hidden(IndexedElementVisibility {
            index: 0,
            series: Some("a"),
            hidden_categories: &[],
            category_governed: false,
            hidden_series: &[],
            series_governed: false,
            declared_category_hidden: false,
            declared_series_hidden: true,
            range: None,
        }));
        assert!(!is_indexed_element_hidden(IndexedElementVisibility {
            index: 0,
            series: Some("a"),
            hidden_categories: &[],
            category_governed: false,
            hidden_series: &[],
            series_governed: false,
            declared_category_hidden: false,
            declared_series_hidden: false,
            range: None,
        }));
        // 期間範囲は凡例の有無に関わらず優先して非表示化する。
        assert!(is_indexed_element_hidden(IndexedElementVisibility {
            index: 9,
            series: Some("a"),
            hidden_categories: &[],
            category_governed: false,
            hidden_series: &[],
            series_governed: false,
            declared_category_hidden: false,
            declared_series_hidden: false,
            range: Some((0, 3)),
        }));
    }

    #[test]
    fn is_indexed_element_hidden_series_governed_still_applies_ungoverned_category_declared_state()
    {
        // 系列凡例だけを併設した `RadialChartProps { hidden_categories: &[1], .. }`
        // では、category 次元が凡例に管理されていなくても
        // `declared_category_hidden` の非表示を維持しなければならない
        // （series 側が可視でも、category 側の宣言が優先して非表示に
        // なる）。
        assert!(is_indexed_element_hidden(IndexedElementVisibility {
            index: 1,
            series: Some("a"),
            hidden_categories: &[],
            category_governed: false,
            hidden_series: &[],
            series_governed: true,
            declared_category_hidden: true,
            declared_series_hidden: false,
            range: None,
        }));
        // 系列凡例が対象系列を非表示にしていなければ、category 側の
        // 宣言が無い場合は可視のまま。
        assert!(!is_indexed_element_hidden(IndexedElementVisibility {
            index: 0,
            series: Some("a"),
            hidden_categories: &[],
            category_governed: false,
            hidden_series: &[],
            series_governed: true,
            declared_category_hidden: false,
            declared_series_hidden: false,
            range: None,
        }));
    }

    #[test]
    fn is_indexed_element_hidden_category_governed_still_applies_ungoverned_series_declared_state()
    {
        // 上記の対称ケース: category 凡例だけを併設した `RadialChartProps {
        // hidden_series: &["b"], .. }` では、series 次元が凡例に管理され
        // ていなくても `declared_series_hidden` の非表示を維持しなければ
        // ならない（category 側が可視でも、series 側の宣言が優先して
        // 非表示になる）。
        assert!(is_indexed_element_hidden(IndexedElementVisibility {
            index: 0,
            series: Some("b"),
            hidden_categories: &[],
            category_governed: true,
            hidden_series: &[],
            series_governed: false,
            declared_category_hidden: false,
            declared_series_hidden: true,
            range: None,
        }));
        // category 凡例が対象カテゴリを非表示にしていなければ、series
        // 側の宣言が無い場合は可視のまま（series 側の宣言が `false` なら、
        // 次元が片方だけ凡例に管理されていても可視で変わらない）。
        assert!(!is_indexed_element_hidden(IndexedElementVisibility {
            index: 0,
            series: Some("a"),
            hidden_categories: &[],
            category_governed: true,
            hidden_series: &[],
            series_governed: false,
            declared_category_hidden: false,
            declared_series_hidden: false,
            range: None,
        }));
    }

    #[test]
    fn decompose_declared_hidden_radial_bar_category_marker_only_is_category_hidden_only() {
        // RadialChart 相当の構成: `hidden_categories: &[1]` の bar（data-index="1"
        // data-series="s"）は SSR で `data-hidden`/`data-hidden-category`
        // を持つが `data-hidden-series` は持たない（系列 "s" 自体は
        // 非表示系列ではないため）。
        let (category, series) = decompose_declared_hidden(true, false, true, true);
        assert!(category);
        assert!(!series);
        // 系列凡例だけを併設した構成（category_governed = false,
        // series_governed = true）でも、category 側の宣言が優先して
        // 非表示を維持する（系列 "s" 自体は可視のまま）。
        assert!(is_indexed_element_hidden(IndexedElementVisibility {
            index: 1,
            series: Some("s"),
            hidden_categories: &[],
            category_governed: false,
            hidden_series: &[],
            series_governed: true,
            declared_category_hidden: category,
            declared_series_hidden: series,
            range: None,
        }));
    }

    #[test]
    fn decompose_declared_hidden_radial_bar_series_marker_only_is_series_hidden_only() {
        // 上記の対称ケース（RadialChart 相当）: `hidden_series: &["b"]`
        // の bar（category は可視）は SSR で `data-hidden`/
        // `data-hidden-series` を持つが `data-hidden-category` は
        // 持たない。
        let (category, series) = decompose_declared_hidden(false, true, true, true);
        assert!(!category);
        assert!(series);
        // category 凡例だけを併設した構成（category_governed = true,
        // series_governed = false）でも、series 側の宣言が優先して
        // 非表示を維持する（カテゴリ自体は可視のまま）。
        assert!(is_indexed_element_hidden(IndexedElementVisibility {
            index: 0,
            series: Some("b"),
            hidden_categories: &[],
            category_governed: true,
            hidden_series: &[],
            series_governed: false,
            declared_category_hidden: category,
            declared_series_hidden: series,
            range: None,
        }));
    }

    #[test]
    fn decompose_declared_hidden_radial_bar_no_marker_but_category_visible_is_series_hidden() {
        // radial bar でカテゴリが可視（マーカー無し）のとき、combined
        // （`declared_combined`）は系列の寄与のみで説明できるため、
        // series 側へそのまま伝播する（category 側は `false`）。
        let (category, series) = decompose_declared_hidden(false, false, true, true);
        assert!(!category);
        assert!(series);
    }

    #[test]
    fn decompose_declared_hidden_bar_line_no_marker_has_series_attr_reads_combined_as_series() {
        // BarChart/LineChart（category 概念自体が無い。マーカーは
        // 常に無い）の bar/point: `declared_combined` はそのまま系列の
        // 宣言値になり、category 側は常に `false`（category 概念が無い
        // ことを表す）。
        let (category, series) = decompose_declared_hidden(false, false, true, true);
        assert!(!category);
        assert!(series);
        let (category_visible, series_visible) =
            decompose_declared_hidden(false, false, true, false);
        assert!(!category_visible);
        assert!(!series_visible);
    }

    #[test]
    fn decompose_declared_hidden_category_only_element_without_series_attr_reads_combined_as_category(
    ) {
        // donut の `segment`・pie 非 stacked の `segment`・radial の
        // `track`/`label` 等（`data-series` を持たない）は
        // `declared_combined` がそのままカテゴリの宣言値になる。
        let (category, series) = decompose_declared_hidden(false, false, false, true);
        assert!(category);
        assert!(!series);
    }
}
