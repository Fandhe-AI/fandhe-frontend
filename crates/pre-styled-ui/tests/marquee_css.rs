//! styled Marquee（`docs/policy/intentional-non-adoption.md` §3.24 の再導入）の決定的 CSS 出力
//! ゴールデンテスト。
//!
//! `crates/pre-styled-ui/tests/skeleton_css.rs` と同じ golden fixture 方式で、`css()` が返す CSS 全文を
//! バイト単位で固定する。`direction` variant ごとの規則・`@keyframes`・`:hover`/`:focus-within` の
//! 常時一時停止規則・`@media (prefers-reduced-motion: reduce)` を含む全文の出力順の崩れや、
//! 意図しない宣言の追加・欠落を検知する。
//!
//! - `gap` のフォールバックは `var(--fandhe-space-4)`（テーマトークン経由）。
//! - `root` は両端フェード用の `mask-image`（`--fandhe-marquee-fade`、既定 `0px`）と、コンテンツ枠
//!   （`position: relative`・`box-sizing: border-box`・`padding: var(--fandhe-marquee-padding, 0)`）を持つ。
//! - `@media (prefers-reduced-motion: reduce)` は静止時に折り返して全文表示し、両端フェードを解除する
//!   （`crates/pre-styled-ui/src/marquee.rs` モジュール doc「イシュー #1583」節）。ブロック内の
//!   `item` は `overflow-wrap: anywhere`・`word-break: break-word`（互換フォールバック）を持つ。
//!   `flex-wrap: wrap`/`min-width: 0` だけでは空白を含まない長文（URL・識別子等）に改行機会が生まれず、
//!   `root` の `overflow: hidden` により静止時にも末尾がクリップされるため。

use fandhe_frontend_pre_styled_ui::marquee;

const MARQUEE_GOLDEN_CSS: &str = r#"[data-scope="marquee"][data-part="root"] {
  display: flex;
  overflow: hidden;
  gap: var(--fandhe-marquee-gap, var(--fandhe-space-4));
  mask-image: linear-gradient(to right, transparent, black var(--fandhe-marquee-fade, 0px), black calc(100% - var(--fandhe-marquee-fade, 0px)), transparent);
  position: relative;
  box-sizing: border-box;
  padding: var(--fandhe-marquee-padding, 0);
}

[data-scope="marquee"][data-part="content"] {
  display: flex;
  flex: none;
  align-items: center;
  min-width: max-content;
  gap: var(--fandhe-marquee-gap, var(--fandhe-space-4));
  animation: fd-marquee-scroll var(--fandhe-marquee-duration, 20s) linear infinite;
  animation-direction: var(--fandhe-marquee-direction, normal);
}

[data-scope="marquee"][data-part="item"] {
  flex: none;
}

[data-scope="marquee"][data-part="root"].fd-marquee--direction-start {
  --fandhe-marquee-direction: normal;
}

[data-scope="marquee"][data-part="root"].fd-marquee--direction-end {
  --fandhe-marquee-direction: reverse;
}

@keyframes fd-marquee-scroll {
  from {
    transform: translateX(0);
  }
  to {
    transform: translateX(calc(-100% - var(--fandhe-marquee-gap, var(--fandhe-space-4))));
  }
}

[data-scope="marquee"][data-part="root"]:hover [data-part="content"],
[data-scope="marquee"][data-part="root"]:focus-within [data-part="content"] {
  animation-play-state: paused;
}

@media (prefers-reduced-motion: reduce) {
  [data-scope="marquee"][data-part="content"] {
    animation: none;
    min-width: 0;
    flex: 1 1 auto;
    flex-wrap: wrap;
  }

  [data-scope="marquee"][data-part="content"][aria-hidden="true"] {
    display: none;
  }

  [data-scope="marquee"][data-part="item"] {
    flex: 0 1 auto;
    min-width: 0;
    overflow-wrap: anywhere;
    word-break: break-word;
  }

  [data-scope="marquee"][data-part="root"] {
    mask-image: none;
  }
}
"#;

#[test]
fn marquee_css_matches_golden_fixture_byte_for_byte() {
    assert_eq!(marquee::css(), MARQUEE_GOLDEN_CSS);
}

#[test]
fn marquee_css_never_contains_external_resource_references() {
    assert!(!marquee::css().contains("url("));
}
