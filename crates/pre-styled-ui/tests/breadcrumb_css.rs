//! styled Breadcrumb（`size`/`variant` variant 展開）の決定的 CSS 出力ゴールデンテスト。
//! `crates/pre-styled-ui/tests/accordion_css.rs` と同じ golden fixture 方式で、`stylesheet()` が返す
//! CSS 全文をバイト単位で固定し、出力順（base → variants → states）の崩れや意図しない宣言の
//! 追加・欠落を検知する。
//!
//! - `list`/`item` の `gap` はトークン化（`var(--fandhe-space-1-5, 0.375rem)`）。`Theme::empty()` 系
//!   カスタムテーマでの後方互換のためフォールバック値を明示する。
//! - `link` は hover（`@media (hover: hover)` 集約出力、`fg-muted` → `fg`）・キーボードフォーカスリング
//!   （`focus_ring_declarations(Token, Outside)`）・色 transition・フォーカスリング形状のための
//!   `border-radius` を持つ。
//! - 意図的に追随しない差分（size 5 段維持・colorPalette 軸不採用・disabled 状態なし・非対話 slot への
//!   hover なし）は `crates/pre-styled-ui/src/breadcrumb.rs` モジュール doc「参考サイト基準への調整
//!   （イシュー #1517）」節に記録する。
//! - `list` は `overflow-wrap: break-word`（shadcn `BreadcrumbList` の `break-words` 相当）。
//! - `item`/`link`/`current-link` は flex item（`min-width` 初期値 `auto`）で、`overflow-wrap` だけでは
//!   長いラベルの折り返し候補が幅計算に含まれず溢れるため、3 パーツとも `min-width: 0`。
//! - `list` は `SlotRecipe::breakpoint`（`crates/pre-styled-ui/src/recipe.rs`）の最初の消費者で、
//!   states の後・`@media (hover: hover)` の前に `@media (min-width: 640px) { ... }` が 1 つ出る
//!   （shadcn `BreadcrumbList` の `sm:gap-2.5` 相当）。詳細は `breadcrumb.rs` モジュール doc
//!   「breakpoint 初適用（イシュー #2198）」節。

use fandhe_frontend_pre_styled_ui::breadcrumb;

const BREADCRUMB_GOLDEN_CSS: &str = r#"[data-scope="breadcrumb"][data-part="list"] {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--fandhe-space-1-5, 0.375rem);
  list-style: none;
  margin: 0;
  padding: 0;
  font-size: var(--fandhe-breadcrumb-font-size, var(--fandhe-font-font-size-md));
  overflow-wrap: break-word;
}

[data-scope="breadcrumb"][data-part="item"] {
  display: inline-flex;
  align-items: center;
  gap: var(--fandhe-space-1-5, 0.375rem);
  min-width: 0;
}

[data-scope="breadcrumb"][data-part="link"] {
  color: var(--fandhe-color-fg-muted);
  text-decoration: var(--fandhe-breadcrumb-link-text-decoration, none);
  border-radius: var(--fandhe-radius-sm, 0.25rem);
  min-width: 0;
}

[data-scope="breadcrumb"][data-part="link"] {
  transition-property: color;
  transition-duration: var(--fandhe-motion-duration-fast);
  transition-timing-function: var(--fandhe-motion-easing-standard);
}

[data-scope="breadcrumb"][data-part="current-link"] {
  color: var(--fandhe-color-fg);
  font-weight: var(--fandhe-font-font-weight-medium);
  min-width: 0;
}

[data-scope="breadcrumb"][data-part="separator"] {
  display: inline-flex;
  align-items: center;
  color: var(--fandhe-color-fg-subtle);
}

[data-scope="breadcrumb"][data-part="ellipsis"] {
  display: inline-flex;
  align-items: center;
  color: var(--fandhe-color-fg-subtle);
}

[data-scope="breadcrumb"][data-part="root"].fd-breadcrumb--size-xs {
  --fandhe-breadcrumb-font-size: var(--fandhe-font-font-size-xs);
}

[data-scope="breadcrumb"][data-part="root"].fd-breadcrumb--size-sm {
  --fandhe-breadcrumb-font-size: var(--fandhe-font-font-size-sm);
}

[data-scope="breadcrumb"][data-part="root"].fd-breadcrumb--size-md {
  --fandhe-breadcrumb-font-size: var(--fandhe-font-font-size-md);
}

[data-scope="breadcrumb"][data-part="root"].fd-breadcrumb--size-lg {
  --fandhe-breadcrumb-font-size: var(--fandhe-font-font-size-lg);
}

[data-scope="breadcrumb"][data-part="root"].fd-breadcrumb--size-xl {
  --fandhe-breadcrumb-font-size: var(--fandhe-font-font-size-xl);
}

[data-scope="breadcrumb"][data-part="root"].fd-breadcrumb--variant-plain {
  --fandhe-breadcrumb-link-text-decoration: none;
}

[data-scope="breadcrumb"][data-part="root"].fd-breadcrumb--variant-underline {
  --fandhe-breadcrumb-link-text-decoration: underline;
}

[data-scope="breadcrumb"][data-part="link"]:focus-visible {
  outline: var(--fandhe-focus-ring-width, 2px) solid var(--fandhe-color-focus-ring, var(--fandhe-color-accent));
  outline-offset: var(--fandhe-focus-ring-offset, 2px);
}

@media (min-width: 640px) {
  [data-scope="breadcrumb"][data-part="list"] {
    gap: var(--fandhe-space-2-5, 0.625rem);
  }
}

@media (hover: hover) {
  [data-scope="breadcrumb"][data-part="link"]:hover:not([data-disabled]) {
    color: var(--fandhe-color-fg);
  }
}
"#;

#[test]
fn breadcrumb_stylesheet_matches_golden_fixture() {
    assert_eq!(breadcrumb::stylesheet(), BREADCRUMB_GOLDEN_CSS);
}

#[test]
fn stylesheet_is_byte_identical_across_calls() {
    assert_eq!(breadcrumb::stylesheet(), breadcrumb::stylesheet());
}

#[test]
fn stylesheet_never_contains_style_breakout_sequences() {
    let css = breadcrumb::stylesheet();
    assert!(!css.contains("</style"));
    assert!(!css.contains('<'));
}
