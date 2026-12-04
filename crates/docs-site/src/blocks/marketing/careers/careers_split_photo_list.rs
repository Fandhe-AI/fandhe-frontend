//! `careers-split-photo-list` block。写真付き見出し + 求人リスト（対応表 ID R0778 のみが構造の参照元）。参照元の分類は blog だが右列が求人一覧のため careers とし、構造のみ参照する。
//! 取得手段・ファイル名・内部コンポーネント識別子は記載しない（`motion-reference-adoption-policy.md` §9 と同じライセンス上の転記制限）。文言・配色・装飾・アイコンは持ち込まない。
//! 部品は `heading`/`text`/`image`/`separator`/`link`/`link-overlay`/`visually-hidden` の 7 部品で [`BLOCK`] の `parts` に一致させる契約。見出しは H3、職種名は H4。
//! `drop_class_attr` が `class` を除去する部品のフックは `data-blocks-careers-split-photo-list-*` 属性（[`LAYOUT_CSS`] も同じ）、素の `div`/`span` は `.blocks-careers-split-photo-list-*` クラス。
//! `text::text` は `core::text` と同名のため `styled_text` として import する。
//! [`link_overlay::overlay`] の `aria-label` は可視の職種名と一致させ、行内に他のクリック要素は置かない（overlay は `z-index: 0` で覆う）。「すべての募集を見る」`link` は [`link_overlay::root`] の外（兄弟）に置く。
//! 写真は [`AspectRatio::Landscape`]（4:3）を両幅で固定し `width: 100%`。参照元の 6:5・固定高 34.5rem は再現しない（`AspectRatio` に 6:5 は無く、固定高は狭い親で比率を崩す。原稿「原案差分メモ」参照）。
//! `src` は [`dummy_assets::BACKGROUND_SRC`]（`data:` URI は使わない）、`alt=""` の装飾扱い。`id`/`aria-describedby` は出さない。`<form>`・送信処理は持たず応募処理は利用者側の責務（`intentional-non-adoption.md` §3.25）。文言・給与・勤務地は架空。
//!
//! # レイアウト（lg = 64rem をブレークポイントとする理由）
//! `< 64rem` は 1 カラム、`>= 64rem` で左に見出し・説明・写真、右に求人リストの 2 カラム。`@media` 内ではトークンを解決できず `Lg`（1024px）のリテラルを直書きする。grid class は `demo_class` と別名（同名だと Demo ラッパーが 1 トラックになる）。
//!
//! # `dl`/`dt`/`dd` を再現しない（原稿「原案差分メモ」参照）
//! [`visually_hidden::root`] は `<span>`（phrasing content）のため、sr-only の `dt` や見出しの子だけを隠すと親が flow に残り gap や余白が生じる。求人 1 件は `div` と [`link_overlay::root`] で組み、
//! 可視の給与・勤務地の内側に `visually_hidden::root` で「給与：」「勤務地：」を補う。sr-only のリスト見出しは作らない（空見出しの余白を避ける。左列の見出しが全体の見出し）。
//!
//! # 罫線 = `separator`（`<hr>`）を求人の間に 2 本
//! `list` の直接の子は `listitem` の求人行のみ（`list` は `listitem`/`group` 以外を所有できない）。`<hr>` は各求人行（末尾を除く）の末尾の子として `listitem` 内に置き、`list` と兄弟にしない（`intentional-non-adoption.md` §3.25 と同じ判断軸）。
//!
//! # `href="#"` を使わない・`base_path` を受け取れない制約
//! [`Block::demo`] は `base_path` を受け取れないため、リンク先はすべて [`REPO`]（実在する GitHub リポジトリの外部絶対 URL）に固定し、死リンク `href="#"` は使わない。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use crate::blocks::dummy_assets;
use fandhe_frontend_core::{div, span, text, Node};
use fandhe_frontend_pre_styled_ui::heading::{
    heading, HeadingLevel, HeadingProps, HeadingSize, HeadingWeight,
};
use fandhe_frontend_pre_styled_ui::image::{self, AspectRatio, ImageProps, ImageShape};
use fandhe_frontend_pre_styled_ui::link::{self, LinkProps};
use fandhe_frontend_pre_styled_ui::link_overlay::{self, overlay};
use fandhe_frontend_pre_styled_ui::separator::{separator, SeparatorProps};
use fandhe_frontend_pre_styled_ui::text::{self as styled_text, TextProps, TextSize, TextVariant};
use fandhe_frontend_pre_styled_ui::visually_hidden;

/// リンク先の固定外部 URL（モジュール doc「`href="#"` を使わない」節参照）。
const REPO: &str = "https://github.com/Fandhe-AI/fandhe-frontend";

/// 求人 1 件分のダミーデータ（架空、実在の人物・企業とは無関係）。
struct Job {
    title: &'static str,
    description: &'static str,
    salary: &'static str,
    location: &'static str,
}

