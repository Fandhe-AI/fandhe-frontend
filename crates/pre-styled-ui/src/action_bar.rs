//! styled ActionBar。`fandhe_frontend_headless_ui::action_bar` の 6 anatomy パーツと
//! [`fandhe_frontend_headless_ui::action_bar::ActionBar`] 状態機械を再エクスポートし、
//! [`stylesheet`] で既定 CSS を提供する（方針は [`crate::dialog`]/[`crate::tooltip`] と同じ）。
//!
//! # スタイル
//!
//! - `positioner` は `position: fixed` で画面下部中央へ固定する。`z-index` は dropdown
//!   （[`crate::menu`]/[`crate::select`]: 10）より上、[`crate::dialog`] の backdrop（1000）より下（900）。
//! - closed の `positioner` は headless 層が `hidden` を付けるが、base の `display: flex` が UA の
//!   `[hidden]` に詳細度で勝つ（[`crate::dialog`] と同型）。`[hidden]` 向けの `display: none`
//!   上書き規則を `recipe` に置いて固定する。
//! - `content` の `border-radius`/`box-shadow` は [`crate::theme`] のトークン（`--fandhe-radius-lg`/
//!   `--fandhe-shadow-md`）。他 overlay 系部品と同じ浮遊感に揃える。
//! - `selection-trigger`/`close-trigger` は headless 層が面を持たないため `recipe` で面を足し、
//!   hover（[`crate::recipe::hover_bg_muted`] + [`crate::recipe::hover_surface_declarations`]）と
//!   `:focus-visible`（[`crate::recipe::focus_ring_declarations`]、`FocusRingColor::Token`）を登録する。
//! - `content` に transition は付けない。開閉は祖先 `positioner` の `[hidden]` と同期して即座に
//!   切り替わり、slide-fade は成立しないため。size/variant 軸と disabled 視覚も持たない
//!   （`data-disabled` は発行されず、トリガー内の `Button` が担う）。
//! - Portal・外側クリック閉鎖・状態機械側のアニメーション・`placement` variant は対象外。

use crate::css::decl;
use crate::recipe::{
    focus_ring_declarations, hover_bg_muted, hover_surface_declarations, transition_declarations,
    FocusRingColor, FocusRingOffset, MotionDuration, SlotRecipe, StateCondition,
};

// REEXPORT-GLOB-REVIEWED: 本モジュールが定義する pub 項目は stylesheet() の
// みで styled パーツ関数・variant 型を再定義しない（規約 B-1）。variant 軸
// も提供せず（規約 B-2）、CSS 到達は [data-scope]/[data-part] 属性セレクタ
// のみに依存する（規約 B-3、イシュー #1062 規約参照）。
pub use fandhe_frontend_headless_ui::action_bar::*;
// `root`/`positioner`/`content` 等の `state` 引数・`ActionBar::new`・
// `ActionBar` の `Component::Action`（dispatch 対象）はいずれも `state`
// モジュール由来で上記 glob 再エクスポートでは到達しない。呼び出し側が
// `fandhe-frontend-pre-styled-ui` のみに依存して呼び出せることを保証するための
// 明示再エクスポート（イシュー #685 の先例に倣う）。
pub use fandhe_frontend_headless_ui::state::{DisclosureAction, OpenState};

/// headless `action-bar` anatomy の `data-part` 一覧（`crates/headless-ui/src/action_bar.rs`
/// の `ANATOMY.part(...)` 呼び出しと同期させる契約。ずれると [`stylesheet`] が
/// 一部パーツの CSS を出力しない fail-closed 側の不具合として現れるため、
/// 変更時は両ファイルを合わせて確認する）。
const SLOTS: &[&str] = &[
    "root",
    "positioner",
    "content",
    "selection-trigger",
    "separator",
    "close-trigger",
];

