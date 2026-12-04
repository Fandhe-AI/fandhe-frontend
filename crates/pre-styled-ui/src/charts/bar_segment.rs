//! BarSegment（構成比バー、100% 積み上げ、イシュー #849・親 Phase #845）。
//!
//! chakra-ui `charts/bar-segment.md` 相当を HTML（`<div>` ベース）で再構成する。[`super::data::ChartData`] の 1 系列を
//! 対象に、各カテゴリを 1 セグメントとして「系列合計に対する比率」で幅を割り当てた単一の横棒（100% 積み上げ）として描画する。新規 anatomy
//! `data-scope="bar-segment"` を本モジュールで定義する（[`crate::table`]/[`crate::charts::bar_list`] と同型の判断、
//! `fandhe-frontend-headless-ui` 側に対応する anatomy はない）。
//!
//! # 配色
//!
//! 各セグメントはカテゴリ index を [`super::series_color_var`] に渡して `chart-1`〜`chart-6` を循環させる（chakra-ui
//! BarSegment がアイテムごとに色を割り当てる挙動に対応。[`super::bar_chart`] が系列 index で循環させるのとは対象が異なる点に注意）。
//!
//! # 比率の伝搬（インライン custom property）
//!
//! セグメント幅は [`super::data::value_percent`]（合計に対する割合、0 合計は `0.0` を返す既存契約）を [`super::svg::fmt_coord`] で
//! 文字列化し、`style="--fandhe-bar-segment-percent: <n>%"` としてインライン伝搬する（[`super::bar_list`] の
//! `--fandhe-bar-list-percent` 方式と同型）。
//!
//! # fail-closed（`.claude/rules/security.md` A04 対応、[`super::bar_list`] との違い）
//!
//! - 対象系列が存在しない場合 [`ChartError::UnknownSeriesName`]。
//! - 系列中に負値が 1 件でもあれば [`ChartError::NegativeValue`]。
//! - **系列合計が 0 の場合は [`ChartError::ZeroTotal`] で構築を拒否する**（[`super::data::value_percent`] の「合計 0 → `0.0`
//!   を返す」契約に黙って乗ると、全セグメント幅 0% の空バーが「データなし」なのか「構成比が定義できない」なのか利用者が区別できない silent failure になる。
//!   [`super::bar_list`] の「値 0 → 幅 0」は個々の値と幅の対応関係が自明だが、本部品は「合計に対する比率」という関係性そのものが失われるため、両部品で挙動を意図的に
//!   変えている、モジュール doc に明記する実装判断）。
//!
//! # セキュリティ不変条件
//!
//! マークアップはすべてノード木 API 経由（`raw_html()` 不使用、REQ-1）。
//! 値の文字列化は [`super::svg::fmt_coord`] にのみ一元化する。インライン
//! `style` 属性値は固定テンプレートのみで構成する（[`super::bar_list`] と
//! 同型の不変条件）。
//!
//! # legend（`showPercent` 相当）
//!
//! `legend` は各セグメントの色マーカー・ラベル・比率テキストを静的出力する最小実装であり、#847 の汎用 Legend（軸/凡例横断部品）とは独立している（境界を明示する。将来的な統合は
//! #847 側の設計判断に委ねる）。
//!
//! # 本イシューのスコープ外
//!
//! - `examples/headless-pre-styled-ui` への追随は crates.io 公開後に別途。
//!
//! # 参考サイト基準への調整（イシュー #1592）
//!
//! 親 Phase #1588「Themes / Charts のスタイル調整」の子。参照 4 サイト（chakra-ui / Ark UI / Radix Primitives / Radix
//! Themes）に対応部品が存在しないため、評価軸は**内部整合のみ**（`--fandhe-*` トークン適用・ダーク時の可読性・系列色パレットの識別性・データラベルのコントラスト）に限定する
//! （[`crate::area_chart`] イシュー #1589 と同じ判断）。
//!
//! | 軸 | 結論 |
//! |---|---|
//! | サイズ | 非該当（size バリアントを持たない。参照軸なし） |
//! | バリアント / colorPalette | 非採用（参照軸なし。配色はカテゴリ index で `chart-1`〜`chart-6` 循環） |
//! | 色 | 是正 1 点（下記「`bar` の track 背景」）。他は全宣言がトークン経由で現状維持 |
//! | 状態 `data-*` | headless 由来の `data-*` は持たない。区切り線の
//!   要否は DOM 構造（`segment-divider` 子要素の有無）で表現するため、
//!   打ち消し用の専有 `data-*`（`data-fandhe-bar-segment-end`/
//!   `data-fandhe-bar-segment-empty`）は持たない（下記「是正した点」参照） |
//! | ダークモード | 現状維持（`chart-N`・`fg`・`fg-muted`・`bg-muted` はいずれも dark 値定義済み。凡例テキストのコントラストは light `fg-muted #4a4a4a`/`bg #ffffff` ≈ 8.9:1、dark `#cccccc`/`#111111` ≈ 11.8:1 で本文 4.5:1 を満たす） |
//! | フォーカス | 非該当（表示専用、フォーカス可能要素なし） |
//! | 余白・角丸・影 | 是正（生リテラルを `--fandhe-space-*`/`--fandhe-radius-*` スケールへ統一。影は不使用のまま） |
//! | hover / disabled / トランジション | 非採用（表示専用部品、状態遷移なし） |
//! | 内部整合（実欠陥） | 是正 3 点（下記） |
//!
//! ## 是正した点
//!
//! - **`bar` の track 背景**: `background: var(--fandhe-color-bg-muted)` を追加した。丸め
//!   剰余（[`super::data::value_percent`] の百分率丸め）で各セグメント幅の合計が 100% にわずかに満たない場合にページ背景が透けて見えるのを防ぎ、
//!   [`super::bar_list`]/`progress` の track 面（いずれも `bg-muted` 背景）と整合させる。
//! - **セグメント間の区切り線**: 隣接カテゴリの色境界を明確にするため、`segment` の子要素として `position: absolute` の `segment-divider`
//!   （`inset-block: 0`・`inset-inline-end: 0`・`width: 1px`・`background: var(--fandhe-color-bg)`）を条件付きで
//!   描画する（`segment()` 参照。通常フローに参加しない絶対配置要素のため、`segment` 自身の `width`〔合計に対する比率〕には一切影響しない）。
//!
//!   向きは `inset-inline-end`（論理方向プロパティ）とし、`direction: rtl` 継承時も物理辺が自動で入れ替わる（物理右辺固定の
//!   `box-shadow: inset -1px 0 0 ...` は RTL で打ち消し対象が逆転するため採らない）。区切り線を出さないのは値 0 の segment と「最後の可視（正値）
//!   segment」（右端〔RTL では左端〕が `bar` の `overflow: hidden` + `border-radius` で直線に切れ、残すと 1px の欠けに見える）で、後者は
//!   DOM 順の `:last-child`（値 0 の末尾カテゴリで対象が不可視要素に奪われる）ではなく `root()` が算出する index 基準で判定する。
//!
//!   区切り線を `border-inline-end` + `box-sizing: border-box` の境界線で表現しないのは、border-box の要素が自身の border 幅より
//!   外形幅を小さくできず、幅 0% の segment や 1px 未満の**極小な正値** segment （例: 100px 幅で 0.1%）も border ぶんの 1px に拡大されて後続
//!   segment を圧迫し、比率の真正性を崩すため（box model 自体の制約で、値の正負による属性の出し分けでは塞げない）。絶対配置の子要素なら `segment` の外形幅は常に
//!   `width` の指定値どおりになる。
//!
//!   `segment` は `overflow: hidden` とし、`segment-divider` の描画を `segment` 自身の実描画幅の内側へクリップする。1px 未満の極小な正値
//!   segment（例: 100px 幅で 0.1%＝0.1px 幅）では `inset-inline-end: 0` + 固定 `width: 1px` の区切り線が隣接領域へ約 0.9px 張り
//!   出して隣接カテゴリの色を上書きするため。区切り線を描画しない案ではなく、極小 segment では可視部分が縮むだけでカテゴリ色を侵食しない案を採る（`bar` 自身も同じ
//!   `overflow: hidden` パターンを用いる）。
//! - **凡例のマーカー寸法・間隔**: 同 crate の [`super::legend`] と数値を揃える。`legend-marker` は `0.75rem`、`legend-item` の
//!   `gap` は `var(--fandhe-space-2, 0.5rem)`（同一 crate 内の凡例表現で寸法が異なる不整合を避ける）。トークン置換箇所はすべて
//!   `Theme::empty()`/`css()` 単体利用（テーマ CSS 未注入）時のフォールバック値を付す（`switch.rs`/`splitter.rs`/`timeline.rs`
//!   等の先例と同型）。
//!
//! ## 意図的に合わせなかった点
//!
//! - chakra `barSize` 既定 `2.5rem` への追随はしない。値・ラベルをセグメント内に描画しない本部品では現行の細いバーで足り、`bar` の高さは
//!   `var(--fandhe-bar-segment-bar-height, 0.75rem)` で利用者が上書き可能にするに留める（[`super::bar_list`]/`progress`
//!   の `--fandhe-bar-list-track-height`/`--fandhe-progress-track-height` 先例と同型）。
//! - 極小セグメントの最小幅は設けない（比率の真正性を崩さないため。[`super::bar_list`] イシュー #1591 と同じ判断）。
//! - `segment` へ `border-radius: inherit` は付けない。[`super::bar_list`] と異なりセグメントは隙間なく隣接充填するため、付けると内側の境界が
//!   丸まり隙間状に見えてしまう（`bar` の `overflow: hidden` で外側の端は既に丸く切れている）。
//! - `bar` の角丸段（`radius-sm`）は維持する（[`super::bar_list`] イシュー
//!   #1591 が「bar-segment と揃えるため radius-sm 維持」とした判断を
//!   踏襲し、本部品側から変えない）。
//! - chakra の `Value`/`Label`（セグメント直上直下の描画）・`Reference`・`Tooltip` に相当する anatomy 追加は行わない（`data-part`
//!   契約の拡張は本イシューの内部整合スコープ外）。

