//! `grid-list-file-thumbnails` block（Application / Grid List）。画像サムネイルを 2〜4 列のグリッドに並べ、各サムネイルの下にファイル名とサイズを
//! 表示する（R0978、代表構成 1 件のみで差分の並記なし。対応表 ID のみ記す）。
//!
//! - 使用部品: `image` / `button` / `text` / `list` / `visually-hidden` の 5 部品（[`BLOCK`] の `parts` と一致させる契約）。新しい UI 部品は追加しない。
//! - サムネイル全体を `button::button`（`ButtonVariant::Plain`）で包み、「詳細を表示」は [`visually_hidden::root`] のラベルで伝える（画像は名前を持たないため）。
//!   画像は `alt=""`（同一プレースホルダーに同文言の `alt` を並べるとスクリーンリーダーで連呼される。WCAG 1.1.1）。
//! - 列数は `@container`（Demo 枠幅はビューポートと一致しない）: 外側スタックの `container-type: inline-size`、既定 2 列、`min-width: 30rem` で 3 列、`40rem` で 4 列。
//!   `.docs-content`（`max-width: 46rem`）から `.blocks-demo` の左右 `padding: 1.5rem` を引くと上限は 43rem で、48rem/64rem では 3・4 列へ到達しないため 30rem/40rem にする。
//! - サムネイル画像は `dummy_assets` の 5 種（商品・アバター・ロゴ・スクリーンショット・背景タイル）を [`THUMBNAIL_SRCS`] で `FILES` のインデックスに応じて循環割当し、単調さを避ける。
//! - メタ情報（ファイル名・サイズ）の `<p>` には `.docs-content p` の下余白が効くため、`[data-blocks-grid-list-file-thumbnails-meta] p` へ `margin: 0` を付け、間隔は `gap: var(--fandhe-space-1)` のみで制御する。
//! - 各部品は `drop_class_attr` で `class` を除くため固有フックは `data-blocks-grid-list-file-thumbnails-*`（素の `div`/`p` はクラスセレクタ）。
//! - `<form>`・送信処理・データ取得なし。ファイル名・サイズは架空（PII なし）。詳細表示の中身（ダイアログ等）は作らない（`docs/policy/intentional-non-adoption.md` §3.25）。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use crate::blocks::dummy_assets;
use fandhe_frontend_core::{div, p, text, Node};
use fandhe_frontend_pre_styled_ui::button::{self, ButtonProps, ButtonVariant};
use fandhe_frontend_pre_styled_ui::image::{self, AspectRatio, ImageProps};
use fandhe_frontend_pre_styled_ui::list::{self, ListType, ListVariant};
use fandhe_frontend_pre_styled_ui::text::{self as styled_text, TextProps, TextSize, TextVariant};
use fandhe_frontend_pre_styled_ui::visually_hidden;

/// 架空のファイル名とサイズのセット（12 件。12 は 2/3/4 いずれの列数でも
/// 割り切れる最小公倍数のため、2/3/4 列のいずれでも最終行が埋まる）。実在の
/// 人名・社名・PII は含まない。
const FILES: [(&str, &str); 12] = [
    ("IMG_4821.jpg", "3.9 MB"),
    ("harbor-sunset.png", "2.4 MB"),
    ("team-offsite-04.jpg", "5.1 MB"),
    ("product-mockup-v2.png", "1.8 MB"),
    ("mountain-trail.jpg", "4.6 MB"),
    ("workshop-notes.png", "0.9 MB"),
    ("studio-shelf.jpg", "3.2 MB"),
    ("river-bridge-evening.jpg", "6.0 MB"),
    ("conference-badge.png", "0.7 MB"),
    ("rooftop-garden.jpg", "4.1 MB"),
    ("archive-notes-scan.png", "1.2 MB"),
    ("lakeside-cabin.jpg", "5.5 MB"),
];

/// [`FILES`] のインデックスへ循環割当するサムネイル `src` の候補
/// （`dummy_assets` の 5 種すべて。PR #3364 Codex(P2) 指摘の是正、モジュール
/// doc 参照）。
const THUMBNAIL_SRCS: [&str; 5] = [
    dummy_assets::PRODUCT_SRC,
    dummy_assets::AVATAR_SRC,
    dummy_assets::LOGO_SRC,
    dummy_assets::SCREENSHOT_SRC,
    dummy_assets::BACKGROUND_SRC,
];

/// キャプション（見出し代わりの短い説明文）。
fn caption() -> Node {
    p(
        vec![("class", "blocks-grid-list-file-thumbnails-caption")],
        vec![text("最近アップロードした画像")],
    )
}

