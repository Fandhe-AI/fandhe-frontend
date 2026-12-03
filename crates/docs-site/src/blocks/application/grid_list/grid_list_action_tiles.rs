//! `grid-list-action-tiles` block（Application / Grid List）。境界線を共有するアクションタイルのグリッド（主参照 R0977）。出典の固有名・ファイル名は
//! 書かず対応表 ID のみ記す（`team_avatar_grid` 等と同じ転記制限）。配色・文言・アイコンは独自で、`<form>`・データ取得/送信なし（PII なし）。
//!
//! - 使用部品: `item` / `icon` / `heading` / `text` / `link-overlay` の 5 部品（[`BLOCK`] の `parts` と一致させる契約。`blocks_nav.rs`/`blocks_contract.rs` が検証）。
//! - 境界共有: グリッドの `gap: 1px` + `background: var(--fandhe-color-border)`（タイルごとの `border` は二重線になる）。`overflow: hidden` は使わない
//!   （角丸外枠の内側で `link_overlay` のフォーカスリング〔`:focus-visible` + `border-radius: inherit`〕が切り取られるため）。
//! - 角丸: 1 列時は `:first-child`（上 2 角）・`:last-child`（下 2 角）のみ。`@media (min-width: 40rem)`（`Breakpoint::Sm` と一致するリテラル。トークンは
//!   `@media` 内で解決できない）の 2 列では 4 隅（`:first-child`・`:nth-child(2)`・`:nth-last-child(2)`・`:last-child`）を毎回明示し、後勝ちに依存しない。
//! - アクセシブル名: [`overlay`] にタイル見出しと同じ `aria-label`。`id`/`aria-labelledby` は出さない（`demo_output_has_no_dangling_aria_references_or_duplicate_ids`）。
//!   アイコン・矢印は装飾（`IconProps::label` なし、実在ブランドを模さない線画）。見出しは `HeadingLevel::H3`（ページ側が `h2`）。
//! - media: `pre-styled-ui.css` の `[data-scope="item"][data-part="media"][data-variant="icon"]`（詳細度 (0,3,0)）と同格の 3 属性セレクタで [`LAYOUT_CSS`] が上書きする（`!important` 不使用）。
//!   `blocks.css` は `pre-styled-ui.css` より後に `<link>` される（`build.rs` の `extra_stylesheets` 配線順）ため、同詳細度ならソース順で本 block が勝つ。
//!
//! # タイル全体のリンク化と矢印の配置
//!
//! [`link_overlay::root`] で `item::root` を包み [`overlay`] を最後の子にして全面クリック可能にする。矢印（`item::actions`）は `link_overlay::root` 基準の `position: absolute` で右上。
//!
//! # href の方針
//!
//! `href="#"` を使わず、6 タイルはサイト内に実在する索引ページへの相対パスを指す（[`Block::demo`] は `base_path` を受けない）。実利用時の差し替えは `site/blocks/grid-list-action-tiles.md` の導入文で明記する。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use fandhe_frontend_core::{div, el, text, Node};
use fandhe_frontend_pre_styled_ui::heading::{heading, HeadingLevel, HeadingProps};
use fandhe_frontend_pre_styled_ui::icon::{icon, IconProps};
use fandhe_frontend_pre_styled_ui::item::{self, ItemMediaVariant, ItemRootProps};
use fandhe_frontend_pre_styled_ui::link_overlay::{self, overlay};
use fandhe_frontend_pre_styled_ui::text::{self as styled_text, TextProps, TextVariant};

const TILE_ATTR: &str = "data-blocks-grid-list-action-tiles-tile";
const ITEM_ATTR: &str = "data-blocks-grid-list-action-tiles-item";
const MEDIA_ATTR: &str = "data-blocks-grid-list-action-tiles-media";
const CONTENT_ATTR: &str = "data-blocks-grid-list-action-tiles-content";
const ARROW_ATTR: &str = "data-blocks-grid-list-action-tiles-arrow";

/// タイル 1 件分のデータ（モジュール doc「href の方針」節参照）。
struct Tile {
    href: &'static str,
    title: &'static str,
    description: &'static str,
    icon_path_d: &'static str,
}

