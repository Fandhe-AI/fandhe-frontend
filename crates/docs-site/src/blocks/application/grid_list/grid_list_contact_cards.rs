//! `grid-list-contact-cards` block（Application / Grid List）。連絡先カードを 1〜4 列のグリッドに並べる。R0973（主参照、横型）と R0974（集約元、縦型）を集約。
//! 部品は `card`/`avatar`/`badge`/`button`/`icon`/`list` の 6 部品（[`BLOCK`] の `parts` と一致させる契約）。文言・配色・アイコンは独自（転記制限）で PII なし。
//!
//! # horizontal / vertical の 2 インスタンスを並べる理由
//! 主参照 R0973（[`horizontal_card`]、左に名前・役職・権限バッジ、右に小アバター）に対し、集約元 R0974（[`vertical_card`]、中央に大アバター、下に名前などを縦積み）を並記する。
//! `testimonial_card_grid` と同型の判断で、1 つの Demo に詰めるより 2 例を並べる方が違いを読み取りやすい。
//!
//! # CSS フックの選び方
//! `card::root`/`avatar::root`/`badge::badge`/`button::button`/`icon::icon`/`list::root` は `drop_class_attr` で `class` を除くため固有フックは `data-blocks-grid-list-contact-cards-*`。
//! `card::body`/`card::footer`/`button::button` の recipe セレクタ（詳細度 (0,2,0,0)）が `flex-direction`/padding を宣言するため単一クラスの上書きは負ける（横型が縦積みになった実例）。
//! `.…-main`/`.…-actions` は recipe 要素への複合セレクタ（詳細度 (0,3,0,0)）で書く（`layout_css_contract` テスト参照）。
//!
//! # `@container` で列数を切り替える理由
//! Demo 枠幅はビューポートと一致しないため `@container`。`28rem`/`34rem` で 1→2→3 列、`vertical` のみ `40rem` で 4 列（横型は情報量が多く 4 列だと窮屈なため据え置く。Demo 枠の上限は約 `43rem`）。
//! `@container` 内の規則はコンテナー自身へ効かず、variant 属性はコンテナーに付くため、縦型判定は grid 要素の `data-…-grid-variant="vertical"` で行う。
//!
//! # 3・4 列でのアクションボタンのクリップ回避
//! 2 分割アクションは `footer` の `gap: 0` を明示（区切り線が片側へ寄るため）。既定 `Size::Md` の ghost ボタンは半幅より広く `overflow: hidden` の `card::root` にクリップされるため、
//! `Size::Sm`（[`mail_icon`]/[`phone_icon`] も `Size::Sm`）+ ボタンの `min-width: 0`。4 列（カード約 `142px`、ボタン約 `71px` 対 content 約 `90px`）ではなお不足するため、
//! 3 列以上（`34rem` 幅から。3 列でもカード幅次第で不足し得るため 4 列限定にしない）で `[data-blocks-grid-list-contact-cards-action] svg` を非表示にし、ボタン padding を `--fandhe-space-2` へ縮める。
//!
//! # アバター・アイコンの a11y
//! avatar の画像は隣接する氏名と同じ情報のため `alt=""`、無 JS のため `ImageStatus::Loaded` を明示。メール・電話アイコンは自作の幾何図形で `IconProps { label: None, .. }`（`aria-hidden="true"`）で、操作の意味は可視テキストが伝える。
//! 見出しは置かない（ページ側が `## Demo` で `h2` を出す。状態ラベルは素の `div`）。
//!
//! # `mailto:`/`tel:` リンクを使わない理由
//! Issue がボタン表現を指定しているため `href` 付きの `<a>` ではなく `button::button`（既定 `type="button"`）を使う。送信先を持たない静的表示で、暗黙の送信・遷移は起こらない。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use crate::blocks::dummy_assets;
use fandhe_frontend_core::{div, el, text, Node};
use fandhe_frontend_pre_styled_ui::avatar::{self, AvatarProps, AvatarShape, ImageStatus};
use fandhe_frontend_pre_styled_ui::badge::{self, BadgeProps, BadgeVariant};
use fandhe_frontend_pre_styled_ui::button::{self, ButtonProps, ButtonVariant};
use fandhe_frontend_pre_styled_ui::card::{self, CardProps};
use fandhe_frontend_pre_styled_ui::icon::{icon, IconProps};
use fandhe_frontend_pre_styled_ui::list::{self, ListType, ListVariant};
use fandhe_frontend_pre_styled_ui::{ColorPalette, Size};

