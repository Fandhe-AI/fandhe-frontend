//! Tooltip（イシュー #533）の統合テスト。`src/tooltip.rs` の inline unit tests が
//! パーツ単体を固定するのに対し、本ファイルは「root > trigger + positioner > (content +
//! arrow)」全体の data-*/ARIA 対応（describedby↔id）・dispatch 統合・SSR/hydration・
//! XSS 回帰を公開 API のみで固定する。
//!
//! # 参照突合
//!
//! ark-ui・chakra-ui・Radix Primitives と突合し、`src/tooltip.rs` の是正は不要と判定した。
//! - anatomy: ark-ui/chakra の 6 パーツ、Radix の Provider > Root > Trigger > Portal > Content > Arrow と一致。
//!   `Provider`/`Portal` は全体方針で不採用（`docs/policy/intentional-non-adoption.md` §3.25）。
//! - `data-*`: `data-state`（`"open"`/`"closed"`）・`data-disabled` は同義。zag/chakra の `data-expanded`、
//!   `data-placement`/Radix の `[data-side]`/`[data-align]`（positioner が同役割、#590）、Radix の
//!   `delayed-open`/`instant-open`（`OpenState` 語彙統一を優先）は意図的に非採用。
//! - ARIA: `aria-describedby`（trigger）↔ `role="tooltip"`（content）は一致。zag/Radix は
//!   open 時のみ出すが、本実装は `describedby` が `Some` なら状態によらず常時出力する（SSR 静的出力のため。
//!   `hidden` な参照先も説明に含まれ害は無い。意図的差分）。
//! - キーボード: wasm-full の [`tooltip::wiring::TooltipDelayController::register_tooltip`]
//!   （focusin/focusout → 即時 open/close。wasm-full の `tests/tooltip_delay_browser.rs` でブラウザ実測済み）・[`overlay::OverlayKind::Tooltip`]（Escape で閉鎖）・
//!   `headless::MAPPING_TABLE`（trigger → `"toggle"`）が配線を担う。参照（ark `closeOnClick`、
//!   Radix の Space/Enter）は閉じるのみだが本実装の click は開閉反転（wasm-full 側の差でスコープ外）。

use fandhe_frontend_core::render;
use fandhe_frontend_headless_ui::tooltip::{self, Tooltip};
use fandhe_frontend_headless_ui::{
    compute_position, css_vars_style, placement_attrs, Align, OpenState, Placement,
    PositioningConfig, Rect, Side, Size,
};
use fandhe_frontend_interactive::{
    dispatch, render_for_hydration, Component, Hydrate, HydrateError,
};

