//! `bento-staggered` block。Motion+ `sections/bento-grids` 相当の合成例で、`crate::blocks` モジュール doc の契約に従う。
//! 出典は Motion+ で、コードの転写ではなく Rust/CSS での独自再実装
//! （`docs/design/motion-reference-adoption-policy.md` §9 準拠。`docs-site-blocks-section.md` §3 の 7 件確定とは別系統の純追加）。
//! 使用部品は `card`（各 bento セル）+ `icon`（装飾）で、[`BLOCK`] の `parts` に一致させる契約。
//!
//! # scroll-driven stagger の実体（`animation-delay` ではなく `animation-range`）
//!
//! 各セルは `animation-timeline: view()` でビューポート進入時にフェード＋下方向スライドインする。
//! 順送りは `stagger_index_style` が書く `--fandhe-motion-stagger-index` を `animation-range` の
//! 開始点オフセット（進行度軸）へ乗せて表現し、`animation-delay`（時間軸）は使わない
//! （`view()` 配下で時間値の delay を併用した解釈は仕様上複雑で確証が持てないため）。
//!
//! 設計判断:
//!
//! - `.blocks-demo` の `overflow-x: auto` は仕様上 `overflow-y` も同値に強制しスクロールコンテナ化する。
//!   `view()` の基準が枠自身になり要素が最初から entry 済みになり得るため、本 block だけ `overflow: visible` に打ち消す。
//! - `content_height.rs`（wasm-full）は JS ランタイム機構で、無 JS 前提（`tests/no_js_contract.rs`）の docs では使えない。CSS のみで完結する。
//! - hover の新規配線は持たない（`motion-reference-adoption-policy.md` §4: hover は A 群で既存実装の範囲のみ）。
//! - `<form>` は出力しない。機能名・説明文は架空で、実企業名・実サービス名・実クレデンシャル・PII を含まない。
//! - `card::root` は `drop_class_attr` で `class` を除去するが `data-*`・`style` は連結される。ラッパー `div` を足さず `attrs` へ直接渡す。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use fandhe_frontend_core::{div, el, text, Node};
use fandhe_frontend_pre_styled_ui::card::{self, CardProps, CardVariant};
use fandhe_frontend_pre_styled_ui::icon::{icon, IconProps};
use fandhe_frontend_pre_styled_ui::recipe::stagger_index_style;
use fandhe_frontend_pre_styled_ui::Size;

/// 装飾用の自作幾何アイコン（lucide 等の著作物を複製しないための単純図形、
/// `sidebar_07::geo_icon` と同型の判断）。`children` は呼び出し側が組み立てる
/// `path`/`circle`/`rect` 等の SVG 子ノード。
fn geo_icon(children: Vec<Node>) -> Node {
    icon(&IconProps::default(), vec![], children)
}

/// 1 枚分のセルデータ（架空の SaaS 機能名 + 1 行説明 + アイコン子ノード）。
struct BentoItem {
    title: &'static str,
    description: &'static str,
    icon_children: fn() -> Vec<Node>,
}

const ITEMS: [BentoItem; 6] = [
    BentoItem {
        title: "Realtime Sync",
        description: "複数デバイス間の状態を数百ミリ秒以内に同期します。",
        icon_children: || {
            vec![el(
                "path",
                vec![("d", "M12 3v6l4-3-4-3zM12 21v-6l-4 3 4 3z")],
                vec![],
            )]
        },
    },
    BentoItem {
        title: "Smart Search",
        description: "自然文クエリからインデックス済みデータを検索します。",
        icon_children: || {
            vec![
                el(
                    "circle",
                    vec![
                        ("cx", "10"),
                        ("cy", "10"),
                        ("r", "6"),
                        ("fill", "none"),
                        ("stroke", "currentColor"),
                        ("stroke-width", "2"),
                    ],
                    vec![],
                ),
                el(
                    "path",
                    vec![
                        ("d", "M15 15l6 6"),
                        ("stroke", "currentColor"),
                        ("stroke-width", "2"),
                    ],
                    vec![],
                ),
            ]
        },
    },
    BentoItem {
        title: "Access Control",
        description: "ロールベースの権限管理で機密データを保護します。",
        icon_children: || {
            vec![el(
                "path",
                vec![("d", "M12 2l8 4v6c0 5-3.5 8-8 10-4.5-2-8-5-8-10V6z")],
                vec![],
            )]
        },
    },
    BentoItem {
        title: "Automation Rules",
        description: "トリガーと条件を組み合わせた業務フローを自動化します。",
        icon_children: || vec![el("path", vec![("d", "M4 12h6l2-4 4 8 2-4h2")], vec![])],
    },
    BentoItem {
        title: "Usage Insights",
        description: "利用状況を可視化し、傾向を素早く把握できます。",
        icon_children: || {
            vec![
                el(
                    "rect",
                    vec![("x", "4"), ("y", "12"), ("width", "3"), ("height", "8")],
                    vec![],
                ),
                el(
                    "rect",
                    vec![("x", "10"), ("y", "8"), ("width", "3"), ("height", "12")],
                    vec![],
                ),
                el(
                    "rect",
                    vec![("x", "16"), ("y", "4"), ("width", "3"), ("height", "16")],
                    vec![],
                ),
            ]
        },
    },
    BentoItem {
        title: "Global CDN",
        description: "世界各地のエッジノードから低遅延で配信します。",
        icon_children: || {
            vec![el(
                "path",
                vec![("d", "M12 2a10 10 0 100 20 10 10 0 000-20zM2 12h20M12 2c2.5 2.5 4 6.2 4 10s-1.5 7.5-4 10c-2.5-2.5-4-6.2-4-10s1.5-7.5 4-10z")],
                vec![],
            )]
        },
    },
];

