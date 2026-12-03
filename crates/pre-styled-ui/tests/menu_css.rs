//! styled Menu（`size` variant 展開）の決定的 CSS 出力ゴールデンテスト。
//! `crates/pre-styled-ui/tests/switch_css.rs` と同じ golden fixture 方式で、`stylesheet()` の CSS 全文を
//! バイト単位で固定し、出力順（base → variants → states）の崩れや意図しない宣言の追加・欠落を検知する。
//!
//! - padding: `trigger`/`item`/`content` は `root` の `size` variant が登録する root スコープ CSS
//!   custom property（`--fandhe-menu-trigger-padding`/`-item-padding`/`-content-padding`）を
//!   `var(..., <Md 既定値>)` で参照する。フォールバックは固定値と同一で、headless 直接利用時の外観を保つ。
//!   `--fandhe-reference-width`/`--fandhe-arrow-*`/`--fandhe-x`/`--fandhe-y`（wasm positioning 契約）は不変。
//!   `color-palette` 軸は持たない。
//! - パート: `trigger`/`content`（radius/shadow のトークン化、`trigger` の hover/disabled/transition/
//!   focus-visible ヘルパ統一）、`item`/`indicator`（`item` の flex 化・hover/disabled/transition、
//!   `indicator` の開閉回転）、`checkbox-item`/`radio-item`/`trigger-item`/`context-trigger`、
//!   `item-text`、`item` の `data-danger`/`data-inset`（`[data-danger][data-highlighted]` 合成ブロックは
//!   `[data-highlighted]` 直後・`[data-disabled]` 直前）。`arrow-tip` の `transform` は
//!   `rotate(var(--fandhe-menu-arrow-rotate, 45deg))`、回転変数は `positioner[data-side=...]` が定義する。
//! - 意図的に規則を持たない・対応しない: `item-group`/`item-group-label`/`separator`（現状維持）、
//!   `radio-item-group`、`item-indicator` の `.base`、ネスト時のサブメニュー配置（静的 CSS では対応しない）。
//!   `src/menu.rs` rustdoc「担当パートの是正」「destructive（危険操作）項目 `data-danger`」節ほか。
//! - `content` の開閉は `SlotRecipe::presence_transition`（base 直後の transition 宣言・末尾側 `content[hidden]`・
//!   `@starting-style` 集約。`data-state="closed"` の静的切替は持たない。「content の開閉トランジション」節）。

use fandhe_frontend_pre_styled_ui::menu;

const MENU_GOLDEN_CSS: &str = r#"[data-scope="menu"][data-part="root"] {
  position: relative;
}

[data-scope="menu"][data-part="trigger"] {
  cursor: pointer;
  background: var(--fandhe-color-bg);
  color: var(--fandhe-color-fg);
  border: 1px solid var(--fandhe-color-border);
  border-radius: var(--fandhe-radius-md);
  padding: var(--fandhe-menu-trigger-padding, var(--fandhe-space-2) var(--fandhe-space-3));
  --fandhe-hover-bg: var(--fandhe-color-bg-muted);
}

[data-scope="menu"][data-part="trigger"] {
  transition-property: border-color, background, color;
  transition-duration: var(--fandhe-motion-duration-fast);
  transition-timing-function: var(--fandhe-motion-easing-standard);
}

[data-scope="menu"][data-part="indicator"] {
  display: inline-block;
  color: var(--fandhe-color-fg-muted);
}

[data-scope="menu"][data-part="indicator"] {
  transition-property: transform;
  transition-duration: var(--fandhe-motion-duration-fast);
  transition-timing-function: var(--fandhe-motion-easing-standard);
}

[data-scope="menu"][data-part="positioner"] {
  position: absolute;
  top: 100%;
  left: 0;
  z-index: 10;
  margin-top: var(--fandhe-space-1);
  --fandhe-menu-arrow-rotate: 45deg;
}

