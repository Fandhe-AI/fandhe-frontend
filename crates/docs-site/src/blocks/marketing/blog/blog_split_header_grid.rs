//! `blog-split-header-grid` block。見出し左 + 記事グリッド右（対応表 ID R0419 のみが構造の参照元）。取得手段・ファイル名・内部コンポーネント識別子は記載しない
//! （`motion-reference-adoption-policy.md` §9 と同じライセンス上の転記制限）。
//! 部品は `heading`/`text`/`badge`/`card`/`image`/`link` の 6 部品で [`BLOCK`] の `parts` に一致させる契約。`avatar`・`separator`・`link_overlay` は使わない（著者はテキスト表示のみ・カード全面のクリック領域なし）。
//! 見出しは H3、記事タイトルは H4（ページ側が `h2`。`card::title` は `<h3>` 固定のため使わず `card::body` 内に `heading(H4, …)` を置く）。`<form>` は持たず、文言・人名は架空（PII を含まない）。
//! `drop_class_attr` が `class` を除去する部品のフックは `data-blocks-blog-split-header-grid-*` 属性（[`LAYOUT_CSS`] も同じ）、素の `div`/`time` と `card::cover`/`card::body` は `.blocks-blog-split-header-grid-*` クラス。
//! 参照元との差分（原稿「原案差分メモ」参照）: 参照元に無い著者をイシュー仕様に従い追加し、カードの 2 列化は参照元の 48rem でなく 64rem からにする（狭い幅は常に 1 列）。 `text::text` は `core::text` と同名のため `styled_text` として import する。
//!
//! # レイアウト（lg = 64rem をブレークポイントとする理由）
//! `< 64rem` は見出し列（tagline・見出し・説明・「すべての記事を見る」リンク）の下にカードが 1 列で積まれ、`>= 64rem` で左が見出し列（2fr）・右がカード 2 列グリッド（3fr）になる。
//! `@media` 内ではトークンを解決できないため `Breakpoint::Lg`（1024px）のリテラルを [`LAYOUT_CSS`] へ直書きする。ルート grid class は [`demo`] 直下の `blocks-blog-split-header-grid-layout` で、
//! [`Block::demo_class`] とは別名にする（同名だと Demo ラッパーが 1 トラック目に押し込まれる）。
//!
//! # `href="#"` を使わない・`base_path` を受け取れない制約
//! [`Block::demo`] は `base_path` を受け取れないため、記事タイトルと「すべての記事を見る」のリンク先はいずれも [`REPO`]（実在する GitHub リポジトリの外部絶対 URL。外部は `linkcheck::check_links` の対象外）に固定する。
//!
//! # 「すべての記事を見る」は死んだ操作要素にしない（是正）
//! `href` を持てない `<button type="button">` は押しても何も起きない dead control で操作契約・a11y に反するため、[`link::root`] を使う。リンク先は `REPO`、矢印は `aria-hidden` の装飾専用 `<span>`（`blog_featured_with_list::read_more_footer` と同型）。
//!
//! # `<time datetime>` と表示日付の一致
//! 機械可読な ISO 8601 日付（`datetime`）と表示用の日本語表記は別フィールドだが、常に同じ日を指す値を組にする。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use crate::blocks::dummy_assets;
use fandhe_frontend_core::{div, el, text, Node};
use fandhe_frontend_pre_styled_ui::badge::{self, BadgeProps};
use fandhe_frontend_pre_styled_ui::card::{self, CardProps, CardVariant};
use fandhe_frontend_pre_styled_ui::heading::{
    heading, HeadingLevel, HeadingProps, HeadingSize, HeadingWeight,
};
use fandhe_frontend_pre_styled_ui::image::{self, AspectRatio, ImageProps, ImageShape};
use fandhe_frontend_pre_styled_ui::link::{self, LinkProps, LinkVariant};
use fandhe_frontend_pre_styled_ui::text::{self as styled_text, TextProps, TextSize, TextVariant};

/// リンク先の固定外部 URL（モジュール doc「`href="#"` を使わない」節参照）。
const REPO: &str = "https://github.com/Fandhe-AI/fandhe-frontend";