/// 1 枚分の bento セル（`card`）を組み立てる。`index` は 0 始まりの
/// 表示順であり、`--fandhe-motion-stagger-index` へそのまま渡す
/// （モジュール doc「scroll-driven stagger の実体」節参照）。`is_hero`
/// は最初のセルのみ `true` で、`data-blocks-bento-staggered-hero` を付与し
/// [`LAYOUT_CSS`] 側の `grid-column`/`grid-row` span へつなげる。
fn bento_card(item: &BentoItem, index: usize, is_hero: bool) -> Node {
    let style = stagger_index_style(index);
    let mut attrs: Vec<(&str, &str)> = vec![
        ("data-blocks-bento-staggered-item", ""),
        ("style", style.as_str()),
    ];
    if is_hero {
        attrs.push(("data-blocks-bento-staggered-hero", ""));
    }
    card::root(
        CardProps {
            variant: CardVariant::Outline,
            size: Size::Md,
        },
        attrs,
        vec![
            card::header(
                vec![],
                vec![
                    div(
                        vec![("data-blocks-bento-staggered-icon-wrap", "")],
                        vec![geo_icon((item.icon_children)())],
                    ),
                    card::title(vec![], vec![text(item.title)]),
                ],
            ),
            card::body(
                vec![],
                vec![card::description(vec![], vec![text(item.description)])],
            ),
        ],
    )
}

/// `bento-staggered` の Demo 本体。呼び出しごとに同一の `Node` を返す
/// 純関数。1 枚目（`Realtime Sync`）を hero（2x2 span）として配置し、
/// 残り 5 枚を通常サイズで並べる。
pub fn demo() -> Node {
    let cells: Vec<Node> = ITEMS
        .iter()
        .enumerate()
        .map(|(i, item)| bento_card(item, i, i == 0))
        .collect();
    div(vec![("class", "blocks-bento-staggered-grid")], cells)
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/bento-staggered/",
    title: "bento-staggered",
    category: BlockCategory::Bento,
    rust_source: "crates/docs-site/src/blocks/marketing/bento/bento_staggered.rs",
    demo_class: "blocks-bento-staggered",
    parts: &[
        Part {
            label: "Card",
            path: "/themes/card/",
        },
        Part {
            label: "Icon",
            path: "/themes/icon/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `bento_staggered` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節。他 block と同型で `pub(super)` として
/// `super::stylesheet` から連結される）。
///
/// ドリフト防止（モジュール doc「scroll-driven stagger の実体」節が参照する
/// 定数とのリテラル一致）は本ファイル末尾の `#[cfg(test)]` が検証する。
const LAYOUT_CSS: &str = "\
.blocks-demo.blocks-bento-staggered {\n  overflow: visible;\n}\n\
.blocks-bento-staggered-grid {\n  display: grid;\n  grid-template-columns: repeat(4, 1fr);\n  grid-auto-rows: 1fr;\n  gap: 1rem;\n}\n\
[data-blocks-bento-staggered-hero] {\n  grid-column: span 2;\n  grid-row: span 2;\n}\n\
[data-blocks-bento-staggered-icon-wrap] {\n  display: inline-flex;\n  align-items: center;\n  justify-content: center;\n  width: 2.5rem;\n  height: 2.5rem;\n  border-radius: var(--fandhe-radius-md, 0.375rem);\n  background: var(--fandhe-color-bg-subtle);\n  margin-bottom: 0.5rem;\n}\n\
@media (max-width: 39.99rem) {\n  .blocks-bento-staggered-grid {\n    grid-template-columns: repeat(2, 1fr);\n  }\n  [data-blocks-bento-staggered-hero] {\n    grid-column: span 2;\n    grid-row: span 1;\n  }\n}\n\
@supports (animation-timeline: view()) {\n  [data-blocks-bento-staggered-item] {\n    animation-name: fd-motion-slide-from-bottom;\n    animation-timing-function: linear;\n    animation-fill-mode: backwards;\n    animation-timeline: view();\n    animation-range: entry calc(10% + var(--fandhe-motion-stagger-index, 0) * 8%) entry 100%;\n  }\n}\n\
@media (prefers-reduced-motion: reduce) {\n  [data-blocks-bento-staggered-item] {\n    animation: none;\n  }\n}\n";

#[cfg(test)]
mod tests {
    use super::LAYOUT_CSS;
    use fandhe_frontend_pre_styled_ui::motion::SLIDE_FROM_BOTTOM_KEYFRAMES_NAME;
    use fandhe_frontend_pre_styled_ui::recipe::STAGGER_INDEX_VAR;

    /// [`LAYOUT_CSS`] が参照する `@keyframes` 名・stagger var 名が、
    /// `motion`/`recipe` モジュール側の定数と実際に一致していること
    /// （モジュール doc「scroll-driven stagger の実体」節の設計が
    /// 手書き文字列のドリフトで崩れないことを固定する）。
    #[test]
    fn layout_css_references_the_shared_keyframes_name_and_stagger_var() {
        assert!(LAYOUT_CSS.contains(SLIDE_FROM_BOTTOM_KEYFRAMES_NAME));
        assert!(LAYOUT_CSS.contains(STAGGER_INDEX_VAR));
    }
}
