//! `blog-list-image` block。見出し + 画像横並びの記事リスト（対応表 ID R0776 のみが構造の参照元）。画像は正方形（[`AspectRatio::Square`]）で、狭い幅で巨大化しないよう `max-width` の上限を付ける。
//! 取得手段・ファイル名・内部コンポーネント識別子は記載しない（`docs/design/motion-reference-adoption-policy.md` §9 と同じライセンス上の転記制限）。
//! 部品は `heading`/`text`/`badge`/`image`/`avatar`（イニシャル fallback のみ）/`separator`/`link`/`link-overlay` の 8 部品で [`BLOCK`] の `parts` に一致させる契約。
//! `<form>`・データ取得/送信は持たず、文言・人名は架空（実企業名・実クレデンシャル・PII を含まない）。見出しは H3、記事タイトルは H4（ページ側が `h2`）。 `text::text` は `core::text` と同名のため `styled_text` として import する。
//! `drop_class_attr` が `class` を除去する部品のフックは `data-blocks-blog-list-image-*` 属性（[`LAYOUT_CSS`] も同じ）、素の `div`/`article`/`time` は `.blocks-blog-list-image-*` クラス。
//!
//! # レイアウト（lg = 64rem をブレークポイントとする理由）
//! `< 64rem` は画像が上・本文が下の縦積み、`>= 64rem` で画像が左・本文が右の横並び。`@media` 内ではトークンを解決できないため `Breakpoint::Lg`（1024px = 64rem）と一致するリテラルを [`LAYOUT_CSS`] へ直書きする。
//! ルート grid class は [`demo`] 直下の `blocks-blog-list-image-layout` で、[`Block::demo_class`] とは別名にする（同名だと Demo ラッパーが grid の 1 トラックになる）。
//!
//! # 記事リンクの入れ子を避ける 2 段構成（`link_overlay` + 著者リンク）
//! `link_overlay::overlay` は `z-index: 0` で記事本文全面に重なり、著者リンクを `link_overlay::root` の内側に置くと隠れる。記事本文（`[data-blocks-blog-list-image-body]`）直下に
//! `root`（メタ行・見出し・抜粋・overlay）と「区切り線 + 著者行」を兄弟に並べ、著者リンクは `position: relative; z-index: 1` で前面に出す。
//! 画像は `alt=""` の装飾でクリック範囲に含めない。カテゴリはリンクでなく `badge::badge`（overlay 内に 3 つ目のクリック可能要素を重ねないため）。
//!
//! # `href="#"` を使わない・`base_path` を受け取れない制約
//! [`Block::demo`] は `base_path` を受け取れないため、記事・著者のリンク先は [`REPO`]（実在する GitHub リポジトリの外部絶対 URL。`linkcheck::check_links` は外部を検証しない）に固定し、死リンク `href="#"` は使わない。
//!
//! # `<time datetime>` と表示日付の一致
//! 機械可読な ISO 8601 日付（`datetime`）と表示用の日本語表記は別フィールドだが、常に同じ日を指す値を組にする。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use crate::blocks::dummy_assets;
use fandhe_frontend_core::{article, div, el, text, Node};
use fandhe_frontend_pre_styled_ui::avatar::{self, AvatarProps, ImageStatus};
use fandhe_frontend_pre_styled_ui::badge::{self, BadgeProps};
use fandhe_frontend_pre_styled_ui::heading::{
    heading, HeadingLevel, HeadingProps, HeadingSize, HeadingWeight,
};
use fandhe_frontend_pre_styled_ui::image::{self, AspectRatio, ImageProps, ImageShape};
use fandhe_frontend_pre_styled_ui::link::{self, LinkProps};
use fandhe_frontend_pre_styled_ui::link_overlay::{self, overlay};
use fandhe_frontend_pre_styled_ui::separator::{separator, SeparatorProps};
use fandhe_frontend_pre_styled_ui::text::{self as styled_text, TextProps, TextSize, TextVariant};
use fandhe_frontend_pre_styled_ui::Size;

/// リンク先の固定外部 URL（モジュール doc「`href="#"` を使わない」節参照）。
const REPO: &str = "https://github.com/Fandhe-AI/fandhe-frontend";

/// 記事 1 件分のダミーデータ（架空、実在の人物・企業とは無関係）。
struct Post {
    date_iso: &'static str,
    date_label: &'static str,
    category: &'static str,
    title: &'static str,
    excerpt: &'static str,
    image_src: &'static str,
    author_index: usize,
}