/// グリッド 1 セル分（サムネイル全体を「詳細を表示」ボタンにし、下へ
/// ファイル名・サイズを表示する）。`thumbnail_src` は [`THUMBNAIL_SRCS`] を
/// 呼び出し側が循環割当した値。
fn cell(name: &str, size: &str, thumbnail_src: &str) -> Node {
    let sr_label = format!("{name} の詳細を表示");
    let trigger = button::button(
        &ButtonProps {
            variant: ButtonVariant::Plain,
            ..ButtonProps::default()
        },
        vec![("data-blocks-grid-list-file-thumbnails-trigger", "")],
        vec![
            image::image(
                &ImageProps {
                    aspect_ratio: AspectRatio::Landscape,
                    ..ImageProps::new(thumbnail_src, "")
                },
                vec![("data-blocks-grid-list-file-thumbnails-image", "")],
            ),
            visually_hidden::root(vec![], vec![text(&sr_label)]),
        ],
    );
    let meta = div(
        vec![("data-blocks-grid-list-file-thumbnails-meta", "")],
        vec![
            styled_text::text(&TextProps::default(), vec![], vec![text(name)]),
            styled_text::text(
                &TextProps {
                    variant: TextVariant::Muted,
                    size: TextSize::Sm,
                    ..TextProps::default()
                },
                vec![],
                vec![text(size)],
            ),
        ],
    );
    list::item(
        vec![("data-blocks-grid-list-file-thumbnails-item", "")],
        vec![trigger, meta],
    )
}

