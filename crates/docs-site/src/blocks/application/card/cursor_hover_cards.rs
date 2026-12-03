//! `cursor-hover-cards` block（Motion+ Cursor 由来の合成例）。
//!
//! - 使用部品: `card`（hover 対象のカード 3 枚）のみ（[`BLOCK`] の `parts` と一致、`blocks_nav.rs`/
//!   `blocks_contract.rs` が検証）。カスタムカーソル要素（`cursor::cursor`）は独立部品ページを持たないため
//!   `parts` に含めない（`cta_banner_magnetic` の `data-fandhe-magnetic` と同型）。
//! - `<form>` を使わない（`crate::blocks` モジュール doc の不変条件）。
//! - CSS フック: `card::root` は `drop_class_attr` で `class` を除去するため、グリッドは `div` ラッパーの `class` で組み、`data-*` は不要。
//!
//! # cursor 効果の実体（`fandhe-frontend-wasm-full` の `cursor` feature）
//!
//! `data-fandhe-cursor-target`（バリアント名 `"ring"`）・`data-fandhe-cursor-target-label`・
//! `data-fandhe-cursor-target-magnetic`（値なし存在属性）は `crates/wasm-full/src/cursor.rs` が消費する
//! opt-in マーカー。`cursor` feature（既定 on）有効時、カード上でカーソルがリング化し、ラベルを表示し、
//! （3 枚目のみ）カード中心へ吸着する。
//!
//! # no-JS（docs サイト）での静的表示（重要な既知の制約）
//!
//! docs サイトは JS ハイドレーションを行わない（`crate::blocks` モジュール doc 参照）ため `pointermove` が
//! 発生せず、カーソル要素は `CURSOR_CSS` の `:not([data-fandhe-cursor-state])` 規則で `display: none` のまま。
//! 本 Demo はマークアップと opt-in 属性の使い方を示す静的な実例（`cta_banner_magnetic` と同型）。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use fandhe_frontend_core::{div, text, Node};
use fandhe_frontend_pre_styled_ui::card::{self, CardProps, CardVariant};
use fandhe_frontend_pre_styled_ui::cursor;

/// `cursor-hover-cards` の Demo 本体。呼び出しごとに同一の `Node` を返す
/// 純関数。
pub fn demo() -> Node {
    let plain_card = card::root(
        CardProps::from(CardVariant::Outline),
        vec![("data-fandhe-cursor-target", "ring")],
        vec![
            card::title(vec![], vec![text("Explore")]),
            card::description(vec![], vec![text("Hover to see the cursor change shape.")]),
        ],
    );
    let labeled_card = card::root(
        CardProps::from(CardVariant::Outline),
        vec![
            ("data-fandhe-cursor-target", "ring"),
            ("data-fandhe-cursor-target-label", "View"),
        ],
        vec![
            card::title(vec![], vec![text("View details")]),
            card::description(
                vec![],
                vec![text("Hover to see a label attached to the cursor.")],
            ),
        ],
    );
    let magnetic_card = card::root(
        CardProps::from(CardVariant::Outline),
        vec![
            ("data-fandhe-cursor-target", "ring"),
            ("data-fandhe-cursor-target-label", "Focus"),
            ("data-fandhe-cursor-target-magnetic", ""),
        ],
        vec![
            card::title(vec![], vec![text("Magnetic focus")]),
            card::description(
                vec![],
                vec![text("Hover to see the cursor snap to the card center.")],
            ),
        ],
    );

    div(
        vec![("data-blocks-cursor-hover-cards-grid", "")],
        vec![
            plain_card,
            labeled_card,
            magnetic_card,
            cursor::cursor(vec![]),
        ],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/cursor-hover-cards/",
    title: "cursor-hover-cards",
    category: BlockCategory::Card,
    rust_source: "crates/docs-site/src/blocks/application/card/cursor_hover_cards.rs",
    demo_class: "blocks-cursor-hover-cards",
    parts: &[Part {
        label: "Card",
        path: "/themes/card/",
    }],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `cursor_hover_cards` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節。`login_01` 等と同型で `pub(super)`
/// として `super::stylesheet` から連結される）。
const LAYOUT_CSS: &str = "\
.blocks-cursor-hover-cards {\n  padding: 3rem 1.5rem;\n}\n\
[data-blocks-cursor-hover-cards-grid] {\n  display: grid;\n  grid-template-columns: repeat(auto-fit, minmax(14rem, 1fr));\n  gap: 1rem;\n}\n";
