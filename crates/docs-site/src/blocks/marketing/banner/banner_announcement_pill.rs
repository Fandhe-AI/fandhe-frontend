//! `banner-announcement-pill` block（Marketing / Banner カテゴリ）。中央寄せの角丸ピルによる告知リンク。
//!
//! # レイアウト
//! 中央寄せの角丸ピル 1 個の中に短い告知文と矢印アイコンを横並びに置き、ピル全体を 1 個のリンクにする。
//! 2 バリエーション（基準形／重なりアバター群付き）を明暗 2 種とあわせて計 4 パターン Demo に並べる。参照元（private 素材）の文言・配色・装飾・アイコンは持ち込まず、独自の抽象図形と英語ダミー文言のみで構成する。
//! 使用部品は `link`（ピル本体）/ `icon`（矢印、自作幾何 SVG）/ `avatar`（重なりアバター群、[`crate::blocks::dummy_assets`] の架空素材）の 3 部品で、[`BLOCK`] の `parts` と一致させる契約。
//!
//! # CSS フックの選び方（`drop_class_attr` の契約）
//!
//! `link::root`/`icon::icon`/`avatar::root` は `drop_class_attr` で呼び出し側 `class` を除去するため、これら 3 パーツへの Demo 固有スタイルは
//! `data-blocks-banner-announcement-pill-*` 属性で渡し、[`LAYOUT_CSS`] も同じ属性セレクタで対応する。素の `div`/`span`/`avatar::group` は `.blocks-banner-announcement-pill-*` クラスを使う。
//! 明暗 2 種はトークン反転で表す。テーマ切り替え（`:root[data-theme="dark"]`/`prefers-color-scheme`）は `:root` にしか効かず同一ページで明暗を同時に見せられないため、
//! `data-blocks-banner-announcement-pill-surface="dark"` の面で `background: var(--fandhe-color-fg)` / `color: var(--fandhe-color-bg)` へ反転する（dark テーマ閲覧時に明暗が入れ替わるのは許容済み）。
//! # `href` に絶対 URL を使う理由
//! `Block::demo` は `base_path` を受け取れずサイト内の絶対パスをリンク先にできず、`linkcheck::check_links` は fragment のみの `href="#"` を fail-closed に broken と検知する。
//! そのため `footer_newsletter`/`footer_sticky_reveal` と同じ判断で、リンク先はリポジトリの絶対 URL（[`REPO`]）の定数にする。
//! # アバター群を `aria-hidden` にする a11y 判断
//! アクセシブルネームは可視テキスト（告知文の `span`）から決まるよう、装飾的なアバター群には `avatar::group` へ `aria-hidden="true"` を付ける。矢印アイコンも `IconProps::label: None`（既定）で `aria-hidden="true"` を保つ。
//! `<form>` は出力しない（REQ-1。`crate::blocks` モジュール doc の不変条件）。送信処理・遷移先の検証は本 block の範囲外。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use crate::blocks::dummy_assets;
use fandhe_frontend_core::{div, el, span, text, Node};
use fandhe_frontend_pre_styled_ui::avatar::{self, AvatarProps, ImageStatus};
use fandhe_frontend_pre_styled_ui::icon::{icon, IconProps};
use fandhe_frontend_pre_styled_ui::link::{self, LinkProps};
use fandhe_frontend_pre_styled_ui::Size;

/// リンク先（`docs/design/docs-site-blocks-section.md` §3 と同じ判断で
/// 実在の自リポジトリへの絶対 URL を使う。モジュール doc「`href` に
/// 絶対 URL を使う理由」参照）。
const REPO: &str = "https://github.com/Fandhe-AI/fandhe-frontend";

/// [`avatar_stack`] が使う架空イニシャル 3 件（[`dummy_assets::PERSON_NAMES`]
/// 先頭 3 名から手書きした定数）。
const AVATAR_INITIALS: [&str; 3] = ["HF", "EV", "KB"];

/// 矢印アイコン（右向き、2 本の `path` からなる自作幾何 SVG）。装飾用途
/// のため `label: None`（既定）のまま渡し `aria-hidden="true"` を保つ。
fn arrow_icon() -> Node {
    icon(
        &IconProps {
            size: Size::Sm,
            ..IconProps::default()
        },
        vec![("data-blocks-banner-announcement-pill-arrow", "")],
        vec![
            el(
                "path",
                vec![
                    ("d", "M5 12h14"),
                    ("fill", "none"),
                    ("stroke", "currentColor"),
                    ("stroke-width", "2"),
                    ("stroke-linecap", "round"),
                    ("stroke-linejoin", "round"),
                ],
                vec![],
            ),
            el(
                "path",
                vec![
                    ("d", "m13 6 6 6-6 6"),
                    ("fill", "none"),
                    ("stroke", "currentColor"),
                    ("stroke-width", "2"),
                    ("stroke-linecap", "round"),
                    ("stroke-linejoin", "round"),
                ],
                vec![],
            ),
        ],
    )
}

