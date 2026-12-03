//! `empty-state-starter-grid` block（Application / Empty State）。サイト内の索引ページ等の候補を「アイコン + 題名 +
//! 説明 + 開く操作」のタイルでグリッド表示する空状態（主参照 R0463、集約元 R1396）。遷移先は索引への案内で開始操作ではない。
//!
//! - 使用部品: `item` / `icon` / `heading` / `text` / `link` の 5 部品（[`BLOCK`] の `parts` と一致させる契約。
//!   `blocks_nav.rs`/`blocks_contract.rs` が検証）。新しい UI 部品は追加しない。
//! - `button` を使わない: タイル全体リンクと開くボタンの両立は `<a>` に `<button>` を入れ子にして HTML 不正になり、
//!   無 JS ボタンをリンク下へ並べる案も無意味な追加停止点を増やす。[`super::super::marketing::footer::footer_cta_columns`]
//!   と同型で `link::root`（[`open_link`]）をボタン風にし、stretched-link（`::after { inset: 0 }`）で全面へ拡張する。
//!   末尾の「Blocks 一覧に戻る」も `link::root`（`LinkVariant::Underline`、`href="../"` は索引へ戻る）。
//! - `id`/`aria-labelledby` を出さないため 2 版を同一 Demo に並記しても衝突しない（`demo_output_has_no_dangling_aria_references_or_duplicate_ids`）。
//! - アイコンは [`icon::icon`] へ [`el`] の線画（`stroke="currentColor"`, `fill="none"`、`IconProps::label` なし）。実在ブランドのロゴ・商標は模さない。
//!   文言は架空（PII なし）。`<form>` なし。
//!
//! # 構造
//!
//! `link_overlay` を使わず「開く」リンクを `position: relative` の `item::root` 全面に広げる。名前は `aria-label="<題名> を開く"`。
//! 列数は `@container` で `36rem` 未満 1 列・以上 2 列・`56rem` 以上かつ `data-columns="3"` のみ 3 列。
//!
//! # href の方針
//!
//! `href="#"` を使わず、サイト内に実在する索引ページへの相対パスを指す。実利用時の差し替えは `site/blocks/empty-state-starter-grid.md` の導入文で明記する。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use fandhe_frontend_core::{div, el, text, Node};
use fandhe_frontend_pre_styled_ui::heading::{heading, HeadingLevel, HeadingProps};
use fandhe_frontend_pre_styled_ui::icon::{icon, IconProps};
use fandhe_frontend_pre_styled_ui::item::{self, ItemMediaVariant, ItemRootProps};
use fandhe_frontend_pre_styled_ui::link::{self, LinkProps, LinkVariant};
use fandhe_frontend_pre_styled_ui::text::{self as styled_text, TextProps, TextSize, TextVariant};

const TILE_ATTR: &str = "data-blocks-empty-state-starter-grid-tile";
const MEDIA_ATTR: &str = "data-blocks-empty-state-starter-grid-media";
const OPEN_ATTR: &str = "data-blocks-empty-state-starter-grid-open";

/// タイル 1 件分のデータ（モジュール doc「href の方針」節参照）。
struct Tile {
    href: &'static str,
    title: &'static str,
    description: &'static str,
    icon_path_d: &'static str,
}