/// 連絡先 1 件分の静的データ（架空、実企業名・PII を含まない）。
struct Contact {
    name: &'static str,
    role: &'static str,
    permission: &'static str,
    palette: ColorPalette,
}

/// `horizontal`（R0973）用の 6 件。
const CONTACTS_HORIZONTAL: [Contact; 6] = [
    Contact {
        name: "Haruto Fujimaki",
        role: "Product Designer",
        permission: "管理者",
        palette: ColorPalette::Success,
    },
    Contact {
        name: "Elena Vasquez",
        role: "Engineering Lead",
        permission: "編集者",
        palette: ColorPalette::Info,
    },
    Contact {
        name: "Kwame Boateng",
        role: "Customer Success Manager",
        permission: "閲覧者",
        palette: ColorPalette::Neutral,
    },
    Contact {
        name: "Mei Lindqvist",
        role: "Data Analyst",
        permission: "編集者",
        palette: ColorPalette::Info,
    },
    Contact {
        name: "Noor Al-Sayed",
        role: "Marketing Strategist",
        permission: "閲覧者",
        palette: ColorPalette::Neutral,
    },
    Contact {
        name: "Ola Bergström",
        role: "Operations Coordinator",
        permission: "管理者",
        palette: ColorPalette::Success,
    },
];

/// `vertical`（R0974）用の 8 件。
const CONTACTS_VERTICAL: [Contact; 8] = [
    Contact {
        name: "Priya Chandran",
        role: "Customer Success Manager",
        permission: "編集者",
        palette: ColorPalette::Info,
    },
    Contact {
        name: "Théo Marchetti",
        role: "Data Analyst",
        permission: "閲覧者",
        palette: ColorPalette::Neutral,
    },
    Contact {
        name: "Ingrid Solheim",
        role: "Product Manager",
        permission: "管理者",
        palette: ColorPalette::Success,
    },
    Contact {
        name: "Diego Alcantara",
        role: "Support Engineer",
        permission: "閲覧者",
        palette: ColorPalette::Neutral,
    },
    Contact {
        name: "Amara Okafor",
        role: "Sales Manager",
        permission: "編集者",
        palette: ColorPalette::Info,
    },
    Contact {
        name: "Lukas Hoffmann",
        role: "QA Engineer",
        permission: "閲覧者",
        palette: ColorPalette::Neutral,
    },
    Contact {
        name: "Saanvi Rao",
        role: "Content Strategist",
        permission: "編集者",
        palette: ColorPalette::Info,
    },
    Contact {
        name: "Marcus Lindberg",
        role: "Operations Analyst",
        permission: "管理者",
        palette: ColorPalette::Success,
    },
];

/// メール封筒アイコン（装飾、モジュール doc「アバター・アイコンの a11y」節）。
/// `Size::Sm`（`actions_footer` のボタンサイズに合わせる。モジュール doc
/// 「3・4 列でのアクションボタンのクリップ回避」節参照）。
fn mail_icon() -> Node {
    icon(
        &IconProps {
            size: Size::Sm,
            label: None,
            ..IconProps::default()
        },
        vec![],
        vec![el(
            "path",
            vec![
                ("d", "M4 6h16v12H4z M4 6l8 7 8-7"),
                ("fill", "none"),
                ("stroke", "currentColor"),
                ("stroke-width", "1.5"),
                ("stroke-linejoin", "round"),
                ("stroke-linecap", "round"),
            ],
            vec![],
        )],
    )
}

/// 電話受話器アイコン（装飾、`Size::Sm`。`mail_icon` と同じ理由）。
fn phone_icon() -> Node {
    icon(
        &IconProps {
            size: Size::Sm,
            label: None,
            ..IconProps::default()
        },
        vec![],
        vec![el(
            "path",
            vec![
                (
                    "d",
                    "M5 4h3l2 5-2.5 1.5a11 11 0 0 0 5 5L14 13l5 2v3a2 2 0 0 1-2 2A15 15 0 0 1 3 6a2 2 0 0 1 2-2z",
                ),
                ("fill", "none"),
                ("stroke", "currentColor"),
                ("stroke-width", "1.5"),
                ("stroke-linejoin", "round"),
                ("stroke-linecap", "round"),
            ],
            vec![],
        )],
    )
}