/// 記事一覧（架空、3 件）。`author_index` は
/// [`dummy_assets::PERSON_NAMES`]/[`dummy_assets::JOB_TITLES`] への添字。
const POSTS: [Post; 3] = [
    Post {
        date_iso: "2026-09-18",
        date_label: "2026年9月18日",
        category: "設計",
        title: "ノード木 API で HTML 文字列組み立てを避ける",
        excerpt: "既定エスケープを弱めずに合成例を増やすための、部品合成の考え方をまとめました。",
        image_src: dummy_assets::SCREENSHOT_SRC,
        author_index: 0,
    },
    Post {
        date_iso: "2026-09-10",
        date_label: "2026年9月10日",
        category: "運用",
        title: "block 追加を長文追記なしで回せるようにした話",
        excerpt: "ドキュメントへの逐次追記をやめ、レジストリと原稿を正にした運用の振り返りです。",
        image_src: dummy_assets::PRODUCT_SRC,
        author_index: 1,
    },
    Post {
        date_iso: "2026-09-02",
        date_label: "2026年9月2日",
        category: "アクセシビリティ",
        title: "画像スロットの alt を空にしてよい条件",
        excerpt: "装飾目的の画像とそうでない画像を切り分ける、実務上の判断基準を紹介します。",
        image_src: dummy_assets::BACKGROUND_SRC,
        author_index: 2,
    },
];

/// `<time datetime>` を組み立てる（モジュール doc「`<time datetime>` と
/// 表示日付の一致」節）。
fn post_date(iso: &str, label: &str) -> Node {
    el(
        "time",
        vec![("class", "blocks-blog-list-image-date"), ("datetime", iso)],
        vec![text(label)],
    )
}

/// メタ行（カテゴリ badge + 日付）。
fn meta_row(post: &Post) -> Node {
    div(
        vec![("class", "blocks-blog-list-image-meta")],
        vec![
            post_date(post.date_iso, post.date_label),
            badge::badge(
                &BadgeProps::default(),
                vec![("data-blocks-blog-list-image-category", "")],
                vec![text(post.category)],
            ),
        ],
    )
}

/// 著者行（アバターのイニシャル fallback + 氏名 + 肩書）。`overlay` の外へ
/// 兄弟として置くことでクリック可能なまま保つ（モジュール doc「記事
/// リンクの入れ子を避ける 2 段構成」節参照）。
fn author_row(name: &str, role: &str) -> Node {
    let initials: String = name
        .split_whitespace()
        .filter_map(|part| part.chars().next())
        .collect();
    div(
        vec![("data-blocks-blog-list-image-author", "")],
        vec![
            avatar::root(
                &AvatarProps {
                    size: Size::Sm,
                    ..AvatarProps::default()
                },
                vec![],
                vec![avatar::fallback(
                    ImageStatus::Error,
                    vec![],
                    vec![text(initials)],
                )],
            ),
            div(
                vec![],
                vec![
                    link::root(
                        REPO,
                        &LinkProps::default(),
                        vec![("data-blocks-blog-list-image-author-link", "")],
                        vec![text(name)],
                    ),
                    styled_text::text(
                        &TextProps {
                            size: TextSize::Sm,
                            variant: TextVariant::Muted,
                            ..TextProps::default()
                        },
                        vec![],
                        vec![text(role)],
                    ),
                ],
            ),
        ],
    )
}

/// 記事 1 件（正方形画像 + 本文。本文上部はメタ行・見出し・抜粋 +
/// 全面クリック用 `overlay`、下端に区切り線 + 著者行）。
fn post_item(post: &Post) -> Node {
    let author = dummy_assets::PERSON_NAMES[post.author_index];
    let role = dummy_assets::JOB_TITLES[post.author_index % dummy_assets::JOB_TITLES.len()];
    article(
        vec![("class", "blocks-blog-list-image-article")],
        vec![
            div(
                vec![("class", "blocks-blog-list-image-figure")],
                vec![image::image(
                    &ImageProps {
                        aspect_ratio: AspectRatio::Square,
                        shape: ImageShape::Rounded,
                        ..ImageProps::new(post.image_src, "")
                    },
                    vec![("data-blocks-blog-list-image-image", "")],
                )],
            ),
            div(
                vec![("class", "blocks-blog-list-image-body")],
                vec![
                    link_overlay::root(
                        vec![("data-blocks-blog-list-image-main", "")],
                        vec![
                            meta_row(post),
                            heading(
                                HeadingLevel::H4,
                                &HeadingProps::default(),
                                vec![],
                                vec![text(post.title)],
                            ),
                            styled_text::text(
                                &TextProps {
                                    variant: TextVariant::Muted,
                                    ..TextProps::default()
                                },
                                vec![],
                                vec![text(post.excerpt)],
                            ),
                            overlay(REPO, vec![("aria-label", post.title)], vec![]),
                        ],
                    ),
                    div(
                        vec![("class", "blocks-blog-list-image-footer")],
                        vec![
                            separator(
                                &SeparatorProps::default(),
                                vec![("data-blocks-blog-list-image-separator", "")],
                            ),
                            author_row(author, role),
                        ],
                    ),
                ],
            ),
        ],
    )
}

