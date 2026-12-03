//! styled `charts::bar_segment` の決定的 CSS 出力ゴールデンテスト。
//!
//! `crates/pre-styled-ui/tests/scroll_area_css.rs` と同型の golden fixture テスト
//! （`docs/internal/pre-styled-ui-golden-test-update-guide.md` §2.1 方式 (a) バイト一致）。
//! `charts::bar_segment` は同ガイド §3.3「charts 内部パーツ」に該当し、共有ファイル
//! `charts_parts_css.rs`（`charts::axis`/`grid`/`legend`/`tooltip` 用）へは追記せず、
//! `bar_chart`/`bar_list` と同様に部品単位の独立ファイルとする。
//!
//! `crate::charts::bar_segment` モジュール冒頭 rustdoc「参考サイト基準への調整（イシュー #1592）」節を
//! 正として、出力全体をバイト単位で固定する。更新手順は上記ガイド §5
//! （`#[ignore]` 追加・`contains` への緩和は禁止、`.claude/rules/coding-rust.md`「テスト」節）。
//!
//! `segment` の区切り線:
//! - 通常フローに参加しない絶対配置の `segment-divider` slot（`segment` の子。値 0 と最後の可視〔正値〕
//!   segment では生成しない）で表現する。`border-inline-end`/`box-shadow`/`:last-child` や
//!   `data-fandhe-bar-segment-end`/`-empty` 存在属性は使わない（RTL での物理右辺固定、
//!   ゼロ値末尾の誤判定、極小な正値 segment が `border-box` の border 幅より小さくできず
//!   比率を崩すことを避けるため）。
//! - `segment` は `overflow: hidden` で `segment-divider` の描画を自身の実描画幅の内側へクリップする
//!   （1px 未満の極小な正値 segment で区切り線が隣接領域へ張り出し、隣の色を上書きするのを防ぐ）。

use fandhe_frontend_pre_styled_ui::charts::bar_segment;

const BAR_SEGMENT_GOLDEN_CSS: &str = r#"[data-scope="bar-segment"][data-part="root"] {
  display: flex;
  flex-direction: column;
  gap: var(--fandhe-space-3, 0.75rem);
  width: 100%;
}

[data-scope="bar-segment"][data-part="bar"] {
  display: flex;
  width: 100%;
  height: var(--fandhe-bar-segment-bar-height, 0.75rem);
  border-radius: var(--fandhe-radius-sm);
  background: var(--fandhe-color-bg-muted);
  overflow: hidden;
}

[data-scope="bar-segment"][data-part="segment"] {
  height: 100%;
  width: var(--fandhe-bar-segment-percent, 0%);
  position: relative;
  overflow: hidden;
}

[data-scope="bar-segment"][data-part="segment-divider"] {
  position: absolute;
  inset-block: 0;
  inset-inline-end: 0;
  width: 1px;
  background: var(--fandhe-color-bg);
  pointer-events: none;
}

[data-scope="bar-segment"][data-part="legend"] {
  display: flex;
  flex-wrap: wrap;
  gap: var(--fandhe-space-3, 0.75rem) var(--fandhe-space-4, 1rem);
}

[data-scope="bar-segment"][data-part="legend-item"] {
  display: inline-flex;
  align-items: center;
  gap: var(--fandhe-space-2, 0.5rem);
  font-size: var(--fandhe-font-font-size-sm);
}

[data-scope="bar-segment"][data-part="legend-marker"] {
  width: 0.75rem;
  height: 0.75rem;
  border-radius: var(--fandhe-radius-full, 9999px);
  flex-shrink: 0;
}

[data-scope="bar-segment"][data-part="legend-label"] {
  color: var(--fandhe-color-fg);
}

[data-scope="bar-segment"][data-part="legend-value"] {
  color: var(--fandhe-color-fg-muted);
  font-variant-numeric: tabular-nums;
}
"#;

#[test]
fn bar_segment_css_matches_golden_fixture() {
    assert_eq!(bar_segment::css(), BAR_SEGMENT_GOLDEN_CSS);
}

#[test]
fn css_is_byte_identical_across_calls() {
    assert_eq!(bar_segment::css(), bar_segment::css());
}

#[test]
fn css_never_contains_style_breakout_sequences() {
    let css = bar_segment::css();
    assert!(!css.contains("</style"));
    assert!(!css.contains('<'));
}