/// 権限バッジ 1 件（`Size::Sm`・`BadgeVariant::Subtle`）。
fn permission_badge(item: &Contact) -> Node {
    badge::badge(
        &BadgeProps {
            variant: BadgeVariant::Subtle,
            size: Size::Sm,
            palette: item.palette,
            shape: None,
        },
        vec![],
        vec![text(item.permission)],
    )
}

/// メール・電話の 2 分割アクション行（横型・縦型共通、モジュール doc
/// 「`mailto:`/`tel:` リンクを使わない理由」節）。`Size::Sm`（既定 `Md`
/// より水平 padding・font-size が小さい）にする理由はモジュール doc
/// 「3・4 列でのアクションボタンのクリップ回避」節参照（イシュー #3363
/// レビュー指摘）。
fn actions_footer() -> Node {
    card::footer(
        vec![("class", "blocks-grid-list-contact-cards-actions")],
        vec![
            button::button(
                &ButtonProps {
                    variant: ButtonVariant::Ghost,
                    size: Size::Sm,
                    ..ButtonProps::default()
                },
                vec![("data-blocks-grid-list-contact-cards-action", "")],
                vec![mail_icon(), text("メール")],
            ),
            button::button(
                &ButtonProps {
                    variant: ButtonVariant::Ghost,
                    size: Size::Sm,
                    ..ButtonProps::default()
                },
                vec![("data-blocks-grid-list-contact-cards-action", "")],
                vec![phone_icon(), text("電話")],
            ),
        ],
    )
}

/// 横型カード 1 枚（R0973。左に名前・役職・権限バッジ、右に小さい
/// アバター）。
fn horizontal_card(item: &Contact) -> Node {
    card::root(
        CardProps::default(),
        vec![],
        vec![
            card::body(
                vec![("class", "blocks-grid-list-contact-cards-main")],
                vec![
                    div(
                        vec![("class", "blocks-grid-list-contact-cards-info")],
                        vec![
                            div(vec![], vec![text(item.name)]),
                            permission_badge(item),
                            div(
                                vec![("class", "blocks-grid-list-contact-cards-role")],
                                vec![text(item.role)],
                            ),
                        ],
                    ),
                    avatar::root(
                        &AvatarProps {
                            size: Size::Md,
                            shape: AvatarShape::Circle,
                            ..AvatarProps::default()
                        },
                        vec![("data-blocks-grid-list-contact-cards-avatar", "")],
                        vec![avatar::image(
                            ImageStatus::Loaded,
                            dummy_assets::AVATAR_SRC,
                            "",
                            vec![],
                        )],
                    ),
                ],
            ),
            actions_footer(),
        ],
    )
}

/// 縦型カード 1 枚（R0974。中央に大きいアバター、その下に名前などを縦に
/// 積む）。
fn vertical_card(item: &Contact) -> Node {
    card::root(
        CardProps::default(),
        vec![],
        vec![
            card::body(
                vec![("class", "blocks-grid-list-contact-cards-stack")],
                vec![
                    avatar::root(
                        &AvatarProps {
                            size: Size::Xl,
                            shape: AvatarShape::Circle,
                            ..AvatarProps::default()
                        },
                        vec![("data-blocks-grid-list-contact-cards-avatar", "")],
                        vec![avatar::image(
                            ImageStatus::Loaded,
                            dummy_assets::AVATAR_SRC,
                            "",
                            vec![],
                        )],
                    ),
                    div(vec![], vec![text(item.name)]),
                    div(
                        vec![("class", "blocks-grid-list-contact-cards-role")],
                        vec![text(item.role)],
                    ),
                    permission_badge(item),
                ],
            ),
            actions_footer(),
        ],
    )
}

