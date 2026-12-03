//! styled Accordion。`fandhe_frontend_headless_ui::accordion` の 5 anatomy パーツと状態機械
//! [`fandhe_frontend_headless_ui::accordion::Accordion`] を再エクスポートし、[`stylesheet`] で既定 CSS を提供する。
//!
//! # 選択的 re-export
//!
//! `size` variant クラス付与の styled [`root`] が headless の `root` と衝突するため `pub use ...::*` は使わず、
//! [`item`]/[`item_trigger`]/[`item_indicator`]/[`item_content`]/[`Accordion`]/[`MultiAccordion`] 等だけを出す。
//! 状態機械は root への inherent メソッドを持たないため再エクスポートを続ける。未スタイルの `root` は直接 import する。
//!
//! # スタイル
//!
//! - `recipe` に `data-state`・`:focus-visible`・hover・disabled・transition を登録し、`item-indicator` は
//!   `transform` が効くよう base に `display: inline-block`。`size`（[`Size`]）は root の
//!   `--fandhe-accordion-trigger-padding`/`-content-padding` で切り替え、`var()` は Md 相当を持つ。
//! - `item-content` は `@starting-style` と `--fandhe-content-height` で高さトランジション（JS 無効時は `hidden`
//!   で即時切替、`docs/design/collapsible-height-animation.md`）。`color-palette` 軸は持たない。
//! - 意図的に非採用（`docs/policy/intentional-non-adoption.md`）: variant 軸の新設（既定は chakra `enclosed`
//!   相当の外枠 + 角丸で、コンテナ枠なしの `plain` は採らない）、open 時のトリガー文字色の固定（shadcn は
//!   chevron 回転のみで色不変だが、当部品は interaction visual language に従い強調する）。

use crate::class_attr::drop_class_attr;
use crate::css::decl;
use crate::recipe::{
    disabled_declarations, focus_ring_declarations, hover_bg_muted, hover_surface_declarations,
    transition_declarations, FocusRingColor, FocusRingOffset, MotionDuration, Size, SlotRecipe,
    StateCondition, VariantValue,
};

// headless 自由関数 `root` はあえて再エクスポートしない（本モジュール冒頭の
// rustdoc「選択的 re-export」節参照）。未スタイル・variant クラス非付与の
// 実体が必要な呼び出し側は `fandhe_frontend_headless_ui::accordion` を
// 直接 import する。
// `AccordionProps`（イシュー #1636、orientation/disabled）は `item`/
// `item_trigger`/`item_indicator`/`item_content` の全パーツ関数と本モジュール
// の styled `root` が引数に取るため、`item`/`Accordion` 等と同じく明示
// 再エクスポートする（呼び出し側が `fandhe-frontend-pre-styled-ui` のみへの
// 依存で完結できることを保証する、イシュー #685 と同じ判断）。
pub use fandhe_frontend_headless_ui::accordion::{
    item, item_content, item_indicator, item_trigger, Accordion, AccordionProps, MultiAccordion,
};
use fandhe_frontend_headless_ui::fandhe_frontend_core::Node;
// `item`/`item_trigger`/`item_indicator`/`item_content` の `state` 引数・
// `Accordion::item_state` 戻り値・`Accordion`/`MultiAccordion` の
// `Component::Action`（dispatch 対象）はいずれも `state` モジュール由来で
// 上記選択的再エクスポートでは到達しない。呼び出し側が
// `fandhe-frontend-pre-styled-ui` のみに依存して呼び出せることを保証するための
// 明示再エクスポート（イシュー #685）。
pub use fandhe_frontend_headless_ui::state::{MultiSelectAction, OpenState, SingleSelectAction};

/// headless `accordion` anatomy の `data-part` 一覧（`crates/headless-ui/src/accordion.rs`
/// の `ANATOMY.part(...)` 呼び出しと同期させる契約）。
const SLOTS: &[&str] = &[
    "root",
    "item",
    "item-trigger",
    "item-indicator",
    "item-content",
];