/// タイル 6 件（サイト内に実在する索引ページのみを指す）。
const TILES: [Tile; 6] = [
    Tile {
        href: "../../guides/",
        title: "ガイドを読む",
        description: "導入から実践までの手順を順番に確認できます。",
        icon_path_d: "M4 4h12v16H4zM8 8h4M8 12h4",
    },
    Tile {
        href: "../../examples/",
        title: "サンプルを試す",
        description: "実際に動くサンプルプロジェクトを確認できます。",
        icon_path_d: "M12 3l2.5 5.5L20 9l-4 4 1 6-5-3-5 3 1-6-4-4 5.5-.5z",
    },
    Tile {
        href: "../../primitives/",
        title: "Primitives を見る",
        description: "構造とアクセシビリティを担う headless 部品一覧です。",
        icon_path_d: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
    },
    Tile {
        href: "../../themes/",
        title: "Themes を見る",
        description: "そのまま使える意匠付きの部品一覧です。",
        icon_path_d: "M4 6h16M4 12h16M4 18h10",
    },
    Tile {
        href: "../",
        title: "Blocks 一覧に戻る",
        description: "既存部品を組み合わせた合成例の一覧です。",
        icon_path_d: "M20 12H4M10 6l-6 6 6 6",
    },
    Tile {
        href: "../../api/",
        title: "API Reference を読む",
        description: "公開 API の詳細なリファレンスを確認できます。",
        icon_path_d: "m9 6 6 6-6 6",
    },
];

/// 自作の線画（stroke）アイコンを組み立てる（
/// [`super::super::marketing::cta::cta_feature_links::geo_icon`] と同型の
/// パターン。装飾用途のため `IconProps::label` は付けない）。
fn geo_icon(path_d: &'static str) -> Node {
    icon(
        &IconProps::default(),
        vec![],
        vec![el(
            "path",
            vec![
                ("d", path_d),
                ("fill", "none"),
                ("stroke", "currentColor"),
                ("stroke-width", "2"),
                ("stroke-linecap", "round"),
                ("stroke-linejoin", "round"),
            ],
            vec![],
        )],
    )
}

/// タイル 1 件分を組み立てる（モジュール doc「タイル全体のリンク化と矢印
/// の配置」節）。
fn action_tile(tile: &Tile) -> Node {
    link_overlay::root(
        vec![(TILE_ATTR, "")],
        vec![
            item::root(
                ItemRootProps::default(),
                vec![(ITEM_ATTR, "")],
                vec![
                    item::media(
                        ItemMediaVariant::Icon,
                        vec![(MEDIA_ATTR, "")],
                        vec![geo_icon(tile.icon_path_d)],
                    ),
                    item::content(
                        vec![(CONTENT_ATTR, "")],
                        vec![
                            heading(
                                HeadingLevel::H3,
                                &HeadingProps::default(),
                                vec![],
                                vec![text(tile.title)],
                            ),
                            styled_text::text(
                                &TextProps {
                                    variant: TextVariant::Muted,
                                    ..TextProps::default()
                                },
                                vec![],
                                vec![text(tile.description)],
                            ),
                        ],
                    ),
                    item::actions(vec![(ARROW_ATTR, "")], vec![geo_icon("m9 18 6-6-6-6")]),
                ],
            ),
            overlay(tile.href, vec![("aria-label", tile.title)], vec![]),
        ],
    )
}