[data-scope="menu"][data-part="content"] {
  background: var(--fandhe-color-bg);
  color: var(--fandhe-color-fg);
  border: 1px solid var(--fandhe-color-border);
  border-radius: var(--fandhe-radius-md);
  box-shadow: var(--fandhe-shadow-md);
  padding: var(--fandhe-menu-content-padding, var(--fandhe-space-2));
  min-width: var(--fandhe-reference-width, 10rem);
}

[data-scope="menu"][data-part="content"] {
  opacity: 1;
  transition-property: opacity, transform, display;
  transition-duration: var(--fandhe-motion-duration-normal);
  transition-timing-function: var(--fandhe-motion-easing-standard);
  transition-behavior: allow-discrete;
}

[data-scope="menu"][data-part="arrow"] {
  position: absolute;
  left: var(--fandhe-arrow-x, 50%);
  top: var(--fandhe-arrow-y, 0);
  transform: translate(-50%, -50%);
}

[data-scope="menu"][data-part="arrow-tip"] {
  width: 0.5rem;
  height: 0.5rem;
  background: var(--fandhe-color-bg);
  border-left: 1px solid var(--fandhe-color-border);
  border-top: 1px solid var(--fandhe-color-border);
  transform: rotate(var(--fandhe-menu-arrow-rotate, 45deg));
}

[data-scope="menu"][data-part="item"] {
  display: flex;
  align-items: center;
  gap: var(--fandhe-space-2);
  padding: var(--fandhe-menu-item-padding, var(--fandhe-space-2) var(--fandhe-space-3));
  cursor: pointer;
  border-radius: var(--fandhe-radius-sm);
  --fandhe-hover-bg: var(--fandhe-color-bg-muted);
}

[data-scope="menu"][data-part="item"] {
  transition-property: background, color;
  transition-duration: var(--fandhe-motion-duration-fast);
  transition-timing-function: var(--fandhe-motion-easing-standard);
}

[data-scope="menu"][data-part="item-group-label"] {
  color: var(--fandhe-color-fg-muted);
  font-size: var(--fandhe-font-font-size-xs);
  padding: var(--fandhe-space-2) var(--fandhe-space-3);
}

[data-scope="menu"][data-part="separator"] {
  border: 0;
  border-top: 1px solid var(--fandhe-color-border-muted);
  margin: var(--fandhe-space-2) 0;
}

[data-scope="menu"][data-part="trigger-item"] {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--fandhe-space-2);
  padding: var(--fandhe-menu-item-padding, var(--fandhe-space-2) var(--fandhe-space-3));
  cursor: pointer;
  border-radius: var(--fandhe-radius-sm);
  --fandhe-hover-bg: var(--fandhe-color-bg-muted);
}

[data-scope="menu"][data-part="trigger-item"] {
  transition-property: background, color;
  transition-duration: var(--fandhe-motion-duration-fast);
  transition-timing-function: var(--fandhe-motion-easing-standard);
}

[data-scope="menu"][data-part="context-trigger"] {
  cursor: pointer;
  background: var(--fandhe-color-bg);
  color: var(--fandhe-color-fg);
  border: 1px solid var(--fandhe-color-border);
  border-radius: var(--fandhe-radius-md);
  padding: var(--fandhe-menu-trigger-padding, var(--fandhe-space-2) var(--fandhe-space-3));
  --fandhe-hover-bg: var(--fandhe-color-bg-muted);
}

[data-scope="menu"][data-part="context-trigger"] {
  transition-property: border-color, background, color;
  transition-duration: var(--fandhe-motion-duration-fast);
  transition-timing-function: var(--fandhe-motion-easing-standard);
}

[data-scope="menu"][data-part="checkbox-item"] {
  display: flex;
  align-items: center;
  gap: var(--fandhe-space-2);
  padding: var(--fandhe-menu-item-padding, var(--fandhe-space-2) var(--fandhe-space-3));
  cursor: pointer;
  border-radius: var(--fandhe-radius-sm);
  --fandhe-hover-bg: var(--fandhe-color-bg-muted);
}

