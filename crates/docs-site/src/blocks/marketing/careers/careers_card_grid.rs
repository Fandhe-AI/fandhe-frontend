//! `careers-card-grid` block。求人カードグリッド（対応表 ID R0033 のみが構造の参照元）。取得手段・ファイル名・内部コンポーネント識別子は記載しない
//! （`motion-reference-adoption-policy.md` §9 と同じライセンス上の転記制限）。
//! 部品は `heading`/`text`/`badge`/`card`/`icon`/`link` の 6 部品で [`BLOCK`] の `parts` に一致させる契約。詳細への導線は何も起きない dead control を避けるため `button` でなく `link::root` + 固定 URL（[`REPO`]）にする。
//! `<form>` は持たずフォーム送信・XHR も行わない。文言・部署名・勤務地は架空（実企業名・実クレデンシャル・PII を含まない）。
//! セクション見出しは H3、職種名は `card::title`（`<h3>` 固定）でなく `heading` の H4 にする（H3 がページ内で重複するため。原稿「原案差分メモ」参照）。
//! `drop_class_attr` が `class` を除去する部品のフックは `data-blocks-careers-card-grid-*` 属性（[`LAYOUT_CSS`] も同じ）、素の `div` と variant なしの `card::header`/`body`/`footer`/`description` は `class` セレクタを使う。
//! `text::text` は `core::text` と同名のため `styled_text` として import する。
//! アイコン（位置ピン・時計・右矢印）は既存セットの path を複製しない自作ヘルパ [`geo_icon`] で描く。`path` に `fill="none"` + `stroke="currentColor"` を明示して `<svg>` 側の `fill="currentColor"` を上書きする。
//! アイコンは隣に可視テキストがあるため装飾扱い（`IconProps::label` は `None`、`aria-hidden="true"`）。
//! 同名の「詳細を見る」リンクが 4 つ並ぶため `aria-label="詳細を見る（<職種名>）"` で区別する（可視テキストを含み WCAG 2.5.3 label-in-name に適合）。`id`/`aria-describedby` は出力しない。
//!
//! # レイアウト（md = 48rem をブレークポイントとする理由）
//! `< 48rem` はカード 1 列、`>= 48rem` で 2 列。`@media` 内ではトークンを解決できないため `Breakpoint::Md`（768px = 48rem）のリテラルを [`LAYOUT_CSS`] へ直書きする。
//! ルート grid class は [`demo`] 直下の `blocks-careers-card-grid-layout` で、[`Block::demo_class`] とは別名にする（同名だと Demo ラッパーが grid の 1 トラックになる）。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
const REPO: &str = "https://github.com/Fandhe-AI/fandhe-frontend";

use fandhe_frontend_core::{div, el, text, Node};
use fandhe_frontend_pre_styled_ui::badge::{self, BadgeProps};
use fandhe_frontend_pre_styled_ui::card::{self, CardProps};
use fandhe_frontend_pre_styled_ui::heading::{
    heading, HeadingLevel, HeadingProps, HeadingSize, HeadingWeight,
};
use fandhe_frontend_pre_styled_ui::icon::{icon, IconProps};
use fandhe_frontend_pre_styled_ui::link::{self, LinkProps, LinkVariant};
use fandhe_frontend_pre_styled_ui::recipe::ColorPalette;
use fandhe_frontend_pre_styled_ui::text::{
    self as styled_text, TextProps, TextSize, TextVariant, TextWeight,
};
use fandhe_frontend_pre_styled_ui::Size;

