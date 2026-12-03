//! `feed-upvote-cards` block（Application / Feed）。投票数付き投稿カードのフィード（R0110）。`<form>`・送信処理・状態機械なしの静的例で、
//! 文言・人名は架空（PII なし）。取得手段・ファイル名・内部識別子は書かない（`docs/design/motion-reference-adoption-policy.md` §9 の転記制限）。
//!
//! - 使用部品: `card` / `avatar` / `badge` / `button` / `status` / `icon` の 6 部品（[`BLOCK`] の `parts` と一致させる契約。
//!   `blocks_nav.rs`/`blocks_contract.rs` が検証）。`heading`/`text` は足さず、タイトル・抜粋は `card::title`/`card::description`。
//! - レイアウト: `< 48rem` は投票ボタン + 得票数の列が上部で横並び、`>= 48rem` で `grid-template-columns: minmax(0, 1fr) auto`
//!   に切り替え投票列を `grid-column: 2` へ固定する（DOM 順は不変。`48rem` は `Breakpoint::Md` と一致するリテラルを直書き）。
//! - `status::root`/`indicator` が投稿の状態（「受付中」/「解決済み」）を表す。`role="status"`（live region）を持たない静的表示用。
//! - アバターは `dummy_assets` の画像に頼らず `avatar::fallback(ImageStatus::Error, …)` のイニシャル（氏名から機械的に導く）。
//! - `role="feed"` を付けない: feed は動的な追加読み込み（`aria-busy`・`aria-posinset`/`aria-setsize`）向けで、本 Demo は件数固定のため素の `ul`/`li`。
//! - 部品は `drop_class_attr` で `class` を除くため固有フックは `data-blocks-feed-upvote-cards-*`（素の `ul`/`li`/`div`/`span`/`time` は `.blocks-feed-upvote-cards-*`）。
//!
//! # 投票ボタンを 1 件だけ「投票済み」で固定する理由
//!
//! 無 JS の静的表示のため、1 件を `ButtonVariant::Solid` + `aria-pressed="true"`、残りを `ButtonVariant::Outline` +
//! `aria-pressed="false"` に固定して 2 状態を並記する。`disabled` は付けない（クリックしても何も起きない静的ボタンだが操作自体は妨げない）。得票数の `span` は `aria-hidden` を付けず読み上げる。
//!
//! # ルート class
//!
//! [`demo`] の `<ul>` は `blocks-feed-upvote-cards-list` を持ち、[`Block::demo_class`]（`blocks-feed-upvote-cards`）とは意図的に別名にする。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use crate::blocks::dummy_assets;
use fandhe_frontend_core::{div, el, li, span, text, ul, Node};
use fandhe_frontend_pre_styled_ui::avatar::{self, AvatarProps, ImageStatus};
use fandhe_frontend_pre_styled_ui::badge::{self, BadgeProps, BadgeVariant};
use fandhe_frontend_pre_styled_ui::button::{self, ButtonProps, ButtonVariant};
use fandhe_frontend_pre_styled_ui::card::{self, CardVariant};
use fandhe_frontend_pre_styled_ui::icon::{self, IconProps};
use fandhe_frontend_pre_styled_ui::status::{self, StatusProps};
use fandhe_frontend_pre_styled_ui::{ColorPalette, Size};

/// 投稿 1 件分のダミーデータ（架空、実在の人物・企業とは無関係）。
struct Post {
    /// [`dummy_assets::PERSON_NAMES`] への添字。
    author_index: usize,
    date_iso: &'static str,
    date_label: &'static str,
    title: &'static str,
    excerpt: &'static str,
    tags: &'static [&'static str],
    votes: u32,
    /// `true` の投稿のみ投票済み（モジュール doc「投票ボタンを 1 件だけ
    /// 『投票済み』で固定する理由」節）で固定表示する。
    voted: bool,
    status_label: &'static str,
    status_palette: ColorPalette,
}

