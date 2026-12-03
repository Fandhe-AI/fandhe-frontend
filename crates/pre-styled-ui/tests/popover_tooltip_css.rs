//! styled Popover / Tooltip の決定的 CSS 出力ゴールデンテスト。
//! [`crates/pre-styled-ui/tests/recipe_css.rs`] と同じ golden fixture 方式で、`stylesheet()` の CSS 全文を
//! バイト単位で固定し、出力順（base → variants → compound → states）の崩れや意図しない宣言の追加・欠落を検知する。
//!
//! - `TOOLTIP_GOLDEN_CSS`: `trigger` は枠線付きボタン化し、hover/disabled/focus-visible は共通
//!   ビジュアル言語（`crate::recipe`）。`positioner` の z-index と `content` の角丸はトークン化し、
//!   影を持つ（`src/tooltip.rs` rustdoc「イシュー #1548 の参照サイト比較（7 軸チェック）」節）。
//! - `arrow`/`arrow-tip` の `data-side` 連動装飾（両 `src/popover.rs`/`src/tooltip.rs` モジュール rustdoc
//!   「arrow / arrow-tip の `data-side` 連動」節）: `arrow`/`arrow-tip` base 2 ブロックを `content`
//!   直前へ置き、末尾側 states へ `positioner[data-side="top"/"left"/"right"]`（回転変数定義。
//!   tooltip は既存 3 ブロックへ回転・静的座標変数も追記）と `positioner[data-positioned]`
//!   （wasm 実座標追従。tooltip では `data-side` 3 state より後段に登録し `bottom`/`right`/`margin-*` を
//!   フルリセットする）を持つ。
//! - `positioner[data-positioned]` は [`crate::menu`] と異なり `transform: translate3d(...)` を使わず
//!   `top`/`left` へ直接 `--fandhe-x`/`--fandhe-y` を消費させる（`content` は任意のネストした
//!   Tooltip/Menu/Popover を保持しうるため、`transform` が作る包含ブロックで nested
//!   `position: fixed` の座標が壊れるのを防ぐ）。
//! - 開閉は `SlotRecipe::presence_transition`（各モジュール rustdoc「トランジション」節）。
//!   `content` の 1 個目 base 直後に presence base ブロック 1 個、末尾側（states の最後・`@media (hover: hover)`
//!   直前）に `[hidden]` state と `@starting-style` ブロック。`content[data-state="closed"]` state は持たない。

use fandhe_frontend_pre_styled_ui::{popover, tooltip};

const POPOVER_GOLDEN_CSS: &str = r#"[data-scope="popover"][data-part="root"] {
  position: relative;
}

[data-scope="popover"][data-part="trigger"] {
  cursor: pointer;
  background: var(--fandhe-color-bg);
  color: var(--fandhe-color-fg);
  border: 1px solid var(--fandhe-color-border);
  border-radius: var(--fandhe-radius-md, 0.375rem);
  padding: var(--fandhe-space-2) var(--fandhe-space-3);
  --fandhe-hover-bg: var(--fandhe-color-bg-muted);
  transition-property: background, border-color;
  transition-duration: var(--fandhe-motion-duration-fast);
  transition-timing-function: var(--fandhe-motion-easing-standard);
}

[data-scope="popover"][data-part="positioner"] {
  position: absolute;
  top: 100%;
  left: 0;
  z-index: var(--fandhe-z-index-popover, 10);
  margin-top: var(--fandhe-space-1);
  --fandhe-popover-arrow-rotate: 45deg;
  --fandhe-arrow-x: initial;
  --fandhe-arrow-y: initial;
}

[data-scope="popover"][data-part="arrow"] {
  position: absolute;
  left: var(--fandhe-arrow-x, 50%);
  top: var(--fandhe-arrow-y, 0);
  transform: translate(-50%, -50%);
}

[data-scope="popover"][data-part="arrow-tip"] {
  width: 0.5rem;
  height: 0.5rem;
  background: var(--fandhe-color-bg);
  border-left: 1px solid var(--fandhe-color-border);
  border-top: 1px solid var(--fandhe-color-border);
  transform: rotate(var(--fandhe-popover-arrow-rotate, 45deg));
}

[data-scope="popover"][data-part="content"] {
  background: var(--fandhe-color-bg);
  color: var(--fandhe-color-fg);
  border: 1px solid var(--fandhe-color-border);
  border-radius: var(--fandhe-radius-lg, 0.5rem);
  box-shadow: var(--fandhe-shadow-md, 0 4px 6px rgba(0, 0, 0, 0.15));
  padding: var(--fandhe-space-4);
  min-width: var(--fandhe-reference-width, auto);
}