/// 求人一覧（架空、3 件）。
const JOBS: [Job; 3] = [
    Job {
        title: "バックエンドエンジニア",
        description: "描画コアとサーバーサイド API の設計・実装を担当します。",
        salary: "年収 600万〜900万円",
        location: "東京（リモート可）",
    },
    Job {
        title: "プロダクトデザイナー",
        description: "UI コンポーネント層のビジュアルデザインとアクセシビリティ検証を担当します。",
        salary: "年収 550万〜850万円",
        location: "大阪（リモート可）",
    },
    Job {
        title: "カスタマーサクセス",
        description: "導入企業への技術サポートとフィードバック収集を担当します。",
        salary: "年収 450万〜650万円",
        location: "フルリモート",
    },
];

/// 求人 1 件の行（見出し + 説明 + 給与・勤務地 + 全面リンク）。
///
/// `dl`/`dt`/`dd` を再現せず `div` + [`link_overlay::root`] で組む（モジュール
/// doc「`dl`/`dt`/`dd` を再現しない」節）。給与・勤務地はスクリーンリーダー
/// 向けラベルを [`visually_hidden::root`] で可視テキストの内側に補う。
/// `role="listitem"` を付与し、[`demo`] 側の `role="list"` コンテナと対で
/// 一覧構造をアクセシビリティツリーへ公開する（`<hr>` を `<li>` 直下に
/// 置けないため `ul`/`li` は使えず、ARIA role で代替する判断）。
///
/// `with_separator` が `true` のとき、`<hr>`（[`separator::separator`]）を
/// この求人行自身の**末尾の子要素**として追加する（モジュール doc「罫線」
/// 節。`role="list"` の直下ではなく `role="listitem"` の子孫に置くことで
/// list の required owned elements 制約〔listitem/group のみ〕を満たす）。
fn job_item(job: &Job, with_separator: bool) -> Node {
    let mut children = vec![
        heading(
            HeadingLevel::H4,
            &HeadingProps::default(),
            vec![],
            vec![text(job.title)],
        ),
        styled_text::text(
            &TextProps {
                variant: TextVariant::Muted,
                ..TextProps::default()
            },
            vec![],
            vec![text(job.description)],
        ),
        div(
            vec![("class", "blocks-careers-split-photo-list-meta")],
            vec![
                styled_text::text(
                    &TextProps {
                        size: TextSize::Sm,
                        ..TextProps::default()
                    },
                    vec![("data-blocks-careers-split-photo-list-salary", "")],
                    vec![
                        visually_hidden::root(vec![], vec![text("給与：")]),
                        text(job.salary),
                    ],
                ),
                span(
                    vec![
                        ("class", "blocks-careers-split-photo-list-dot"),
                        ("aria-hidden", "true"),
                    ],
                    vec![text("・")],
                ),
                styled_text::text(
                    &TextProps {
                        size: TextSize::Sm,
                        ..TextProps::default()
                    },
                    vec![("data-blocks-careers-split-photo-list-location", "")],
                    vec![
                        visually_hidden::root(vec![], vec![text("勤務地：")]),
                        text(job.location),
                    ],
                ),
            ],
        ),
        overlay(REPO, vec![("aria-label", job.title)], vec![]),
    ];
    if with_separator {
        children.push(separator(
            &SeparatorProps::default(),
            vec![("data-blocks-careers-split-photo-list-separator", "")],
        ));
    }
    link_overlay::root(
        vec![
            ("data-blocks-careers-split-photo-list-job", ""),
            ("role", "listitem"),
        ],
        children,
    )
}