/// `grid-list-file-thumbnails` の Demo 本体。呼び出しごとに同一の `Node`
/// を返す純関数。
pub fn demo() -> Node {
    let items = FILES
        .iter()
        .enumerate()
        .map(|(i, (name, size))| cell(name, size, THUMBNAIL_SRCS[i % THUMBNAIL_SRCS.len()]))
        .collect();
    let grid = list::root(
        ListType::Unordered,
        ListVariant::Plain,
        vec![("data-blocks-grid-list-file-thumbnails-grid", "")],
        items,
    );
    div(
        vec![("class", "blocks-grid-list-file-thumbnails-stack")],
        vec![caption(), grid],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ。
pub const BLOCK: Block = Block {
    path: "/blocks/grid-list-file-thumbnails/",
    title: "grid-list-file-thumbnails",
    category: BlockCategory::GridList,
    rust_source: "crates/docs-site/src/blocks/application/grid_list/grid_list_file_thumbnails.rs",
    demo_class: "blocks-grid-list-file-thumbnails",
    parts: &[
        Part {
            label: "Image",
            path: "/themes/image/",
        },
        Part {
            label: "Button",
            path: "/themes/button/",
        },
        Part {
            label: "Text",
            path: "/themes/text/",
        },
        Part {
            label: "List",
            path: "/themes/list/",
        },
        Part {
            label: "Visually Hidden",
            path: "/themes/visually-hidden/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `grid_list_file_thumbnails` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節）。セレクタは
/// `.blocks-grid-list-file-thumbnails-*` と
/// `[data-blocks-grid-list-file-thumbnails-*]` のみを用いる。
const LAYOUT_CSS: &str = "\
.blocks-grid-list-file-thumbnails-stack {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-4);\n  container-type: inline-size;\n  container-name: blocks-grid-list-file-thumbnails;\n}\n\
.blocks-grid-list-file-thumbnails-stack .blocks-grid-list-file-thumbnails-caption {\n  margin: 0;\n  color: var(--fandhe-color-fg-muted);\n  font-size: var(--fandhe-font-font-size-sm);\n}\n\
[data-scope=\"list\"][data-part=\"root\"][data-blocks-grid-list-file-thumbnails-grid] {\n  display: grid;\n  grid-template-columns: repeat(2, minmax(0, 1fr));\n  gap: var(--fandhe-space-4);\n  margin: 0;\n  padding: 0;\n  list-style: none;\n}\n\
[data-scope=\"list\"][data-part=\"root\"][data-blocks-grid-list-file-thumbnails-grid] > [data-scope=\"list\"][data-part=\"item\"][data-blocks-grid-list-file-thumbnails-item] {\n  display: flex;\n  flex-direction: column;\n  align-items: stretch;\n  gap: var(--fandhe-space-2);\n  margin-block: 0;\n  min-width: 0;\n}\n\
[data-scope=\"button\"][data-part=\"root\"][data-blocks-grid-list-file-thumbnails-trigger] {\n  display: block;\n  width: 100%;\n  height: auto;\n  min-height: 0;\n  padding: 0;\n  overflow: hidden;\n  border-radius: var(--fandhe-radius-md);\n}\n\
[data-scope=\"image\"][data-part=\"root\"][data-blocks-grid-list-file-thumbnails-image] {\n  display: block;\n  width: 100%;\n  transition: opacity var(--fandhe-motion-duration-fast, 150ms) var(--fandhe-motion-easing-standard, ease);\n}\n\
[data-blocks-grid-list-file-thumbnails-trigger]:hover [data-blocks-grid-list-file-thumbnails-image] {\n  opacity: 0.75;\n}\n\
[data-blocks-grid-list-file-thumbnails-meta] {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-1);\n  min-width: 0;\n}\n\
[data-blocks-grid-list-file-thumbnails-meta] p {\n  margin: 0;\n  overflow: hidden;\n  text-overflow: ellipsis;\n  white-space: nowrap;\n}\n\
@media (prefers-reduced-motion: reduce) {\n  [data-scope=\"image\"][data-part=\"root\"][data-blocks-grid-list-file-thumbnails-image] {\n    transition: none;\n  }\n}\n\
@container blocks-grid-list-file-thumbnails (min-width: 30rem) {\n  [data-scope=\"list\"][data-part=\"root\"][data-blocks-grid-list-file-thumbnails-grid] {\n    grid-template-columns: repeat(3, minmax(0, 1fr));\n  }\n}\n\
@container blocks-grid-list-file-thumbnails (min-width: 40rem) {\n  [data-scope=\"list\"][data-part=\"root\"][data-blocks-grid-list-file-thumbnails-grid] {\n    grid-template-columns: repeat(4, minmax(0, 1fr));\n  }\n}\n";

#[cfg(test)]
mod tests {
    use super::{demo, FILES, LAYOUT_CSS, THUMBNAIL_SRCS};
    use fandhe_frontend_core::render;

    /// Demo が期待する部品・構造・非対話制約を満たしていることの単体
    /// 回帰（`crates/docs-site/tests/blocks_contract.rs` の横断検査と重複
    /// し過ぎない範囲での個別固定）。
    #[test]
    fn demo_composes_expected_parts_and_avoids_forms() {
        let html = render(&demo());
        for scope in [
            "data-scope=\"image\"",
            "data-scope=\"button\"",
            "data-scope=\"text\"",
            "data-scope=\"list\"",
        ] {
            assert!(html.contains(scope), "demo output should contain {scope}");
        }
        assert_eq!(html.matches("<img").count(), FILES.len());
        assert_eq!(
            html.matches("type=\"button\"").count(),
            FILES.len(),
            "each trigger must be a native type=\"button\""
        );
        assert_eq!(html.matches("<li").count(), FILES.len());
        for (name, size) in FILES {
            assert!(html.contains(name), "file name {name} should be rendered");
            assert!(html.contains(size), "file size {size} should be rendered");
        }
        assert!(!html.contains("<form"));
        assert!(!html.contains("<script"));
        assert!(!html.contains("src=\"data:"));
        // 素の `id="` 部分一致は自前の `data-blocks-...-grid` 属性名末尾
        // （`...grid="..."` は文字列として `id="` を部分文字列に含む）と
        // 衝突するため、先頭空白付きで判定する
        // （`crates/docs-site/tests/blocks_contract.rs` の既存パターンと
        // 同型）。
        assert!(!html.contains(" id=\""));
    }

    /// `demo()` が決定的（呼び出しごとに同じ `Node`）であること。
    #[test]
    fn demo_is_deterministic() {
        assert_eq!(render(&demo()), render(&demo()));
    }

    /// 12 件のファイルへ同一プレースホルダー
    /// 画像のみを割り当てず、[`THUMBNAIL_SRCS`] の全種を使い回すこと。
    #[test]
    fn demo_cycles_through_all_thumbnail_srcs() {
        let html = render(&demo());
        for src in THUMBNAIL_SRCS {
            assert!(
                html.contains(src),
                "demo output should reference thumbnail src {src}"
            );
        }
    }

    /// [`LAYOUT_CSS`] がコンテナクエリ（2 → 3 → 4 列）と `:hover` 強調を
    /// 含むこと。
    #[test]
    fn layout_css_declares_container_query_column_steps_and_hover() {
        assert!(LAYOUT_CSS.contains("container-type: inline-size"));
        assert!(LAYOUT_CSS.contains("grid-template-columns: repeat(2, minmax(0, 1fr));"));
        assert!(
            LAYOUT_CSS.contains("@container blocks-grid-list-file-thumbnails (min-width: 30rem)")
        );
        assert!(
            LAYOUT_CSS.contains("@container blocks-grid-list-file-thumbnails (min-width: 40rem)")
        );
        assert!(LAYOUT_CSS.contains(":hover"));
    }

    /// メタ情報の段落が `.docs-content p` の
    /// 既定下余白を持ち込まないよう `margin: 0` を明示していること。
    #[test]
    fn layout_css_resets_meta_paragraph_margin() {
        assert!(
            LAYOUT_CSS.contains("[data-blocks-grid-list-file-thumbnails-meta] p {\n  margin: 0;\n")
        );
    }
}
