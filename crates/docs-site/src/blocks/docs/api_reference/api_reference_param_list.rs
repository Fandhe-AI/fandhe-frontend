//! `api-reference-param-list` block（集約元は対応表 ID R0194（主参照）・R0195）。
//!
//! - 部品: `heading` / `badge` / `text` / `link` / `code` / `separator`（[`BLOCK`] の `parts` と一致、`blocks_nav.rs`/`blocks_contract.rs` が検証）。
//! - レイアウト: 見出しの下に `separator` 区切りで項目を縦に並べる。各項目は「名前（`code`）・型バッジ・必須バッジ」の行と説明文で、
//!   列挙型は許可値をバッジで並べる。名前の横に項目へのアンカーリンク（[`link::root`]）を置く。
//! - 単一インスタンス: 集約元の差分（R0194 のアンカー・型バッジ、R0195 の必須・許可値バッジ）は各項目へ統合できるため、id と検索インデックスが
//!   倍になる併記は避けた（対応は `site/blocks/api-reference-param-list.md` の「集約元との差分メモ」節）。
//! - フック: `heading`/`badge`/`text`/`link::root`/`code`/`separator` は `drop_class_attr` で `class` を捨てるため、`data-blocks-api-reference-param-list-*` で渡す。
//! - REQ-1: ノード木 API とパート関数のみで組み、`raw_html()` や HTML 文字列の直接組み立ては使わない。`<form>`・送信・取得なし。
//!   パラメータ名・型・説明・許可値は独自の架空で、実在 API・実企業名・実クレデンシャル・PII を含まない。
//!
//! # `id` を意図的に出力する理由
//!
//! 各項目の名前見出しへ `blocks-api-reference-param-list-<name>` 形の `'static` 定数 id を付け、同項目のアンカー `href` から参照する（`id` は `drop_class_attr` の除去対象外）。`linkcheck.rs` の `#fragment` 検証が整合性を固定する。
//!
//! # アンカーの可視化方法
//!
//! [`LAYOUT_CSS`] は既定で `opacity: 0` とし、項目の `:hover`・`:focus-within`、アンカーの `:focus-visible` で `opacity: 1` に戻す。キーボード・スクリーンリーダーの到達性のため `visibility`/`display: none` は使わない。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use fandhe_frontend_core::{div, text, Node};
use fandhe_frontend_pre_styled_ui::badge::{self, BadgeProps, BadgeVariant};
use fandhe_frontend_pre_styled_ui::code::{self, CodeProps};
use fandhe_frontend_pre_styled_ui::heading::{heading, HeadingLevel, HeadingProps, HeadingSize};
use fandhe_frontend_pre_styled_ui::link::{self, LinkProps};
use fandhe_frontend_pre_styled_ui::recipe::ColorPalette;
use fandhe_frontend_pre_styled_ui::separator::{separator, SeparatorProps};
use fandhe_frontend_pre_styled_ui::text::{self as styled_text, TextProps, TextSize, TextVariant};

/// 架空のクエリパラメータ 1 件（名前・id・href・型・必須か・説明・許可値）。
/// `id`/`href` はアンカーリンクと見出しの対応表の唯一の情報源。
struct Param {
    name: &'static str,
    id: &'static str,
    href: &'static str,
    ty: &'static str,
    required: bool,
    description: &'static str,
    allowed: &'static [&'static str],
}

/// 架空のクエリパラメータ一覧（実在サービスの API 名は含まない）。
const PARAMS: [Param; 4] = [
    Param {
        name: "project_id",
        id: "blocks-api-reference-param-list-project-id",
        href: "#blocks-api-reference-param-list-project-id",
        ty: "string",
        required: true,
        description: "対象プロジェクトの識別子。",
        allowed: &[],
    },
    Param {
        name: "status",
        id: "blocks-api-reference-param-list-status",
        href: "#blocks-api-reference-param-list-status",
        ty: "enum",
        required: true,
        description: "取得対象の状態。",
        allowed: &["active", "archived"],
    },
    Param {
        name: "sort",
        id: "blocks-api-reference-param-list-sort",
        href: "#blocks-api-reference-param-list-sort",
        ty: "enum",
        required: false,
        description: "並び順の基準。",
        allowed: &["created", "updated", "name"],
    },
    Param {
        name: "limit",
        id: "blocks-api-reference-param-list-limit",
        href: "#blocks-api-reference-param-list-limit",
        ty: "integer",
        required: false,
        description: "1 ページあたりの最大件数。",
        allowed: &[],
    },
];