/// `careers-split-photo-list` の Demo 本体。呼び出しごとに同一の `Node` を
/// 返す純関数（モジュール doc「レイアウト」節）。
pub fn demo() -> Node {
    let intro = div(
        vec![("class", "blocks-careers-split-photo-list-intro")],
        vec![
            heading(
                HeadingLevel::H3,
                &HeadingProps {
                    size: HeadingSize::Xl2,
                    weight: HeadingWeight::Bold,
                },
                vec![],
                vec![text("一緒にプロダクトを育てる仲間を募集しています")],
            ),
            styled_text::text(
                &TextProps {
                    variant: TextVariant::Muted,
                    ..TextProps::default()
                },
                vec![],
                vec![text(
                    "描画コアからドキュメントサイトまで、フレームワーク全体を横断して開発する仲間を探しています。",
                )],
            ),
            div(
                vec![("class", "blocks-careers-split-photo-list-figure")],
                vec![image::image(
                    &ImageProps {
                        aspect_ratio: AspectRatio::Landscape,
                        shape: ImageShape::Rounded,
                        ..ImageProps::new(dummy_assets::BACKGROUND_SRC, "")
                    },
                    vec![("data-blocks-careers-split-photo-list-photo", "")],
                )],
            ),
        ],
    );

    let list_items: Vec<Node> = JOBS
        .iter()
        .enumerate()
        .map(|(index, job)| job_item(job, index + 1 < JOBS.len()))
        .collect();

    let jobs = div(
        vec![("class", "blocks-careers-split-photo-list-jobs")],
        vec![
            div(
                vec![
                    ("class", "blocks-careers-split-photo-list-list"),
                    ("role", "list"),
                ],
                list_items,
            ),
            div(
                vec![("class", "blocks-careers-split-photo-list-footer")],
                vec![link::root(
                    REPO,
                    &LinkProps::default(),
                    vec![("data-blocks-careers-split-photo-list-all-link", "")],
                    vec![
                        text("すべての募集を見る"),
                        span(vec![("aria-hidden", "true")], vec![text("→")]),
                    ],
                )],
            ),
        ],
    );

    div(
        vec![("class", "blocks-careers-split-photo-list-layout")],
        vec![intro, jobs],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/careers-split-photo-list/",
    title: "careers-split-photo-list",
    category: BlockCategory::Careers,
    rust_source: "crates/docs-site/src/blocks/marketing/careers/careers_split_photo_list.rs",
    demo_class: "blocks-careers-split-photo-list",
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
            label: "Image",
            path: "/themes/image/",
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
        Part {
            label: "Visually Hidden",
            path: "/themes/visually-hidden/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `careers_split_photo_list` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節。他 block と同型で `pub(super)` ではなく
/// 本ファイル内 private 定数として `super::stylesheet` 経由の `push_css` で
/// 連結される）。
///
/// セレクタは `.blocks-careers-split-photo-list-*` と
/// `[data-blocks-careers-split-photo-list-*]` のみを用い、他 block や部品の
/// 素のセレクタへ影響させない（`blog_list_image` と同じ名前空間分離）。
const LAYOUT_CSS: &str = "\
.blocks-careers-split-photo-list-layout {\n  display: grid;\n  gap: var(--fandhe-space-12);\n}\n\
.blocks-careers-split-photo-list-intro {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-4);\n}\n\
.blocks-careers-split-photo-list-figure {\n  width: 100%;\n}\n\
[data-blocks-careers-split-photo-list-photo] {\n  display: block;\n  width: 100%;\n}\n\
.blocks-careers-split-photo-list-jobs {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-8);\n}\n\
.blocks-careers-split-photo-list-list {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-6);\n}\n\
[data-blocks-careers-split-photo-list-job] {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-2);\n  padding-block: var(--fandhe-space-2);\n}\n\
[data-blocks-careers-split-photo-list-separator] {\n  margin: 0;\n}\n\
.blocks-careers-split-photo-list-meta {\n  display: flex;\n  flex-wrap: wrap;\n  align-items: center;\n  gap: var(--fandhe-space-2);\n}\n\
.blocks-careers-split-photo-list-dot {\n  color: var(--fandhe-color-fg-muted);\n}\n\
@media (min-width: 64rem) {\n  .blocks-careers-split-photo-list-layout {\n    grid-template-columns: repeat(2, minmax(0, 1fr));\n    gap: var(--fandhe-space-16);\n    align-items: start;\n  }\n}\n";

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
            "data-scope=\"image\"",
            "data-scope=\"separator\"",
            "data-scope=\"link\"",
            "data-scope=\"link-overlay\"",
            "data-scope=\"visually-hidden\"",
        ] {
            assert!(html.contains(scope), "demo output should contain {scope}");
        }
        assert_eq!(
            html.matches("data-blocks-careers-split-photo-list-job")
                .count(),
            3,
            "demo should render exactly 3 job rows"
        );
        assert_eq!(
            html.matches("data-blocks-careers-split-photo-list-separator")
                .count(),
            2,
            "demo should render exactly 2 separators (N-1 for 3 jobs)"
        );
        assert!(!html.contains("href=\"#\""));
        assert!(!html.contains("<form"));
        assert!(!html.contains("src=\"data:"));
        assert!(!html.contains("id=\""));
        assert!(!html.contains("<ul"));
    }

    /// [`LAYOUT_CSS`] が想定するブレークポイント条件・2 カラムを持つこと。
    #[test]
    fn layout_css_declares_lg_breakpoint_and_two_columns() {
        assert!(LAYOUT_CSS.contains("@media (min-width: 64rem)"));
        assert!(LAYOUT_CSS.contains("grid-template-columns"));
    }

    /// ルート grid class（`demo_class` とは別名）が `demo()` の出力へ
    /// 実際に現れること（モジュール doc「レイアウト」節。
    /// `blog_list_image` と同じ回帰）。
    #[test]
    fn layout_root_class_differs_from_demo_class() {
        let html = render(&demo());
        assert!(html.contains("class=\"blocks-careers-split-photo-list-layout\""));
        assert_ne!(
            super::BLOCK.demo_class,
            "blocks-careers-split-photo-list-layout"
        );
    }
}