use super::data::{self, ChartData};
use super::svg::fmt_coord;
use super::{series_color_var, ChartError};
use crate::css::decl;
use crate::recipe::SlotRecipe;
use fandhe_frontend_headless_ui::fandhe_frontend_core::{text, Node};
use fandhe_frontend_headless_ui::{anatomy, Anatomy};

/// `data-scope="bar-segment"` を固定した anatomy。
const ANATOMY: Anatomy = anatomy("bar-segment");

/// [`SlotRecipe::new`] に渡す slot 一覧。
const SLOTS: &[&str] = &[
    "root",
    "bar",
    "segment",
    "segment-divider",
    "legend",
    "legend-item",
    "legend-marker",
    "legend-label",
    "legend-value",
];

/// この BarSegment の既定 CSS を組み立てる（内部ヘルパ、[`css`] のみが呼ぶ）。
fn recipe() -> SlotRecipe {
    SlotRecipe::new("bar-segment", SLOTS)
        .base(
            "root",
            vec![
                decl("display", "flex"),
                decl("flex-direction", "column"),
                // イシュー #1592: 生リテラル 0.75rem を `--fandhe-space-3`
                // （等価値）へ統一。
                decl("gap", "var(--fandhe-space-3, 0.75rem)"),
                decl("width", "100%"),
            ],
        )
        .base(
            "bar",
            vec![
                decl("display", "flex"),
                decl("width", "100%"),
                // イシュー #1592: 呼び出し側からの高さ上書きを可能にする
                // （[`super::bar_list`] の
                // `--fandhe-bar-list-track-height`/progress の
                // `--fandhe-progress-track-height` と同型。フォールバックは
                // 従来の生リテラル値を維持）。
                decl("height", "var(--fandhe-bar-segment-bar-height, 0.75rem)"),
                decl("border-radius", "var(--fandhe-radius-sm)"),
                // イシュー #1592: track 背景を追加。百分率丸め
                // （[`super::data::value_percent`]）でセグメント幅の合計が
                // 100% にわずかに満たない場合にページ背景が透けて見えるのを
                // 防ぐ（[`super::bar_list`]/progress の track 面と同じ役割）。
                decl("background", "var(--fandhe-color-bg-muted)"),
                decl("overflow", "hidden"),
            ],
        )
        .base(
            "segment",
            vec![
                decl("height", "100%"),
                decl("width", "var(--fandhe-bar-segment-percent, 0%)"),
                // 区切り線はレイアウト幅を消費する境界線（`border-inline-end` +
                // `box-sizing: border-box`）ではなく、`position: absolute` で
                // フローから外した子要素 [`segment-divider`] で描画する。
                // border-box の境界線では 1px 未満の極小な正値 segment
                // （例: 100px 幅で 0.1%）も border ぶんの 1px へ拡大され、後続
                // segment を圧迫して比率の真正性を崩す。絶対配置要素は幅計算に
                // 参加しないため、`segment` の外形幅は `width`（合計に対する比率）
                // のままになる。基準点を持つため `position: relative` を付ける。
                decl("position", "relative"),
                // `segment-divider` は `inset-inline-end: 0` + 固定 `width: 1px` の
                // ため、1px 未満の極小な正値 segment（例: 100px バー中 0.1%＝
                // 0.1px 幅）では隣接領域へ最大 0.9px 張り出し、隣接カテゴリの色を
                // 上書きする。`overflow: hidden` で描画を `segment` 自身の実描画幅の
                // 内側へクリップする（極小 segment では区切り線の可視部分が縮むだけ）。
                decl("overflow", "hidden"),
            ],
        )
        .base(
            "segment-divider",
            vec![
                // `inset-inline-end`（論理方向プロパティ）で `direction: rtl`
                // 継承時も物理辺を自動反転させる。`position: absolute` の
                // ため `segment` の外形幅には一切影響しない（極小 segment でも
                // 幅を拡大しない）。
                decl("position", "absolute"),
                decl("inset-block", "0"),
                decl("inset-inline-end", "0"),
                decl("width", "1px"),
                decl("background", "var(--fandhe-color-bg)"),
                decl("pointer-events", "none"),
            ],
        )
        .base(
            "legend",
            vec![
                decl("display", "flex"),
                decl("flex-wrap", "wrap"),
                // 余白スケール `--fandhe-space-3`/`--fandhe-space-4`
                // （0.75rem/1rem と等価）。
                decl(
                    "gap",
                    "var(--fandhe-space-3, 0.75rem) var(--fandhe-space-4, 1rem)",
                ),
            ],
        )
        .base(
            "legend-item",
            vec![
                decl("display", "inline-flex"),
                decl("align-items", "center"),
                // 0.375rem → `--fandhe-space-2`（0.5rem）。同 crate の
                // [`super::legend`] の `item` gap と揃える（値変更を伴う是正、
                // rustdoc「是正した点」参照）。
                decl("gap", "var(--fandhe-space-2, 0.5rem)"),
                decl("font-size", "var(--fandhe-font-font-size-sm)"),
            ],
        )
        .base(
            "legend-marker",
            vec![
                // イシュー #1592: 0.625rem → 0.75rem。同 crate の
                // [`super::legend`] の `marker` と同寸に揃える（寸法は
                // 余白/角丸/影のトークン区分外のため生リテラルのまま）。
                decl("width", "0.75rem"),
                decl("height", "0.75rem"),
                decl("border-radius", "var(--fandhe-radius-full, 9999px)"),
                decl("flex-shrink", "0"),
            ],
        )
        .base(
            "legend-label",
            vec![decl("color", "var(--fandhe-color-fg)")],
        )
        .base(
            "legend-value",
            vec![
                decl("color", "var(--fandhe-color-fg-muted)"),
                decl("font-variant-numeric", "tabular-nums"),
            ],
        )
}