/// この styled Accordion の既定 CSS を組み立てる（内部ヘルパ、[`stylesheet`] のみが呼ぶ）。
fn recipe() -> SlotRecipe {
    SlotRecipe::new("accordion", SLOTS)
        .base(
            "root",
            vec![
                decl("border", "1px solid var(--fandhe-color-border)"),
                // イシュー #1515: 生値 `0.5rem` からトークン参照へ（値は不変、
                // `docs/design/pre-styled-ui-scale-tokens.md` §5.3 の写像表
                // どおり `radius-lg`）。
                decl("border-radius", "var(--fandhe-radius-lg)"),
                decl("overflow", "hidden"),
            ],
        )
        .base(
            "item",
            vec![decl(
                "border-bottom",
                "1px solid var(--fandhe-color-border-muted)",
            )],
        )
        // イシュー #1515: 最終 item は `root` の外枠 border と `item` の
        // `border-bottom` が重なり二重罫線に見えるため打ち消す
        // （`steps.rs` の `LastChild` 先例と同型。同一 slot への状態規則は
        // 登録順の後勝ちで上書きされる契約のため base より後に置く）。
        .state(
            "item",
            StateCondition::LastChild,
            vec![decl("border-bottom", "0")],
        )
        .base(
            "item-trigger",
            vec![
                decl("display", "flex"),
                // イシュー #1515: 参照 3 サイト（chakra-ui / Radix Primitives
                // / ark-ui）共通のラベル左・シェブロン右配置。
                decl("align-items", "center"),
                decl("justify-content", "space-between"),
                decl("gap", "var(--fandhe-space-2)"),
                decl("width", "100%"),
                decl(
                    "padding",
                    "var(--fandhe-accordion-trigger-padding, var(--fandhe-space-4))",
                ),
                decl("background", "var(--fandhe-color-bg)"),
                decl("color", "var(--fandhe-color-fg)"),
                // イシュー #1515: 見出し級のタイポ（参照 3 サイト共通）。
                decl("font-weight", "var(--fandhe-font-font-weight-medium)"),
                decl("cursor", "pointer"),
                decl("border", "0"),
                decl("text-align", "left"),
                // イシュー #1515: hover 面色（off 面 1 色のみのため
                // `hover_bg_muted()` を base 直置きにする。variant 軸を
                // 持たない部品のため `crate::toggle` のような on/off 面差し
                // 替えは不要、`crate::recipe` 冒頭 doc「hover」節参照）。
                hover_bg_muted(),
            ],
        )
        .base(
            "item-trigger",
            transition_declarations("background, color", MotionDuration::Fast),
        )
        .base(
            "item-indicator",
            vec![
                decl("display", "inline-block"),
                decl("color", "var(--fandhe-color-fg-muted)"),
            ],
        )
        .base(
            "item-indicator",
            transition_declarations("transform", MotionDuration::Normal),
        )
        .base(
            "item-content",
            vec![
                decl(
                    "padding",
                    "var(--fandhe-accordion-content-padding, var(--fandhe-space-4))",
                ),
                decl("color", "var(--fandhe-color-fg)"),
            ],
        )
        // イシュー #551 受け入れ条件: 開いている項目の trigger/indicator を強調する。
        .state(
            "item-trigger",
            StateCondition::AttrEq("data-state", "open"),
            vec![decl("color", "var(--fandhe-color-accent)")],
        )
        .state(
            "item-indicator",
            StateCondition::AttrEq("data-state", "open"),
            vec![decl("transform", "rotate(180deg)")],
        )
        // イシュー #1515: hover の実適用は 1 本のみ（`--fandhe-hover-bg` の
        // 間接参照経由。`Hover` は `:not([data-disabled])` 込みで
        // `@media (hover: hover)` へ集約出力される既存機構、`crate::toggle`
        // と同型のパターン）。
        .state(
            "item-trigger",
            StateCondition::Hover,
            hover_surface_declarations(),
        )
        // headless 層（`crates/headless-ui/src/accordion.rs`）が
        // `item`/`item-trigger` へ出力する `data-disabled` を CSS 側で消費する。
        .state(
            "item-trigger",
            StateCondition::Attr("data-disabled"),
            disabled_declarations(),
        )
        // イシュー #643 → #1515: キーボード操作時のみのフォーカスリング。
        // 直書き 2 宣言を Phase 0（#1424）の canonical ヘルパへ置換する。
        // `Token`: accordion は palette 軸を持たない部品
        // （`docs/api/pre-styled-ui-api.md` §4d）。`Inset`: `root` が
        // `overflow: hidden` を持ち、外側リング（`Outside`）は root 境界で
        // 切れるため（`FocusRingOffset::Inset` の rustdoc が明記する想定
        // ユースケース。docs-site ローカルビルドで視覚確認済み）。
        .state(
            "item-trigger",
            StateCondition::FocusVisible,
            focus_ring_declarations(FocusRingColor::Token, FocusRingOffset::Inset),
        )
        // 高さトランジション（イシュー #2192、案 C）。base 2 個目ブロック・
        // `[hidden]` state・`@starting-style` を一括登録する。
        .content_height_transition("item-content", MotionDuration::Normal)
        // イシュー #729: `size` variant（root スコープの CSS custom property。
        // Md はフォールバック値と同一の現行外観を維持する）。
        // イシュー #1681: Xs/Xl は Sm→Md→Lg の `space-3`/`4`/`5` の等差進行を
        // 両端へ 1 段ずつ外挿した `space-2`/`space-6`。
        .variant(
            Size::Xs,
            "root",
            vec![
                decl(
                    "--fandhe-accordion-trigger-padding",
                    "var(--fandhe-space-2)",
                ),
                decl(
                    "--fandhe-accordion-content-padding",
                    "var(--fandhe-space-2)",
                ),
            ],
        )
        .variant(
            Size::Sm,
            "root",
            vec![
                decl(
                    "--fandhe-accordion-trigger-padding",
                    "var(--fandhe-space-3)",
                ),
                decl(
                    "--fandhe-accordion-content-padding",
                    "var(--fandhe-space-3)",
                ),
            ],
        )
        .variant(
            Size::Md,
            "root",
            vec![
                decl(
                    "--fandhe-accordion-trigger-padding",
                    "var(--fandhe-space-4)",
                ),
                decl(
                    "--fandhe-accordion-content-padding",
                    "var(--fandhe-space-4)",
                ),
            ],
        )
        .variant(
            Size::Lg,
            "root",
            vec![
                decl(
                    "--fandhe-accordion-trigger-padding",
                    "var(--fandhe-space-5)",
                ),
                decl(
                    "--fandhe-accordion-content-padding",
                    "var(--fandhe-space-5)",
                ),
            ],
        )
        .variant(
            Size::Xl,
            "root",
            vec![
                decl(
                    "--fandhe-accordion-trigger-padding",
                    "var(--fandhe-space-6)",
                ),
                decl(
                    "--fandhe-accordion-content-padding",
                    "var(--fandhe-space-6)",
                ),
            ],
        )
        .default_variant(Size::Md)
}

