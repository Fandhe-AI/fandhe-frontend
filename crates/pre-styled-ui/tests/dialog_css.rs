//! styled Dialog（`size` variant 展開）の決定的 CSS 出力ゴールデンテスト。
//! `crates/pre-styled-ui/tests/switch_css.rs` と同じ golden fixture 方式で、`stylesheet()` の CSS 全文を
//! バイト単位で固定し、出力順（base → variants → states）の崩れや意図しない宣言の追加・欠落を検知する。
//!
//! - `content`/`title` の寸法・書体は `root` の `size` variant が登録する root スコープ CSS custom
//!   property（`--fandhe-dialog-content-padding`/`-content-max-width`/`-title-font-size`）を
//!   `var(..., <Md 既定値>)` で参照する。フォールバックは固定値と同一で、headless 直接利用時の
//!   外観を保つ。dialog は `color-palette` 軸を持たない。
//! - 外枠パート: trigger はボタン化（背景・枠・角丸・padding・hover surface・transition）、backdrop は
//!   `--fandhe-color-bg-overlay`/`--fandhe-z-index-overlay`、positioner は `--fandhe-z-index-modal`、content は
//!   `--fandhe-radius-lg` + `--fandhe-shadow-lg`（`crates/pre-styled-ui/src/dialog.rs` rustdoc）。
//! - 内部パート（`title`/`description`/`close-trigger`、`dialog.rs` 冒頭 rustdoc「内部パートのスタイル調整」節）:
//!   `close-trigger` は text variant（`[data-variant="text"]`）の state 規則と `box-sizing: border-box`、
//!   `title` の `padding-inline-end` は `calc(var(--fandhe-space-8) + var(--fandhe-space-2))`
//!   （close-trigger の実占有幅 + 絶対配置の inset 分）。
//! - content/backdrop の開閉は presence（enter/exit）で、旧 `data-state` 連動の静的切替は持たない。
//!   `transition-property` による開閉トランジションは headless 層の `hidden` 即時付与契約と
//!   両立しないため追加しない（同 rustdoc「開閉トランジションを追加しない理由」節）。
//! - pre-styled-only の `footer`（alert-dialog 構成のアクション列、9 番目の part。「alert-dialog 構成」節）と
//!   `body`（スクロール可能コンテンツ、10 番目の part。「pre-styled-only `body` パート」節）。

use fandhe_frontend_pre_styled_ui::dialog;

const DIALOG_GOLDEN_CSS: &str = r#"[data-scope="dialog"][data-part="trigger"] {
  background: var(--fandhe-color-bg);
  border: 1px solid var(--fandhe-color-border);
  border-radius: var(--fandhe-radius-md);
  padding: var(--fandhe-space-2) var(--fandhe-space-3);
  cursor: pointer;
  color: var(--fandhe-color-fg);
  --fandhe-hover-bg: var(--fandhe-color-bg-muted);
  transition-property: background, border-color;
  transition-duration: var(--fandhe-motion-duration-fast);
  transition-timing-function: var(--fandhe-motion-easing-standard);
}

[data-scope="dialog"][data-part="backdrop"] {
  position: fixed;
  inset: 0;
  z-index: var(--fandhe-z-index-overlay, 1000);
  background: var(--fandhe-color-bg-overlay, rgba(0, 0, 0, 0.4));
}

[data-scope="dialog"][data-part="backdrop"] {
  opacity: 1;
  transition-property: opacity, display;
  transition-duration: var(--fandhe-motion-duration-slow);
  transition-timing-function: var(--fandhe-motion-easing-standard);
  transition-behavior: allow-discrete;
}

[data-scope="dialog"][data-part="positioner"] {
  position: fixed;
  inset: 0;
  z-index: var(--fandhe-z-index-modal, 1001);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: var(--fandhe-space-4);
}

[data-scope="dialog"][data-part="content"] {
  position: relative;
  background: var(--fandhe-color-bg);
  color: var(--fandhe-color-fg);
  border-radius: var(--fandhe-radius-lg, 0.5rem);
  box-shadow: var(--fandhe-shadow-lg);
  padding: var(--fandhe-dialog-content-padding, var(--fandhe-space-6));
  max-width: var(--fandhe-dialog-content-max-width, 32rem);
  width: 100%;
}

[data-scope="dialog"][data-part="content"] {
  opacity: 1;
  transition-property: opacity, transform, display;
  transition-duration: var(--fandhe-motion-duration-slow);
  transition-timing-function: var(--fandhe-motion-easing-standard);
  transition-behavior: allow-discrete;
}

[data-scope="dialog"][data-part="title"] {
  font-size: var(--fandhe-dialog-title-font-size, var(--fandhe-font-font-size-lg));
  font-weight: var(--fandhe-font-font-weight-semibold);
  line-height: var(--fandhe-font-line-height-tight);
  margin: 0 0 var(--fandhe-space-2) 0;
  padding-inline-end: calc(var(--fandhe-space-8) + var(--fandhe-space-2));
}

[data-scope="dialog"][data-part="description"] {
  color: var(--fandhe-color-fg-muted);
  line-height: var(--fandhe-font-line-height-normal);
  margin: 0 0 var(--fandhe-space-4) 0;
}

[data-scope="dialog"][data-part="body"] {
  overflow-y: auto;
  max-height: 50vh;
  overscroll-behavior: contain;
}

[data-scope="dialog"][data-part="footer"] {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: var(--fandhe-space-3);
  margin-block-start: var(--fandhe-space-4);
}

