//! `blog-overlay-cards` block。背景画像へ下から上のグラデーションを重ね、カード下端にメタ行 + タイトルを載せる記事カードのグリッド（対応表 ID R0774 のみが構造の参照元）。
//! 取得手段・ファイル名・内部コンポーネント識別子は記載しない（`motion-reference-adoption-policy.md` §9 と同じライセンス上の転記制限）。
//! 部品は `heading`/`text`/`card`/`image`/`avatar`/`link-overlay` の 6 部品で [`BLOCK`] の `parts` に一致させる契約。
//! 見出しは `<h3>`、カードタイトルは `<h4>`（Demo 内に `<h1>`/`<h2>` を置くとページ側と重複するため）。`<form>` は持たず、文言・人名は架空（PII を含まない）。
//! `drop_class_attr` が `class` を除去する部品のフックは `data-blocks-blog-overlay-cards-*` 属性（[`LAYOUT_CSS`] も同じ）、素の要素は `.blocks-blog-overlay-cards-*` クラス。
//! 背景画像は `<img>`（相対パスの `BACKGROUND_SRC` は CSS の `url()` だと CSS ファイル起点で解決先がずれる）。
//! 配色はスクリム `--fandhe-color-fg`・本文 `--fandhe-color-bg` の反転ペアで light/dark どちらでも高コントラスト（`--fandhe-color-bg-overlay` はライトで不足）。`text::text`（styled）は `core::text`（ノード生成）と同名のため `styled_text` として import する。
//! `overlay` の `FocusRingOffset::Outside` は祖先に `overflow: hidden` が無い前提だが、`card::root` が角丸クリップで持つためリングが切れる。
//! 全域 CSS の recipe は変えず、`data-blocks-blog-overlay-cards-overlay` 付き `overlay` の `outline-offset` を [`LAYOUT_CSS`] で内側へ上書きする（`accordion::recipe` と同じ判断）。
//!
//! # レイアウト（lg = 64rem をブレークポイントとする理由）
//! 中央寄せの見出し + 導入文の下に記事カードを並べ、`< 64rem` は 1 列、`>= 64rem` は 3 列。`@media` 内ではトークンを解決できないため `Breakpoint::Lg`（1024px）のリテラルを直書きし、`grid-auto-rows: 1fr` で行内の高さを揃える（`min-height` だけでは行ごとの高さのばらつきを吸収できない）。
//! grid は内側の `.blocks-blog-overlay-cards-grid` に適用し [`Block::demo_class`] とは別名にする（同名だと Demo ラッパー〔子 1 個〕が 3 カラムの 1 トラックに押し込まれる）。
//!
//! # 重なり順（背景画像 → スクリム → 本文 → overlay）
//! `card::root` 内の `link_overlay::root` に、(1) 背景画像、(2) グラデーション（`aria-hidden`）、(3) メタ行 + タイトル（`root` の高さを確立する唯一の子）、(4) `overlay` の順で重ねる。(1)(2)(4) は `absolute; inset: 0`、`overlay` は `z-index: 0`。
//!
//! # 詳細度を (0,3,0) へ引き上げる理由
//! `card::root`・`image::image` の base 宣言（`border`・`max-width`・`height`、(0,2,0)）を上書きするため、`[data-scope="…"][data-part="root"][data-blocks-blog-overlay-cards-*]` の (0,3,0) にする。
//!
//! # リンク先の方針
//! `Block::demo` は `base_path` を受け取れないため、外部の絶対 URL `https://github.com/Fandhe-AI/fandhe-frontend` を記事リンク先に使い、死リンク `href="#"` は使わない。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use crate::blocks::dummy_assets;
use fandhe_frontend_core::{div, el, span, text, Node};
use fandhe_frontend_pre_styled_ui::avatar::{self, AvatarProps, ImageStatus};
use fandhe_frontend_pre_styled_ui::card::{self, CardProps};
use fandhe_frontend_pre_styled_ui::heading::{self, HeadingLevel, HeadingProps, HeadingSize};
use fandhe_frontend_pre_styled_ui::image::{self, ImageProps};
use fandhe_frontend_pre_styled_ui::link_overlay::{self, overlay};
use fandhe_frontend_pre_styled_ui::text::{self as styled_text, TextProps, TextSize};
use fandhe_frontend_pre_styled_ui::Size;