/// 1 枚のカードを `list::item` へ包む（モジュール doc「CSS フックの選び方」
/// 節。`ListVariant::Plain` の item は `display: flex; align-items:
/// flex-start` になり item 自身は親 grid セルいっぱいに伸びるが、その
/// 唯一の子である card は主軸方向（既定 row）にサイズが content 依存の
/// まま先頭寄せに残る。`blocks-grid-list-contact-cards-item` 側は
/// `min-width: 0`（オーバーフロー対策）のみを持ち、card 側のセレクタへ
/// `flex: 1; width: 100%` を持たせてグリッドセルいっぱいへ伸長させる）。
///
/// `list::item` recipe（`[data-scope="list"][data-part="item"]`）の既定
/// `margin-block: var(--fandhe-space-1)` はリセットされておらず、grid の
/// `gap`（行間隔）に上乗せされて先頭・末尾行に余分な余白を生む（Bugbot 指摘、
/// イシュー #3363 レビュー）。grid レイアウトでは行間隔は `gap` のみが担う
/// べきのため、`[data-scope="list"][data-part="item"].blocks-grid-list-contact-cards-item`
/// の複合セレクタ（recipe と同じ詳細度 (0,2,0,0)）で `margin-block: 0` を
/// 明示上書きする。
fn card_item(card: Node) -> Node {
    list::item(
        vec![("class", "blocks-grid-list-contact-cards-item")],
        vec![card],
    )
}

/// インスタンス 1 件分（状態ラベル + グリッド）を組み立てる。
fn instance(variant: &'static str, label: &'static str, cards: Vec<Node>) -> Node {
    div(
        vec![("data-blocks-grid-list-contact-cards-variant", variant)],
        vec![
            div(
                vec![("class", "blocks-grid-list-contact-cards-label")],
                vec![text(label)],
            ),
            list::root(
                ListType::Unordered,
                ListVariant::Plain,
                vec![
                    ("data-blocks-grid-list-contact-cards-grid", ""),
                    ("data-blocks-grid-list-contact-cards-grid-variant", variant),
                ],
                cards,
            ),
        ],
    )
}

