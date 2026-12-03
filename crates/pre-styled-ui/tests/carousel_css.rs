//! styled Carousel の決定的 CSS 出力ゴールデンテスト。
//! `crates/pre-styled-ui/tests/select_css.rs`/`slider_css.rs` と同じ golden fixture 方式で、
//! `stylesheet()` の CSS 全文をバイト単位で固定する（更新手順は
//! `docs/internal/pre-styled-ui-golden-test-update-guide.md`）。
//!
//! `item-group` の `transform` は `--fandhe-carousel-index`（headless `Carousel::item_group` の `style` 契約、
//! `crates/headless-ui/src/carousel.rs`）を参照する。`size` variant のみで `color-palette` 軸は持たない
//! （`crate::carousel` module doc）。hover・フォーカスリング・disabled 減光・トランジションは Phase 0 共通規約。
//!
//! 縦方向（`data-orientation="vertical"`）の構造:
//! - `item-group`: `flex-direction: column`、`--fandhe-carousel-height`（既定 20rem）の確定高さ、
//!   `overflow: hidden`、`transform: none`（base の `translateX` を打ち消す）。自身は動かない静止した
//!   クリッパーで、確定高さがないと `item` の `flex: 0 0 100%`（主軸=高さ）が解決できない。`root` に確定高さを
//!   与えると兄弟 `control` が `root` の `overflow: hidden` で隠れるため、`root` は auto のまま。
//! - `item`: `translateY` とトランジションを持つ（全 `item` へ同量の `translateY` は `item-group` を動かすのと
//!   等価で、クリップ座標系は動かない。`crate::carousel` module doc「transform ベースのスライド位置表現」節）。
//! - `item` base は向きによらず `min-width: 0`/`min-height: 0`/`overflow: hidden`。これが無いと内容が大きいとき
//!   `item` が伸びて `translate` の百分率基準が `item-group` の寸法と食い違い、はみ出しが隣のスライドに出る
//!   （`crate::carousel` の `.base("item", ...)` rustdoc 参照）。

use fandhe_frontend_pre_styled_ui::carousel;

const CAROUSEL_GOLDEN_CSS: &str = r#"[data-scope="carousel"][data-part="root"] {
  position: relative;
  overflow: hidden;
}

[data-scope="carousel"][data-part="control"] {
  display: flex;
  align-items: center;
  gap: var(--fandhe-space-2);
}

[data-scope="carousel"][data-part="prev-trigger"] {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  background: var(--fandhe-color-bg);
  color: var(--fandhe-color-fg);
  border: 1px solid var(--fandhe-color-border);
  border-radius: var(--fandhe-radius-full, 9999px);
  cursor: pointer;
  width: var(--fandhe-carousel-trigger-size, 2.5rem);
  height: var(--fandhe-carousel-trigger-size, 2.5rem);
  --fandhe-hover-bg: var(--fandhe-color-bg-muted);
  transition-property: background, border-color, color;
  transition-duration: var(--fandhe-motion-duration-fast);
  transition-timing-function: var(--fandhe-motion-easing-standard);
}

[data-scope="carousel"][data-part="next-trigger"] {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  background: var(--fandhe-color-bg);
  color: var(--fandhe-color-fg);
  border: 1px solid var(--fandhe-color-border);
  border-radius: var(--fandhe-radius-full, 9999px);
  cursor: pointer;
  width: var(--fandhe-carousel-trigger-size, 2.5rem);
  height: var(--fandhe-carousel-trigger-size, 2.5rem);
  --fandhe-hover-bg: var(--fandhe-color-bg-muted);
  transition-property: background, border-color, color;
  transition-duration: var(--fandhe-motion-duration-fast);
  transition-timing-function: var(--fandhe-motion-easing-standard);
}

[data-scope="carousel"][data-part="item-group"] {
  display: flex;
  flex: 1;
  transition-property: transform;
  transition-duration: var(--fandhe-carousel-transition-duration, var(--fandhe-motion-duration-normal, 200ms));
  transition-timing-function: var(--fandhe-motion-easing-standard);
  transform: translateX(calc(var(--fandhe-carousel-index, 0) * -1 * var(--fandhe-carousel-item-basis, 100%)));
}

[data-scope="carousel"][data-part="item"] {
  flex: 0 0 var(--fandhe-carousel-item-basis, 100%);
  min-width: 0;
  min-height: 0;
  overflow: hidden;
}