/// 記事 1 件分のダミーデータ（架空、実在の人物・企業とは無関係）。
struct Post {
    date_iso: &'static str,
    date_label: &'static str,
    category: &'static str,
    title: &'static str,
    image_src: &'static str,
    author_index: usize,
}

/// 記事一覧（架空、4 件。`author_index` は
/// [`dummy_assets::PERSON_NAMES`] への添字）。
const POSTS: [Post; 4] = [
    Post {
        date_iso: "2026-09-16",
        date_label: "2026年9月16日",
        category: "設計",
        title: "見出しと一覧を分ける 2 カラム構成の考え方",
        image_src: dummy_assets::SCREENSHOT_SRC,
        author_index: 0,
    },
    Post {
        date_iso: "2026-09-09",
        date_label: "2026年9月9日",
        category: "運用",
        title: "block の索引を長文追記なしで回す",
        image_src: dummy_assets::PRODUCT_SRC,
        author_index: 1,
    },
    Post {
        date_iso: "2026-09-01",
        date_label: "2026年9月1日",
        category: "アクセシビリティ",
        title: "装飾画像の alt を空にしてよい条件",
        image_src: dummy_assets::BACKGROUND_SRC,
        author_index: 2,
    },
    Post {
        date_iso: "2026-08-24",
        date_label: "2026年8月24日",
        category: "テスト",
        title: "合成例のグリッドをブレークポイント別に固定する",
        image_src: dummy_assets::LOGO_SRC,
        author_index: 3,
    },
];

/// `<time datetime>` を組み立てる（モジュール doc「`<time datetime>` と
/// 表示日付の一致」節）。
fn post_date(iso: &str, label: &str) -> Node {
    el(
        "time",
        vec![
            ("class", "blocks-blog-split-header-grid-date"),
            ("datetime", iso),
        ],
        vec![text(label)],
    )
}

/// メタ行（日付 + カテゴリ badge）。
fn meta_row(post: &Post) -> Node {
    div(
        vec![("class", "blocks-blog-split-header-grid-meta")],
        vec![
            post_date(post.date_iso, post.date_label),
            badge::badge(
                &BadgeProps::default(),
                vec![("data-blocks-blog-split-header-grid-category", "")],
                vec![text(post.category)],
            ),
        ],
    )
}

/// 記事カード 1 件（画像 + メタ行 + タイトルリンク + 著者）。
fn post_card(post: &Post) -> Node {
    let author = dummy_assets::PERSON_NAMES[post.author_index];
    card::root(
        CardProps {
            variant: CardVariant::Outline,
            ..CardProps::default()
        },
        vec![("data-blocks-blog-split-header-grid-card", "")],
        vec![
            card::cover(
                vec![("class", "blocks-blog-split-header-grid-cover")],
                vec![image::image(
                    &ImageProps {
                        aspect_ratio: AspectRatio::Landscape,
                        shape: ImageShape::Square,
                        ..ImageProps::new(post.image_src, "")
                    },
                    vec![("data-blocks-blog-split-header-grid-image", "")],
                )],
            ),
            card::body(
                vec![("class", "blocks-blog-split-header-grid-body")],
                vec![
                    meta_row(post),
                    heading(
                        HeadingLevel::H4,
                        &HeadingProps::default(),
                        vec![],
                        vec![link::root(
                            REPO,
                            &LinkProps::default(),
                            vec![("data-blocks-blog-split-header-grid-title-link", "")],
                            vec![text(post.title)],
                        )],
                    ),
                    styled_text::text(
                        &TextProps {
                            size: TextSize::Sm,
                            variant: TextVariant::Muted,
                            ..TextProps::default()
                        },
                        vec![("data-blocks-blog-split-header-grid-author", "")],
                        vec![text(author)],
                    ),
                ],
            ),
        ],
    )
}