[data-scope="menu"][data-part="checkbox-item"] {
  transition-property: background, color;
  transition-duration: var(--fandhe-motion-duration-fast);
  transition-timing-function: var(--fandhe-motion-easing-standard);
}

[data-scope="menu"][data-part="radio-item"] {
  display: flex;
  align-items: center;
  gap: var(--fandhe-space-2);
  padding: var(--fandhe-menu-item-padding, var(--fandhe-space-2) var(--fandhe-space-3));
  cursor: pointer;
  border-radius: var(--fandhe-radius-sm);
  --fandhe-hover-bg: var(--fandhe-color-bg-muted);
}

[data-scope="menu"][data-part="radio-item"] {
  transition-property: background, color;
  transition-duration: var(--fandhe-motion-duration-fast);
  transition-timing-function: var(--fandhe-motion-easing-standard);
}

[data-scope="menu"][data-part="item-text"] {
  flex: 1;
  min-width: 0;
}

[data-scope="menu"][data-part="root"].fd-menu--size-xs {
  --fandhe-menu-trigger-padding: var(--fandhe-space-0-5) var(--fandhe-space-1);
  --fandhe-menu-item-padding: var(--fandhe-space-0-5) var(--fandhe-space-1);
  --fandhe-menu-content-padding: var(--fandhe-space-0-5);
}

[data-scope="menu"][data-part="root"].fd-menu--size-sm {
  --fandhe-menu-trigger-padding: var(--fandhe-space-1) var(--fandhe-space-2);
  --fandhe-menu-item-padding: var(--fandhe-space-1) var(--fandhe-space-2);
  --fandhe-menu-content-padding: var(--fandhe-space-1);
}

[data-scope="menu"][data-part="root"].fd-menu--size-md {
  --fandhe-menu-trigger-padding: var(--fandhe-space-2) var(--fandhe-space-3);
  --fandhe-menu-item-padding: var(--fandhe-space-2) var(--fandhe-space-3);
  --fandhe-menu-content-padding: var(--fandhe-space-2);
}

[data-scope="menu"][data-part="root"].fd-menu--size-lg {
  --fandhe-menu-trigger-padding: var(--fandhe-space-3) var(--fandhe-space-4);
  --fandhe-menu-item-padding: var(--fandhe-space-3) var(--fandhe-space-4);
  --fandhe-menu-content-padding: var(--fandhe-space-3);
}

[data-scope="menu"][data-part="root"].fd-menu--size-xl {
  --fandhe-menu-trigger-padding: var(--fandhe-space-4) var(--fandhe-space-5);
  --fandhe-menu-item-padding: var(--fandhe-space-4) var(--fandhe-space-5);
  --fandhe-menu-content-padding: var(--fandhe-space-4);
}

[data-scope="menu"][data-part="trigger"][data-state="open"] {
  border-color: var(--fandhe-color-accent);
}

[data-scope="menu"][data-part="item"][data-danger] {
  color: var(--fandhe-color-danger-fg-subtle);
}

[data-scope="menu"][data-part="item"][data-highlighted] {
  background: var(--fandhe-color-accent);
  color: var(--fandhe-color-accent-fg);
}

[data-scope="menu"][data-part="item"][data-danger][data-highlighted] {
  background: var(--fandhe-color-danger-subtle);
  color: var(--fandhe-color-danger-fg-subtle);
}

[data-scope="menu"][data-part="item"][data-disabled] {
  opacity: 0.5;
  cursor: not-allowed;
}

[data-scope="menu"][data-part="indicator"][data-state="open"] {
  transform: rotate(180deg);
}

[data-scope="menu"][data-part="trigger"]:focus-visible {
  outline: var(--fandhe-focus-ring-width, 2px) solid var(--fandhe-color-focus-ring, var(--fandhe-color-accent));
  outline-offset: var(--fandhe-focus-ring-offset, 2px);
}

[data-scope="menu"][data-part="trigger"][data-disabled] {
  opacity: 0.5;
  cursor: not-allowed;
}