/// `grid-list-contact-cards` の Demo 本体。呼び出しごとに同一の `Node` を
/// 返す純関数。horizontal/vertical の 2 インスタンスを縦に並べる
/// （モジュール doc「horizontal / vertical の 2 インスタンスを並べる理由」
/// 節）。
pub fn demo() -> Node {
    let horizontal_cards: Vec<Node> = CONTACTS_HORIZONTAL
        .iter()
        .map(|item| card_item(horizontal_card(item)))
        .collect();
    let vertical_cards: Vec<Node> = CONTACTS_VERTICAL
        .iter()
        .map(|item| card_item(vertical_card(item)))
        .collect();

    div(
        vec![("class", "blocks-grid-list-contact-cards-layout")],
        vec![
            instance("horizontal", "横型カード（主参照）", horizontal_cards),
            instance("vertical", "縦型カード（集約元）", vertical_cards),
        ],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの
/// `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/grid-list-contact-cards/",
    title: "grid-list-contact-cards",
    category: BlockCategory::GridList,
    rust_source: "crates/docs-site/src/blocks/application/grid_list/grid_list_contact_cards.rs",
    demo_class: "blocks-grid-list-contact-cards",
    parts: &[
        Part {
            label: "Card",
            path: "/themes/card/",
        },
        Part {
            label: "Avatar",
            path: "/themes/avatar/",
        },
        Part {
            label: "Badge",
            path: "/themes/badge/",
        },
        Part {
            label: "Button",
            path: "/themes/button/",
        },
        Part {
            label: "Icon",
            path: "/themes/icon/",
        },
        Part {
            label: "List",
            path: "/themes/list/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `grid_list_contact_cards` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節と同型）。既定（狭幅）は 1 列、`28rem`
/// 以上で 2 列、`34rem` 以上で 3 列、`vertical` インスタンスのみ `40rem`
/// 以上でさらに 4 列へ増やす（モジュール doc「`@container` で列数を
/// 切り替える理由」節）。
const LAYOUT_CSS: &str = "\
.blocks-grid-list-contact-cards-layout {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-10);\n}\n\
.blocks-grid-list-contact-cards-layout > [data-blocks-grid-list-contact-cards-variant] {\n  container-type: inline-size;\n  container-name: blocks-grid-list-contact-cards;\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-4);\n}\n\
.blocks-grid-list-contact-cards-label {\n  color: var(--fandhe-color-fg-muted);\n  font-size: 0.875rem;\n}\n\
[data-blocks-grid-list-contact-cards-grid] {\n  display: grid;\n  grid-template-columns: minmax(0, 1fr);\n  gap: var(--fandhe-space-6);\n  margin: 0;\n  padding: 0;\n}\n\
.blocks-grid-list-contact-cards-item {\n  min-width: 0;\n}\n\
[data-scope=\"list\"][data-part=\"item\"].blocks-grid-list-contact-cards-item {\n  margin-block: 0;\n}\n\
.blocks-grid-list-contact-cards-item [data-scope=\"card\"][data-part=\"root\"] {\n  display: flex;\n  flex: 1;\n  flex-direction: column;\n  width: 100%;\n  height: 100%;\n  overflow: hidden;\n}\n\
[data-scope=\"card\"][data-part=\"body\"].blocks-grid-list-contact-cards-main {\n  display: flex;\n  flex-direction: row;\n  justify-content: space-between;\n  align-items: center;\n  gap: var(--fandhe-space-4);\n}\n\
.blocks-grid-list-contact-cards-info {\n  display: flex;\n  flex-direction: column;\n  align-items: flex-start;\n  gap: var(--fandhe-space-1);\n  min-width: 0;\n}\n\
.blocks-grid-list-contact-cards-role {\n  color: var(--fandhe-color-fg-muted);\n  font-size: 0.875rem;\n}\n\
.blocks-grid-list-contact-cards-stack {\n  display: flex;\n  flex-direction: column;\n  align-items: center;\n  text-align: center;\n  gap: var(--fandhe-space-2);\n}\n\
[data-blocks-grid-list-contact-cards-avatar] {\n  flex-shrink: 0;\n}\n\
[data-scope=\"card\"][data-part=\"footer\"].blocks-grid-list-contact-cards-actions {\n  display: flex;\n  gap: 0;\n  padding: 0;\n  border-top: 1px solid var(--fandhe-color-border);\n  margin-top: auto;\n}\n\
[data-scope=\"button\"][data-part=\"root\"][data-blocks-grid-list-contact-cards-action] {\n  flex: 1;\n  min-width: 0;\n  border-radius: 0;\n  display: flex;\n  align-items: center;\n  justify-content: center;\n  gap: var(--fandhe-space-2);\n}\n\
[data-blocks-grid-list-contact-cards-action] + [data-blocks-grid-list-contact-cards-action] {\n  border-inline-start: 1px solid var(--fandhe-color-border);\n}\n\
@container blocks-grid-list-contact-cards (min-width: 28rem) {\n  \
[data-blocks-grid-list-contact-cards-grid] {\n    grid-template-columns: repeat(2, minmax(0, 1fr));\n  }\n\
}\n\
@container blocks-grid-list-contact-cards (min-width: 34rem) {\n  \
[data-blocks-grid-list-contact-cards-grid] {\n    grid-template-columns: repeat(3, minmax(0, 1fr));\n  }\n  \
[data-scope=\"button\"][data-part=\"root\"][data-blocks-grid-list-contact-cards-action] {\n    padding: 0 var(--fandhe-space-2);\n  }\n  \
[data-blocks-grid-list-contact-cards-action] svg {\n    display: none;\n  }\n\
}\n\
@container blocks-grid-list-contact-cards (min-width: 40rem) {\n  \
[data-blocks-grid-list-contact-cards-grid][data-blocks-grid-list-contact-cards-grid-variant=\"vertical\"] {\n    grid-template-columns: repeat(4, minmax(0, 1fr));\n  }\n\
}\n";

#[cfg(test)]
mod tests {
    use super::{demo, LAYOUT_CSS};
    use fandhe_frontend_core::render;

    fn demo_html() -> String {
        render(&demo())
    }

    #[test]
    fn demo_composes_expected_parts() {
        let html = demo_html();
        for scope in [
            "data-scope=\"card\"",
            "data-scope=\"avatar\"",
            "data-scope=\"badge\"",
            "data-scope=\"button\"",
            "data-scope=\"list\"",
        ] {
            assert!(html.contains(scope), "demo should contain {scope}");
        }
        assert!(
            html.contains("<svg"),
            "demo should render icon svg elements"
        );
        assert!(html.contains(crate::blocks::dummy_assets::AVATAR_SRC));
    }

    #[test]
    fn no_form_semantics_or_dead_links() {
        let html = demo_html();
        assert_eq!(html.matches(r#"type="button""#).count(), 2 * (6 + 8));
        assert!(!html.contains("<form"));
        assert!(!html.contains("href=\"#\""));
        assert!(!html.contains("href="));
        assert!(!html.contains("src=\"data:"));
    }

    #[test]
    fn both_variants_are_present_exactly_once() {
        let html = demo_html();
        for variant in ["horizontal", "vertical"] {
            let attr = format!(r#"data-blocks-grid-list-contact-cards-variant="{variant}""#);
            assert_eq!(
                html.matches(&attr).count(),
                1,
                "variant {variant} should appear exactly once"
            );
        }
    }

    #[test]
    fn card_and_list_counts_match_instances() {
        let html = demo_html();
        assert_eq!(
            html.matches("data-scope=\"card\" data-part=\"root\"")
                .count(),
            6 + 8
        );
        assert_eq!(html.matches("<ul").count(), 2);
    }

    #[test]
    fn layout_css_contract() {
        assert!(!LAYOUT_CSS.contains('<'));
        assert!(LAYOUT_CSS.contains("container-type: inline-size;"));
        assert!(LAYOUT_CSS.contains("@container blocks-grid-list-contact-cards (min-width: 28rem)"));
        assert!(LAYOUT_CSS.contains("@container blocks-grid-list-contact-cards (min-width: 34rem)"));
        assert!(LAYOUT_CSS.contains("@container blocks-grid-list-contact-cards (min-width: 40rem)"));
        assert!(LAYOUT_CSS.contains("repeat(4, minmax(0, 1fr));"));
        // 縦型限定の 4 列判定は grid 要素自身の属性で行う（コンテナー自身
        // への祖先参照を含む子孫セレクタは @container 内で一致しないため、
        // モジュール doc「`@container` で列数を切り替える理由」節参照）。
        assert!(LAYOUT_CSS.contains(
            "[data-blocks-grid-list-contact-cards-grid][data-blocks-grid-list-contact-cards-grid-variant=\"vertical\"]"
        ));
        // horizontal card の main は card::body recipe（詳細度 (0,2,0,0)）に
        // 勝つため複合セレクタ（詳細度 (0,3,0,0)）で flex-direction を
        // 明示上書きする（モジュール doc「CSS フックの選び方」節参照）。
        assert!(LAYOUT_CSS.contains(
            "[data-scope=\"card\"][data-part=\"body\"].blocks-grid-list-contact-cards-main {\n  display: flex;\n  flex-direction: row;"
        ));
        // footer の recipe 既定 gap（`--fandhe-space-2`）を 0 で上書きしない
        // と、2 分割アクションのボタン間に隙間が残り区切り線が片側へ寄る
        // （モジュール doc「3・4 列でのアクションボタンのクリップ回避」節参照）。
        assert!(LAYOUT_CSS.contains(
            "[data-scope=\"card\"][data-part=\"footer\"].blocks-grid-list-contact-cards-actions {\n  display: flex;\n  gap: 0;"
        ));
        // ボタンへ `min-width: 0` を与えないと flex item は content サイズ
        // 未満に縮まず、3・4 列カードで overflow: hidden により
        // メール/電話アクションがクリップされる。
        assert!(LAYOUT_CSS.contains(
            "[data-scope=\"button\"][data-part=\"root\"][data-blocks-grid-list-contact-cards-action] {\n  flex: 1;\n  min-width: 0;"
        ));
        // list::item recipe の既定 margin-block（モジュール doc
        // 「1 枚のカードを list::item へ包む」節参照）を
        // リセットしないと grid の gap に上乗せされ、先頭・末尾行に余分な
        // 余白が生じる。
        assert!(LAYOUT_CSS.contains(
            "[data-scope=\"list\"][data-part=\"item\"].blocks-grid-list-contact-cards-item {\n  margin-block: 0;"
        ));
        // 3 列以上ではアイコン＋ラベル＋既定 padding の content 幅がカード
        // 幅の半分を上回り、4 列（`40rem`）では実測で約 90px 対 71px と
        // クリップする（モジュール doc「3・4
        // 列でのアクションボタンのクリップ回避」節参照）。装飾アイコンを
        // 非表示にし padding をさらに縮めて安全余裕を確保する。
        assert!(LAYOUT_CSS.contains(
            "[data-scope=\"button\"][data-part=\"root\"][data-blocks-grid-list-contact-cards-action] {\n    padding: 0 var(--fandhe-space-2);"
        ));
        assert!(LAYOUT_CSS
            .contains("[data-blocks-grid-list-contact-cards-action] svg {\n    display: none;"));
    }

    #[test]
    fn layout_root_class_differs_from_demo_class() {
        let html = demo_html();
        assert!(html.contains("class=\"blocks-grid-list-contact-cards-layout\""));
        assert_ne!(
            super::BLOCK.demo_class,
            "blocks-grid-list-contact-cards-layout"
        );
    }
}