/// 候補タイル 6 件（サイト内に実在する索引ページのみを指す）。
const TILES: [Tile; 6] = [
    Tile {
        href: "../../guides/",
        title: "ガイド集",
        description: "手順に沿って機能の使い方を学べるガイド一覧から始めます。",
        icon_path_d: "M4 4h16v16H4zM8 8h8M8 12h8M8 16h5",
    },
    Tile {
        href: "../../examples/",
        title: "サンプル集",
        description: "動く構成をそのまま確認できるサンプル一覧から始めます。",
        icon_path_d: "M4 4h7v7H4zM13 4h7v4h-7zM13 11h7v9h-7zM4 14h7v6H4z",
    },
    Tile {
        href: "../../primitives/",
        title: "Primitives 一覧",
        description: "アクセシブルな headless UI 部品一覧から始めます。",
        icon_path_d: "M4 4h16v6H4zM4 13h16M4 17h10",
    },
    Tile {
        href: "../../themes/",
        title: "Themes 一覧",
        description: "スタイル済みの UI 部品一覧から始めます。",
        icon_path_d: "M4 4h6v16H4zM12 4h8v16h-8zM14 8h4M14 12h4",
    },
    Tile {
        href: "../",
        title: "Blocks 一覧",
        description: "既存部品を組み合わせた合成例一覧から始めます。",
        icon_path_d: "M12 3l1.2 2.4 2.6.4-1.9 1.9.5 2.6-2.4-1.3-2.4 1.3.5-2.6-1.9-1.9 2.6-.4z",
    },
    Tile {
        href: "../../api/",
        title: "API カタログ",
        description: "エンドポイント一覧を備えた参照ページから始めます。",
        icon_path_d: "M4 4h16v16H4zM4 9h16",
    },
];

/// 自作の線画（stroke）アイコンを組み立てる（`grid_list_action_tiles::
/// geo_icon` と同型のパターン。装飾用途のため `IconProps::label` は付けない）。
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
                ("stroke-width", "1.5"),
                ("stroke-linecap", "round"),
                ("stroke-linejoin", "round"),
            ],
            vec![],
        )],
    )
}

