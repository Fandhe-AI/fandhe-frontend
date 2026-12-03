//! styled RadioGroup（`size`/`palette` variant、`data-focus-visible` フォーカスリング反映）の決定的
//! CSS 出力ゴールデンテスト。
//!
//! `crates/pre-styled-ui/tests/switch_css.rs` と同じ golden fixture 方式で、`stylesheet()` が返す
//! CSS 全文をバイト単位で固定する。出力順（base → variants → compound → states）の崩れや
//! 意図しない宣言の追加・欠落を検知する。
//!
//! - root/item/item-control: hover・transition・disabled の canonical 化、`data-invalid` 反映、
//!   box-sizing、focus ring の palette 統一。
//! - size バリアントは `size_variants` 経由の一括登録（xs/sm は 4px 格子）。`root`/`item` の gap は
//!   size 連動 custom property、horizontal orientation は折り返し、`label`/`item-text` は型階層を持つ。
//! - `root` の `[data-disabled]` 規則は登録せず、対応する CSS ブロック自体を出力しない。`item` base が
//!   独立に `cursor: pointer` を宣言するため root 側の `cursor: not-allowed` は item 要素上では
//!   カスケードで無効化され隙間にしか表示されない。custom property 経由の伝播案も、
//!   `crate::checkbox_group` が撤回した同型の伝播と同じく「CSS だけでは disabled の実効性を偽装できない」
//!   ため不採用（`radio_group.rs` の `root()` disabled 状態コメント参照）。

use fandhe_frontend_pre_styled_ui::radio_group;

const RADIO_GROUP_GOLDEN_CSS: &str = r#"[data-scope="radio-group"][data-part="root"] {
  display: flex;
  flex-direction: column;
  gap: var(--fandhe-radio-group-gap, var(--fandhe-space-1));
}

[data-scope="radio-group"][data-part="label"] {
  display: block;
  color: var(--fandhe-color-fg);
  font-size: var(--fandhe-radio-group-font-size, var(--fandhe-font-font-size-sm));
  font-weight: var(--fandhe-font-font-weight-medium);
  line-height: var(--fandhe-font-line-height-normal);
  margin-bottom: var(--fandhe-space-1);
  flex-basis: var(--fandhe-radio-group-label-basis, auto);
  flex-shrink: 0;
}

[data-scope="radio-group"][data-part="item"] {
  display: flex;
  align-items: center;
  gap: var(--fandhe-radio-group-item-gap, var(--fandhe-space-2));
  cursor: pointer;
  width: fit-content;
}

[data-scope="radio-group"][data-part="item-control"] {
  display: inline-flex;
  box-sizing: border-box;
  width: var(--fandhe-radio-group-control-size, 1rem);
  height: var(--fandhe-radio-group-control-size, 1rem);
  border: 1px solid var(--fandhe-color-border);
  border-radius: 50%;
  background: var(--fandhe-color-bg);
  flex-shrink: 0;
  --fandhe-hover-bg: var(--fandhe-color-bg-muted);
}

[data-scope="radio-group"][data-part="item-control"] {
  transition-property: background, border-color;
  transition-duration: var(--fandhe-motion-duration-fast);
  transition-timing-function: var(--fandhe-motion-easing-standard);
}

[data-scope="radio-group"][data-part="item-text"] {
  color: var(--fandhe-color-fg);
  font-size: var(--fandhe-radio-group-font-size, var(--fandhe-font-font-size-sm));
  line-height: var(--fandhe-font-line-height-normal);
  user-select: none;
}

[data-scope="radio-group"][data-part="item-hidden-input"] {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  margin: -1px;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  white-space: nowrap;
  border: 0;
}

[data-scope="radio-group"][data-part="root"].fd-radio-group--size-xs {
  --fandhe-radio-group-control-size: 0.75rem;
  --fandhe-radio-group-dot-inset: 1px;
  --fandhe-radio-group-font-size: var(--fandhe-font-font-size-xs);
  --fandhe-radio-group-item-gap: var(--fandhe-space-1);
  --fandhe-radio-group-gap: var(--fandhe-space-0-5);
}

[data-scope="radio-group"][data-part="root"].fd-radio-group--size-sm {
  --fandhe-radio-group-control-size: 0.875rem;
  --fandhe-radio-group-dot-inset: 2px;
  --fandhe-radio-group-font-size: var(--fandhe-font-font-size-sm);
  --fandhe-radio-group-item-gap: var(--fandhe-space-1-5);
  --fandhe-radio-group-gap: var(--fandhe-space-1);
}

[data-scope="radio-group"][data-part="root"].fd-radio-group--size-md {
  --fandhe-radio-group-control-size: 1rem;
  --fandhe-radio-group-dot-inset: 3px;
  --fandhe-radio-group-font-size: var(--fandhe-font-font-size-sm);
  --fandhe-radio-group-item-gap: var(--fandhe-space-2);
  --fandhe-radio-group-gap: var(--fandhe-space-1);
}

[data-scope="radio-group"][data-part="root"].fd-radio-group--size-lg {
  --fandhe-radio-group-control-size: 1.25rem;
  --fandhe-radio-group-dot-inset: 4px;
  --fandhe-radio-group-font-size: var(--fandhe-font-font-size-md);
  --fandhe-radio-group-item-gap: var(--fandhe-space-2-5);
  --fandhe-radio-group-gap: var(--fandhe-space-1-5);
}

[data-scope="radio-group"][data-part="root"].fd-radio-group--size-xl {
  --fandhe-radio-group-control-size: 1.5rem;
  --fandhe-radio-group-dot-inset: 5px;
  --fandhe-radio-group-font-size: var(--fandhe-font-font-size-lg);
  --fandhe-radio-group-item-gap: var(--fandhe-space-3);
  --fandhe-radio-group-gap: var(--fandhe-space-2);
}