/// この styled ActionBar の既定 CSS を組み立てる（内部ヘルパ、[`stylesheet`] のみが呼ぶ）。
fn recipe() -> SlotRecipe {
    SlotRecipe::new("action-bar", SLOTS)
        .base(
            "positioner",
            vec![
                decl("position", "fixed"),
                decl("bottom", "var(--fandhe-space-4)"),
                decl("left", "50%"),
                decl("transform", "translateX(-50%)"),
                decl("z-index", "900"),
                decl("display", "flex"),
                decl("justify-content", "center"),
            ],
        )
        .base(
            "content",
            vec![
                decl("display", "flex"),
                decl("align-items", "center"),
                decl("gap", "var(--fandhe-space-3)"),
                decl("background", "var(--fandhe-color-bg)"),
                decl("color", "var(--fandhe-color-fg)"),
                decl("border", "1px solid var(--fandhe-color-border)"),
                decl("border-radius", "var(--fandhe-radius-lg)"),
                decl("box-shadow", "var(--fandhe-shadow-md)"),
                decl("padding", "var(--fandhe-space-3) var(--fandhe-space-4)"),
                // 祖先 positioner の `[hidden]`（display: none）と同期的に
                // 切り替わるため、opacity/translate の transition は視覚的に
                // 成立しない。よって transition_declarations は宣言しない。
            ],
        )
        .base("selection-trigger", {
            let mut declarations = vec![
                decl("display", "inline-flex"),
                decl("align-items", "center"),
                decl("gap", "var(--fandhe-space-2)"),
                decl("font-size", "var(--fandhe-font-font-size-sm)"),
                decl("color", "var(--fandhe-color-fg)"),
                decl("padding", "var(--fandhe-space-1) var(--fandhe-space-3)"),
                decl("border", "1px dashed var(--fandhe-color-border)"),
                decl("border-radius", "var(--fandhe-radius-md)"),
                decl("background", "transparent"),
                decl("cursor", "pointer"),
                hover_bg_muted(),
            ];
            declarations.extend(transition_declarations("background", MotionDuration::Fast));
            declarations
        })
        .base(
            "separator",
            vec![
                decl("width", "1px"),
                decl("align-self", "stretch"),
                decl("background", "var(--fandhe-color-border)"),
            ],
        )
        .base("close-trigger", {
            let mut declarations = vec![
                decl("color", "var(--fandhe-color-fg-muted)"),
                decl("padding", "var(--fandhe-space-1)"),
                decl("border", "none"),
                decl("border-radius", "var(--fandhe-radius-md)"),
                decl("background", "transparent"),
                decl("cursor", "pointer"),
                hover_bg_muted(),
            ];
            declarations.extend(transition_declarations("background", MotionDuration::Fast));
            declarations
        })
        // `content` の開閉状態に応じた見た目の切り替え（opacity + 軽い
        // slide-fade）。
        .state(
            "content",
            StateCondition::AttrEq("data-state", "open"),
            vec![decl("opacity", "1"), decl("translate", "0 0")],
        )
        .state(
            "content",
            StateCondition::AttrEq("data-state", "closed"),
            vec![decl("opacity", "0"), decl("translate", "0 0.5rem")],
        )
        // selection-trigger/close-trigger の hover（イシュー #1425 共通
        // ビジュアル言語。`--fandhe-hover-bg` は上記 base の `hover_bg_muted()`
        // が定義する）。
        .state(
            "selection-trigger",
            StateCondition::Hover,
            hover_surface_declarations(),
        )
        .state(
            "close-trigger",
            StateCondition::Hover,
            hover_surface_declarations(),
        )
        // closed 時の positioner は必ず非表示化する: positioner の base 規則が `display: flex` を宣言しており、
        // UA 既定の `[hidden] { display: none }` を上書きしてしまうため、
        // より詳細度の高い `[hidden]` 属性セレクタで明示的に上書きする。
        .state(
            "positioner",
            StateCondition::Attr("hidden"),
            vec![decl("display", "none")],
        )
        // キーボード操作時のみのフォーカスリング（イシュー #1424 canonical
        // ヘルパへ移行。`palette` 軸を持たないため `FocusRingColor::Token`）。
        .state(
            "selection-trigger",
            StateCondition::FocusVisible,
            focus_ring_declarations(FocusRingColor::Token, FocusRingOffset::Outside),
        )
        .state(
            "close-trigger",
            StateCondition::FocusVisible,
            focus_ring_declarations(FocusRingColor::Token, FocusRingOffset::Outside),
        )
}