/// `grid-list-action-tiles` の Demo 本体。呼び出しごとに同一の `Node` を
/// 返す純関数。
pub fn demo() -> Node {
    div(
        vec![("class", "blocks-grid-list-action-tiles-grid")],
        TILES.iter().map(action_tile).collect(),
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの
/// `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/grid-list-action-tiles/",
    title: "grid-list-action-tiles",
    category: BlockCategory::GridList,
    rust_source: "crates/docs-site/src/blocks/application/grid_list/grid_list_action_tiles.rs",
    demo_class: "blocks-grid-list-action-tiles",
    parts: &[
        Part {
            label: "Item",
            path: "/themes/item/",
        },
        Part {
            label: "Icon",
            path: "/themes/icon/",
        },
        Part {
            label: "Heading",
            path: "/themes/heading/",
        },
        Part {
            label: "Text",
            path: "/themes/text/",
        },
        Part {
            label: "Link Overlay",
            path: "/themes/link-overlay/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `grid_list_action_tiles` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節と同型で private 定数として
/// `super::stylesheet` 経由の `push_css` で連結される）。
///
/// セレクタは `.blocks-grid-list-action-tiles-*` と
/// `[data-blocks-grid-list-action-tiles-*]` のみを用い、他 block や部品の
/// 素のセレクタへ影響させない（`team_avatar_grid` と同じ名前空間分離）。
/// 色リテラル（`#fff`/`white` 等）は使わず、可読性の確保はすべて
/// `--fandhe-*` トークンで行う。
const LAYOUT_CSS: &str = "\
.blocks-grid-list-action-tiles-grid {\n  display: grid;\n  grid-template-columns: minmax(0, 1fr);\n  gap: 1px;\n  background: var(--fandhe-color-border);\n  border: 1px solid var(--fandhe-color-border);\n  border-radius: var(--fandhe-radius-lg);\n}\n\
[data-scope=\"link-overlay\"][data-part=\"root\"][data-blocks-grid-list-action-tiles-tile] {\n  background: var(--fandhe-color-bg);\n  padding: var(--fandhe-space-6);\n  border-radius: 0;\n}\n\
[data-scope=\"link-overlay\"][data-part=\"root\"][data-blocks-grid-list-action-tiles-tile]:first-child {\n  border-top-left-radius: var(--fandhe-radius-lg);\n  border-top-right-radius: var(--fandhe-radius-lg);\n}\n\
[data-scope=\"link-overlay\"][data-part=\"root\"][data-blocks-grid-list-action-tiles-tile]:last-child {\n  border-bottom-left-radius: var(--fandhe-radius-lg);\n  border-bottom-right-radius: var(--fandhe-radius-lg);\n}\n\
[data-scope=\"item\"][data-part=\"root\"][data-blocks-grid-list-action-tiles-item] {\n  flex-direction: column;\n  align-items: flex-start;\n  padding: 0;\n  border: 0;\n  border-radius: 0;\n  gap: var(--fandhe-space-4);\n}\n\
[data-scope=\"item\"][data-part=\"media\"][data-blocks-grid-list-action-tiles-media] {\n  width: 2.5rem;\n  height: 2.5rem;\n  border-radius: var(--fandhe-radius-md);\n}\n\
[data-scope=\"item\"][data-part=\"content\"][data-blocks-grid-list-action-tiles-content] {\n  padding-right: var(--fandhe-space-8);\n}\n\
[data-blocks-grid-list-action-tiles-arrow] {\n  position: absolute;\n  top: var(--fandhe-space-6);\n  right: var(--fandhe-space-6);\n  color: var(--fandhe-color-fg-muted);\n}\n\
@media (min-width: 40rem) {\n  .blocks-grid-list-action-tiles-grid {\n    grid-template-columns: repeat(2, minmax(0, 1fr));\n  }\n\
  [data-scope=\"link-overlay\"][data-part=\"root\"][data-blocks-grid-list-action-tiles-tile]:first-child {\n    border-top-left-radius: var(--fandhe-radius-lg);\n    border-top-right-radius: 0;\n    border-bottom-left-radius: 0;\n    border-bottom-right-radius: 0;\n  }\n\
  [data-scope=\"link-overlay\"][data-part=\"root\"][data-blocks-grid-list-action-tiles-tile]:nth-child(2) {\n    border-top-left-radius: 0;\n    border-top-right-radius: var(--fandhe-radius-lg);\n    border-bottom-left-radius: 0;\n    border-bottom-right-radius: 0;\n  }\n\
  [data-scope=\"link-overlay\"][data-part=\"root\"][data-blocks-grid-list-action-tiles-tile]:nth-last-child(2) {\n    border-top-left-radius: 0;\n    border-top-right-radius: 0;\n    border-bottom-left-radius: var(--fandhe-radius-lg);\n    border-bottom-right-radius: 0;\n  }\n\
  [data-scope=\"link-overlay\"][data-part=\"root\"][data-blocks-grid-list-action-tiles-tile]:last-child {\n    border-top-left-radius: 0;\n    border-top-right-radius: 0;\n    border-bottom-left-radius: 0;\n    border-bottom-right-radius: var(--fandhe-radius-lg);\n  }\n}\n";

#[cfg(test)]
mod tests {
    use super::{demo, LAYOUT_CSS};
    use fandhe_frontend_core::render;

    /// Demo が使用部品（item/icon/heading/text/link-overlay）の anatomy を
    /// すべて実際に出力していることを固定する。
    #[test]
    fn demo_composes_expected_parts() {
        let html = render(&demo());
        for scope in [
            "data-scope=\"item\"",
            "data-scope=\"icon\"",
            "data-scope=\"heading\"",
            "data-scope=\"text\"",
            "data-scope=\"link-overlay\"",
        ] {
            assert!(html.contains(scope), "demo output should contain {scope}");
        }
    }

    /// overlay の件数（タイル 6 件分）とそれぞれの `aria-label` を固定する。
    #[test]
    fn demo_renders_six_overlays_with_aria_label() {
        let html = render(&demo());
        assert_eq!(html.matches(r#"data-part="overlay""#).count(), 6);
        assert_eq!(html.matches("aria-label=").count(), 6);
    }

    /// 非対話・XSS の不変条件（`crate::blocks` モジュール doc）を固定する。
    #[test]
    fn demo_has_no_form_dead_links_or_unsafe_output() {
        let html = render(&demo());
        for absent in ["<form", "href=\"#\"", "src=\"data:", " id=\"", "<script"] {
            assert!(!html.contains(absent), "demo should never contain {absent}");
        }
        for href in [
            "../../guides/",
            "../../examples/",
            "../../primitives/",
            "../../themes/",
            "../../api/",
        ] {
            assert!(
                html.contains(&format!(r#"href="{href}""#)),
                "demo should link to {href}"
            );
        }
        assert!(
            html.contains(r#"href="../""#),
            "demo should link back to blocks index"
        );
    }

    /// [`LAYOUT_CSS`] が想定するブレークポイント・境界共有・角丸分岐の
    /// 各セレクタを持ち、色リテラルを含まないことを固定する。
    #[test]
    fn layout_css_declares_breakpoint_and_corner_selectors() {
        assert!(!LAYOUT_CSS.contains('<'));
        assert!(!LAYOUT_CSS.contains('#'));
        assert!(!LAYOUT_CSS.contains("white"));
        assert!(LAYOUT_CSS.contains("@media (min-width: 40rem)"));
        assert!(LAYOUT_CSS.contains("repeat(2, minmax(0, 1fr))"));
        assert!(LAYOUT_CSS.contains("gap: 1px"));
        assert!(LAYOUT_CSS.contains("var(--fandhe-color-border)"));
        assert!(LAYOUT_CSS.contains(":first-child"));
        assert!(LAYOUT_CSS.contains(":last-child"));
        assert!(LAYOUT_CSS.contains(":nth-child(2)"));
        assert!(LAYOUT_CSS.contains(":nth-last-child(2)"));
    }

    /// ルート class が `demo()` の出力へ実際に現れること。
    #[test]
    fn layout_root_class_is_present() {
        let html = render(&demo());
        assert!(html.contains("class=\"blocks-grid-list-action-tiles-grid\""));
    }

    /// media（アイコン枠）の寸法上書きセレクタが `pre-styled-ui.css` の
    /// `[data-scope="item"][data-part="media"][data-variant="icon"]`
    /// （詳細度 `(0,3,0)`）と同格の 3 属性セレクタであることを固定する
    /// （モジュール doc の media の項。
    /// 単一属性セレクタへ後退すると詳細度で負けて上書きが効かなくなる
    /// 回帰を防ぐ）。
    #[test]
    fn layout_css_media_size_selector_matches_icon_variant_specificity() {
        assert!(LAYOUT_CSS.contains(
            "[data-scope=\"item\"][data-part=\"media\"][data-blocks-grid-list-action-tiles-media] {"
        ));
    }
}
