//! `grid-list-compact-tiles` block（Application / Grid List）。横長のコンパクトなタイルのグリッド。部品は `list` / `avatar` / `heading` / `link` / `link-overlay` / `button` / `menu` / `item` の
//! 8 部品（[`BLOCK`] の `parts` と一致させる契約。`blocks_nav.rs`/`blocks_contract.rs` が検証）。取得手段・ファイル名は書かない（`docs/design/motion-reference-adoption-policy.md` §9）。
//!
//! # 2 variant 併記
//!
//! JS ハイドレーションが無いため、「イニシャル枠 + 全面リンク + 三点メニュー」（プロジェクト）と「アバター + タイル自体がリンク」（人物、メニューなし）を縦に併記する。
//!
//! # `item::root` を `link_overlay::root` で包まない理由
//!
//! `item::root` は自身が `display: flex` で `media`/`content`/`actions` を横並びにするため、`link_overlay::root` で包むと直接の子が 1 個になり縦積みへ崩れる。
//! そこで `overlay` パーツ単体を `item::root` の直接の子へ入れ、`item::root` に `data-blocks-grid-list-compact-tiles-tile` で `position: relative` を与える。
//! 三点メニューの trigger（`data-blocks-grid-list-compact-tiles-menu-trigger`）は `position: relative; z-index: 1;` で overlay（`z-index: 0`）より前面に出す。
//! menu content の id は `blocks-grid-list-compact-tiles-menu-<index>` で一意にする。
//!
//! # グリッドの列数
//!
//! `< 40rem` 1 列、`>= 40rem` 2 列、`>= 64rem` 4 列（`Breakpoint::Md`/`Lg` と一致するリテラル。トークンは `@media` 内で解決できない）。
//! グリッドの class は [`BLOCK::demo_class`] とは別名（`.blocks-grid-list-compact-tiles-grid`）にする（Demo ラッパー自身がグリッドの 1 個目のトラックへ押し込まれる不具合の再発防止）。
//! `list::item` 以外は `drop_class_attr` で `class` を除くため固有フックは `data-blocks-grid-list-compact-tiles-*`。
//!
//! # リンク先の方針
//!
//! `Block::demo` は `base_path` を受け取れないため、全リンクは固定の外部 URL `https://github.com/Fandhe-AI/fandhe-frontend` を指し、`href="#"` は使わない。見出しは `<h3>`、styled `text` は `styled_text` で取り込む。
//!
//! # `<form>` を持たない・データ取得/送信を行わない
//!
//! `crate::blocks` モジュール doc の不変条件どおりフォーム・状態機械を持たない静的例。メニュー項目（開く/固定を解除/削除）は表示のみで処理を持たない。文言は架空（PII なし）。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use crate::blocks::dummy_assets;
use fandhe_frontend_core::{div, text, Node};
use fandhe_frontend_pre_styled_ui::avatar::{self, AvatarProps, AvatarShape, ImageStatus};
use fandhe_frontend_pre_styled_ui::button::{self, ButtonProps, ButtonVariant};
use fandhe_frontend_pre_styled_ui::heading::{self, HeadingLevel, HeadingProps, HeadingSize};
use fandhe_frontend_pre_styled_ui::item::{
    self, ItemMediaVariant, ItemRootProps, ItemSize, ItemVariant,
};
use fandhe_frontend_pre_styled_ui::link::{self, LinkProps};
use fandhe_frontend_pre_styled_ui::link_overlay::overlay;
use fandhe_frontend_pre_styled_ui::list::{self, ListType, ListVariant};
use fandhe_frontend_pre_styled_ui::menu::{self, OpenState};
use fandhe_frontend_pre_styled_ui::Size;

/// リンク先の固定外部 URL（モジュール doc「リンク先の方針」節参照）。
const REPO: &str = "https://github.com/Fandhe-AI/fandhe-frontend";