/// 左列（tagline + 見出し + 説明 + 「すべての記事を見る」リンク）。
fn lead_column() -> Node {
    div(
        vec![("class", "blocks-blog-split-header-grid-lead")],
        vec![
            badge::badge(
                &BadgeProps::default(),
                vec![("data-blocks-blog-split-header-grid-tagline", "")],
                vec![text("開発ブログ")],
            ),
            heading(
                HeadingLevel::H3,
                &HeadingProps {
                    size: HeadingSize::Xl2,
                    weight: HeadingWeight::Bold,
                },
                vec![("data-blocks-blog-split-header-grid-heading", "")],
                vec![text("最新の開発ノート")],
            ),
            styled_text::text(
                &TextProps {
                    size: TextSize::Lg,
                    variant: TextVariant::Muted,
                    ..TextProps::default()
                },
                vec![],
                vec![text(
                    "設計・運用・アクセシビリティに関する記事を、書きためた順に紹介しています。",
                )],
            ),
            link::root(
                REPO,
                &LinkProps {
                    variant: LinkVariant::Underline,
                    ..LinkProps::default()
                },
                vec![("data-blocks-blog-split-header-grid-view-all", "")],
                vec![
                    text("すべての記事を見る"),
                    el("span", vec![("aria-hidden", "true")], vec![text(" →")]),
                ],
            ),
        ],
    )
}