/// この BarSegment が生成する静的 CSS 全量を返す（決定的）。
#[must_use]
pub fn css() -> String {
    recipe().css()
}

/// BarSegment 本体（`bar` + `legend`）を組み立てる。
///
/// `data` から `series_name` の系列を取り出し、[`ChartData::categories`] の
/// 順にセグメントを描画する。
///
/// # Errors
///
/// - `series_name` に一致する系列がない場合 [`ChartError::UnknownSeriesName`]
/// - 系列中に負値が含まれる場合 [`ChartError::NegativeValue`]
/// - 系列合計が 0 の場合 [`ChartError::ZeroTotal`]（モジュール doc
///   「fail-closed」節参照）
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::render;
/// use fandhe_frontend_pre_styled_ui::charts::bar_segment::root;
/// use fandhe_frontend_pre_styled_ui::charts::data::{ChartData, Series};
///
/// let data = ChartData::new(
///     vec!["a".to_string(), "b".to_string()],
///     vec![Series::new("visits", vec![25.0, 75.0])],
/// )
/// .unwrap();
/// let node = root(&data, "visits").unwrap();
/// assert!(render(&node).contains(r#"data-scope="bar-segment" data-part="root""#));
/// ```
pub fn root(data: &ChartData, series_name: &str) -> Result<Node, ChartError> {
    let series = data
        .series()
        .iter()
        .find(|s| s.name == series_name)
        .ok_or(ChartError::UnknownSeriesName)?;

    if series.values.iter().any(|&v| v < 0.0) {
        return Err(ChartError::NegativeValue);
    }
    if data::total(series) == 0.0 {
        return Err(ChartError::ZeroTotal);
    }

    let categories = data.categories();
    // 「最後の可視（正値）
    // segment」を DOM 順（`:last-child`）ではなく値そのものから求める。
    // `series.values.iter().any(|&v| v < 0.0)` を上で既に拒否しているが、
    // `data::total(series) == 0.0` は非有限値（NaN 等）が混在すると
    // `false` を返し得るため正値の存在を無条件には保証しない
    // （`.claude/rules/coding-rust.md` 「ライブラリコードでの `unwrap()`/
    // `expect()`/`panic!` を避ける」に従い `expect()` は使わず、
    // `rposition` が `None` を返す経路を [`ChartError::ZeroTotal`] で
    // fail-closed に扱う。正値寄与が 1 件も無い＝比率が定義できないという
    // 意味論はモジュール doc「fail-closed」節の `ZeroTotal` 契約と一致する）。
    let Some(_last_positive_idx) = series.values.iter().rposition(|&v| v > 0.0) else {
        return Err(ChartError::ZeroTotal);
    };
    // 上の `_last_positive_idx`（生の値が正である最後の index）を divider
    // 抑制の基準にすると、`value_percent` を [`fmt_coord`] で 2 桁丸め
    // した結果が `"0%"`（総和に対する寄与が極小な末尾セグメント）に
    // なるケースで、実際に `bar` の右端・丸角を占める直前の可視
    // segment へ誤って `segment-divider` が付き 1px の背景色の欠けが
    // 見える。「最後の可視 segment」は生の値ではなく、実際にレンダリング
    // される幅文字列（`fmt_coord(value_percent(..))`）が `"0"` でないかで
    // 判定する（レイアウト上の可視幅こそが `bar` の丸角と重なるかどうかを
    // 決めるため）。全 segment の丸め後幅が `"0"` になる病的ケース（総和は
    // 非 0 だが個々の比率が丸め精度未満、カテゴリ数が極端に多い場合等）は
    // `rposition` が `None` を返すが、この場合はどの segment も視覚上
    // `bar` の右端を占めないため、一致し得ない番兵値（`usize::MAX`）へ
    // フォールバックし `is_last_visible` を常に `false` にする（安全側。
    // 余分な divider が付くだけで欠けは生じない、無害なフォールバック）。
    let last_visible_idx = series
        .values
        .iter()
        .rposition(|&v| fmt_coord(data::value_percent(series, v)) != "0")
        .unwrap_or(usize::MAX);
    let segments: Vec<Node> = categories
        .iter()
        .zip(series.values.iter())
        .enumerate()
        .map(|(idx, (_category, &value))| segment(idx, value, series, idx == last_visible_idx))
        .collect();
    let bar = ANATOMY.part("bar", "div", vec![], segments);

    let legend = legend(categories, series);

    Ok(ANATOMY.part("root", "div", vec![], vec![bar, legend]))
}