/// 投稿一覧（架空、4 件）。`voted: true` はちょうど 1 件のみ。
const POSTS: [Post; 4] = [
    Post {
        author_index: 0,
        date_iso: "2026-09-20",
        date_label: "2026年9月20日",
        title: "既定エスケープの回帰テストを増強しました",
        excerpt:
            "SSR/SSG/CSR の各経路で XSS 回帰テストを追加した提案です。レビューをお願いします。",
        tags: &["設計", "テスト"],
        votes: 42,
        voted: false,
        status_label: "受付中",
        status_palette: ColorPalette::Info,
    },
    Post {
        author_index: 1,
        date_iso: "2026-09-18",
        date_label: "2026年9月18日",
        title: "block 追加 PR のレビュー時間を短縮する提案",
        excerpt: "レジストリと原稿を分離したことで、レビュー観点を絞り込めるようになりました。",
        tags: &["運用"],
        votes: 128,
        voted: true,
        status_label: "解決済み",
        status_palette: ColorPalette::Success,
    },
    Post {
        author_index: 2,
        date_iso: "2026-09-12",
        date_label: "2026年9月12日",
        title: "Wireframe UI のダークモード対応について",
        excerpt: "モノクロトークンをダークモードでどう反転させるか、意見を募集しています。",
        tags: &["デザイン", "アクセシビリティ"],
        votes: 7,
        voted: false,
        status_label: "受付中",
        status_palette: ColorPalette::Info,
    },
    Post {
        author_index: 3,
        date_iso: "2026-09-05",
        date_label: "2026年9月5日",
        title: "docs サイト検索インデックスのサイズ上限メモ",
        excerpt: "検索インデックスの決定性とサイズ上限の関係を整理したメモです。",
        tags: &["ドキュメント"],
        votes: 15,
        voted: false,
        status_label: "受付中",
        status_palette: ColorPalette::Info,
    },
];