/// 許可値バッジの並び（列挙型の項目のみ出力する）。
fn allowed_values_row(allowed: &[&'static str]) -> Option<Node> {
    if allowed.is_empty() {
        return None;
    }
    let mut children: Vec<Node> = vec![styled_text::text(
        &TextProps {
            variant: TextVariant::Muted,
            size: TextSize::Sm,
            ..TextProps::default()
        },
        vec![],
        vec![text("許可値:")],
    )];
    children.extend(allowed.iter().map(|value| {
        badge::badge(
            &BadgeProps {
                variant: BadgeVariant::Surface,
                ..BadgeProps::default()
            },
            vec![],
            vec![text(*value)],
        )
    }));
    Some(div(
        vec![("data-blocks-api-reference-param-list-values", "")],
        children,
    ))
}

/// パラメータ 1 件分（名前・バッジ行 + 説明 + 任意の許可値行）。
fn param_item(param: &Param) -> Node {
    // `aria-label` に `param.name` を含める。全項目で固定文言にすると
    // スクリーンリーダーのリンク一覧上でどのパラメータへのリンクか
    // 区別できないため（イシュー #3101 レビュー指摘）。
    let anchor_label = format!("{} 項目へのリンク", param.name);
    let mut meta_children: Vec<Node> = vec![
        code::code(&CodeProps::default(), vec![], vec![text(param.name)]),
        link::root(
            param.href,
            &LinkProps::default(),
            vec![
                ("aria-label", anchor_label.as_str()),
                ("data-blocks-api-reference-param-list-anchor", ""),
            ],
            vec![text("#")],
        ),
        badge::badge(
            &BadgeProps {
                variant: BadgeVariant::Outline,
                ..BadgeProps::default()
            },
            vec![],
            vec![text(param.ty)],
        ),
    ];
    if param.required {
        meta_children.push(badge::badge(
            &BadgeProps {
                variant: BadgeVariant::Subtle,
                palette: ColorPalette::Danger,
                ..BadgeProps::default()
            },
            vec![],
            vec![text("必須")],
        ));
    }

    let mut children: Vec<Node> = vec![
        heading(
            HeadingLevel::H4,
            &HeadingProps {
                size: HeadingSize::Md,
                ..HeadingProps::default()
            },
            vec![("id", param.id)],
            meta_children,
        ),
        styled_text::text(&TextProps::default(), vec![], vec![text(param.description)]),
    ];
    if let Some(values_row) = allowed_values_row(param.allowed) {
        children.push(values_row);
    }

    div(
        vec![("data-blocks-api-reference-param-list-item", "")],
        children,
    )
}

/// パラメータ一覧（項目の間にだけ `separator` を置く。末尾には置かない）。
fn param_list() -> Node {
    let mut children: Vec<Node> = Vec::new();
    for (index, param) in PARAMS.iter().enumerate() {
        if index > 0 {
            children.push(separator(&SeparatorProps::default(), vec![]));
        }
        children.push(param_item(param));
    }
    div(
        vec![("data-blocks-api-reference-param-list-list", "")],
        children,
    )
}

/// `api-reference-param-list` の Demo 本体。呼び出しごとに同一の `Node` を
/// 返す純関数。
pub fn demo() -> Node {
    div(
        vec![("data-blocks-api-reference-param-list-layout", "")],
        vec![
            heading(
                HeadingLevel::H3,
                &HeadingProps {
                    size: HeadingSize::Xl2,
                    ..HeadingProps::default()
                },
                vec![],
                vec![text("クエリパラメータ")],
            ),
            styled_text::text(
                &TextProps {
                    variant: TextVariant::Muted,
                    ..TextProps::default()
                },
                vec![],
                vec![text("一覧取得エンドポイントで指定できる条件です。")],
            ),
            param_list(),
        ],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/api-reference-param-list/",
    title: "api-reference-param-list",
    category: BlockCategory::ApiReference,
    rust_source: "crates/docs-site/src/blocks/docs/api_reference/api_reference_param_list.rs",
    demo_class: "blocks-api-reference-param-list",
    parts: &[
        Part {
            label: "Heading",
            path: "/themes/heading/",
        },
        Part {
            label: "Badge",
            path: "/themes/badge/",
        },
        Part {
            label: "Text",
            path: "/themes/text/",
        },
        Part {
            label: "Link",
            path: "/themes/link/",
        },
        Part {
            label: "Code",
            path: "/themes/code/",
        },
        Part {
            label: "Separator",
            path: "/themes/separator/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `api_reference_param_list` 固有のレイアウト規則
/// （`crate::blocks` モジュール doc「CSS の置き場」節）。
///
/// セレクタは `[data-blocks-api-reference-param-list-*]` のみを用い、値は
/// `--fandhe-*` トークンのみを使う。アンカーの可視化は `opacity`（既定
/// `0`、hover/focus-within/focus-visible で `1`）のみで行い、
/// `visibility`/`display: none` は使わない（モジュール doc「アンカーの
/// 可視化方法」節）。transition は付けず `prefers-reduced-motion` 対応は
/// 不要。
const LAYOUT_CSS: &str = "\
[data-blocks-api-reference-param-list-layout] {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-4);\n}\n\
[data-blocks-api-reference-param-list-list] {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-4);\n}\n\
[data-blocks-api-reference-param-list-item] {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-2);\n}\n\
[data-blocks-api-reference-param-list-item] h4 {\n  display: flex;\n  flex-wrap: wrap;\n  align-items: center;\n  gap: var(--fandhe-space-2);\n  margin: 0;\n  font-size: inherit;\n  font-weight: inherit;\n}\n\
[data-blocks-api-reference-param-list-values] {\n  display: flex;\n  flex-wrap: wrap;\n  align-items: center;\n  gap: var(--fandhe-space-2);\n}\n\
[data-blocks-api-reference-param-list-anchor] {\n  opacity: 0;\n}\n\
[data-blocks-api-reference-param-list-item]:hover [data-blocks-api-reference-param-list-anchor] {\n  opacity: 1;\n}\n\
[data-blocks-api-reference-param-list-item]:focus-within [data-blocks-api-reference-param-list-anchor] {\n  opacity: 1;\n}\n\
[data-blocks-api-reference-param-list-anchor]:focus-visible {\n  opacity: 1;\n}\n";

#[cfg(test)]
mod tests {
    use super::{demo, LAYOUT_CSS, PARAMS};
    use fandhe_frontend_core::render;

    /// Demo が期待する 6 種の部品を含むことの単体回帰（`blocks_contract.rs`
    /// の横断検査と重複し過ぎない範囲での個別固定）。
    #[test]
    fn demo_composes_expected_parts() {
        let html = render(&demo());
        for scope in [
            "data-scope=\"heading\"",
            "data-scope=\"badge\"",
            "data-scope=\"text\"",
            "data-scope=\"link\"",
            "data-scope=\"code\"",
            "data-scope=\"separator\"",
        ] {
            assert!(html.contains(scope), "demo output should contain {scope}");
        }
        assert!(!html.contains("<form"));
        assert!(!html.contains("href=\"#\""));
        assert!(!html.contains("src=\"data:"));
    }

    /// アンカーリンクの `href` fragment がすべて対応する `id` と対になり、
    /// 項目ごとに一意であること（モジュール doc「`id` を意図的に出力する
    /// 理由」節）。
    #[test]
    fn every_anchor_link_has_exactly_one_matching_heading_id() {
        let html = render(&demo());
        for param in &PARAMS {
            let frag = param.href.trim_start_matches('#');
            assert_eq!(param.id, frag, "PARAMS id/href pair should match");
            let needle = format!("id=\"{}\"", param.id);
            let count = html.matches(&needle).count();
            assert_eq!(
                count, 1,
                "expected exactly one id=\"{}\" in demo output, found {count}",
                param.id
            );
        }
    }

    /// アンカーの件数・`aria-label` の件数がいずれも項目数と一致し、かつ
    /// `aria-label` が `param.name` を含む項目ごとに異なる文言である
    /// こと（固定文言だとスクリーン
    /// リーダーのリンク一覧上でどのパラメータへのリンクか区別できない）。
    #[test]
    fn anchor_and_aria_label_count_matches_param_count() {
        let html = render(&demo());
        assert_eq!(
            html.matches("data-blocks-api-reference-param-list-anchor")
                .count(),
            PARAMS.len(),
            "html={html}"
        );
        for param in &PARAMS {
            let needle = format!("aria-label=\"{} 項目へのリンク\"", param.name);
            assert_eq!(
                html.matches(&needle).count(),
                1,
                "expected exactly one {needle} in demo output, found html={html}"
            );
        }
    }

    /// 必須バッジ 2 件・許可値バッジ 5 件（2 + 3）・separator 3 件
    /// （項目数 − 1）を固定する。
    #[test]
    fn badge_and_separator_counts_match_fixture_data() {
        let html = render(&demo());
        assert_eq!(html.matches("必須").count(), 2, "html={html}");
        let allowed_badge_count = PARAMS.iter().map(|p| p.allowed.len()).sum::<usize>();
        assert_eq!(allowed_badge_count, 5);
        assert_eq!(
            html.matches("data-scope=\"separator\"").count(),
            PARAMS.len() - 1,
            "html={html}"
        );
    }

    /// [`LAYOUT_CSS`] がアンカーの可視化条件（`opacity: 0`・`:hover`・
    /// `:focus-within`・`:focus-visible`）を持ち、`display: none` を
    /// 持たないこと（モジュール doc「アンカーの可視化方法」節）。
    #[test]
    fn layout_css_uses_opacity_for_anchor_visibility() {
        assert!(LAYOUT_CSS.contains("opacity: 0;"));
        assert!(LAYOUT_CSS.contains(":hover"));
        assert!(LAYOUT_CSS.contains(":focus-within"));
        assert!(LAYOUT_CSS.contains(":focus-visible"));
        assert!(!LAYOUT_CSS.contains("display: none"));
    }
}