/// 1 セグメント（`segment`）を組み立てる（内部ヘルパ）。
///
/// `background` はベアな HTML 属性としては存在しないため（ブラウザは無視し
/// `<div>` は無色描画のままになる）、legend マーカー
/// （[`legend`] 内）と同様に `style` 属性値の一部として埋め込む。
fn segment(idx: usize, value: f64, series: &data::Series, is_last_visible: bool) -> Node {
    let percent = data::value_percent(series, value);
    let color = series_color_var(idx);
    let style = format!(
        "--fandhe-bar-segment-percent: {}%; background: {color}",
        fmt_coord(percent)
    );
    // 区切り線を
    // `segment` 自身の border ではなく、フローに参加しない
    // `position: absolute` の子要素 [`segment-divider`]（`recipe()`
    // 参照）で表現する。値が正でも 0 でも `segment` の外形幅は常に
    // `width`（合計に対する比率）のみで決まり、区切り線の有無に左右
    // されない。区切り線が要らないケース（値 0＝隣接カテゴリとの境界を
    // 引く意味がない・最後の可視〔正値〕segment＝`bar` の丸角と重なって
    // 1px の欠けに見える、モジュール doc「セグメント間の区切り線」節参照）
    // では子要素自体を生成しない。
    let children = if value > 0.0 && !is_last_visible {
        vec![ANATOMY.part(
            "segment-divider",
            "span",
            vec![("aria-hidden", "true")],
            vec![],
        )]
    } else {
        vec![]
    };
    ANATOMY.part("segment", "div", vec![("style", style.as_str())], children)
}