[data-scope="dialog"][data-part="close-trigger"] {
  position: absolute;
  inset-block-start: var(--fandhe-space-2);
  inset-inline-end: var(--fandhe-space-2);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  box-sizing: border-box;
  width: var(--fandhe-space-8);
  height: var(--fandhe-space-8);
  overflow: hidden;
  border: none;
  border-radius: var(--fandhe-radius-sm);
  background: transparent;
  padding: var(--fandhe-space-1);
  cursor: pointer;
  color: var(--fandhe-color-fg-muted);
  --fandhe-hover-bg: var(--fandhe-color-bg-muted);
  transition-property: background;
  transition-duration: var(--fandhe-motion-duration-fast);
  transition-timing-function: var(--fandhe-motion-easing-standard);
}

[data-scope="dialog"][data-part="root"].fd-dialog--size-xs {
  --fandhe-dialog-content-padding: var(--fandhe-space-2);
  --fandhe-dialog-content-max-width: 16rem;
  --fandhe-dialog-title-font-size: var(--fandhe-font-font-size-sm);
}

[data-scope="dialog"][data-part="root"].fd-dialog--size-sm {
  --fandhe-dialog-content-padding: var(--fandhe-space-4);
  --fandhe-dialog-content-max-width: 24rem;
  --fandhe-dialog-title-font-size: var(--fandhe-font-font-size-md);
}

[data-scope="dialog"][data-part="root"].fd-dialog--size-md {
  --fandhe-dialog-content-padding: var(--fandhe-space-6);
  --fandhe-dialog-content-max-width: 32rem;
  --fandhe-dialog-title-font-size: var(--fandhe-font-font-size-lg);
}

[data-scope="dialog"][data-part="root"].fd-dialog--size-lg {
  --fandhe-dialog-content-padding: var(--fandhe-space-8);
  --fandhe-dialog-content-max-width: 42rem;
  --fandhe-dialog-title-font-size: var(--fandhe-font-font-size-xl);
}

[data-scope="dialog"][data-part="root"].fd-dialog--size-xl {
  --fandhe-dialog-content-padding: var(--fandhe-space-10);
  --fandhe-dialog-content-max-width: 52rem;
  --fandhe-dialog-title-font-size: var(--fandhe-font-font-size-2xl);
}

[data-scope="dialog"][data-part="content"][hidden] {
  opacity: 0;
  transform: scale(0.95);
}

[data-scope="dialog"][data-part="backdrop"][hidden] {
  opacity: 0;
}

[data-scope="dialog"][data-part="positioner"][hidden] {
  display: none;
}

[data-scope="dialog"][data-part="trigger"]:focus-visible {
  outline: var(--fandhe-focus-ring-width, 2px) solid var(--fandhe-color-focus-ring, var(--fandhe-color-accent));
  outline-offset: var(--fandhe-focus-ring-offset, 2px);
}

[data-scope="dialog"][data-part="close-trigger"]:focus-visible {
  outline: var(--fandhe-focus-ring-width, 2px) solid var(--fandhe-color-focus-ring, var(--fandhe-color-accent));
  outline-offset: var(--fandhe-focus-ring-offset, 2px);
}

[data-scope="dialog"][data-part="close-trigger"][data-variant="text"] {
  position: static;
  inset-block-start: auto;
  inset-inline-end: auto;
  box-sizing: border-box;
  width: auto;
  height: auto;
  overflow: visible;
  background: var(--fandhe-color-bg);
  border: 1px solid var(--fandhe-color-border);
  border-radius: var(--fandhe-radius-md);
  padding: var(--fandhe-space-2) var(--fandhe-space-3);
  color: var(--fandhe-color-fg);
}

[data-scope="dialog"][data-part="footer"][data-subtle] {
  background: var(--fandhe-color-bg-subtle);
  margin-inline: calc(-1 * var(--fandhe-dialog-content-padding, var(--fandhe-space-6)));
  margin-block-end: calc(-1 * var(--fandhe-dialog-content-padding, var(--fandhe-space-6)));
  padding-block: var(--fandhe-space-3);
  padding-inline: var(--fandhe-dialog-content-padding, var(--fandhe-space-6));
  border-end-start-radius: var(--fandhe-radius-lg, 0.5rem);
  border-end-end-radius: var(--fandhe-radius-lg, 0.5rem);
}

@starting-style {
  [data-scope="dialog"][data-part="content"] {
    opacity: 0;
    transform: scale(0.95);
  }

  [data-scope="dialog"][data-part="backdrop"] {
    opacity: 0;
  }
}

@media (hover: hover) {
  [data-scope="dialog"][data-part="close-trigger"]:hover:not([data-disabled]) {
    background: var(--fandhe-hover-bg);
  }

  [data-scope="dialog"][data-part="trigger"]:hover:not([data-disabled]) {
    background: var(--fandhe-hover-bg);
  }
}
"#;

#[test]
fn dialog_stylesheet_matches_golden_fixture() {
    assert_eq!(dialog::stylesheet(), DIALOG_GOLDEN_CSS);
}

#[test]
fn stylesheet_is_byte_identical_across_calls() {
    assert_eq!(dialog::stylesheet(), dialog::stylesheet());
}

#[test]
fn stylesheet_never_contains_style_breakout_sequences() {
    let css = dialog::stylesheet();
    assert!(!css.contains("</style"));
    assert!(!css.contains('<'));
}

/// イシュー #3127: footer の `data-subtle`（淡色背景 opt-in）のセレクタが
/// 出力されることを固定する。
#[test]
fn dialog_css_declares_footer_subtle_state_selector() {
    let css = dialog::stylesheet();
    assert!(css.contains(r#"[data-scope="dialog"][data-part="footer"][data-subtle]"#));
}