/// プロジェクトタイル 1 件分のダミーデータ（架空）。
struct Project {
    /// 色トークンの軸（`--fandhe-color-{tone}-subtle`/`-fg-subtle` の組と
    /// 対応。`-fg`は solid 背景用のコントラスト色でありパステル調の
    /// `-subtle` 背景とは組み合わせない、`docs/design/color-token-system.md`
    /// §8「subtle 表示」参照）。
    tone: &'static str,
    /// イニシャル枠に表示する 2 文字。
    initials: &'static str,
    name: &'static str,
    member_label: &'static str,
}

/// プロジェクトタイル 4 件（架空、実在の企業・プロダクトとは無関係）。
const PROJECTS: [Project; 4] = [
    Project {
        tone: "accent",
        initials: "FE",
        name: "Frontend Refresh",
        member_label: "メンバー 12 人",
    },
    Project {
        tone: "info",
        initials: "DS",
        name: "Docs Site v2",
        member_label: "メンバー 5 人",
    },
    Project {
        tone: "success",
        initials: "SR",
        name: "Server Runtime",
        member_label: "メンバー 8 人",
    },
    Project {
        tone: "warning",
        initials: "QA",
        name: "Release QA",
        member_label: "メンバー 4 人",
    },
];

/// プロジェクトタイルの三点メニュー（開く/固定を解除/削除。処理は持たない
/// 表示専用、モジュール doc「`<form>` を持たない」節参照）。
fn project_menu(index: usize, project_name: &str) -> Node {
    let content_id = format!("blocks-grid-list-compact-tiles-menu-{index}");
    let trigger_label = format!("{project_name} の操作を開く");
    let trigger = menu::trigger(
        OpenState::Closed,
        false,
        Some(content_id.as_str()),
        vec![
            ("aria-label", trigger_label.as_str()),
            ("data-blocks-grid-list-compact-tiles-menu-trigger", ""),
        ],
        vec![text("\u{2026}")],
    );
    let content = menu::content(
        OpenState::Closed,
        Some(content_id.as_str()),
        None,
        vec![],
        vec![
            menu::item("open", false, false, vec![], vec![text("開く")]),
            menu::item("unpin", false, false, vec![], vec![text("固定を解除")]),
            menu::separator(vec![], vec![]),
            menu::item("delete", false, false, vec![], vec![text("削除")]),
        ],
    );
    let positioner = menu::positioner(OpenState::Closed, vec![], vec![content]);
    menu::root(
        Size::Sm,
        OpenState::Closed,
        vec![],
        vec![trigger, positioner],
    )
}

/// プロジェクトタイル 1 件（イニシャル枠 + 全面クリック用 `overlay` +
/// 三点メニュー、モジュール doc「`item::root` を `link_overlay::root` で
/// 包まない理由」節参照）。
fn project_tile(index: usize, project: &Project) -> Node {
    item::root(
        ItemRootProps {
            variant: ItemVariant::Outline,
            size: ItemSize::Sm,
            ..ItemRootProps::default()
        },
        vec![("data-blocks-grid-list-compact-tiles-tile", "")],
        vec![
            item::media(
                ItemMediaVariant::Default,
                vec![
                    ("data-blocks-grid-list-compact-tiles-icon", ""),
                    ("data-tone", project.tone),
                    ("aria-hidden", "true"),
                ],
                vec![text(project.initials)],
            ),
            item::content(
                vec![],
                vec![
                    item::title(vec![], vec![text(project.name)]),
                    item::description(vec![], vec![text(project.member_label)]),
                ],
            ),
            overlay(REPO, vec![("aria-label", project.name)], vec![]),
            item::actions(vec![], vec![project_menu(index, project.name)]),
        ],
    )
}