/// タイル 1 件分を組み立てる（モジュール doc「構造」節。`item::root` へ
/// `position: relative`（[`LAYOUT_CSS`]）を持たせ、`open_link` の
/// stretched-link（`::after { inset: 0 }`）でタイル全面をクリック可能に
/// する）。
fn starter_tile(tile: &Tile) -> Node {
    item::root(
        ItemRootProps::default(),
        vec![(TILE_ATTR, "")],
        vec![
            item::media(
                ItemMediaVariant::Icon,
                vec![(MEDIA_ATTR, "")],
                vec![geo_icon(tile.icon_path_d)],
            ),
            item::content(
                vec![],
                vec![
                    heading(
                        HeadingLevel::H4,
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
            item::actions(
                vec![],
                vec![link::root(
                    tile.href,
                    &LinkProps::default(),
                    vec![
                        (OPEN_ATTR, ""),
                        ("aria-label", &format!("{} を開く", tile.title)),
                    ],
                    vec![text("開く")],
                )],
            ),
        ],
    )
}

/// 見出し + 説明文 + タイルグリッド + 末尾導線の 1 インスタンス分を
/// 組み立てる。`columns` は `[data-columns]` の値（`@container` 側で
/// 参照、[`LAYOUT_CSS`]）。
fn starter_instance(
    heading_text: &'static str,
    description_text: &'static str,
    columns: &'static str,
    tiles: &[Tile],
) -> Node {
    div(
        vec![("class", "blocks-empty-state-starter-grid-instance")],
        vec![
            div(
                vec![("class", "blocks-empty-state-starter-grid-header")],
                vec![
                    heading(
                        HeadingLevel::H3,
                        &HeadingProps::default(),
                        vec![],
                        vec![text(heading_text)],
                    ),
                    styled_text::text(
                        &TextProps {
                            variant: TextVariant::Muted,
                            ..TextProps::default()
                        },
                        vec![],
                        vec![text(description_text)],
                    ),
                ],
            ),
            div(
                vec![
                    ("class", "blocks-empty-state-starter-grid-grid"),
                    ("data-columns", columns),
                ],
                tiles.iter().map(starter_tile).collect(),
            ),
            div(
                vec![("class", "blocks-empty-state-starter-grid-footer")],
                vec![
                    styled_text::text(
                        &TextProps {
                            size: TextSize::Sm,
                            variant: TextVariant::Muted,
                            ..TextProps::default()
                        },
                        vec![],
                        vec![text("候補が合わない場合は")],
                    ),
                    link::root(
                        "../",
                        &LinkProps {
                            variant: LinkVariant::Underline,
                            ..LinkProps::default()
                        },
                        vec![],
                        vec![text("Blocks 一覧に戻る")],
                    ),
                ],
            ),
        ],
    )
}

/// 版ラベル（`empty_state_invite_team::variant_label` と同型）。
fn variant_label(label: &'static str) -> Node {
    styled_text::text(
        &TextProps {
            size: TextSize::Sm,
            variant: TextVariant::Muted,
            ..TextProps::default()
        },
        vec![],
        vec![text(label)],
    )
}

/// `empty-state-starter-grid` の Demo 本体。呼び出しごとに同一の `Node`
/// を返す純関数（モジュール doc「2 版と集約元の対応」節）。
pub fn demo() -> Node {
    div(
        vec![("class", "blocks-empty-state-starter-grid-stack")],
        vec![
            variant_label("代表構成・3 列（R0463）"),
            starter_instance(
                "どこから見ますか",
                "気になる入り口を選ぶと、対応する一覧ページへ移動します。",
                "3",
                &TILES,
            ),
            variant_label("テンプレート選択・2 列（R1396）"),
            starter_instance(
                "調べたい分野を選ぶ",
                "気になる分野を選ぶと、そのページへ移動します。",
                "2",
                &TILES[..4],
            ),
        ],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの
/// `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/empty-state-starter-grid/",
    title: "empty-state-starter-grid",
    category: BlockCategory::EmptyState,
    rust_source: "crates/docs-site/src/blocks/application/empty_state/empty_state_starter_grid.rs",
    demo_class: "blocks-empty-state-starter-grid",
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
            label: "Link",
            path: "/themes/link/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `empty_state_starter_grid` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節と同型）。色リテラル
/// （`#`/`white` 等）は使わず可読性の確保はすべて `--fandhe-*` トークンで
/// 行う。
const LAYOUT_CSS: &str = "\
.blocks-empty-state-starter-grid-stack {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-10);\n  container-type: inline-size;\n  container-name: blocks-empty-state-starter-grid;\n}\n\
.blocks-empty-state-starter-grid-instance {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-6);\n}\n\
.blocks-empty-state-starter-grid-header {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-2);\n  text-align: center;\n  max-width: 32rem;\n  margin-inline: auto;\n}\n\
.blocks-empty-state-starter-grid-grid {\n  display: grid;\n  gap: var(--fandhe-space-4);\n  grid-template-columns: minmax(0, 1fr);\n}\n\
[data-scope=\"item\"][data-part=\"root\"][data-blocks-empty-state-starter-grid-tile] {\n  position: relative;\n  flex-direction: column;\n  align-items: flex-start;\n  gap: var(--fandhe-space-4);\n}\n\
[data-scope=\"item\"][data-part=\"media\"][data-blocks-empty-state-starter-grid-media] {\n  width: 2.5rem;\n  height: 2.5rem;\n  border-radius: var(--fandhe-radius-md);\n}\n\
[data-blocks-empty-state-starter-grid-tile] > [data-scope=\"item\"][data-part=\"content\"] {\n  align-self: stretch;\n}\n\
[data-scope=\"link\"][data-part=\"root\"][data-blocks-empty-state-starter-grid-open] {\n  display: inline-flex;\n  align-items: center;\n  padding: var(--fandhe-space-2) var(--fandhe-space-4);\n  border: 1px solid var(--fandhe-color-border);\n  border-radius: var(--fandhe-radius-md);\n  color: var(--fandhe-color-fg);\n}\n\
[data-scope=\"link\"][data-part=\"root\"][data-blocks-empty-state-starter-grid-open]::after {\n  content: \"\";\n  position: absolute;\n  inset: 0;\n}\n\
.blocks-empty-state-starter-grid-footer {\n  display: flex;\n  flex-wrap: wrap;\n  gap: var(--fandhe-space-2);\n  align-items: baseline;\n  justify-content: center;\n}\n\
@container blocks-empty-state-starter-grid (min-width: 36rem) {\n  \
.blocks-empty-state-starter-grid-grid[data-columns=\"2\"] {\n    grid-template-columns: repeat(2, minmax(0, 1fr));\n  }\n  \
.blocks-empty-state-starter-grid-grid[data-columns=\"3\"] {\n    grid-template-columns: repeat(2, minmax(0, 1fr));\n  }\n\
}\n\
@container blocks-empty-state-starter-grid (min-width: 56rem) {\n  \
.blocks-empty-state-starter-grid-grid[data-columns=\"3\"] {\n    grid-template-columns: repeat(3, minmax(0, 1fr));\n  }\n\
}\n";

#[cfg(test)]
mod tests {
    use super::{demo, LAYOUT_CSS};
    use fandhe_frontend_core::render;

    /// Demo が使用部品（item/icon/heading/text/link）の anatomy をすべて
    /// 実際に出力していることを固定する。
    #[test]
    fn demo_composes_expected_parts() {
        let html = render(&demo());
        for scope in [
            "data-scope=\"item\"",
            "data-scope=\"icon\"",
            "data-scope=\"heading\"",
            "data-scope=\"text\"",
            "data-scope=\"link\"",
        ] {
            assert!(html.contains(scope), "demo output should contain {scope}");
        }
    }

    /// 「開く」リンク（6 + 4 = 10 件）と、それぞれの `aria-label`・末尾
    /// 導線リンク 2 件を固定する。
    #[test]
    fn demo_renders_ten_tile_links_with_aria_label() {
        let html = render(&demo());
        assert_eq!(
            html.matches("data-blocks-empty-state-starter-grid-open")
                .count(),
            10
        );
        assert_eq!(html.matches("を開く\"").count(), 10);
        assert_eq!(html.matches("Blocks 一覧に戻る").count(), 2);
    }

    /// 非対話・XSS の不変条件（`crate::blocks` モジュール doc）と、
    /// `<button>` を使わない設計判断（モジュール doc参照）を固定する。
    #[test]
    fn demo_has_no_form_dead_links_or_unsafe_output() {
        let html = render(&demo());
        for absent in [
            "<form",
            "href=\"#\"",
            "src=\"data:",
            " id=\"",
            "<script",
            "<button",
        ] {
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

    /// [`LAYOUT_CSS`] が想定する `@container`・stretched-link を持ち、
    /// 色リテラルを含まないことを固定する。
    #[test]
    fn layout_css_declares_container_queries_and_stretched_link() {
        assert!(!LAYOUT_CSS.contains('<'));
        assert!(!LAYOUT_CSS.contains('#'));
        assert!(!LAYOUT_CSS.contains("white"));
        assert!(LAYOUT_CSS.contains("container-type: inline-size;"));
        assert!(
            LAYOUT_CSS.contains("@container blocks-empty-state-starter-grid (min-width: 36rem)")
        );
        assert!(
            LAYOUT_CSS.contains("@container blocks-empty-state-starter-grid (min-width: 56rem)")
        );
        assert!(LAYOUT_CSS.contains("repeat(3, minmax(0, 1fr))"));
        assert!(LAYOUT_CSS.contains("inset: 0;"));
    }

    /// タイルセレクタが `item` recipe の詳細度（3 属性セレクタ）と同格で
    /// あることを固定する（`grid_list_action_tiles` と同型の判断）。
    #[test]
    fn layout_css_tile_selector_matches_item_recipe_specificity() {
        assert!(LAYOUT_CSS.contains(
            "[data-scope=\"item\"][data-part=\"root\"][data-blocks-empty-state-starter-grid-tile] {"
        ));
    }
}