[data-scope="popover"][data-part="content"] {
  opacity: 1;
  transition-property: opacity, transform, display;
  transition-duration: var(--fandhe-motion-duration-normal);
  transition-timing-function: var(--fandhe-motion-easing-standard);
  transition-behavior: allow-discrete;
}

[data-scope="popover"][data-part="title"] {
  font-size: var(--fandhe-font-font-size-lg);
  font-weight: var(--fandhe-font-font-weight-semibold);
  margin: 0 0 var(--fandhe-space-2) 0;
}

[data-scope="popover"][data-part="description"] {
  color: var(--fandhe-color-fg-muted);
  margin: 0;
}

[data-scope="popover"][data-part="close-trigger"] {
  cursor: pointer;
  color: var(--fandhe-color-fg-muted);
  background: transparent;
  border: none;
  border-radius: var(--fandhe-radius-sm);
  padding: var(--fandhe-space-1);
  --fandhe-hover-bg: var(--fandhe-color-bg-muted);
  transition-property: background;
  transition-duration: var(--fandhe-motion-duration-fast);
  transition-timing-function: var(--fandhe-motion-easing-standard);
}

[data-scope="popover"][data-part="trigger"][data-state="open"] {
  border-color: var(--fandhe-color-accent);
}

[data-scope="popover"][data-part="trigger"][data-disabled] {
  opacity: 0.5;
  cursor: not-allowed;
}

[data-scope="popover"][data-part="trigger"]:focus-visible {
  outline: var(--fandhe-focus-ring-width, 2px) solid var(--fandhe-color-focus-ring, var(--fandhe-color-accent));
  outline-offset: var(--fandhe-focus-ring-offset, 2px);
}

[data-scope="popover"][data-part="close-trigger"]:focus-visible {
  outline: var(--fandhe-focus-ring-width, 2px) solid var(--fandhe-color-focus-ring, var(--fandhe-color-accent));
  outline-offset: var(--fandhe-focus-ring-offset, 2px);
}

[data-scope="popover"][data-part="positioner"][data-side="top"] {
  --fandhe-popover-arrow-rotate: 225deg;
}

[data-scope="popover"][data-part="positioner"][data-side="left"] {
  --fandhe-popover-arrow-rotate: 135deg;
}

[data-scope="popover"][data-part="positioner"][data-side="right"] {
  --fandhe-popover-arrow-rotate: 315deg;
}

[data-scope="popover"][data-part="positioner"][data-positioned] {
  position: fixed;
  top: var(--fandhe-y, 0px);
  left: var(--fandhe-x, 0px);
  margin-top: 0;
}

[data-scope="popover"][data-part="content"][hidden] {
  opacity: 0;
  transform: scale(0.95);
}

@starting-style {
  [data-scope="popover"][data-part="content"] {
    opacity: 0;
    transform: scale(0.95);
  }
}

@media (hover: hover) {
  [data-scope="popover"][data-part="trigger"]:hover:not([data-disabled]) {
    background: var(--fandhe-hover-bg);
  }

  [data-scope="popover"][data-part="close-trigger"]:hover:not([data-disabled]) {
    background: var(--fandhe-hover-bg);
  }
}
"#;

const TOOLTIP_GOLDEN_CSS: &str = r#"[data-scope="tooltip"][data-part="root"] {
  position: relative;
}

[data-scope="tooltip"][data-part="trigger"] {
  cursor: pointer;
  background: var(--fandhe-color-bg);
  color: var(--fandhe-color-fg);
  border: 1px solid var(--fandhe-color-border);
  border-radius: var(--fandhe-radius-md, 0.375rem);
  padding: var(--fandhe-space-2) var(--fandhe-space-3);
  --fandhe-hover-bg: var(--fandhe-color-bg-muted);
  transition-property: background, border-color;
  transition-duration: var(--fandhe-motion-duration-fast);
  transition-timing-function: var(--fandhe-motion-easing-standard);
}

[data-scope="tooltip"][data-part="positioner"] {
  position: absolute;
  bottom: 100%;
  left: 0;
  z-index: var(--fandhe-z-index-tooltip, 1100);
  margin-bottom: var(--fandhe-space-1);
  --fandhe-tooltip-arrow-rotate: 225deg;
  --fandhe-tooltip-arrow-x: 50%;
  --fandhe-tooltip-arrow-y: 100%;
  --fandhe-arrow-x: initial;
  --fandhe-arrow-y: initial;
}