/// 「固定したプロジェクト」セクション（Variant A、主参照相当の代表構成）。
fn instance_projects() -> Node {
    let tiles: Vec<Node> = PROJECTS
        .iter()
        .enumerate()
        .map(|(i, project)| list::item(vec![], vec![project_tile(i, project)]))
        .collect();
    div(
        vec![("class", "blocks-grid-list-compact-tiles-section")],
        vec![
            div(
                vec![("class", "blocks-grid-list-compact-tiles-header")],
                vec![
                    heading::heading(
                        HeadingLevel::H3,
                        &HeadingProps {
                            size: HeadingSize::Xl2,
                            ..HeadingProps::default()
                        },
                        vec![],
                        vec![text("固定したプロジェクト")],
                    ),
                    button::button(
                        &ButtonProps {
                            variant: ButtonVariant::Outline,
                            size: Size::Sm,
                            ..ButtonProps::default()
                        },
                        vec![],
                        vec![text("新規プロジェクト")],
                    ),
                ],
            ),
            list::root(
                ListType::Unordered,
                ListVariant::Plain,
                vec![("data-blocks-grid-list-compact-tiles-list", "")],
                tiles,
            ),
        ],
    )
}

/// 人物タイル 1 件（アバター + タイル自体がリンク、メニューなし。
/// モジュール doc「2 variant 併記」節参照）。
fn member_tile(index: usize) -> Node {
    let name = dummy_assets::PERSON_NAMES[index];
    let role = dummy_assets::JOB_TITLES[index % dummy_assets::JOB_TITLES.len()];
    let initials: String = name
        .split_whitespace()
        .filter_map(|part| part.chars().next())
        .collect();
    item::root(
        ItemRootProps {
            href: Some(REPO),
            variant: ItemVariant::Outline,
            size: ItemSize::Sm,
            ..ItemRootProps::default()
        },
        vec![],
        vec![
            item::media(
                ItemMediaVariant::Default,
                vec![],
                vec![avatar::root(
                    &AvatarProps {
                        shape: AvatarShape::Circle,
                        size: Size::Sm,
                        ..AvatarProps::default()
                    },
                    vec![],
                    vec![
                        avatar::image(ImageStatus::Loaded, dummy_assets::AVATAR_SRC, "", vec![]),
                        avatar::fallback(ImageStatus::Loaded, vec![], vec![text(initials)]),
                    ],
                )],
            ),
            item::content(
                vec![],
                vec![
                    item::title(vec![], vec![text(name)]),
                    item::description(vec![], vec![text(role)]),
                ],
            ),
        ],
    )
}

/// 「チームメンバー」セクション（Variant B、集約元相当の全面リンクカード
/// 版）。
fn instance_members() -> Node {
    let tiles: Vec<Node> = (0..4)
        .map(|i| list::item(vec![], vec![member_tile(i)]))
        .collect();
    div(
        vec![("class", "blocks-grid-list-compact-tiles-section")],
        vec![
            div(
                vec![("class", "blocks-grid-list-compact-tiles-header")],
                vec![
                    heading::heading(
                        HeadingLevel::H3,
                        &HeadingProps {
                            size: HeadingSize::Xl2,
                            ..HeadingProps::default()
                        },
                        vec![],
                        vec![text("チームメンバー")],
                    ),
                    link::root(
                        REPO,
                        &LinkProps {
                            external: true,
                            ..LinkProps::default()
                        },
                        vec![],
                        vec![text("すべて表示")],
                    ),
                ],
            ),
            list::root(
                ListType::Unordered,
                ListVariant::Plain,
                vec![("data-blocks-grid-list-compact-tiles-list", "")],
                tiles,
            ),
        ],
    )
}