/// リンク先の固定外部 URL（モジュール doc「リンク先の方針」節参照）。
const REPO: &str = "https://github.com/Fandhe-AI/fandhe-frontend";

/// 記事カード 1 件分のダミーデータ（架空、実在の人物・企業とは無関係）。
struct Post {
    date_iso: &'static str,
    date_label: &'static str,
    title: &'static str,
    author_name: &'static str,
}

/// 記事カード 3 件（架空）。タイトルの長さを意図的にばらつかせ、
/// `grid-auto-rows: 1fr` による行の高さ統一が実際に効いていることを
/// 目視確認しやすくする。
const POSTS: [Post; 3] = [
    Post {
        date_iso: "2026-09-18",
        date_label: "2026年9月18日",
        title: "既定エスケープを崩さないレビュー観点",
        author_name: "遠藤 佑奈",
    },
    Post {
        date_iso: "2026-09-11",
        date_label: "2026年9月11日",
        title: "単一バイナリ配布で削った依存",
        author_name: "冨田 千夏",
    },
    Post {
        date_iso: "2026-09-04",
        date_label: "2026年9月4日",
        title: "ノード木 API のまま重ね表示を組み立てる",
        author_name: "宮下 大和",
    },
];

/// 日付・区切り・著者（アバター + 氏名）のメタ行を組み立てる。
fn post_meta(post: &Post) -> Node {
    let initials: String = post
        .author_name
        .split_whitespace()
        .filter_map(|part| part.chars().next())
        .collect();
    div(
        vec![("class", "blocks-blog-overlay-cards-meta")],
        vec![
            el(
                "time",
                vec![("datetime", post.date_iso)],
                vec![text(post.date_label)],
            ),
            span(vec![("aria-hidden", "true")], vec![text("\u{00B7}")]),
            div(
                vec![("class", "blocks-blog-overlay-cards-author")],
                vec![
                    avatar::root(
                        &AvatarProps {
                            size: Size::Xs,
                            ..AvatarProps::default()
                        },
                        vec![("data-blocks-blog-overlay-cards-avatar", "")],
                        vec![
                            avatar::image(
                                ImageStatus::Loaded,
                                dummy_assets::AVATAR_SRC,
                                "",
                                vec![],
                            ),
                            avatar::fallback(ImageStatus::Loaded, vec![], vec![text(initials)]),
                        ],
                    ),
                    styled_text::text(
                        &TextProps {
                            size: TextSize::Sm,
                            ..TextProps::default()
                        },
                        vec![],
                        vec![text(post.author_name)],
                    ),
                ],
            ),
        ],
    )
}

/// 記事カード 1 件（背景画像 + スクリム + メタ行/タイトル + 全面
/// クリック用 `overlay`。モジュール doc「重なり順」節参照）。
fn overlay_card(post: &Post) -> Node {
    card::root(
        CardProps::default(),
        vec![("data-blocks-blog-overlay-cards-card", "")],
        vec![link_overlay::root(
            vec![("data-blocks-blog-overlay-cards-link", "")],
            vec![
                image::image(
                    &ImageProps::new(dummy_assets::BACKGROUND_SRC, ""),
                    vec![("data-blocks-blog-overlay-cards-bg", "")],
                ),
                div(
                    vec![
                        ("class", "blocks-blog-overlay-cards-scrim"),
                        ("aria-hidden", "true"),
                    ],
                    vec![],
                ),
                div(
                    vec![("class", "blocks-blog-overlay-cards-content")],
                    vec![
                        post_meta(post),
                        heading::heading(
                            HeadingLevel::H4,
                            &HeadingProps::default(),
                            vec![("data-blocks-blog-overlay-cards-title", "")],
                            vec![text(post.title)],
                        ),
                    ],
                ),
                overlay(
                    REPO,
                    vec![
                        ("aria-label", post.title),
                        ("data-blocks-blog-overlay-cards-overlay", ""),
                    ],
                    vec![],
                ),
            ],
        )],
    )
}