[data-scope="carousel"][data-part="indicator-group"] {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: var(--fandhe-space-2);
}

[data-scope="carousel"][data-part="indicator"] {
  display: inline-block;
  background: var(--fandhe-color-bg-muted);
  border: none;
  border-radius: var(--fandhe-radius-full, 9999px);
  cursor: pointer;
  width: var(--fandhe-carousel-indicator-size, 0.5rem);
  height: var(--fandhe-carousel-indicator-size, 0.5rem);
  --fandhe-hover-bg: var(--fandhe-color-bg-emphasized);
  transition-property: background;
  transition-duration: var(--fandhe-motion-duration-fast);
  transition-timing-function: var(--fandhe-motion-easing-standard);
}

[data-scope="carousel"][data-part="root"].fd-carousel--size-xs {
  --fandhe-carousel-trigger-size: 1.5rem;
  --fandhe-carousel-indicator-size: 0.25rem;
}

[data-scope="carousel"][data-part="root"].fd-carousel--size-sm {
  --fandhe-carousel-trigger-size: 2rem;
  --fandhe-carousel-indicator-size: 0.375rem;
}

[data-scope="carousel"][data-part="root"].fd-carousel--size-md {
  --fandhe-carousel-trigger-size: 2.5rem;
  --fandhe-carousel-indicator-size: 0.5rem;
}

[data-scope="carousel"][data-part="root"].fd-carousel--size-lg {
  --fandhe-carousel-trigger-size: 3rem;
  --fandhe-carousel-indicator-size: 0.625rem;
}

[data-scope="carousel"][data-part="root"].fd-carousel--size-xl {
  --fandhe-carousel-trigger-size: 3.5rem;
  --fandhe-carousel-indicator-size: 0.75rem;
}

[data-scope="carousel"][data-part="item-group"][data-orientation="vertical"] {
  flex-direction: column;
  height: var(--fandhe-carousel-height, 20rem);
  overflow: hidden;
  transform: none;
}

[data-scope="carousel"][data-part="item"][data-orientation="vertical"] {
  transition-property: transform;
  transition-duration: var(--fandhe-carousel-transition-duration, var(--fandhe-motion-duration-normal, 200ms));
  transition-timing-function: var(--fandhe-motion-easing-standard);
  transform: translateY(calc(var(--fandhe-carousel-index, 0) * -100%));
}

[data-scope="carousel"][data-part="prev-trigger"][data-disabled] {
  opacity: 0.5;
  cursor: not-allowed;
}

[data-scope="carousel"][data-part="next-trigger"][data-disabled] {
  opacity: 0.5;
  cursor: not-allowed;
}

[data-scope="carousel"][data-part="prev-trigger"]:focus-visible {
  outline: var(--fandhe-focus-ring-width, 2px) solid var(--fandhe-color-focus-ring, var(--fandhe-color-accent));
  outline-offset: var(--fandhe-focus-ring-offset, 2px);
}

[data-scope="carousel"][data-part="next-trigger"]:focus-visible {
  outline: var(--fandhe-focus-ring-width, 2px) solid var(--fandhe-color-focus-ring, var(--fandhe-color-accent));
  outline-offset: var(--fandhe-focus-ring-offset, 2px);
}

[data-scope="carousel"][data-part="indicator"][data-current] {
  background: var(--fandhe-color-accent);
}

[data-scope="carousel"][data-part="indicator"]:focus-visible {
  outline: var(--fandhe-focus-ring-width, 2px) solid var(--fandhe-color-focus-ring, var(--fandhe-color-accent));
  outline-offset: var(--fandhe-focus-ring-offset, 2px);
}

@media (hover: hover) {
  [data-scope="carousel"][data-part="prev-trigger"]:hover:not([data-disabled]) {
    background: var(--fandhe-hover-bg);
  }

  [data-scope="carousel"][data-part="next-trigger"]:hover:not([data-disabled]) {
    background: var(--fandhe-hover-bg);
  }

  [data-scope="carousel"][data-part="indicator"]:hover:not([data-disabled]):not([data-current]) {
    background: var(--fandhe-hover-bg);
  }
}
"#;

#[test]
fn carousel_stylesheet_matches_golden_css() {
    assert_eq!(carousel::stylesheet(), CAROUSEL_GOLDEN_CSS);
}

#[test]
fn carousel_stylesheet_is_deterministic_across_calls() {
    assert_eq!(carousel::stylesheet(), carousel::stylesheet());
}