#[test]
fn full_assembly_wires_aria_describedby_to_content_id() {
    let trigger = tooltip::trigger(OpenState::Open, false, Some("tip-1"), vec![], vec![]);
    let arrow = tooltip::arrow(vec![], vec![tooltip::arrow_tip(vec![], vec![])]);
    let content = tooltip::content(OpenState::Open, Some("tip-1"), vec![], vec![arrow]);
    let positioner = tooltip::positioner(OpenState::Open, vec![], vec![content]);
    let root = tooltip::root(OpenState::Open, vec![], vec![trigger, positioner]);

    let html = render(&root);
    assert!(html.contains(r#"data-scope="tooltip""#));
    assert!(html.contains(r#"data-part="root""#));
    assert!(html.contains(r#"data-part="trigger""#));
    assert!(html.contains(r#"data-part="positioner""#));
    assert!(html.contains(r#"data-part="content""#));
    assert!(html.contains(r#"data-part="arrow""#));
    assert!(html.contains(r#"data-part="arrow-tip""#));
    assert!(html.contains(r#"role="tooltip""#));
    assert!(html.contains(r#"aria-describedby="tip-1""#));
    assert!(html.contains(r#"id="tip-1""#));
    // tooltip パターンでは aria-expanded/aria-controls を使わない。
    assert!(!html.contains("aria-expanded"));
    assert!(!html.contains("aria-controls"));
    // open 状態のため content に hidden 存在属性は付かない。arrow の
    // aria-hidden="true"（装飾目的、substring として "hidden" を含む）とは
    // 区別するため、hidden 存在属性の具体的な出現形で判定する。
    assert!(!html.contains(r#" hidden="""#));
}

#[test]
fn trigger_is_native_button_with_type_button_and_aria_describedby() {
    let html = render(&tooltip::trigger(
        OpenState::Closed,
        false,
        Some("tip-2"),
        vec![],
        vec![],
    ));
    assert!(html.trim_start().starts_with("<button"));
    assert!(html.contains(r#"type="button""#));
    assert!(html.contains(r#"aria-describedby="tip-2""#));
}

#[test]
fn trigger_and_content_carry_only_reference_aligned_attrs() {
    // 参照サイト（ark-ui/chakra-ui/Radix）と突合した結果、tooltip パターン
    // では不要と判断した属性群（disclosure 系の aria-expanded/
    // aria-controls、zag/Radix の data-expanded/data-placement、他部品の
    // tabindex/data-ownedby/data-value/data-current）が混入していないこと
    // を固定する（イシュー #1645）。content の role="tooltip" は仕様どおり
    // 存在するため除外リストへ入れない。
    let trigger = tooltip::trigger(OpenState::Open, false, Some("tip-3"), vec![], vec![]);
    let content = tooltip::content(OpenState::Open, Some("tip-3"), vec![], vec![]);
    let html = render(&trigger) + &render(&content);

    for forbidden in [
        "aria-expanded",
        "aria-controls",
        "data-expanded",
        "data-placement",
        "tabindex",
        "data-ownedby",
        "data-value",
        "data-current",
    ] {
        assert!(
            !html.contains(forbidden),
            "unexpected attribute `{forbidden}` in tooltip trigger/content output"
        );
    }
}

#[test]
fn closed_state_hides_positioner_and_content() {
    let content = tooltip::content(OpenState::Closed, Some("tip-4"), vec![], vec![]);
    let positioner = tooltip::positioner(OpenState::Closed, vec![], vec![content]);
    let html = render(&positioner);

    assert_eq!(html.matches(r#"hidden="""#).count(), 2);
    assert_eq!(html.matches(r#"data-state="closed""#).count(), 2);
}

#[test]
fn disabled_trigger_emits_native_and_data_disabled() {
    let html = render(&tooltip::trigger(
        OpenState::Closed,
        true,
        None,
        vec![],
        vec![],
    ));
    assert!(html.contains(r#"disabled="""#));
    assert!(html.contains(r#"data-disabled="""#));
}

#[test]
fn placement_attrs_reach_positioner_not_content() {
    let anchor = Rect {
        x: 0.0,
        y: 0.0,
        width: 40.0,
        height: 20.0,
    };
    let floating = Size {
        width: 120.0,
        height: 60.0,
    };
    let viewport = Size {
        width: 800.0,
        height: 600.0,
    };
    let config = PositioningConfig {
        placement: Placement::new(Side::Bottom, Align::Center),
        offset: 4.0,
        flip: true,
        shift: true,
        same_width: false,
    };
    let resolved = compute_position(anchor, floating, viewport, &config, true);
    let style = css_vars_style(&resolved, anchor.width, config.same_width);
    let mut attrs: Vec<(&str, &str)> = vec![("style", &style)];
    attrs.extend(placement_attrs(resolved.placement));

    let positioner_html = render(&tooltip::positioner(OpenState::Open, attrs, vec![]));
    assert!(positioner_html.contains("data-side="));
    assert!(positioner_html.contains("data-align="));

    let content_html = render(&tooltip::content(OpenState::Open, None, vec![], vec![]));
    assert!(!content_html.contains("data-side="));
    assert!(!content_html.contains("data-align="));
}

#[test]
fn arrow_and_arrow_tip_are_aria_hidden() {
    let html = render(&tooltip::arrow(
        vec![],
        vec![tooltip::arrow_tip(vec![], vec![])],
    ));
    assert_eq!(html.matches(r#"aria-hidden="true""#).count(), 2);
}

#[test]
fn dispatch_toggle_flips_data_state_across_parts() {
    let mut t = Tooltip::default();
    assert_eq!(t.state(), OpenState::Closed);
    assert!(render(&t.content(None, vec![], vec![])).contains(r#"hidden="""#));

    assert!(dispatch(&mut t, "toggle", ""));
    assert!(render(&t.root(vec![], vec![])).contains(r#"data-state="open""#));
    assert!(!render(&t.content(None, vec![], vec![])).contains("hidden"));

    assert!(dispatch(&mut t, "open", ""));
    assert_eq!(t.state(), OpenState::Open);

    assert!(dispatch(&mut t, "close", ""));
    assert_eq!(t.state(), OpenState::Closed);

    assert!(!dispatch(&mut t, "no_such_action", ""));
    assert_eq!(t.state(), OpenState::Closed);
}

#[test]
fn ssr_initial_render_has_no_hydrate_attr() {
    let t = Tooltip::default();
    let html = render(&t.view());
    assert!(!html.contains("data-hydrate-"));
    assert!(html.contains(r#"data-state="closed""#));
}

#[test]
fn hydration_round_trip_via_public_api() {
    let t = Tooltip::new(OpenState::Open);
    let html = render(&render_for_hydration(&t));
    assert!(html.contains(r#"data-hydrate-state="open""#));

    let restored = Tooltip::from_hydration_attrs(&t.hydration_attrs()).unwrap();
    assert_eq!(restored, t);
}

#[test]
fn hydration_tampered_value_returns_error_not_panic() {
    for bogus in ["OPEN", "<script>alert(1)</script>", ""] {
        let attrs = vec![("data-hydrate-state".to_string(), bogus.to_string())];
        let err = Tooltip::from_hydration_attrs(&attrs).unwrap_err();
        assert!(matches!(err, HydrateError::InvalidValue { .. }));
    }
}

// --- XSS 回帰: 呼び出し側が制御しうる動的値すべてに攻撃ペイロードを通す ---

const ATTR_BREAK_PAYLOAD: &str = "\" onmouseover=\"alert(1)";

#[test]
fn describedby_and_id_payloads_are_escaped_end_to_end() {
    let trigger = tooltip::trigger(
        OpenState::Closed,
        false,
        Some(ATTR_BREAK_PAYLOAD),
        vec![],
        vec![],
    );
    let content = tooltip::content(OpenState::Closed, Some(ATTR_BREAK_PAYLOAD), vec![], vec![]);
    let html = render(&tooltip::root(
        OpenState::Closed,
        vec![],
        vec![trigger, content],
    ));

    assert!(!html.contains("onmouseover=\"alert(1)"));
    assert!(html.contains("&quot;"));
}

#[test]
fn caller_attrs_payload_is_escaped_end_to_end() {
    let html = render(&tooltip::root(
        OpenState::Closed,
        vec![("data-testid", ATTR_BREAK_PAYLOAD)],
        vec![],
    ));
    assert!(!html.contains("onmouseover=\"alert(1)"));
}