/// `blog-overlay-cards` の Demo 本体。呼び出しごとに同一の `Node` を返す
/// 純関数（モジュール doc「レイアウト」節）。
pub fn demo() -> Node {
    let cards: Vec<Node> = POSTS.iter().map(overlay_card).collect();
    div(
        vec![("class", "blocks-blog-overlay-cards")],
        vec![
            div(
                vec![("class", "blocks-blog-overlay-cards-header")],
                vec![
                    heading::heading(
                        HeadingLevel::H3,
                        &HeadingProps {
                            size: HeadingSize::Xl2,
                            ..HeadingProps::default()
                        },
                        vec![],
                        vec![text("ブログ")],
                    ),
                    styled_text::text(
                        &TextProps::default(),
                        vec![],
                        vec![text(
                            "チームの運用ノウハウをまとめた記事から、注目の 3 本を選びました。",
                        )],
                    ),
                ],
            ),
            div(vec![("class", "blocks-blog-overlay-cards-grid")], cards),
        ],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/blog-overlay-cards/",
    title: "blog-overlay-cards",
    category: BlockCategory::Blog,
    rust_source: "crates/docs-site/src/blocks/marketing/blog/blog_overlay_cards.rs",
    demo_class: "blocks-blog-overlay-cards",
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
            label: "Card",
            path: "/themes/card/",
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
            label: "Link Overlay",
            path: "/themes/link-overlay/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `blog_overlay_cards` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節。[`BLOCK`] の `layout_css`
/// （[`LayoutCss::Static`]）として自己申告し、[`crate::blocks::stylesheet`]
/// が [`crate::blocks::all_blocks`] を走査して連結する）。
///
/// セレクタは `.blocks-blog-overlay-cards*` と
/// `[data-blocks-blog-overlay-cards-*]`（`[data-scope=…]` と組み合わせる
/// 3 属性セレクタを含む、モジュール doc「詳細度を (0,3,0) へ引き上げる
/// 理由」節参照）のみを用い、他 block や部品の素のセレクタへ影響させない
/// （`blog-featured-with-list` と同じ名前空間分離）。
const LAYOUT_CSS: &str = "\
.blocks-blog-overlay-cards {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-8);\n}\n\
.blocks-blog-overlay-cards-header {\n  text-align: center;\n  display: flex;\n  flex-direction: column;\n  align-items: center;\n  gap: var(--fandhe-space-2);\n  max-width: 40rem;\n  margin-inline: auto;\n}\n\
.blocks-blog-overlay-cards-grid {\n  display: grid;\n  grid-template-columns: 1fr;\n  grid-auto-rows: 1fr;\n  gap: var(--fandhe-space-6);\n}\n\
@media (min-width: 64rem) {\n  .blocks-blog-overlay-cards-grid {\n    grid-template-columns: repeat(3, 1fr);\n  }\n}\n\
[data-scope=\"card\"][data-part=\"root\"][data-blocks-blog-overlay-cards-card] {\n  overflow: hidden;\n  padding: 0;\n  border: 0;\n  background: var(--fandhe-color-fg);\n}\n\
[data-blocks-blog-overlay-cards-link] {\n  display: flex;\n  flex-direction: column;\n  justify-content: flex-end;\n  min-height: 20rem;\n  height: 100%;\n  padding: 8rem var(--fandhe-space-6) var(--fandhe-space-6);\n}\n\
[data-scope=\"image\"][data-part=\"root\"][data-blocks-blog-overlay-cards-bg] {\n  position: absolute;\n  inset: 0;\n  width: 100%;\n  height: 100%;\n  max-width: none;\n  object-fit: cover;\n}\n\
.blocks-blog-overlay-cards-scrim {\n  position: absolute;\n  inset: 0;\n  background: linear-gradient(to top, var(--fandhe-color-fg) 0%, var(--fandhe-color-fg) 20%, transparent 100%);\n  opacity: 0.9;\n}\n\
.blocks-blog-overlay-cards-content {\n  position: relative;\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-2);\n  color: var(--fandhe-color-bg);\n}\n\
.blocks-blog-overlay-cards-meta, .blocks-blog-overlay-cards-author {\n  display: flex;\n  align-items: center;\n  flex-wrap: wrap;\n  gap: var(--fandhe-space-2);\n  font-size: var(--fandhe-font-font-size-sm, 0.875rem);\n}\n\
[data-blocks-blog-overlay-cards-avatar] {\n  flex-shrink: 0;\n}\n\
[data-scope=\"link-overlay\"][data-part=\"overlay\"][data-blocks-blog-overlay-cards-overlay]:focus-visible {\n  outline-offset: calc(-1 * var(--fandhe-focus-ring-offset, 2px));\n}\n";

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
        assert!(html.contains(r#"data-scope="link-overlay""#));
        assert!(html.contains(r#"data-scope="card""#));
        assert!(html.contains(r#"data-scope="image""#));
        assert!(html.contains(r#"data-scope="avatar""#));
        assert!(html.contains(r#"data-scope="heading""#));
        assert!(html.contains(r#"data-scope="text""#));
        assert!(html.contains("datetime=\"2026-09-18\""));
        assert_eq!(
            html.matches("data-blocks-blog-overlay-cards-card=\"\"")
                .count(),
            3,
            "should render exactly 3 overlay cards"
        );
        assert!(!html.contains("href=\"#\""));
        assert!(!html.contains("<form"));
        assert!(!html.contains("src=\"data:"));
    }

    /// [`LAYOUT_CSS`] が想定するブレークポイント条件・行の高さ統一規則を
    /// 持つこと。
    #[test]
    fn layout_css_declares_lg_breakpoint_and_equal_row_height() {
        assert!(LAYOUT_CSS.contains("@media (min-width: 64rem)"));
        assert!(LAYOUT_CSS.contains("grid-auto-rows: 1fr"));
    }

    /// `card::root` の
    /// `overflow: hidden` により `link_overlay::overlay` の既定
    /// `FocusRingOffset::Outside`（`outline-offset` が正方向＝要素の外側）が
    /// カード境界でクリップされないよう、`overlay` 自身に本 block 固有の
    /// `data-*` フックが付与され、[`LAYOUT_CSS`] がそのフック付き
    /// `[data-scope="link-overlay"][data-part="overlay"]` へ内側
    /// （負の）`outline-offset` を上書きしていることを固定する。
    #[test]
    fn overlay_focus_ring_is_pulled_inside_the_clipped_card() {
        let html = render(&demo());
        assert_eq!(
            html.matches("data-blocks-blog-overlay-cards-overlay=\"\"")
                .count(),
            3,
            "should mark exactly 3 overlays with the focus-ring override hook"
        );
        assert!(html.contains(r#"data-scope="link-overlay""#));
        assert!(html.contains(r#"data-part="overlay""#));
        assert!(LAYOUT_CSS.contains(
            "[data-scope=\"link-overlay\"][data-part=\"overlay\"][data-blocks-blog-overlay-cards-overlay]:focus-visible"
        ));
        assert!(
            LAYOUT_CSS.contains("outline-offset: calc(-1 * var(--fandhe-focus-ring-offset, 2px));")
        );
    }
}