/// `grid-list-compact-tiles` の Demo 本体（2 variant 併記）。
pub fn demo() -> Node {
    div(
        vec![("class", "blocks-grid-list-compact-tiles-stack")],
        vec![instance_projects(), instance_members()],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/grid-list-compact-tiles/",
    title: "grid-list-compact-tiles",
    category: BlockCategory::GridList,
    rust_source: "crates/docs-site/src/blocks/application/grid_list/grid_list_compact_tiles.rs",
    demo_class: "blocks-grid-list-compact-tiles",
    parts: &[
        Part {
            label: "List",
            path: "/themes/list/",
        },
        Part {
            label: "Avatar",
            path: "/themes/avatar/",
        },
        Part {
            label: "Heading",
            path: "/themes/heading/",
        },
        Part {
            label: "Link",
            path: "/themes/link/",
        },
        Part {
            label: "Link Overlay",
            path: "/themes/link-overlay/",
        },
        Part {
            label: "Button",
            path: "/themes/button/",
        },
        Part {
            label: "Menu",
            path: "/themes/menu/",
        },
        Part {
            label: "Item",
            path: "/themes/item/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `grid_list_compact_tiles` 固有のレイアウト規則（`--fandhe-*` トークンの
/// みを使用）。セレクタは `.blocks-grid-list-compact-tiles-*` と
/// `[data-blocks-grid-list-compact-tiles-*]`（`[data-scope=…]` と組み合わせる
/// 3 属性セレクタを含む）に限定し、他 block や部品の素のセレクタへ影響
/// させない。既定（狭幅）は 1 列、40rem 以上で 2 列、64rem 以上で 4 列に
/// する（モジュール doc「グリッドの列数」節参照）。
const LAYOUT_CSS: &str = "\
.blocks-grid-list-compact-tiles-stack {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-8);\n}\n\
.blocks-grid-list-compact-tiles-section {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-4);\n}\n\
.blocks-grid-list-compact-tiles-header {\n  display: flex;\n  align-items: center;\n  justify-content: space-between;\n  gap: var(--fandhe-space-4);\n  flex-wrap: wrap;\n}\n\
[data-scope=\"list\"][data-part=\"root\"][data-blocks-grid-list-compact-tiles-list] {\n  margin: 0;\n  padding: 0;\n  display: grid;\n  grid-template-columns: 1fr;\n  gap: var(--fandhe-space-3);\n}\n\
@media (min-width: 40rem) {\n  [data-scope=\"list\"][data-part=\"root\"][data-blocks-grid-list-compact-tiles-list] {\n    grid-template-columns: repeat(2, minmax(0, 1fr));\n  }\n}\n\
@media (min-width: 64rem) {\n  [data-scope=\"list\"][data-part=\"root\"][data-blocks-grid-list-compact-tiles-list] {\n    grid-template-columns: repeat(4, minmax(0, 1fr));\n  }\n}\n\
[data-scope=\"item\"][data-part=\"root\"][data-blocks-grid-list-compact-tiles-tile] {\n  position: relative;\n}\n\
[data-blocks-grid-list-compact-tiles-list] [data-scope=\"item\"][data-part=\"title\"], [data-blocks-grid-list-compact-tiles-list] [data-scope=\"item\"][data-part=\"description\"] {\n  min-width: 0;\n  overflow: hidden;\n  text-overflow: ellipsis;\n  white-space: nowrap;\n}\n\
[data-blocks-grid-list-compact-tiles-icon] {\n  display: flex;\n  align-items: center;\n  justify-content: center;\n  width: var(--fandhe-space-10);\n  height: var(--fandhe-space-10);\n  border-radius: var(--fandhe-radius-sm);\n  font-size: var(--fandhe-font-font-size-sm, 0.875rem);\n  font-weight: var(--fandhe-font-font-weight-medium);\n}\n\
[data-blocks-grid-list-compact-tiles-icon][data-tone=\"accent\"] {\n  background: var(--fandhe-color-accent-subtle);\n  color: var(--fandhe-color-accent-fg-subtle);\n}\n\
[data-blocks-grid-list-compact-tiles-icon][data-tone=\"info\"] {\n  background: var(--fandhe-color-info-subtle);\n  color: var(--fandhe-color-info-fg-subtle);\n}\n\
[data-blocks-grid-list-compact-tiles-icon][data-tone=\"success\"] {\n  background: var(--fandhe-color-success-subtle);\n  color: var(--fandhe-color-success-fg-subtle);\n}\n\
[data-blocks-grid-list-compact-tiles-icon][data-tone=\"warning\"] {\n  background: var(--fandhe-color-warning-subtle);\n  color: var(--fandhe-color-warning-fg-subtle);\n}\n\
[data-blocks-grid-list-compact-tiles-menu-trigger] {\n  position: relative;\n  z-index: 1;\n}\n";

#[cfg(test)]
mod tests {
    use super::{demo, LAYOUT_CSS};
    use fandhe_frontend_core::render;

    /// Demo が期待する 8 部品を持つこと。
    #[test]
    fn demo_composes_expected_parts() {
        let html = render(&demo());
        for scope in [
            "data-scope=\"list\"",
            "data-scope=\"avatar\"",
            "data-scope=\"heading\"",
            "data-scope=\"link\"",
            "data-scope=\"link-overlay\"",
            "data-scope=\"button\"",
            "data-scope=\"menu\"",
            "data-scope=\"item\"",
        ] {
            assert!(html.contains(scope), "demo output should contain {scope}");
        }
    }

    /// 非対話制約（`<form>` なし・`href="#"` なし・`data:` src なし）を
    /// 満たすこと。
    #[test]
    fn demo_has_no_form_dead_links_or_data_uri() {
        let html = render(&demo());
        assert!(!html.contains("<form"));
        assert!(!html.contains("href=\"#\""));
        assert!(!html.contains("src=\"data:"));
    }

    /// タイルの件数が A（プロジェクト）・B（人物）とも 4 件であること。
    #[test]
    fn demo_renders_four_tiles_per_variant() {
        let html = render(&demo());
        assert_eq!(
            html.matches("data-blocks-grid-list-compact-tiles-tile=\"\"")
                .count(),
            4,
            "variant A should render exactly 4 project tiles"
        );
        assert_eq!(
            html.matches("data-scope=\"avatar\" data-part=\"root\"")
                .count(),
            4
        );
    }

    /// menu content に `hidden` が付き、trigger に `aria-expanded="false"`
    /// が付くこと（閉じた静的状態、モジュール doc「`<form>` を持たない」
    /// 節）。
    #[test]
    fn menu_content_is_closed_by_default() {
        let html = render(&demo());
        assert!(html.contains(r#"aria-expanded="false""#));
        assert_eq!(
            html.matches("data-blocks-grid-list-compact-tiles-menu-trigger=\"\"")
                .count(),
            4
        );
    }

    /// B の `item::root`（`href` 付きの `<a>`）の内側に `<button` が無い
    /// こと（対話要素の入れ子を避ける、モジュール doc「2 variant 併記」
    /// 節）。
    #[test]
    fn member_tiles_have_no_nested_interactive_elements() {
        let html = render(&instance_members_only());
        assert!(!html.contains("<button"));
    }

    /// [`member_tiles_have_no_nested_interactive_elements`] 用のヘルパ
    /// （Variant B のみをレンダリングする）。
    fn instance_members_only() -> fandhe_frontend_core::Node {
        super::instance_members()
    }

    /// [`LAYOUT_CSS`] が想定するブレークポイント条件を持つこと。
    #[test]
    fn layout_css_has_responsive_grid_columns() {
        assert!(LAYOUT_CSS.contains("@media (min-width: 40rem)"));
        assert!(LAYOUT_CSS.contains("@media (min-width: 64rem)"));
        assert!(LAYOUT_CSS.contains("grid-template-columns: repeat(4, minmax(0, 1fr));"));
    }

    /// メニュー trigger を overlay より前面へ出す z-index 上書きを固定
    /// する。
    #[test]
    fn layout_css_raises_menu_trigger_above_overlay() {
        assert!(LAYOUT_CSS.contains("[data-blocks-grid-list-compact-tiles-menu-trigger]"));
        assert!(LAYOUT_CSS.contains("z-index: 1;"));
    }
}