/// 凡例（[`legend`] モジュール doc 参照）を組み立てる（内部ヘルパ）。
fn legend(categories: &[String], series: &data::Series) -> Node {
    let items: Vec<Node> = categories
        .iter()
        .zip(series.values.iter())
        .enumerate()
        .map(|(idx, (category, &value))| {
            let percent = data::value_percent(series, value);
            let color = series_color_var(idx);
            let marker_style = format!("background: {color}");
            ANATOMY.part(
                "legend-item",
                "span",
                vec![],
                vec![
                    ANATOMY.part(
                        "legend-marker",
                        "span",
                        vec![("style", marker_style.as_str())],
                        vec![],
                    ),
                    ANATOMY.part(
                        "legend-label",
                        "span",
                        vec![],
                        vec![text(category.to_string())],
                    ),
                    ANATOMY.part(
                        "legend-value",
                        "span",
                        vec![],
                        vec![text(format!("{}%", fmt_coord(percent)))],
                    ),
                ],
            )
        })
        .collect();
    ANATOMY.part("legend", "div", vec![], items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::charts::data::Series;
    use fandhe_frontend_core::render;

    fn sample() -> ChartData {
        ChartData::new(
            vec!["a".to_string(), "b".to_string()],
            vec![Series::new("visits", vec![25.0, 75.0])],
        )
        .unwrap()
    }

    #[test]
    fn root_unknown_series_is_error() {
        assert_eq!(
            root(&sample(), "missing").unwrap_err(),
            ChartError::UnknownSeriesName
        );
    }

    #[test]
    fn root_rejects_negative_values() {
        let data =
            ChartData::new(vec!["a".to_string()], vec![Series::new("s", vec![-1.0])]).unwrap();
        assert_eq!(root(&data, "s").unwrap_err(), ChartError::NegativeValue);
    }

    #[test]
    fn root_omits_divider_on_last_positive_segment_when_tail_is_zero() {
        // 末尾カテゴリが 0 値（`[100, 0]`）のとき、区切り線
        // （`segment-divider` 子要素）は DOM 上の最終 segment（不可視・
        // 幅 0%、2 番目）ではなく、実際にバー右端を占める最後の正値
        // segment（1 番目、index 0）を基準に「出さない」判定が行われる
        // （＝どちらの segment にも `segment-divider` は現れない）。
        let data = ChartData::new(
            vec!["a".to_string(), "b".to_string()],
            vec![Series::new("s", vec![100.0, 0.0])],
        )
        .unwrap();
        let html = render(&root(&data, "s").unwrap());
        assert_eq!(html.matches("data-part=\"segment-divider\"").count(), 0);
        // segment 単位の div を分割し、いずれの segment にも divider 子要素
        // が含まれないことを直接確認する。
        let segment_divs: Vec<&str> = html
            .split("<div data-scope=\"bar-segment\" data-part=\"segment\"")
            .skip(1)
            .collect();
        assert_eq!(segment_divs.len(), 2, "html: {html}");
        assert!(
            segment_divs[0].contains("--fandhe-bar-segment-percent: 100%")
                && !segment_divs[0].contains("segment-divider"),
            "segment[0]: {}",
            segment_divs[0]
        );
        assert!(
            segment_divs[1].contains("--fandhe-bar-segment-percent: 0%")
                && !segment_divs[1].contains("segment-divider"),
            "segment[1]: {}",
            segment_divs[1]
        );
    }

    #[test]
    fn root_omits_divider_on_zero_value_segments_regardless_of_position() {
        // 先頭・中間に 0 値カテゴリが
        // あるとき、それぞれの segment には区切り線（`segment-divider`
        // 子要素）が生成されない（値 0 の segment は隣接カテゴリとの境界を
        // 引く意味がないため）。末尾の最後の正値 segment にも同様に
        // divider は生成されない（`bar` の丸角との重なりを避けるため）。
        let data = ChartData::new(
            vec!["a".to_string(), "b".to_string(), "c".to_string()],
            vec![Series::new("s", vec![0.0, 0.0, 100.0])],
        )
        .unwrap();
        let html = render(&root(&data, "s").unwrap());
        let segment_divs: Vec<&str> = html
            .split("<div data-scope=\"bar-segment\" data-part=\"segment\"")
            .skip(1)
            .collect();
        assert_eq!(segment_divs.len(), 3, "html: {html}");
        // 先頭（index 0、0%）: divider なし。
        assert!(
            segment_divs[0].contains("--fandhe-bar-segment-percent: 0%")
                && !segment_divs[0].contains("segment-divider"),
            "segment[0]: {}",
            segment_divs[0]
        );
        // 中間（index 1、0%）: 同様に divider なし。
        assert!(
            segment_divs[1].contains("--fandhe-bar-segment-percent: 0%")
                && !segment_divs[1].contains("segment-divider"),
            "segment[1]: {}",
            segment_divs[1]
        );
        // 末尾（index 2、100%、最後の正値）: divider なし。
        assert!(
            segment_divs[2].contains("--fandhe-bar-segment-percent: 100%")
                && !segment_divs[2].contains("segment-divider"),
            "segment[2]: {}",
            segment_divs[2]
        );
        assert_eq!(html.matches("data-part=\"segment-divider\"").count(), 0);
    }

    #[test]
    fn root_renders_divider_between_non_final_positive_segments() {
        // 極小な正値 segment（100 分の 1 未満に丸められる値）
        // を含む複数正値カテゴリでは、最後の正値以外の各 segment に
        // `segment-divider` 子要素が 1 件ずつ生成される。区切り線は
        // `position: absolute` の子要素でありレイアウト幅を消費しない
        // ため、極小 segment でも `width`（比率）を拡大しない
        // （`recipe()` の `segment-divider` base 規則参照）。
        let data = ChartData::new(
            vec!["a".to_string(), "b".to_string(), "c".to_string()],
            vec![Series::new("s", vec![0.1, 0.1, 99.8])],
        )
        .unwrap();
        let html = render(&root(&data, "s").unwrap());
        // 最後の正値（index 2）を除く 2 件（index 0, 1）に divider が付く。
        assert_eq!(html.matches("data-part=\"segment-divider\"").count(), 2);
        let segment_divs: Vec<&str> = html
            .split("<div data-scope=\"bar-segment\" data-part=\"segment\"")
            .skip(1)
            .collect();
        assert_eq!(segment_divs.len(), 3, "html: {html}");
        assert!(
            segment_divs[0].contains("segment-divider"),
            "{}",
            segment_divs[0]
        );
        assert!(
            segment_divs[1].contains("segment-divider"),
            "{}",
            segment_divs[1]
        );
        assert!(
            !segment_divs[2].contains("segment-divider"),
            "{}",
            segment_divs[2]
        );
    }

    #[test]
    fn root_omits_divider_on_visible_segment_before_tiny_positive_tail() {
        // 末尾カテゴリが「生の値としては正だが `value_percent` を `fmt_coord` で 2 桁
        // 丸めた結果が `0%` になる極小値」（`[99.9999, 0.0001]`）のとき、
        // 直前（index 0、実質 100% 幅で `bar` の右端・丸角を占める）の
        // segment には divider が付かない。生の値が正である最後の
        // index を基準に判定すると index 1（`0.0001 > 0.0`）が
        // 「最後の正値」扱いになり、index 0 が誤って divider 付きになる
        // （`bar` の丸角に 1px の背景色の欠けが生じる）バグの再発防止。
        let data = ChartData::new(
            vec!["a".to_string(), "b".to_string()],
            vec![Series::new("s", vec![99.9999, 0.0001])],
        )
        .unwrap();
        let html = render(&root(&data, "s").unwrap());
        let segment_divs: Vec<&str> = html
            .split("<div data-scope=\"bar-segment\" data-part=\"segment\"")
            .skip(1)
            .collect();
        assert_eq!(segment_divs.len(), 2, "html: {html}");
        // index 0: 実質 100% 幅（`bar` の右端）を占める最後の可視 segment
        // であり divider は付かない。
        assert!(
            !segment_divs[0].contains("segment-divider"),
            "segment[0]: {}",
            segment_divs[0]
        );
        // index 1: 幅 0% に丸められる（生の値は正だが不可視）ため、
        // divider が付いても付かなくても画面上の見え方に影響しないが、
        // 現行実装は「値が正である限り divider 子要素を生成する」規約
        // （`segment()` の `value > 0.0 && !is_last_visible` 条件）を保つ。
        assert!(
            segment_divs[1].contains("segment-divider"),
            "segment[1]: {}",
            segment_divs[1]
        );
    }

    #[test]
    fn root_rejects_zero_total() {
        let data = ChartData::new(
            vec!["a".to_string(), "b".to_string()],
            vec![Series::new("z", vec![0.0, 0.0])],
        )
        .unwrap();
        assert_eq!(root(&data, "z").unwrap_err(), ChartError::ZeroTotal);
    }

    #[test]
    fn root_computes_percent_relative_to_total() {
        let html = render(&root(&sample(), "visits").unwrap());
        assert!(html.contains("--fandhe-bar-segment-percent: 25%"));
        assert!(html.contains("--fandhe-bar-segment-percent: 75%"));
    }

    #[test]
    fn root_rounds_and_sums_to_100_for_thirds() {
        let data = ChartData::new(
            vec!["a".to_string(), "b".to_string(), "c".to_string()],
            vec![Series::new("s", vec![1.0, 1.0, 1.0])],
        )
        .unwrap();
        let html = render(&root(&data, "s").unwrap());
        // 33.333...% は fmt_coord の丸め規則（{:.2} → 末尾ゼロ除去）で 33.33%。
        // 3 カテゴリそれぞれについて segment の custom property・legend の
        // 比率テキストの計 2 箇所ずつ出現する（合計 6 箇所）。
        assert_eq!(html.matches("33.33%").count(), 6);
        assert_eq!(
            html.matches("--fandhe-bar-segment-percent: 33.33%").count(),
            3
        );
        assert_eq!(html.matches(">33.33%<").count(), 3);
    }

    #[test]
    fn legend_lists_all_categories_with_percent() {
        let html = render(&root(&sample(), "visits").unwrap());
        assert!(html.contains(r#"data-part="legend""#));
        assert!(html.contains(r#"data-part="legend-item""#));
        assert!(html.contains(">a<"));
        assert!(html.contains(">25%<"));
        assert!(html.contains(">b<"));
        assert!(html.contains(">75%<"));
    }

    #[test]
    fn segment_color_is_set_via_style_not_bare_attribute() {
        // 'background' がベア HTML 属性のままだと
        // ブラウザは CSS として扱わず無色描画になる。style 属性値の一部
        // として埋め込まれていることを確認する（bare な `background="..."`
        // 属性は存在しないことも合わせて検証する）。
        let html = render(&root(&sample(), "visits").unwrap());
        assert!(html.contains(
            "style=\"--fandhe-bar-segment-percent: 25%; background: var(--fandhe-color-chart-1)\""
        ));
        assert!(!html.contains(" background=\"var(--fandhe-color-chart-1)\""));
    }

    #[test]
    fn categories_cycle_through_six_color_slots() {
        let data = ChartData::new(
            vec![
                "a".to_string(),
                "b".to_string(),
                "c".to_string(),
                "d".to_string(),
                "e".to_string(),
                "f".to_string(),
                "g".to_string(),
            ],
            vec![Series::new("s", vec![1.0; 7])],
        )
        .unwrap();
        let html = render(&root(&data, "s").unwrap());
        assert!(html.contains("chart-1"));
        assert!(html.contains("chart-6"));
    }

    #[test]
    fn root_is_deterministic() {
        let a = render(&root(&sample(), "visits").unwrap());
        let b = render(&root(&sample(), "visits").unwrap());
        assert_eq!(a, b);
    }

    #[test]
    fn category_labels_are_escaped() {
        let data = ChartData::new(
            vec!["<script>alert(1)</script>".to_string()],
            vec![Series::new("s", vec![1.0])],
        )
        .unwrap();
        let html = render(&root(&data, "s").unwrap());
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;"));
    }

    #[test]
    fn css_is_deterministic_and_has_no_breakout_sequences() {
        let a = css();
        let b = css();
        assert_eq!(a, b);
        assert!(!a.contains('<'));
        assert!(a.contains(r#"[data-scope="bar-segment"]"#));
        // 是正した宣言が実際に出力されていることを固定する。
        assert!(a.contains("var(--fandhe-space-3, 0.75rem)"));
        assert!(a.contains("var(--fandhe-bar-segment-bar-height, 0.75rem)"));
        assert!(a.contains("var(--fandhe-color-bg-muted)"));
        // 区切り線を `segment` 自身の border ではなく、フローに参加しない
        // 絶対配置の `segment-divider` slot で表現していることを固定する
        // （border-inline-end 方式は極小な正値 segment で box-sizing:
        // border-box の最小幅制約に抵触するため採らない）。
        assert!(a.contains(r#"[data-scope="bar-segment"][data-part="segment"] {"#));
        assert!(a.contains("position: relative;"));
        assert!(a.contains(r#"[data-scope="bar-segment"][data-part="segment-divider"] {"#));
        assert!(a.contains("position: absolute;"));
        assert!(a.contains("inset-block: 0;"));
        assert!(a.contains("inset-inline-end: 0;"));
        assert!(!a.contains("border-inline-end"));
        assert!(!a.contains("data-fandhe-bar-segment"));
        assert!(a.contains("var(--fandhe-radius-full, 9999px)"));
        assert!(a.contains("var(--fandhe-space-2, 0.5rem)"));
    }
}