[data-scope="radio-group"][data-part="root"].fd-radio-group--color-palette-accent {
  --fandhe-palette: var(--fandhe-color-accent);
  --fandhe-palette-emphasized: var(--fandhe-color-accent-emphasized);
  --fandhe-palette-fg: var(--fandhe-color-accent-fg);
  --fandhe-palette-subtle: var(--fandhe-color-accent-subtle);
  --fandhe-palette-muted: var(--fandhe-color-accent-muted);
  --fandhe-palette-fg-subtle: var(--fandhe-color-accent-fg-subtle);
}

[data-scope="radio-group"][data-part="root"].fd-radio-group--color-palette-info {
  --fandhe-palette: var(--fandhe-color-info);
  --fandhe-palette-emphasized: var(--fandhe-color-info-emphasized);
  --fandhe-palette-fg: var(--fandhe-color-info-fg);
  --fandhe-palette-subtle: var(--fandhe-color-info-subtle);
  --fandhe-palette-muted: var(--fandhe-color-info-muted);
  --fandhe-palette-fg-subtle: var(--fandhe-color-info-fg-subtle);
}

[data-scope="radio-group"][data-part="root"].fd-radio-group--color-palette-success {
  --fandhe-palette: var(--fandhe-color-success);
  --fandhe-palette-emphasized: var(--fandhe-color-success-emphasized);
  --fandhe-palette-fg: var(--fandhe-color-success-fg);
  --fandhe-palette-subtle: var(--fandhe-color-success-subtle);
  --fandhe-palette-muted: var(--fandhe-color-success-muted);
  --fandhe-palette-fg-subtle: var(--fandhe-color-success-fg-subtle);
}

[data-scope="radio-group"][data-part="root"].fd-radio-group--color-palette-warning {
  --fandhe-palette: var(--fandhe-color-warning);
  --fandhe-palette-emphasized: var(--fandhe-color-warning-emphasized);
  --fandhe-palette-fg: var(--fandhe-color-warning-fg);
  --fandhe-palette-subtle: var(--fandhe-color-warning-subtle);
  --fandhe-palette-muted: var(--fandhe-color-warning-muted);
  --fandhe-palette-fg-subtle: var(--fandhe-color-warning-fg-subtle);
}

[data-scope="radio-group"][data-part="root"].fd-radio-group--color-palette-danger {
  --fandhe-palette: var(--fandhe-color-danger);
  --fandhe-palette-emphasized: var(--fandhe-color-danger-emphasized);
  --fandhe-palette-fg: var(--fandhe-color-danger-fg);
  --fandhe-palette-subtle: var(--fandhe-color-danger-subtle);
  --fandhe-palette-muted: var(--fandhe-color-danger-muted);
  --fandhe-palette-fg-subtle: var(--fandhe-color-danger-fg-subtle);
}

[data-scope="radio-group"][data-part="root"].fd-radio-group--color-palette-neutral {
  --fandhe-palette: var(--fandhe-color-neutral);
  --fandhe-palette-emphasized: var(--fandhe-color-neutral-emphasized);
  --fandhe-palette-fg: var(--fandhe-color-neutral-fg);
  --fandhe-palette-subtle: var(--fandhe-color-neutral-subtle);
  --fandhe-palette-muted: var(--fandhe-color-neutral-muted);
  --fandhe-palette-fg-subtle: var(--fandhe-color-neutral-fg-subtle);
}

[data-scope="radio-group"][data-part="root"][data-orientation="horizontal"] {
  flex-direction: row;
  flex-wrap: wrap;
  column-gap: var(--fandhe-space-4);
  --fandhe-radio-group-label-basis: 100%;
}

[data-scope="radio-group"][data-part="item-control"][data-state="checked"] {
  border-color: var(--fandhe-palette, var(--fandhe-color-accent));
  background: var(--fandhe-palette, var(--fandhe-color-accent));
  box-shadow: inset 0 0 0 var(--fandhe-radio-group-dot-inset, 3px) var(--fandhe-color-bg);
  --fandhe-hover-bg: var(--fandhe-palette-emphasized, var(--fandhe-color-accent-emphasized));
}

[data-scope="radio-group"][data-part="item-control"][data-invalid] {
  border-color: var(--fandhe-color-danger);
}

[data-scope="radio-group"][data-part="item"][data-disabled] {
  opacity: 0.5;
  cursor: not-allowed;
}

[data-scope="radio-group"][data-part="item"]:focus-within {
  outline: var(--fandhe-focus-ring-width, 2px) solid var(--fandhe-palette, var(--fandhe-color-focus-ring, var(--fandhe-color-accent)));
  outline-offset: var(--fandhe-focus-ring-offset, 2px);
}

[data-scope="radio-group"][data-part="item-control"][data-focus-visible] {
  outline: var(--fandhe-focus-ring-width, 2px) solid var(--fandhe-palette, var(--fandhe-color-focus-ring, var(--fandhe-color-accent)));
  outline-offset: var(--fandhe-focus-ring-offset, 2px);
}

@media (hover: hover) {
  [data-scope="radio-group"][data-part="item-control"]:hover:not([data-disabled]) {
    background: var(--fandhe-hover-bg);
  }
}
"#;

#[test]
fn radio_group_stylesheet_matches_golden_fixture() {
    assert_eq!(radio_group::stylesheet(), RADIO_GROUP_GOLDEN_CSS);
}

#[test]
fn stylesheet_is_byte_identical_across_calls() {
    // switch_css.rs / popover_tooltip_css.rs と同観点: 独立呼び出し間で
    // バイト単位の一致を固定する。
    assert_eq!(radio_group::stylesheet(), radio_group::stylesheet());
}