/// 装飾用の自作幾何アイコン（lucide 等の既存アイコンセットの path を
/// 複製しないための単純図形、`feature_expand::geo_icon` と同型の判断）。
fn geo_icon(path_d: &'static str) -> Node {
    icon(
        &IconProps {
            size: Size::Sm,
            ..IconProps::default()
        },
        vec![],
        vec![el(
            "path",
            vec![
                ("d", path_d),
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

/// 位置ピンの幾何アイコン（勤務地メタ行）。
fn location_icon() -> Node {
    geo_icon("M12 21s-7-6.5-7-11a7 7 0 0114 0c0 4.5-7 11-7 11z M12 12a2 2 0 100-4 2 2 0 000 4z")
}

/// 時計の幾何アイコン（雇用形態メタ行）。
fn clock_icon() -> Node {
    geo_icon("M12 3a9 9 0 100 18 9 9 0 000-18z M12 7v5l4 2")
}

/// 右矢印の幾何アイコン（「詳細を見る」ボタン末尾）。
fn arrow_icon() -> Node {
    geo_icon("M4 12h16 M13 5l7 7-7 7")
}

/// 求人 1 件分のダミーデータ（架空、実在の企業・人物とは無関係）。
struct Job {
    dept: &'static str,
    title: &'static str,
    summary: &'static str,
    location: &'static str,
    employment: &'static str,
}

/// 求人一覧（架空、4 件。参照元は 5 件だったが 2 列で割り切れる枚数へ
/// 減らした、原稿「原案差分メモ」参照）。
const JOBS: [Job; 4] = [
    Job {
        dept: "エンジニアリング",
        title: "フロントエンドエンジニア",
        summary: "描画コアと UI コンポーネント層の設計・実装を担当します。",
        location: "リモート",
        employment: "正社員",
    },
    Job {
        dept: "エンジニアリング",
        title: "SRE",
        summary: "配信基盤の信頼性向上と CI/CD の運用改善を担当します。",
        location: "東京（ハイブリッド）",
        employment: "正社員",
    },
    Job {
        dept: "デザイン",
        title: "プロダクトデザイナー",
        summary: "コンポーネントライブラリのビジュアル言語を設計します。",
        location: "リモート",
        employment: "業務委託",
    },
    Job {
        dept: "ドキュメント",
        title: "テクニカルライター",
        summary: "利用者向けガイドと API リファレンスを執筆します。",
        location: "リモート",
        employment: "正社員",
    },
];

/// メタ行 1 件（アイコン + テキストの組。勤務地・雇用形態で共用する）。
fn meta_item(icon_node: Node, label: &str) -> Node {
    div(
        vec![("data-blocks-careers-card-grid-meta-item", "")],
        vec![
            icon_node,
            styled_text::text(
                &TextProps {
                    size: TextSize::Sm,
                    variant: TextVariant::Muted,
                    ..TextProps::default()
                },
                vec![],
                vec![text(label)],
            ),
        ],
    )
}

/// 求人カード 1 枚（部署 badge + 職種名 + 短い説明 + メタ行 + 詳細ボタン）。
fn job_card(job: &Job) -> Node {
    let aria_label = format!("詳細を見る（{}）", job.title);
    card::root(
        CardProps::default(),
        vec![("data-blocks-careers-card-grid-card", "")],
        vec![
            card::header(
                vec![("data-blocks-careers-card-grid-card-header", "")],
                vec![
                    badge::badge(
                        &BadgeProps {
                            palette: ColorPalette::Neutral,
                            ..BadgeProps::default()
                        },
                        vec![("data-blocks-careers-card-grid-dept", "")],
                        vec![text(job.dept)],
                    ),
                    heading(
                        HeadingLevel::H4,
                        &HeadingProps {
                            size: HeadingSize::Md,
                            weight: HeadingWeight::Semibold,
                        },
                        vec![],
                        vec![text(job.title)],
                    ),
                ],
            ),
            card::body(
                vec![("class", "blocks-careers-card-grid-card-body")],
                vec![
                    card::description(vec![], vec![text(job.summary)]),
                    div(
                        vec![("class", "blocks-careers-card-grid-meta")],
                        vec![
                            meta_item(location_icon(), job.location),
                            meta_item(clock_icon(), job.employment),
                        ],
                    ),
                ],
            ),
            card::footer(
                vec![("class", "blocks-careers-card-grid-card-footer")],
                vec![link::root(
                    REPO,
                    &LinkProps {
                        variant: LinkVariant::Underline,
                        palette: ColorPalette::Neutral,
                        ..LinkProps::default()
                    },
                    vec![("aria-label", aria_label.as_str())],
                    vec![text("詳細を見る"), arrow_icon()],
                )],
            ),
        ],
    )
}

/// `careers-card-grid` の Demo 本体（ページ見出し + 求人カードグリッド）。
/// 呼び出しごとに同一の `Node` を返す純関数（モジュール doc「レイアウト」
/// 節）。
pub fn demo() -> Node {
    let header = div(
        vec![("class", "blocks-careers-card-grid-header")],
        vec![
            styled_text::text(
                &TextProps {
                    size: TextSize::Sm,
                    weight: TextWeight::Medium,
                    ..TextProps::default()
                },
                vec![("data-blocks-careers-card-grid-tagline", "")],
                vec![text("採用情報")],
            ),
            heading(
                HeadingLevel::H3,
                &HeadingProps {
                    size: HeadingSize::Xl2,
                    weight: HeadingWeight::Bold,
                },
                vec![],
                vec![text("一緒に働く仲間を募集しています")],
            ),
            styled_text::text(
                &TextProps {
                    variant: TextVariant::Muted,
                    ..TextProps::default()
                },
                vec![],
                vec![text(
                    "現在募集中のポジションです。詳細は各カードからご確認ください。",
                )],
            ),
        ],
    );

    let grid = div(
        vec![("class", "blocks-careers-card-grid-grid")],
        JOBS.iter().map(job_card).collect(),
    );

    div(
        vec![("class", "blocks-careers-card-grid-layout")],
        vec![header, grid],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/careers-card-grid/",
    title: "careers-card-grid",
    category: BlockCategory::Careers,
    rust_source: "crates/docs-site/src/blocks/marketing/careers/careers_card_grid.rs",
    demo_class: "blocks-careers-card-grid",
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
            label: "Icon",
            path: "/themes/icon/",
        },
        Part {
            label: "Link",
            path: "/themes/link/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `careers_card_grid` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節。他 block と同型で `pub(super)` ではなく
/// 本ファイル内 private 定数として `super::stylesheet` 経由の `push_css` で
/// 連結される）。
///
/// セレクタは `.blocks-careers-card-grid-*` と
/// `[data-blocks-careers-card-grid-*]` のみを用い、他 block や部品の素の
/// セレクタへ影響させない（`blog_list_image` と同じ名前空間分離）。
///
/// # `[data-blocks-careers-card-grid-card-header]` の詳細度を Card recipe 以上にする
///
/// `card::header` が出力する要素は `[data-scope="card"][data-part="header"]`
/// （詳細度 (0,2,0)）で `gap: var(--fandhe-space-1-5)` を既に宣言している
/// ため、block 側セレクタを単独の class（詳細度 (0,1,0)）のままにすると
/// Card recipe に負けてバッジと職種見出しの間隔が意図した値へ広がらない。
/// `login_04` と同型の対処として、呼び出し側の属性を `class` ではなく
/// `data-blocks-careers-card-grid-card-header` 属性へ変更し、セレクタを
/// `[data-scope="card"][data-part="header"][data-blocks-careers-card-grid-card-header]`
/// （詳細度 (0,3,0)）へ結合して Card recipe を確実に上書きする。
const LAYOUT_CSS: &str = "\
.blocks-careers-card-grid-layout {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-8);\n}\n\
.blocks-careers-card-grid-header {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-2);\n}\n\
[data-blocks-careers-card-grid-tagline] {\n  color: var(--fandhe-color-accent);\n  text-transform: uppercase;\n  letter-spacing: 0.05em;\n}\n\
.blocks-careers-card-grid-grid {\n  display: grid;\n  grid-template-columns: 1fr;\n  gap: var(--fandhe-space-6);\n}\n\
[data-blocks-careers-card-grid-card] {\n  display: flex;\n  flex-direction: column;\n  height: 100%;\n}\n\
[data-scope=\"card\"][data-part=\"header\"][data-blocks-careers-card-grid-card-header] {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-3);\n}\n\
[data-blocks-careers-card-grid-dept] {\n  align-self: flex-start;\n}\n\
.blocks-careers-card-grid-card-body {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-4);\n  flex: 1;\n}\n\
.blocks-careers-card-grid-meta {\n  display: flex;\n  flex-wrap: wrap;\n  gap: var(--fandhe-space-4);\n}\n\
[data-blocks-careers-card-grid-meta-item] {\n  display: inline-flex;\n  align-items: center;\n  gap: var(--fandhe-space-2);\n}\n\
.blocks-careers-card-grid-card-footer {\n  margin-top: auto;\n}\n\
@media (min-width: 48rem) {\n  .blocks-careers-card-grid-grid {\n    grid-template-columns: repeat(2, minmax(0, 1fr));\n  }\n}\n";

#[cfg(test)]
mod tests {
    use super::{demo, LAYOUT_CSS, REPO};
    use fandhe_frontend_core::render;

    /// Demo が期待する部品・構造・非対話制約を満たしていることの単体
    /// 回帰（`crates/docs-site/tests/blocks_contract.rs` の横断検査と重複
    /// し過ぎない範囲での個別固定）。
    #[test]
    fn demo_composes_expected_parts() {
        let html = render(&demo());
        for scope in [
            "data-scope=\"heading\"",
            "data-scope=\"text\"",
            "data-scope=\"badge\"",
            "data-scope=\"card\"",
            "data-scope=\"icon\"",
            "data-scope=\"link\"",
        ] {
            assert!(html.contains(scope), "demo output should contain {scope}");
        }
        assert_eq!(
            html.matches("data-part=\"root\" class=\"fd-card").count(),
            4
        );
        assert_eq!(
            html.matches(&format!("href=\"{REPO}\"")).count(),
            4,
            "each job card should link to the fixed repository URL"
        );
        assert!(html.contains("詳細を見る（フロントエンドエンジニア）"));
        assert!(!html.contains("<form"));
        assert!(!html.contains("href=\"#\""));
        assert!(!html.contains("src=\"data:"));
        assert!(!html.contains("id=\""));
    }

    /// [`LAYOUT_CSS`] が想定するブレークポイント条件を持つこと。
    #[test]
    fn layout_css_declares_md_breakpoint_and_two_columns() {
        assert!(LAYOUT_CSS.contains("@media (min-width: 48rem)"));
        assert!(LAYOUT_CSS.contains("repeat(2"));
    }

    /// ルート grid class（`demo_class` とは別名）が `demo()` の出力へ
    /// 実際に現れること（モジュール doc「レイアウト」節。
    /// `blog_list_image` と同じ回帰）。
    #[test]
    fn layout_root_class_differs_from_demo_class() {
        let html = render(&demo());
        assert!(html.contains("class=\"blocks-careers-card-grid-layout\""));
        assert_ne!(super::BLOCK.demo_class, "blocks-careers-card-grid-layout");
    }
}
