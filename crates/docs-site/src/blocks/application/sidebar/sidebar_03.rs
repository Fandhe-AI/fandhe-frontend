//! `sidebar-03` block。shadcn/ui Blocks の `sidebar-03`（submenu 付きサイドバー）に相当する合成例。部品は
//! `sidebar`/`breadcrumb`/`separator`/`icon` で [`BLOCK`] の `parts` と一致させる契約（`collapsible`/`menu`/`avatar` は使わない）。`<form>`
//! は出さず認証・送信・永続化を行わず、データは架空（実企業名・実在人物・実クレデンシャル・PII なし）。`sidebar` 全パーツ・`breadcrumb::root`・`separator::separator` は `class`
//! を除く（`drop_class_attr`）ため CSS フックは `data-blocks-sidebar-03-*`。
//! # 無 JS のため静的 1 インスタンス
//! 既定 `collapsible="offcanvas"`（icon 折りたたみなし）のため expanded の 1 インスタンスのみ掲示する（`docs/design/docs-site-blocks-section.md` §2）。
//! # `asChild` 相当が無い点と `href` の扱い
//! 項目は死リンクを出さない（`blocks_contract.rs` が `href="#"` を禁止）ため `href: None`（`<button type="button">`）。`aria-current="page"`
//! は出ないが `data-active` は `href` に依らず出力される。
//! # Issue 見立てとの差異（`input` 付き header は採らない）
//! 参照実物（`docs/design/reference-screenshots/shadcn-block-sidebar-03-1.png`）の header は `SidebarMenuButton size="lg"` 1 個のみで、
//! 検索 `input` も version-switcher も存在しない。受け入れ条件がスクショ比較のため `input` は置かない。
//! `sidebar::input` は `/themes/sidebar/` で別途掲示済みで、不使用は部品の不足を意味しない。
//! # ラベルは一般名詞へ置換（他社製品名を持ち込まない）
//! 他社製品名を持ち込まない方針（`crate::blocks` モジュール doc「セキュリティ不変条件」節）に従い、「Config Options」「Compiler」「Bundler」「Hot Reload」等の一般名にする。
//! # アイコンは自作の単純幾何図形（著作物を複製しない）
//! lucide 等の path データは使わず、`sidebar_07` と同程度の単純な矩形を自作する。
//! # ブランド 2 行ラベルは `pre-styled-ui` 内部マーカーへの子孫セレクタで補う
//! `menu_button` は `children` を内側 `span`（`data-fandhe-sidebar-menu-button-label`、`pub(crate)`）へ集約し `data-*` を付けられないため、
//! 子孫セレクタ `[data-blocks-sidebar-03-brand] [data-fandhe-sidebar-menu-button-label]` で 2 行縦積みにする（[`LAYOUT_CSS`]）。属性名の真実源は
//! `pre-styled-ui` 側で、リネームされると CSS は静かに効かなくなる。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use fandhe_frontend_core::{div, el, span, text, Node};
use fandhe_frontend_pre_styled_ui::breadcrumb::{self, BreadcrumbVariant};
use fandhe_frontend_pre_styled_ui::icon::{icon, IconProps};
use fandhe_frontend_pre_styled_ui::separator::{self, SeparatorProps, SeparatorVariant};
use fandhe_frontend_pre_styled_ui::sidebar;
use fandhe_frontend_pre_styled_ui::sidebar::{
    Sidebar, SidebarMenuButtonProps, SidebarMenuButtonSize, SidebarMenuSubButtonProps,
    SidebarProps, SidebarState,
};
use fandhe_frontend_pre_styled_ui::{Orientation, Size};

/// 自作の単純な矩形アイコン（`d` は呼び出し側が座標を選ぶ、モジュール doc
/// 「アイコンは自作の単純幾何図形」参照）。
fn geo_icon(path_d: &'static str) -> Node {
    icon(
        &IconProps::default(),
        vec![],
        vec![el("path", vec![("d", path_d)], vec![])],
    )
}

/// header のブランド行（`size="lg"` の `menu_button` 1 個。角丸の濃色
/// アイコン枠 + 「Documentation」/「v1.0.0」の 2 行ラベル。モジュール doc
/// 「Issue 見立てとの差異」参照）。
fn brand_header() -> Node {
    let icon_box = div(
        vec![("data-blocks-sidebar-03-brand-icon", "")],
        vec![geo_icon("M4 4h16v16H4z")],
    );
    let button = sidebar::menu_button(
        &SidebarMenuButtonProps {
            href: None,
            size: SidebarMenuButtonSize::Lg,
            ..Default::default()
        },
        Some(icon_box),
        vec![("data-blocks-sidebar-03-brand", "")],
        vec![
            span(vec![], vec![text("Documentation")]),
            span(vec![], vec![text("v1.0.0")]),
        ],
    );
    sidebar::header(
        vec![],
        vec![sidebar::menu(
            vec![],
            vec![sidebar::menu_item(vec![], vec![button])],
        )],
    )
}