[data-scope="menu"][data-part="positioner"][data-side="top"] {
  --fandhe-menu-arrow-rotate: 225deg;
}

[data-scope="menu"][data-part="positioner"][data-side="left"] {
  --fandhe-menu-arrow-rotate: 135deg;
}

[data-scope="menu"][data-part="positioner"][data-side="right"] {
  --fandhe-menu-arrow-rotate: 315deg;
}

[data-scope="menu"][data-part="positioner"][data-positioned] {
  position: fixed;
  top: 0;
  left: 0;
  margin-top: 0;
  transform: translate3d(var(--fandhe-x, 0px), var(--fandhe-y, 0px), 0);
}

[data-scope="menu"][data-part="checkbox-item"][data-state="checked"] {
  background: var(--fandhe-color-bg-muted);
}

[data-scope="menu"][data-part="checkbox-item"][data-highlighted] {
  background: var(--fandhe-color-accent);
  color: var(--fandhe-color-accent-fg);
}

[data-scope="menu"][data-part="checkbox-item"][data-disabled] {
  opacity: 0.5;
  cursor: not-allowed;
}

[data-scope="menu"][data-part="radio-item"][data-state="checked"] {
  background: var(--fandhe-color-bg-muted);
}

[data-scope="menu"][data-part="radio-item"][data-highlighted] {
  background: var(--fandhe-color-accent);
  color: var(--fandhe-color-accent-fg);
}

[data-scope="menu"][data-part="radio-item"][data-disabled] {
  opacity: 0.5;
  cursor: not-allowed;
}

[data-scope="menu"][data-part="trigger-item"][data-state="open"] {
  background: var(--fandhe-color-accent-subtle);
}

[data-scope="menu"][data-part="trigger-item"][data-highlighted] {
  background: var(--fandhe-color-accent);
  color: var(--fandhe-color-accent-fg);
}

[data-scope="menu"][data-part="trigger-item"][data-disabled] {
  opacity: 0.5;
  cursor: not-allowed;
}

[data-scope="menu"][data-part="context-trigger"][data-state="open"] {
  border-color: var(--fandhe-color-accent);
}

[data-scope="menu"][data-part="context-trigger"]:focus-visible {
  outline: var(--fandhe-focus-ring-width, 2px) solid var(--fandhe-color-focus-ring, var(--fandhe-color-accent));
  outline-offset: var(--fandhe-focus-ring-offset, 2px);
}

[data-scope="menu"][data-part="item"][data-inset] {
  padding-inline-start: var(--fandhe-space-6);
}

[data-scope="menu"][data-part="content"][hidden] {
  opacity: 0;
  transform: scale(0.95);
}

@starting-style {
  [data-scope="menu"][data-part="content"] {
    opacity: 0;
    transform: scale(0.95);
  }
}

@media (hover: hover) {
  [data-scope="menu"][data-part="item"]:hover:not([data-disabled]):not([data-highlighted]) {
    background: var(--fandhe-hover-bg);
  }

  [data-scope="menu"][data-part="trigger"]:hover:not([data-disabled]) {
    background: var(--fandhe-hover-bg);
  }

  [data-scope="menu"][data-part="checkbox-item"]:hover:not([data-disabled]):not([data-highlighted]) {
    background: var(--fandhe-hover-bg);
  }

  [data-scope="menu"][data-part="radio-item"]:hover:not([data-disabled]):not([data-highlighted]) {
    background: var(--fandhe-hover-bg);
  }

  [data-scope="menu"][data-part="trigger-item"]:hover:not([data-disabled]):not([data-highlighted]) {
    background: var(--fandhe-hover-bg);
  }

  [data-scope="menu"][data-part="context-trigger"]:hover:not([data-disabled]) {
    background: var(--fandhe-hover-bg);
  }
}
"#;

#[test]
fn menu_stylesheet_matches_golden_fixture() {
    assert_eq!(menu::stylesheet(), MENU_GOLDEN_CSS);
}