/// `blog-list-image` の Demo 本体。呼び出しごとに同一の `Node` を返す
/// 純関数（モジュール doc「レイアウト」節）。
pub fn demo() -> Node {
    let header = div(
        vec![("class", "blocks-blog-list-image-header")],
        vec![
            heading(
                HeadingLevel::H3,
                &HeadingProps {
                    size: HeadingSize::Xl2,
                    weight: HeadingWeight::Bold,
                },
                vec![],
                vec![text("開発ブログ")],
            ),
            styled_text::text(
                &TextProps {
                    variant: TextVariant::Muted,
                    ..TextProps::default()
                },
                vec![],
                vec![text(
                    "設計・運用・アクセシビリティに関する記事を掲載しています。",
                )],
            ),
        ],
    );

    let list = div(
        vec![("class", "blocks-blog-list-image-list")],
        POSTS.iter().map(post_item).collect(),
    );

    div(
        vec![("class", "blocks-blog-list-image-layout")],
        vec![header, list],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/blog-list-image/",
    title: "blog-list-image",
    category: BlockCategory::Blog,
    rust_source: "crates/docs-site/src/blocks/marketing/blog/blog_list_image.rs",
    demo_class: "blocks-blog-list-image",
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
            label: "Image",
            path: "/themes/image/",
        },
        Part {
            label: "Avatar",
            path: "/themes/avatar/",
        },
        Part {
            label: "Separator",
            path: "/themes/separator/",
        },
        Part {
            label: "Link",
            path: "/themes/link/",
        },
        Part {
            label: "Link Overlay",
            path: "/themes/link-overlay/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `blog_list_image` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節。他 block と同型で `pub(super)` ではなく
/// 本ファイル内 private 定数として `super::stylesheet` 経由の `push_css` で
/// 連結される）。
///
/// セレクタは `.blocks-blog-list-image-*` と
/// `[data-blocks-blog-list-image-*]` のみを用い、他 block や部品の素の
/// セレクタへ影響させない（`blog_featured_with_list` と同じ名前空間分離）。
const LAYOUT_CSS: &str = "\
.blocks-blog-list-image-layout {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-12);\n}\n\
.blocks-blog-list-image-header {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-2);\n}\n\
.blocks-blog-list-image-list {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-12);\n}\n\
.blocks-blog-list-image-article {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-6);\n}\n\
.blocks-blog-list-image-figure {\n  width: 100%;\n  max-width: 16rem;\n}\n\
[data-blocks-blog-list-image-image] {\n  display: block;\n  width: 100%;\n}\n\
.blocks-blog-list-image-body {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-4);\n  min-width: 0;\n}\n\
[data-blocks-blog-list-image-main] {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-3);\n}\n\
.blocks-blog-list-image-meta {\n  display: inline-flex;\n  align-items: center;\n  gap: var(--fandhe-space-4);\n}\n\
.blocks-blog-list-image-date {\n  color: var(--fandhe-color-fg-muted);\n  font-size: var(--fandhe-font-font-size-sm, 0.875rem);\n}\n\
.blocks-blog-list-image-footer {\n  margin-top: auto;\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-4);\n}\n\
[data-blocks-blog-list-image-separator] {\n  margin: 0;\n}\n\
[data-blocks-blog-list-image-author] {\n  display: inline-flex;\n  align-items: center;\n  gap: var(--fandhe-space-3);\n}\n\
[data-blocks-blog-list-image-author-link] {\n  position: relative;\n  z-index: 1;\n}\n\
@media (min-width: 64rem) {\n  .blocks-blog-list-image-article {\n    flex-direction: row;\n    gap: var(--fandhe-space-8);\n  }\n  .blocks-blog-list-image-figure {\n    flex: 0 0 16rem;\n    max-width: 16rem;\n  }\n}\n";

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
            "data-scope=\"image\"",
            "data-scope=\"avatar\"",
            "data-scope=\"separator\"",
            "data-scope=\"link\"",
            "data-scope=\"link-overlay\"",
        ] {
            assert!(html.contains(scope), "demo output should contain {scope}");
        }
        assert!(html.contains("datetime=\"2026-09-18\""));
        assert!(html.contains("data-blocks-blog-list-image-author-link"));
        assert_eq!(html.matches("<article").count(), 3);
        assert!(!html.contains("href=\"#\""));
        assert!(!html.contains("<form"));
        assert!(!html.contains("src=\"data:"));
        assert!(!html.contains("id=\""));
    }

    /// [`LAYOUT_CSS`] が想定するブレークポイント条件を持つこと。
    #[test]
    fn layout_css_declares_lg_breakpoint_and_row_switch() {
        assert!(LAYOUT_CSS.contains("@media (min-width: 64rem)"));
        assert!(LAYOUT_CSS.contains("flex-direction: row"));
    }

    /// ルート grid class（`demo_class` とは別名）が `demo()` の出力へ
    /// 実際に現れること（モジュール doc「レイアウト」節。
    /// `blog_featured_with_list` と同じ回帰）。
    #[test]
    fn layout_root_class_differs_from_demo_class() {
        let html = render(&demo());
        assert!(html.contains("class=\"blocks-blog-list-image-layout\""));
        assert_ne!(super::BLOCK.demo_class, "blocks-blog-list-image-layout");
    }
}