/// 重なりアバター群（社会的証明の装飾。モジュール doc「アバター群を
/// `aria-hidden` にする a11y 判断」参照）。[`dummy_assets::AVATAR_SRC`]
/// （ビルド時生成 SVG、`data:` URI ではない）を画像に使い、
/// [`AVATAR_INITIALS`] を fallback イニシャルに使う。
fn avatar_stack() -> Node {
    let avatars: Vec<Node> = AVATAR_INITIALS
        .iter()
        .map(|initials| {
            avatar::root(
                &AvatarProps {
                    size: Size::Xs,
                    stacked: true,
                    ..AvatarProps::default()
                },
                vec![("data-blocks-banner-announcement-pill-avatar", "")],
                vec![
                    avatar::image(ImageStatus::Loaded, dummy_assets::AVATAR_SRC, "", vec![]),
                    avatar::fallback(ImageStatus::Loaded, vec![], vec![text(*initials)]),
                ],
            )
        })
        .collect();
    avatar::group(
        vec![
            ("class", "blocks-banner-announcement-pill-avatars"),
            ("aria-hidden", "true"),
        ],
        avatars,
    )
}

/// ピル本体を 1 個組み立てる。`dark` はピル自身の配色反転
/// （`data-blocks-banner-announcement-pill-tone="dark"`）、`with_avatars`
/// は先頭への [`avatar_stack`] の有無（R0407/R0408 の差分）を表す。
fn pill(dark: bool, with_avatars: bool) -> Node {
    let mut attrs = vec![("data-blocks-banner-announcement-pill-pill", "")];
    if dark {
        attrs.push(("data-blocks-banner-announcement-pill-tone", "dark"));
    }

    let mut children: Vec<Node> = Vec::new();
    if with_avatars {
        children.push(avatar_stack());
    }
    let message = if with_avatars {
        "Trusted by thousands of builders"
    } else {
        "Blocks gallery just got a big update"
    };
    children.push(span(
        vec![("class", "blocks-banner-announcement-pill-label")],
        vec![
            span(
                vec![("class", "blocks-banner-announcement-pill-highlight")],
                vec![text("New")],
            ),
            span(
                vec![("class", "blocks-banner-announcement-pill-message")],
                vec![text(message)],
            ),
        ],
    ));
    children.push(arrow_icon());

    link::root(REPO, &LinkProps::default(), attrs, children)
}

/// 1 面分（Light/Dark どちらか一方 × 基準形/アバター付きどちらか一方）を
/// 組み立てる。`caption` は Demo 上で R0407/R0408・明暗の違いを読み取れる
/// ようにするキャプション文言。
fn cell(caption: &'static str, dark: bool, with_avatars: bool) -> Node {
    let mut attrs = vec![("class", "blocks-banner-announcement-pill-cell")];
    if dark {
        attrs.push(("data-blocks-banner-announcement-pill-surface", "dark"));
    }
    div(
        attrs,
        vec![
            span(
                vec![("class", "blocks-banner-announcement-pill-caption")],
                vec![text(caption)],
            ),
            pill(dark, with_avatars),
        ],
    )
}