#[test]
fn stylesheet_is_byte_identical_across_calls() {
    assert_eq!(menu::stylesheet(), menu::stylesheet());
}

#[test]
fn stylesheet_never_contains_style_breakout_sequences() {
    let css = menu::stylesheet();
    assert!(!css.contains("</style"));
    assert!(!css.contains('<'));
}

/// イシュー #1527: `checkbox-item`/`radio-item`/`trigger-item`/
/// `context-trigger` の代表セレクタが出力に含まれることを固定する
/// （golden バイト一致に加え、パート名・状態組み合わせの存在を明示的に
/// 検証する focused テスト）。
#[test]
fn new_parts_state_selectors_are_present() {
    let css = menu::stylesheet();
    assert!(css.contains(r#"[data-scope="menu"][data-part="checkbox-item"][data-state="checked"]"#));
    assert!(css.contains(r#"[data-scope="menu"][data-part="radio-item"][data-state="checked"]"#));
    assert!(css.contains(r#"[data-scope="menu"][data-part="trigger-item"][data-state="open"]"#));
    assert!(css.contains(r#"[data-scope="menu"][data-part="context-trigger"]:focus-visible"#));
    // context-trigger は disabled 引数を持たないため data-disabled 規則は
    // 登録しない（モジュール rustdoc「担当パートの是正（#1527）」節参照）。
    assert!(!css.contains(r#"[data-scope="menu"][data-part="context-trigger"][data-disabled]"#));
}

/// イシュー #2203 focused テスト: `item` の `[data-danger][data-highlighted]`
/// 合成規則の存在・宣言・ソース順（`[data-highlighted]` 規則の直後）を
/// 固定する。hover 規則が引き続き `:not([data-highlighted])` を持つ
/// （合成規則追加で hover 規則の除外対象が変わっていない）ことも固定する。
#[test]
fn issue_2203_danger_highlighted_composite_rule_is_present() {
    let css = menu::stylesheet();
    let composite_selector =
        r#"[data-scope="menu"][data-part="item"][data-danger][data-highlighted] {"#;
    let highlighted_selector = r#"[data-scope="menu"][data-part="item"][data-highlighted] {"#;

    assert!(css.contains(composite_selector));
    assert!(css.contains("background: var(--fandhe-color-danger-subtle);"));
    assert!(css.contains("color: var(--fandhe-color-danger-fg-subtle);"));

    let highlighted_pos = css.find(highlighted_selector).unwrap();
    let composite_pos = css.find(composite_selector).unwrap();
    assert!(
        composite_pos > highlighted_pos,
        "合成規則は [data-highlighted] 規則より後（source 順）に出力される"
    );

    assert!(css.contains(
        r#"[data-scope="menu"][data-part="item"]:hover:not([data-disabled]):not([data-highlighted])"#
    ));
}

#[test]
fn issue_2033_new_slots_and_states_are_present() {
    // イシュー #2033: `item-text`（#1651 で headless anatomy へ追加済み
    // だったが CSS 未着装だった欠落）・`item` の `data-danger`/
    // `data-inset` 状態を固定する。
    let css = menu::stylesheet();
    assert!(css.contains(r#"[data-scope="menu"][data-part="item-text"] {"#));
    assert!(css.contains("flex: 1;"));
    assert!(css.contains(r#"[data-scope="menu"][data-part="item"][data-danger] {"#));
    assert!(css.contains("color: var(--fandhe-color-danger-fg-subtle);"));
    assert!(css.contains(r#"[data-scope="menu"][data-part="item"][data-inset] {"#));
    assert!(css.contains("padding-inline-start: var(--fandhe-space-6);"));
    // `item-indicator` は意図的に `.base` を追加しない（`hidden` 存在属性
    // との `display` 競合、モジュール rustdoc「担当パートの是正
    // （イシュー #2033）」節参照）ため CSS 規則を持たない。
    assert!(!css.contains(r#"[data-scope="menu"][data-part="item-indicator"] {"#));
}