[data-scope="tooltip"][data-part="content"] {
  background: var(--fandhe-color-fg);
  color: var(--fandhe-color-bg);
  font-size: var(--fandhe-font-font-size-sm);
  border-radius: var(--fandhe-radius-sm, 0.25rem);
  box-shadow: var(--fandhe-shadow-sm);
  padding: var(--fandhe-space-1) var(--fandhe-space-2);
  max-width: 20rem;
}

[data-scope="tooltip"][data-part="content"] {
  opacity: 1;
  transition-property: opacity, transform, display;
  transition-duration: var(--fandhe-motion-duration-fast);
  transition-timing-function: var(--fandhe-motion-easing-standard);
  transition-behavior: allow-discrete;
}

[data-scope="tooltip"][data-part="arrow"] {
  left: var(--fandhe-arrow-x, var(--fandhe-tooltip-arrow-x, 50%));
  top: var(--fandhe-arrow-y, var(--fandhe-tooltip-arrow-y, 100%));
  position: absolute;
  transform: translate(-50%, -50%);
}

[data-scope="tooltip"][data-part="arrow-tip"] {
  width: 0.5rem;
  height: 0.5rem;
  background: var(--fandhe-color-fg);
  transform: rotate(var(--fandhe-tooltip-arrow-rotate, 225deg));
}

[data-scope="tooltip"][data-part="positioner"][data-side="bottom"] {
  top: 100%;
  bottom: auto;
  margin-bottom: 0;
  margin-top: var(--fandhe-space-1);
  --fandhe-tooltip-arrow-rotate: 45deg;
  --fandhe-tooltip-arrow-x: 50%;
  --fandhe-tooltip-arrow-y: 0;
}

[data-scope="tooltip"][data-part="positioner"][data-side="left"] {
  top: 0;
  bottom: auto;
  left: auto;
  right: 100%;
  margin-bottom: 0;
  margin-right: var(--fandhe-space-1);
  --fandhe-tooltip-arrow-rotate: 135deg;
  --fandhe-tooltip-arrow-x: 100%;
  --fandhe-tooltip-arrow-y: 50%;
}

[data-scope="tooltip"][data-part="positioner"][data-side="right"] {
  top: 0;
  bottom: auto;
  left: 100%;
  margin-bottom: 0;
  margin-left: var(--fandhe-space-1);
  --fandhe-tooltip-arrow-rotate: 315deg;
  --fandhe-tooltip-arrow-x: 0;
  --fandhe-tooltip-arrow-y: 50%;
}

[data-scope="tooltip"][data-part="positioner"][data-positioned] {
  position: fixed;
  top: var(--fandhe-y, 0px);
  left: var(--fandhe-x, 0px);
  bottom: auto;
  right: auto;
  margin: 0;
}

[data-scope="tooltip"][data-part="trigger"][data-disabled] {
  opacity: 0.5;
  cursor: not-allowed;
}

[data-scope="tooltip"][data-part="trigger"]:focus-visible {
  outline: var(--fandhe-focus-ring-width, 2px) solid var(--fandhe-color-focus-ring, var(--fandhe-color-accent));
  outline-offset: var(--fandhe-focus-ring-offset, 2px);
}

[data-scope="tooltip"][data-part="content"][hidden] {
  opacity: 0;
  transform: scale(0.95);
}

@starting-style {
  [data-scope="tooltip"][data-part="content"] {
    opacity: 0;
    transform: scale(0.95);
  }
}

@media (hover: hover) {
  [data-scope="tooltip"][data-part="trigger"]:hover:not([data-disabled]) {
    background: var(--fandhe-hover-bg);
  }
}
"#;

#[test]
fn popover_stylesheet_matches_golden_fixture() {
    assert_eq!(popover::stylesheet(), POPOVER_GOLDEN_CSS);
}

#[test]
fn tooltip_stylesheet_matches_golden_fixture() {
    assert_eq!(tooltip::stylesheet(), TOOLTIP_GOLDEN_CSS);
}

#[test]
fn stylesheets_are_byte_identical_across_calls() {
    // recipe_determinism.rs と同観点: 独立呼び出し間でバイト単位の一致を固定する。
    assert_eq!(popover::stylesheet(), popover::stylesheet());
    assert_eq!(tooltip::stylesheet(), tooltip::stylesheet());
}