/// nav の 1 グループ（親見出しの `menu_button` + `menu-sub` の子項目群）。
/// `active` に一致する子項目のみ `data-active` を付与する
/// （モジュール doc「`asChild` 相当が無い点と `href` の扱い」参照）。
fn nav_group(title: &'static str, active: Option<&'static str>, subs: &[&'static str]) -> Node {
    let parent = sidebar::menu_button(
        &SidebarMenuButtonProps {
            href: None,
            ..Default::default()
        },
        None,
        vec![("data-blocks-sidebar-03-parent", "")],
        vec![text(title)],
    );
    let sub_items: Vec<Node> = subs
        .iter()
        .map(|label| {
            sidebar::menu_sub_item(
                vec![],
                vec![sidebar::menu_sub_button(
                    &SidebarMenuSubButtonProps {
                        href: None,
                        active: active == Some(*label),
                        ..Default::default()
                    },
                    vec![],
                    vec![text(*label)],
                )],
            )
        })
        .collect();
    sidebar::menu_item(vec![], vec![parent, sidebar::menu_sub(vec![], sub_items)])
}

/// nav データ（参照実物の 5 グループ・26 項目。他社製品固有名は一般名へ
/// 置換、モジュール doc「ラベルは一般名詞へ置換」参照）。
fn nav_content() -> Node {
    let groups = vec![
        nav_group(
            "Getting Started",
            None,
            &["Installation", "Project Structure"],
        ),
        nav_group(
            "Build Your Application",
            Some("Data Fetching"),
            &[
                "Routing",
                "Data Fetching",
                "Rendering",
                "Caching",
                "Styling",
                "Optimizing",
                "Configuring",
                "Testing",
                "Authentication",
                "Deploying",
                "Upgrading",
                "Examples",
            ],
        ),
        nav_group(
            "API Reference",
            None,
            &[
                "Components",
                "File Conventions",
                "Functions",
                "Config Options",
                "CLI",
                "Edge Runtime",
            ],
        ),
        nav_group(
            "Architecture",
            None,
            &[
                "Accessibility",
                "Hot Reload",
                "Compiler",
                "Supported Browsers",
                "Bundler",
            ],
        ),
        nav_group("Community", None, &["Contribution Guide"]),
    ];
    sidebar::content(
        vec![],
        vec![sidebar::group(
            None,
            vec![],
            vec![sidebar::group_content(
                vec![],
                vec![sidebar::menu(vec![], groups)],
            )],
        )],
    )
}

/// 左サイドバーの `root`（`sidebar_07::app_sidebar` と同型、`provider` の
/// 直接の子として置く）。
fn app_sidebar(state: &Sidebar, props: &SidebarProps, root_id: &str) -> Node {
    sidebar::root(
        state,
        props,
        "Main navigation",
        Some(root_id),
        vec![],
        vec![
            brand_header(),
            nav_content(),
            sidebar::rail(state, "Toggle sidebar rail", vec![], vec![]),
        ],
    )
}

/// inset 側（トリガー + 縦 separator + breadcrumb のヘッダー、3 枚の
/// プレースホルダーカード、大きなプレースホルダー 1 枚。
/// `sidebar_07::inset_area` と同型）。
fn inset_area(state: &Sidebar, root_id: &str) -> Node {
    let header = div(
        vec![("data-blocks-sidebar-03-header", "")],
        vec![
            sidebar::trigger(state, "Toggle sidebar", Some(root_id), vec![], vec![]),
            separator::separator(
                &SeparatorProps {
                    orientation: Orientation::Vertical,
                    variant: SeparatorVariant::Solid,
                },
                vec![],
            ),
            breadcrumb::root(
                Size::Md,
                BreadcrumbVariant::default(),
                Some("Breadcrumb"),
                vec![],
                vec![breadcrumb::list(
                    vec![],
                    vec![
                        breadcrumb::item(
                            vec![],
                            vec![breadcrumb::link(
                                "../",
                                vec![],
                                vec![text("Build Your Application")],
                            )],
                        ),
                        breadcrumb::separator(vec![], vec![text("/")]),
                        breadcrumb::item(
                            vec![],
                            vec![breadcrumb::current_link(
                                vec![],
                                vec![text("Data Fetching")],
                            )],
                        ),
                    ],
                )],
            ),
        ],
    );

    let grid = div(
        vec![("data-blocks-sidebar-03-grid", "")],
        vec![
            div(vec![("data-blocks-sidebar-03-placeholder", "")], vec![]),
            div(vec![("data-blocks-sidebar-03-placeholder", "")], vec![]),
            div(vec![("data-blocks-sidebar-03-placeholder", "")], vec![]),
        ],
    );
    let large_placeholder = div(vec![("data-blocks-sidebar-03-placeholder-lg", "")], vec![]);

    sidebar::inset(vec![], vec![header, grid, large_placeholder])
}

/// `sidebar-03` の Demo 本体。呼び出しごとに同一の `Node` を返す純関数
/// （モジュール doc「無 JS のため静的 1 インスタンス」参照。既定
/// `collapsible: Offcanvas` のまま `Expanded` の単一インスタンスを描画）。
pub fn demo() -> Node {
    let state = Sidebar::new(SidebarState::Expanded);
    let props = SidebarProps::default();
    let root_id = "blocks-sidebar-03-root";
    sidebar::provider(
        &state,
        &props,
        vec![("data-blocks-sidebar-03-instance", "")],
        vec![
            app_sidebar(&state, &props, root_id),
            inset_area(&state, root_id),
        ],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/sidebar-03/",
    title: "sidebar-03",
    category: BlockCategory::Sidebar,
    rust_source: "crates/docs-site/src/blocks/application/sidebar/sidebar_03.rs",
    demo_class: "blocks-sidebar-03",
    parts: &[
        Part {
            label: "Sidebar",
            path: "/themes/sidebar/",
        },
        Part {
            label: "Breadcrumb",
            path: "/themes/breadcrumb/",
        },
        Part {
            label: "Separator",
            path: "/themes/separator/",
        },
        Part {
            label: "Icon",
            path: "/themes/icon/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// [`super::mod@self`] の `stylesheet()` が `push_css` する block 固有の
/// レイアウト CSS（`docs/design/docs-site-blocks-section.md` §10 追記節に
/// 従い、並列進行する他 block との `mod.rs::LAYOUT_CSS` 追記衝突を避け
/// 本モジュール側の定数へ分離する）。
///
/// `[data-blocks-sidebar-03-brand] [data-fandhe-sidebar-menu-button-label]`
/// のセレクタはモジュール doc「ブランド 2 行ラベルは `pre-styled-ui` 内部
/// マーカーへの子孫セレクタで補う」節が参照する `pre-styled-ui` 非公開
/// マーカー属性へ依存する（`pre-styled-ui` 側の属性名変更で静かに効かなく
/// なる、コンパイルエラーにはならない結合）。
const LAYOUT_CSS: &str = "\
.blocks-demo.blocks-sidebar-03 {\n  padding: 0;\n  overflow-x: auto;\n}\n\
[data-blocks-sidebar-03-instance][data-scope=\"sidebar\"][data-part=\"provider\"] {\n  min-height: 40rem;\n  height: auto;\n  min-width: 56rem;\n}\n\
[data-blocks-sidebar-03-brand-icon] {\n  display: flex;\n  align-items: center;\n  justify-content: center;\n  width: 2rem;\n  height: 2rem;\n  flex-shrink: 0;\n  border-radius: var(--fandhe-radius-md);\n  background: var(--fandhe-color-fg);\n  color: var(--fandhe-color-bg);\n}\n\
[data-blocks-sidebar-03-brand] [data-fandhe-sidebar-menu-button-label] {\n  display: flex;\n  flex-direction: column;\n  line-height: 1.2;\n}\n\
[data-blocks-sidebar-03-parent] {\n  font-weight: var(--fandhe-font-font-weight-medium, 500);\n}\n\
[data-blocks-sidebar-03-header] {\n  display: flex;\n  align-items: center;\n  gap: 0.75rem;\n  padding: 1rem 1.5rem;\n  border-bottom: 1px solid var(--fandhe-color-border);\n}\n\
[data-blocks-sidebar-03-grid] {\n  display: grid;\n  grid-template-columns: repeat(3, minmax(0, 1fr));\n  gap: 1rem;\n  padding: 0 1.5rem;\n  margin-top: 1.5rem;\n}\n\
[data-blocks-sidebar-03-placeholder] {\n  aspect-ratio: 16 / 9;\n  border-radius: var(--fandhe-radius-lg);\n  background: var(--fandhe-color-bg-muted);\n}\n\
[data-blocks-sidebar-03-placeholder-lg] {\n  min-height: 16rem;\n  border-radius: var(--fandhe-radius-lg);\n  background: var(--fandhe-color-bg-muted);\n  margin: 1.5rem;\n}\n";