/// この styled Accordion が生成する静的 CSS 全量を返す（決定的。[`crate::dialog::stylesheet`]
/// と同じ契約: 同一プロセス内の複数回呼び出しは常にバイト単位で同一の文字列を返す）。
#[must_use]
pub fn stylesheet() -> String {
    recipe().css()
}

/// styled root パーツを組み立てる。`size` に応じたクラスを付与する唯一の
/// パーツ（`drop_class_attr` により呼び出し側の `class` は除去してから
/// 合成する）。実体は [`fandhe_frontend_headless_ui::accordion::root`] へ
/// 委譲する。`props`（[`AccordionProps`]、イシュー #1636）は
/// `data-orientation`/実効 disabled として全パーツへ伝わる（本 styled
/// `root` は CSS レシピを変更せず、headless 側へそのまま透過する）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::render;
/// use fandhe_frontend_pre_styled_ui::accordion::{self, AccordionProps};
/// use fandhe_frontend_pre_styled_ui::Size;
///
/// let node = accordion::root(Size::Md, &AccordionProps::default(), vec![], vec![]);
/// assert!(render(&node).contains(r#"data-scope="accordion" data-part="root""#));
/// ```
#[must_use]
pub fn root<'a>(
    size: Size,
    props: &AccordionProps,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let recipe = recipe();
    let class = recipe.variant_classes(&[("size", size.value())]);
    let mut merged: Vec<(&str, &str)> = vec![("class", class.as_str())];
    merged.extend(drop_class_attr(attrs));
    fandhe_frontend_headless_ui::accordion::root(props, merged, children)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::render;

    #[test]
    fn stylesheet_is_deterministic_and_targets_data_scope_selectors() {
        let a = stylesheet();
        let b = stylesheet();
        assert_eq!(a, b);
        assert!(a.contains(r#"[data-scope="accordion"][data-part="item-trigger"]"#));
    }

    #[test]
    fn stylesheet_never_contains_style_breakout_sequences() {
        let css = stylesheet();
        assert!(!css.contains("</style"));
        assert!(!css.contains('<'));
    }

    #[test]
    fn item_indicator_has_transformable_display() {
        // item-indicator が transform 可能な display
        // （非デフォルトのインラインボックス）を持つことを固定する。base の
        // `display: inline-block` がないと `transform: rotate(180deg)`
        // （state_css）が実際には効かない。
        let css = stylesheet();
        assert!(css.contains(r#"[data-scope="accordion"][data-part="item-indicator"] {"#));
        assert!(css.contains("display: inline-block;"));
    }

    #[test]
    fn item_content_declares_height_transition_and_hidden_collapse() {
        // イシュー #2192: `content_height_transition` preset が
        // `item-content` slot へ適用されていることを固定する（値の詳細は
        // recipe.rs 側の golden テストが固定する）。
        let css = stylesheet();
        assert!(css.contains(r#"[data-scope="accordion"][data-part="item-content"][hidden] {"#));
        assert!(css.contains("@starting-style {"));
        assert!(css.contains("transition-behavior: allow-discrete;"));
        assert!(css.contains("height: var(--fandhe-content-height, auto);"));
    }

    #[test]
    fn reexported_root_renders_with_headless_anatomy_attrs() {
        let html = render(&root(Size::Md, &AccordionProps::default(), vec![], vec![]));
        assert!(html.contains(r#"data-scope="accordion""#));
        assert!(html.contains(r#"data-part="root""#));
    }

    // --- イシュー #729: size variant ---

    #[test]
    fn size_variant_appends_single_class_to_root_and_drops_caller_class() {
        for size in [Size::Sm, Size::Md, Size::Lg] {
            let html = render(&root(
                size,
                &AccordionProps::default(),
                vec![("class", "attacker")],
                vec![],
            ));
            let expected_class = format!("fd-accordion--size-{}", size.value());
            assert!(html.contains(&expected_class), "html={html}");
            assert!(!html.contains("attacker"));
            assert_eq!(html.matches("class=\"").count(), 1);
        }
    }

    #[test]
    fn default_variant_is_md_and_matches_pre_729_fallback() {
        // Md はフォールバック値と同一の現行外観を維持する（不変条件）。
        let css = stylesheet();
        assert!(css
            .contains("padding: var(--fandhe-accordion-trigger-padding, var(--fandhe-space-4));"));
        assert!(css
            .contains("padding: var(--fandhe-accordion-content-padding, var(--fandhe-space-4));"));
    }

    #[test]
    fn styled_root_propagates_props_to_headless_data_orientation() {
        // イシュー #1636: styled root は `AccordionProps` をそのまま headless
        // `root` へ透過する（CSS レシピは変更しない）。
        use fandhe_frontend_headless_ui::data_attrs::Orientation;
        let props = AccordionProps {
            orientation: Orientation::Horizontal,
            disabled: false,
        };
        let html = render(&root(Size::Md, &props, vec![], vec![]));
        assert!(html.contains(r#"data-orientation="horizontal""#));
    }

    #[test]
    fn stylesheet_links_data_state_to_style_open() {
        // イシュー #551 受け入れ条件: 「headless 層の data-state とスタイルの
        // 連動テスト（[data-state='open'] セレクタ等）」を固定する。
        let css = stylesheet();
        assert!(css
            .contains(r#"[data-scope="accordion"][data-part="item-trigger"][data-state="open"]"#));
        assert!(css.contains(
            r#"[data-scope="accordion"][data-part="item-indicator"][data-state="open"]"#
        ));
    }

    #[test]
    fn ssr_and_hydration_round_trip_via_reexported_accordion_state_machine() {
        // イシュー #551 受け入れ条件: 「SSR / hydration 両経路の動作確認」を
        // 再エクスポートされた `Accordion`（headless の Component/Hydrate 実装を
        // そのまま継承）経由で固定する。
        use fandhe_frontend_interactive::{dispatch, render_for_hydration, Hydrate};

        let mut a = Accordion::default();
        assert_eq!(a.expanded(), None);

        let ssr_html =
            render(&a.item("panel-1", false, &AccordionProps::default(), vec![], vec![]));
        assert!(ssr_html.contains(r#"data-state="closed""#));

        assert!(dispatch(&mut a, "select", "panel-1"));
        assert_eq!(a.expanded(), Some("panel-1"));

        let hydrate_html = render(&render_for_hydration(&a));
        assert!(hydrate_html.contains("data-hydrate-"));

        let restored = Accordion::from_hydration_attrs(&a.hydration_attrs()).unwrap();
        assert_eq!(restored.expanded(), Some("panel-1"));
    }

    #[test]
    fn item_trigger_declares_focus_visible_ring() {
        // イシュー #643 → #1515 受け入れ条件: キーボード操作系属性
        // （:focus-visible）が recipe 経由で反映されることを固定する。
        // #1515 で直書き 2 宣言を canonical ヘルパ（`focus_ring_declarations`、
        // `FocusRingColor::Token` + `FocusRingOffset::Inset`）へ置換した。
        let css = stylesheet();
        assert!(
            css.contains(r#"[data-scope="accordion"][data-part="item-trigger"]:focus-visible {"#)
        );
        assert!(css.contains(
            "outline: var(--fandhe-focus-ring-width, 2px) solid var(--fandhe-color-focus-ring, var(--fandhe-color-accent));"
        ));
        assert!(css.contains("outline-offset: calc(-1 * var(--fandhe-focus-ring-offset, 2px));"));
    }

    // --- イシュー #1515: 参考サイト基準への調整 ---

    #[test]
    fn root_border_radius_uses_radius_lg_token() {
        // 角丸の生値 `0.5rem` をトークン参照へ（値は不変）。
        let css = stylesheet();
        assert!(css.contains("border-radius: var(--fandhe-radius-lg);"));
        assert!(!css.contains("border-radius: 0.5rem;"));
    }

    #[test]
    fn last_item_has_no_double_border() {
        // root の外枠 border と item の border-bottom が重なる二重罫線を
        // last-child で打ち消す。
        let css = stylesheet();
        assert!(
            css.contains(r#"[data-scope="accordion"][data-part="item"]:last-child {"#),
            "css={css}"
        );
        assert!(css.contains("border-bottom: 0;"));
    }

    #[test]
    fn item_trigger_declares_hover_and_disabled_and_transition() {
        let css = stylesheet();
        // hover: タッチ端末の hover 貼り付き対策のため `@media (hover: hover)`
        // 配下へ集約出力される（`crate::recipe::StateCondition::Hover`）。
        assert!(css.contains("@media (hover: hover)"));
        assert!(css.contains(
            r#"[data-scope="accordion"][data-part="item-trigger"]:hover:not([data-disabled]) {"#
        ));
        assert!(css.contains("background: var(--fandhe-hover-bg);"));
        assert!(css.contains("--fandhe-hover-bg: var(--fandhe-color-bg-muted);"));
        // disabled: headless 層が出力する `data-disabled` を CSS 側で消費する。
        assert!(
            css.contains(r#"[data-scope="accordion"][data-part="item-trigger"][data-disabled] {"#)
        );
        assert!(css.contains("opacity: 0.5;"));
        assert!(css.contains("cursor: not-allowed;"));
        // transition: 開閉・hover に伴う視覚変化へ transition を当てる。
        assert!(css.contains("transition-property: background, color;"));
        assert!(css.contains("transition-duration: var(--fandhe-motion-duration-fast);"));
        assert!(css.contains("transition-property: transform;"));
        assert!(css.contains("transition-duration: var(--fandhe-motion-duration-normal);"));
    }

    #[test]
    fn item_trigger_has_space_between_layout_and_medium_weight() {
        // 参照 3 サイト（chakra-ui / Radix Primitives / ark-ui）共通の
        // ラベル左・シェブロン右配置と見出し級タイポ。
        let css = stylesheet();
        let block_start = css
            .find(r#"[data-scope="accordion"][data-part="item-trigger"] {"#)
            .expect("item-trigger base block must exist");
        let block_end = css[block_start..]
            .find('}')
            .map(|i| block_start + i)
            .expect("item-trigger base block must be closed");
        let block = &css[block_start..block_end];
        assert!(block.contains("align-items: center;"), "block={block}");
        assert!(
            block.contains("justify-content: space-between;"),
            "block={block}"
        );
        assert!(
            block.contains("font-weight: var(--fandhe-font-font-weight-medium);"),
            "block={block}"
        );
    }
}