/// この styled ActionBar が生成する静的 CSS 全量を返す（決定的。
/// [`crate::dialog::stylesheet`] と同じ契約）。
#[must_use]
pub fn stylesheet() -> String {
    recipe().css()
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::render;
    use fandhe_frontend_headless_ui::state::OpenState;

    #[test]
    fn stylesheet_is_deterministic_and_targets_data_scope_selectors() {
        let a = stylesheet();
        let b = stylesheet();
        assert_eq!(a, b);
        assert!(a.contains(r#"[data-scope="action-bar"][data-part="content"]"#));
        assert!(a.contains(r#"[data-scope="action-bar"][data-part="positioner"]"#));
    }

    #[test]
    fn stylesheet_never_contains_style_breakout_sequences() {
        let css = stylesheet();
        assert!(!css.contains("</style"));
        assert!(!css.contains('<'));
    }

    #[test]
    fn positioner_is_fixed_to_bottom_center_with_stacking_order() {
        let css = stylesheet();
        assert!(css.contains(r#"[data-scope="action-bar"][data-part="positioner"] {"#));
        assert!(css.contains("position: fixed;"));
        assert!(css.contains("left: 50%;"));
        assert!(css.contains("transform: translateX(-50%);"));
        assert!(css.contains("z-index: 900;"));
    }

    #[test]
    fn closed_positioner_hidden_attr_overrides_display_flex() {
        let css = stylesheet();
        assert!(css.contains(r#"[data-scope="action-bar"][data-part="positioner"][hidden] {"#));
        let rule_start = css
            .find(r#"[data-scope="action-bar"][data-part="positioner"][hidden] {"#)
            .expect("positioner[hidden] rule must be present");
        let rule_body = &css[rule_start..];
        let rule_end = rule_body.find('}').expect("rule must be closed");
        assert!(rule_body[..rule_end].contains("display: none;"));
    }

    #[test]
    fn stylesheet_links_data_state_to_style_open_and_closed() {
        let css = stylesheet();
        assert!(
            css.contains(r#"[data-scope="action-bar"][data-part="content"][data-state="open"]"#)
        );
        assert!(
            css.contains(r#"[data-scope="action-bar"][data-part="content"][data-state="closed"]"#)
        );
    }

    #[test]
    fn selection_trigger_and_close_trigger_declare_focus_visible_ring() {
        let css = stylesheet();
        assert!(css.contains(
            r#"[data-scope="action-bar"][data-part="selection-trigger"]:focus-visible {"#
        ));
        assert!(
            css.contains(r#"[data-scope="action-bar"][data-part="close-trigger"]:focus-visible {"#)
        );
        assert!(css.contains(
            "outline: var(--fandhe-focus-ring-width, 2px) solid var(--fandhe-color-focus-ring, var(--fandhe-color-accent));"
        ));
        assert!(css.contains("outline-offset: var(--fandhe-focus-ring-offset, 2px);"));
    }

    #[test]
    fn content_uses_token_scale_radius_and_shadow() {
        let css = stylesheet();
        assert!(css.contains("border-radius: var(--fandhe-radius-lg);"));
        assert!(css.contains("box-shadow: var(--fandhe-shadow-md);"));
    }

    #[test]
    fn content_open_close_state_switches_instantly_without_a_broken_transition() {
        // content は祖先 positioner の `[hidden]`（display: none）と同期的に
        // 切り替わるため、opacity/translate へ transition-property/duration を
        // 宣言しても視覚的に成立しない。data-state ごとの値自体は維持しつつ、
        // 機能しない transition 宣言が復活していないことを固定する。
        let css = stylesheet();
        assert!(
            css.contains(r#"[data-scope="action-bar"][data-part="content"][data-state="open"]"#)
        );
        assert!(
            css.contains(r#"[data-scope="action-bar"][data-part="content"][data-state="closed"]"#)
        );
        assert!(css.contains("translate: 0 0;"));
        assert!(css.contains("translate: 0 0.5rem;"));
        let content_base_rule_start = css
            .find(r#"[data-scope="action-bar"][data-part="content"] {"#)
            .expect("content base rule must be present");
        let content_base_rule_body = &css[content_base_rule_start..];
        let content_base_rule_end = content_base_rule_body
            .find('}')
            .expect("content base rule must be closed");
        assert!(
            !content_base_rule_body[..content_base_rule_end].contains("transition"),
            "content base rule must not declare a transition: display: none 切り替えと \
             同期するため opacity/translate の transition は視覚的に成立しない"
        );
    }

    #[test]
    fn selection_trigger_and_close_trigger_declare_hover_background() {
        let css = stylesheet();
        assert!(css.contains("@media (hover: hover)"));
        assert!(css.contains(
            r#"[data-scope="action-bar"][data-part="selection-trigger"]:hover:not([data-disabled])"#
        ));
        assert!(css.contains(
            r#"[data-scope="action-bar"][data-part="close-trigger"]:hover:not([data-disabled])"#
        ));
        assert!(css.contains("background: var(--fandhe-hover-bg);"));
        assert!(css.contains("--fandhe-hover-bg: var(--fandhe-color-bg-muted);"));
    }

    #[test]
    fn reexported_root_renders_with_headless_anatomy_attrs() {
        let html = render(&root(OpenState::Closed, vec![], vec![]));
        assert!(html.contains(r#"data-scope="action-bar""#));
        assert!(html.contains(r#"data-part="root""#));
    }

    #[test]
    fn ssr_and_hydration_round_trip_via_reexported_action_bar_state_machine() {
        use fandhe_frontend_interactive::{dispatch, render_for_hydration, Hydrate};

        let mut bar = ActionBar::default();
        assert_eq!(bar.state(), OpenState::Closed);

        // SSR: 状態なし初期描画には data-hydrate-* が出ない。
        let ssr_html = render(&bar.root(vec![], vec![]));
        assert!(ssr_html.contains(r#"data-state="closed""#));

        // dispatch で開閉し、hydration 属性へ反映されることを確認する。
        assert!(dispatch(&mut bar, "open", ""));
        let hydrate_html = render(&render_for_hydration(&bar));
        assert!(hydrate_html.contains(r#"data-hydrate-state="open""#));

        // クライアント側の改ざん耐性のある復元経路が ActionBar 経由でも機能する。
        let restored = ActionBar::from_hydration_attrs(&bar.hydration_attrs()).unwrap();
        assert_eq!(restored.state(), OpenState::Open);
    }
}