/// `banner-announcement-pill` の Demo 本体。呼び出しごとに同一の `Node`
/// を返す純関数。基準形（R0407）とアバター付き（R0408）を、明暗 2 種の
/// 面として計 4 パターン並べる（モジュール doc「レイアウト」節）。
pub fn demo() -> Node {
    div(
        vec![("class", "blocks-banner-announcement-pill-grid")],
        vec![
            cell("Light", false, false),
            cell("Dark", true, false),
            cell("Light · with avatars", false, true),
            cell("Dark · with avatars", true, true),
        ],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/banner-announcement-pill/",
    title: "banner-announcement-pill",
    category: BlockCategory::Banner,
    rust_source: "crates/docs-site/src/blocks/marketing/banner/banner_announcement_pill.rs",
    demo_class: "blocks-banner-announcement-pill",
    parts: &[
        Part {
            label: "Link",
            path: "/themes/link/",
        },
        Part {
            label: "Icon",
            path: "/themes/icon/",
        },
        Part {
            label: "Avatar",
            path: "/themes/avatar/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `banner_announcement_pill` 固有のレイアウト規則（`crate::blocks` モジュール doc「CSS の置き場」節、他 block と同型で
/// ファイル内 private として `super::stylesheet`（`crate::blocks::stylesheet`）から連結される）。
///
/// ピル root（`[data-scope="link"][data-part="root"]`）の `color` は `link` recipe の base `color`（詳細度 (0,2,0)）と
/// 競合するため上書きせず、子の `span`/`svg` 側だけに色を持たせる（モジュール doc「CSS フックの選び方」参照）。
///
/// 矢印アイコンの色は `icon` recipe の base `color: currentColor`（(0,2,0)）に勝つ必要がある。単一の属性セレクタ
/// （(0,1,0)）では負けて `currentColor` を継承するため、親ピルの属性セレクタと連結した子孫セレクタ（(0,2,0)）に揃える。
/// `blocks.css` は `pre-styled-ui.css` より後に `<link>` されるため、詳細度が並べばソース順で本 CSS が勝つ。
///
/// 重なりアバターのリング色（`box-shadow`）反転も詳細度を揃える。`avatar` の `stacked` variant
/// （`[data-scope="avatar"][data-part="root"].fd-avatar--stack-stacked`、(0,3,0)）に勝つよう、ピル root 自身の 2 属性
/// （`[data-blocks-banner-announcement-pill-pill]`・`[data-blocks-banner-announcement-pill-tone="dark"]`）と子孫の
/// `[data-blocks-banner-announcement-pill-avatar]` を連結した 3 属性（(0,3,0)）で、`--fandhe-color-bg` から
/// `--fandhe-color-fg-muted`（tone dark の背景色と同じ）へ上書きする。
///
/// グリッドアイテム `.blocks-banner-announcement-pill-cell` には `min-width: 0` を明示する。Grid アイテムは既定
/// `min-width: auto` のため、無いと `repeat(auto-fit, minmax(16rem, 1fr))` のトラック幅 16rem を、アバター群 + 折り返さない
/// 告知文の min-content 幅が上回ってはみ出す。ピル本体と `.blocks-banner-announcement-pill-label` にも `flex-wrap: wrap` /
/// `min-width: 0` を足し、縮んだセル内で折り返してオーバーフローを防ぐ。
const LAYOUT_CSS: &str = "\
.blocks-banner-announcement-pill-grid {\n  display: grid;\n  gap: 1rem;\n  grid-template-columns: repeat(auto-fit, minmax(16rem, 1fr));\n}\n\
.blocks-banner-announcement-pill-cell {\n  display: flex;\n  flex-direction: column;\n  align-items: center;\n  gap: 0.75rem;\n  padding: 2rem 1rem;\n  min-width: 0;\n  border-radius: var(--fandhe-radius-lg);\n  background: var(--fandhe-color-bg);\n  border: 1px solid var(--fandhe-color-border);\n}\n\
[data-blocks-banner-announcement-pill-surface=\"dark\"] {\n  background: var(--fandhe-color-fg);\n  border-color: var(--fandhe-color-fg);\n}\n\
.blocks-banner-announcement-pill-caption {\n  margin: 0;\n  font-size: var(--fandhe-font-font-size-sm, 0.875rem);\n  color: var(--fandhe-color-fg-muted);\n}\n\
[data-blocks-banner-announcement-pill-surface=\"dark\"] .blocks-banner-announcement-pill-caption {\n  color: var(--fandhe-color-bg);\n}\n\
[data-blocks-banner-announcement-pill-pill] {\n  display: inline-flex;\n  align-items: center;\n  flex-wrap: wrap;\n  gap: var(--fandhe-space-2);\n  padding: var(--fandhe-space-1-5) 1rem;\n  border-radius: var(--fandhe-radius-full);\n  border: 1px solid var(--fandhe-color-border);\n  background: var(--fandhe-color-bg-subtle);\n  font-size: 0.875rem;\n  max-width: 100%;\n  transition: border-color var(--fandhe-motion-duration-fast) var(--fandhe-motion-easing-standard);\n}\n\
[data-blocks-banner-announcement-pill-pill]:hover {\n  border-color: var(--fandhe-color-border-emphasized);\n}\n\
[data-blocks-banner-announcement-pill-tone=\"dark\"] {\n  background: var(--fandhe-color-fg-muted);\n  border-color: var(--fandhe-color-border-emphasized);\n}\n\
.blocks-banner-announcement-pill-label {\n  display: inline-flex;\n  align-items: center;\n  flex-wrap: wrap;\n  min-width: 0;\n  gap: 0.375rem;\n  color: var(--fandhe-color-fg);\n}\n\
[data-blocks-banner-announcement-pill-tone=\"dark\"] .blocks-banner-announcement-pill-label {\n  color: var(--fandhe-color-bg);\n}\n\
.blocks-banner-announcement-pill-highlight {\n  font-weight: var(--fandhe-font-font-weight-medium);\n}\n\
.blocks-banner-announcement-pill-message {\n  color: var(--fandhe-color-fg-muted);\n}\n\
[data-blocks-banner-announcement-pill-tone=\"dark\"] .blocks-banner-announcement-pill-message {\n  color: var(--fandhe-color-bg);\n}\n\
[data-blocks-banner-announcement-pill-pill] [data-blocks-banner-announcement-pill-arrow] {\n  color: var(--fandhe-color-fg-muted);\n}\n\
[data-blocks-banner-announcement-pill-tone=\"dark\"] [data-blocks-banner-announcement-pill-arrow] {\n  color: var(--fandhe-color-bg);\n}\n\
.blocks-banner-announcement-pill-avatars {\n  display: inline-flex;\n}\n\
[data-blocks-banner-announcement-pill-pill][data-blocks-banner-announcement-pill-tone=\"dark\"] [data-blocks-banner-announcement-pill-avatar] {\n  box-shadow: 0 0 0 2px var(--fandhe-color-fg-muted);\n}\n\
";