/// 上向きシェブロンの装飾アイコン（`label: None`、モジュール doc
/// 「投票ボタンを 1 件だけ『投票済み』で固定する理由」節参照）。
fn vote_icon() -> Node {
    icon::icon(
        &IconProps {
            size: button::icon_size_for(Size::Sm),
            ..IconProps::default()
        },
        vec![],
        vec![el(
            "path",
            vec![
                ("d", "M6 15l6-6 6 6"),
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

/// 投票ボタン + 得票数の列。
fn vote_column(post: &Post) -> Node {
    let (variant, pressed) = if post.voted {
        (ButtonVariant::Solid, "true")
    } else {
        (ButtonVariant::Outline, "false")
    };
    // ラベルは投稿ごとに一意な固定文字列にする（同一ページ内で複数の
    // 「投稿に投票」だけのアクセシブル名が重複しないようにするため）。
    let label = format!("「{}」に投票", post.title);
    let button = button::icon_button(
        &ButtonProps {
            variant,
            size: Size::Sm,
            ..ButtonProps::default()
        },
        &label,
        vec![
            ("aria-pressed", pressed),
            ("data-blocks-feed-upvote-cards-vote-button", ""),
        ],
        vec![vote_icon()],
    );
    div(
        vec![("class", "blocks-feed-upvote-cards-vote")],
        vec![
            button,
            span(
                vec![("class", "blocks-feed-upvote-cards-count")],
                vec![text(post.votes.to_string())],
            ),
        ],
    )
}

/// 投稿者アバター（イニシャル fallback）+ 氏名 + 日付 + 状態。
fn post_meta(post: &Post) -> Node {
    let name = dummy_assets::PERSON_NAMES[post.author_index];
    let initials: String = name
        .split_whitespace()
        .filter_map(|part| part.chars().next())
        .collect();
    div(
        vec![("class", "blocks-feed-upvote-cards-meta")],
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
            span(
                vec![("class", "blocks-feed-upvote-cards-author")],
                vec![text(name)],
            ),
            el(
                "time",
                vec![
                    ("class", "blocks-feed-upvote-cards-date"),
                    ("datetime", post.date_iso),
                ],
                vec![text(post.date_label)],
            ),
            status::root(
                &StatusProps {
                    palette: post.status_palette,
                    ..StatusProps::default()
                },
                vec![("data-blocks-feed-upvote-cards-status", "")],
                vec![status::indicator(vec![]), text(post.status_label)],
            ),
        ],
    )
}

/// タグ列（`BadgeVariant::Subtle` 固定）。
fn tags_row(tags: &'static [&'static str]) -> Node {
    div(
        vec![("class", "blocks-feed-upvote-cards-tags")],
        tags.iter()
            .map(|tag| {
                badge::badge(
                    &BadgeProps {
                        variant: BadgeVariant::Subtle,
                        ..BadgeProps::default()
                    },
                    vec![],
                    vec![text(*tag)],
                )
            })
            .collect(),
    )
}

/// 投稿 1 件（投票列 + 本文）。
fn post_card(post: &Post) -> Node {
    li(
        vec![],
        vec![card::root(
            CardVariant::Outline,
            vec![("data-blocks-feed-upvote-cards-card", "")],
            vec![card::body(
                vec![],
                vec![div(
                    vec![("class", "blocks-feed-upvote-cards-post")],
                    vec![
                        vote_column(post),
                        div(
                            vec![("class", "blocks-feed-upvote-cards-main")],
                            vec![
                                post_meta(post),
                                card::title(vec![], vec![text(post.title)]),
                                card::description(vec![], vec![text(post.excerpt)]),
                                tags_row(post.tags),
                            ],
                        ),
                    ],
                )],
            )],
        )],
    )
}

/// `feed-upvote-cards` の Demo 本体。呼び出しごとに同一の `Node` を返す
/// 純関数（モジュール doc「ルート class」節）。
pub fn demo() -> Node {
    ul(
        vec![("class", "blocks-feed-upvote-cards-list")],
        POSTS.iter().map(post_card).collect(),
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/feed-upvote-cards/",
    title: "feed-upvote-cards",
    category: BlockCategory::Feed,
    rust_source: "crates/docs-site/src/blocks/application/feed/feed_upvote_cards.rs",
    demo_class: "blocks-feed-upvote-cards",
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
            label: "Status",
            path: "/themes/status/",
        },
        Part {
            label: "Icon",
            path: "/themes/icon/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `feed_upvote_cards` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節。他 block と同型で `pub(super)` ではなく
/// 本ファイル内 private 定数として `super::stylesheet` 経由の `push_css` で
/// 連結される）。
///
/// セレクタは `.blocks-feed-upvote-cards-*` と
/// `[data-blocks-feed-upvote-cards-*]` のみを用い、他 block や部品の素の
/// セレクタへ影響させない（`blog_list_image` と同じ名前空間分離）。
const LAYOUT_CSS: &str = "\
.blocks-feed-upvote-cards-list {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-4);\n  list-style: none;\n  margin: 0;\n  padding: 0;\n}\n\
.blocks-feed-upvote-cards-post {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-4);\n}\n\
.blocks-feed-upvote-cards-vote {\n  display: flex;\n  flex-direction: row;\n  align-items: center;\n  gap: var(--fandhe-space-2);\n}\n\
.blocks-feed-upvote-cards-count {\n  font-weight: var(--fandhe-font-weight-semibold, 600);\n  color: var(--fandhe-color-fg-muted);\n}\n\
.blocks-feed-upvote-cards-main {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-3);\n  min-width: 0;\n}\n\
.blocks-feed-upvote-cards-meta {\n  display: inline-flex;\n  align-items: center;\n  flex-wrap: wrap;\n  gap: var(--fandhe-space-3);\n}\n\
.blocks-feed-upvote-cards-date {\n  color: var(--fandhe-color-fg-muted);\n  font-size: var(--fandhe-font-font-size-sm, 0.875rem);\n}\n\
.blocks-feed-upvote-cards-tags {\n  display: flex;\n  flex-wrap: wrap;\n  gap: var(--fandhe-space-2);\n}\n\
@media (min-width: 48rem) {\n  .blocks-feed-upvote-cards-post {\n    display: grid;\n    grid-template-columns: minmax(0, 1fr) auto;\n    align-items: start;\n    gap: var(--fandhe-space-6);\n  }\n  .blocks-feed-upvote-cards-vote {\n    grid-column: 2;\n    grid-row: 1;\n    flex-direction: column;\n  }\n  .blocks-feed-upvote-cards-main {\n    grid-column: 1;\n    grid-row: 1;\n  }\n}\n";

#[cfg(test)]
mod tests {
    use super::{demo, LAYOUT_CSS};
    use fandhe_frontend_core::render;

    /// Demo が期待する部品・構造・非対話制約を満たしていることの単体
    /// 回帰（`crates/docs-site/tests/blocks_contract.rs` の横断検査と重複
    /// し過ぎない範囲での個別固定）。
    #[test]
    fn demo_composes_expected_parts_and_static_vote_state() {
        let html = render(&demo());
        for scope in [
            "data-scope=\"card\"",
            "data-scope=\"avatar\"",
            "data-scope=\"badge\"",
            "data-scope=\"button\"",
            "data-scope=\"status\"",
            "data-scope=\"icon\"",
        ] {
            assert!(html.contains(scope), "demo output should contain {scope}");
        }
        assert_eq!(html.matches("<li").count(), 4);
        assert!(html.contains("type=\"button\""));
        assert_eq!(html.matches(r#"aria-pressed="true""#).count(), 1);
        assert_eq!(html.matches(r#"aria-pressed="false""#).count(), 3);
        assert!(!html.contains("<form"));
        assert!(!html.contains("href=\"#\""));
        assert!(!html.contains("src=\"data:"));
        assert!(!html.contains("id=\""));
    }

    /// [`LAYOUT_CSS`] が想定するブレークポイント条件を持つこと。
    #[test]
    fn layout_css_declares_md_breakpoint_and_grid_switch() {
        assert!(LAYOUT_CSS.contains("@media (min-width: 48rem)"));
        assert!(LAYOUT_CSS.contains("grid-template-columns"));
    }

    /// ルート class（`demo_class` とは別名）が `demo()` の出力へ実際に
    /// 現れること（モジュール doc「ルート class」節）。
    #[test]
    fn layout_root_class_differs_from_demo_class() {
        let html = render(&demo());
        assert!(html.contains("class=\"blocks-feed-upvote-cards-list\""));
        assert_ne!(super::BLOCK.demo_class, "blocks-feed-upvote-cards-list");
    }
}