/// `blog-split-header-grid` の Demo 本体。呼び出しごとに同一の `Node` を
/// 返す純関数（モジュール doc「レイアウト」節）。
pub fn demo() -> Node {
    let grid = div(
        vec![("class", "blocks-blog-split-header-grid-grid")],
        POSTS.iter().map(post_card).collect(),
    );

    div(
        vec![("class", "blocks-blog-split-header-grid-layout")],
        vec![lead_column(), grid],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/blog-split-header-grid/",
    title: "blog-split-header-grid",
    category: BlockCategory::Blog,
    rust_source: "crates/docs-site/src/blocks/marketing/blog/blog_split_header_grid.rs",
    demo_class: "blocks-blog-split-header-grid",
    parts: &[
        Part {
            label: "Heading",
            path: "/themes/heading/",
        },
        Part {
            label: "Text",
            path: "/themes/text/",
        },
        Part {
            label: "Badge",
            path: "/themes/badge/",
        },
        Part {
            label: "Card",
            path: "/themes/card/",
        },
        Part {
            label: "Image",
            path: "/themes/image/",
        },
        Part {
            label: "Link",
            path: "/themes/link/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `blog_split_header_grid` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節。他 block と同型で
/// `pub(super)` ではなく本ファイル内 private 定数として
/// `super::stylesheet` 経由の `push_css` で連結される）。
///
/// セレクタは `.blocks-blog-split-header-grid-*` と
/// `[data-blocks-blog-split-header-grid-*]` のみを用い、他 block や部品の
/// 素のセレクタへ影響させない（`blog_list_image` と同じ名前空間分離）。
///
/// 唯一の例外が `title-link` の `color: inherit` 規則で、単一属性セレクタ
/// `[data-blocks-blog-split-header-grid-title-link]`（詳細度 0,1,0）のまま
/// では `link` レシピの `[data-scope="link"][data-part="root"]`（詳細度
/// 0,2,0）に負けて記事タイトルの色がアクセント色のまま残ってしまう。
/// `banner_full_width_bar` の `[data-blocks-banner-full-width-bar-tone="dark"]
/// [data-scope="link"][data-part="root"]` と同じ判断で、`[data-scope="link"]
/// [data-part="root"]` を自前の属性セレクタへ連結し詳細度 0,3,0 へ引き上げ
/// て確実に上書きする。
const LAYOUT_CSS: &str = "\
.blocks-blog-split-header-grid-layout {\n  display: grid;\n  grid-template-columns: minmax(0, 1fr);\n  gap: var(--fandhe-space-12);\n  background: var(--fandhe-color-bg-muted);\n  padding: var(--fandhe-space-12) var(--fandhe-space-6);\n  border-radius: var(--fandhe-radius-lg);\n}\n\
.blocks-blog-split-header-grid-lead {\n  display: flex;\n  flex-direction: column;\n  align-items: flex-start;\n  gap: var(--fandhe-space-6);\n  max-width: 32rem;\n}\n\
[data-blocks-blog-split-header-grid-tagline] {\n  align-self: flex-start;\n}\n\
[data-blocks-blog-split-header-grid-heading] {\n  margin: 0;\n}\n\
[data-blocks-blog-split-header-grid-view-all] {\n  margin-top: var(--fandhe-space-2);\n}\n\
.blocks-blog-split-header-grid-grid {\n  display: grid;\n  grid-template-columns: minmax(0, 1fr);\n  gap: var(--fandhe-space-4);\n}\n\
[data-blocks-blog-split-header-grid-card] {\n  overflow: hidden;\n  display: flex;\n  flex-direction: column;\n  background: var(--fandhe-color-bg);\n}\n\
.blocks-blog-split-header-grid-cover {\n  display: block;\n  width: 100%;\n}\n\
[data-blocks-blog-split-header-grid-image] {\n  display: block;\n  width: 100%;\n}\n\
.blocks-blog-split-header-grid-body {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-3);\n}\n\
.blocks-blog-split-header-grid-meta {\n  display: flex;\n  flex-wrap: wrap;\n  align-items: center;\n  gap: var(--fandhe-space-2);\n}\n\
.blocks-blog-split-header-grid-date {\n  color: var(--fandhe-color-fg-muted);\n  font-size: var(--fandhe-font-font-size-sm, 0.875rem);\n}\n\
[data-blocks-blog-split-header-grid-title-link][data-scope=\"link\"][data-part=\"root\"] {\n  color: inherit;\n}\n\
[data-blocks-blog-split-header-grid-category] {\n  white-space: nowrap;\n}\n\
[data-blocks-blog-split-header-grid-author] {\n  margin: 0;\n}\n\
@media (min-width: 64rem) {\n  .blocks-blog-split-header-grid-layout {\n    grid-template-columns: minmax(0, 2fr) minmax(0, 3fr);\n    column-gap: var(--fandhe-space-12);\n    align-items: start;\n  }\n  .blocks-blog-split-header-grid-grid {\n    grid-template-columns: repeat(2, minmax(0, 1fr));\n  }\n}\n";

#[cfg(test)]
mod tests {
    use super::{demo, LAYOUT_CSS};
    use fandhe_frontend_core::render;

    /// Demo が期待する部品・構造・非対話制約を満たしていることの単体
    /// 回帰（`crates/docs-site/tests/blocks_contract.rs` の横断検査と重複
    /// し過ぎない範囲での個別固定）。
    #[test]
    fn demo_composes_expected_parts_and_avoids_dead_links() {
        let html = render(&demo());
        for scope in [
            "data-scope=\"heading\"",
            "data-scope=\"text\"",
            "data-scope=\"badge\"",
            "data-scope=\"card\"",
            "data-scope=\"image\"",
            "data-scope=\"link\"",
        ] {
            assert!(html.contains(scope), "demo output should contain {scope}");
        }
        assert!(html.contains("datetime=\"2026-09-16\""));
        assert_eq!(
            html.matches("data-blocks-blog-split-header-grid-card=\"\"")
                .count(),
            4
        );
        assert!(!html.contains("href=\"#\""));
        assert!(!html.contains("<form"));
        assert!(!html.contains("<button"));
        assert!(!html.contains("src=\"data:"));
        assert!(!html.contains(" id=\""));
        // 「すべての記事を見る」は dead button でなく実際に遷移する link。
        // href 付きの実リンクとして描画され、4 件の記事タイトルリンクと
        // 合わせて REPO への href が 5 件出力される。
        assert!(html.contains("data-blocks-blog-split-header-grid-view-all=\"\""));
        assert_eq!(
            html.matches(&format!("href=\"{}\"", super::REPO)).count(),
            5,
            "4 article title links + 1 view-all link should all point at REPO"
        );
    }

    /// [`LAYOUT_CSS`] が想定するブレークポイント条件と淡い背景の帯を
    /// 持つこと。
    #[test]
    fn layout_css_declares_lg_breakpoint_and_muted_band() {
        assert!(LAYOUT_CSS.contains("@media (min-width: 64rem)"));
        assert!(LAYOUT_CSS.contains("--fandhe-color-bg-muted"));
    }

    /// ルート grid class（`demo_class` とは別名）が `demo()` の出力へ
    /// 実際に現れること（モジュール doc「レイアウト」節。
    /// `blog_list_image` と同じ回帰）。
    #[test]
    fn layout_root_class_differs_from_demo_class() {
        let html = render(&demo());
        assert!(html.contains("class=\"blocks-blog-split-header-grid-layout\""));
        assert_ne!(
            super::BLOCK.demo_class,
            "blocks-blog-split-header-grid-layout"
        );
    }
}
