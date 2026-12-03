//! `action-panel-with-well` block。タイトルの下に外側カードより一段濃い面色の内側枠
//! （well）を置き、支払手段の概要（カード種別アイコン・番号末尾・有効期限）と右端の編集
//! ボタンを並べるアクションパネルの合成例。部品は `card` / `heading` / `text` / `icon` /
//! `button` の 5 部品のみ（[`BLOCK`] の `parts` に一致させる契約）。
//!
//! well は新規部品ではなく、`card::root(CardVariant::Outline)` の `body` に
//! `card::root(CardVariant::Subtle)` を入れ子にして表す。外側 Outline の背景
//! `--fandhe-color-bg` と内側 Subtle の `--fandhe-color-bg-subtle` の差が「一段濃い面色」で、
//! トークン体系に panel 段が無いため Subtle で近似する（`crates/pre-styled-ui/src/card.rs`）。
//!
//! `text::text` は `drop_class_attr` で `class` を除去する（`page_heading_avatar.rs` の
//! メタ行と同じ制約）。そのためレイアウト用の CSS フックは `card::body` の `class`
//! （`blocks-action-panel-with-well-row`）と、well・編集ボタンの
//! `data-blocks-action-panel-with-well-*` 属性で持たせ、`text::text` へは `class` を渡さない。
//!
//! 狭幅では [`LAYOUT_CSS`] の `flex-wrap: wrap` で編集ボタンが下段へ回るだけで、
//! `display: none` では隠さない。カード種別アイコンは自作の単純図形（角丸長方形 + 帯線）で、
//! 実在ブランドのロゴ・名称は使わない。装飾用途のため `IconProps::default()` のままとし、
//! 隣接する概要テキストがアクセシブルネームを担う。「末尾 0187」「有効期限 2028/07」は架空値。
//! `<form>` を出力せず、編集ボタンは既定 `type="button"` のまま送信先を持たない。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use fandhe_frontend_core::{div, el, text, Node};
use fandhe_frontend_pre_styled_ui::button::{self, ButtonProps, ButtonVariant};
use fandhe_frontend_pre_styled_ui::card::{self, CardProps, CardVariant};
use fandhe_frontend_pre_styled_ui::heading::{self, HeadingLevel, HeadingProps, HeadingSize};
use fandhe_frontend_pre_styled_ui::icon::{icon, IconProps};
use fandhe_frontend_pre_styled_ui::recipe::Size;
use fandhe_frontend_pre_styled_ui::text::{
    self as styled_text, TextProps, TextSize, TextVariant, TextWeight,
};

/// カード種別アイコン（角丸長方形 + 帯線 1 本のカードシルエット、自作の
/// 単純図形）。装飾用途のため `IconProps::default()`（`label: None`）の
/// まま用いる。
fn card_icon() -> Node {
    icon(
        &IconProps::default(),
        vec![],
        vec![el(
            "path",
            vec![
                ("d", "M3 6h18v12H3z M3 10h18"),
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

/// 支払手段の概要（カード種別・番号末尾を 1 行、有効期限を 1 行）。
fn summary() -> Node {
    div(
        vec![("class", "blocks-action-panel-with-well-summary")],
        vec![
            styled_text::text(
                &TextProps {
                    weight: TextWeight::Medium,
                    ..TextProps::default()
                },
                vec![],
                vec![text("クレジットカード 末尾 0187")],
            ),
            styled_text::text(
                &TextProps {
                    size: TextSize::Sm,
                    variant: TextVariant::Muted,
                    ..TextProps::default()
                },
                vec![],
                vec![text("有効期限 2028/07")],
            ),
        ],
    )
}

/// 右端の編集ボタン。
fn edit_button() -> Node {
    button::button(
        &ButtonProps {
            variant: ButtonVariant::Outline,
            size: Size::Sm,
            ..ButtonProps::default()
        },
        vec![("data-blocks-action-panel-with-well-button", "")],
        vec![text("編集")],
    )
}

/// 内側 well（`CardVariant::Subtle` の入れ子）。カード種別アイコン・
/// 概要・編集ボタンを 1 行に並べる。
fn well() -> Node {
    card::root(
        CardProps {
            variant: CardVariant::Subtle,
            size: Size::Sm,
        },
        vec![("data-blocks-action-panel-with-well-well", "")],
        vec![card::body(
            vec![("class", "blocks-action-panel-with-well-row")],
            vec![card_icon(), summary(), edit_button()],
        )],
    )
}

/// `action-panel-with-well` の Demo 本体。呼び出しごとに同一の `Node` を
/// 返す純関数。外側 `Outline` カードのタイトル下に [`well`] を置く。
#[must_use]
pub fn demo() -> Node {
    card::root(
        CardProps::from(CardVariant::Outline),
        vec![("data-blocks-action-panel-with-well-panel", "")],
        vec![
            card::header(
                vec![],
                vec![heading::heading(
                    HeadingLevel::H2,
                    &HeadingProps {
                        size: HeadingSize::Md,
                        ..HeadingProps::default()
                    },
                    vec![],
                    vec![text("支払方法")],
                )],
            ),
            card::body(vec![], vec![well()]),
        ],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの
/// `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/action-panel-with-well/",
    title: "action-panel-with-well",
    category: BlockCategory::ActionPanel,
    rust_source: "crates/docs-site/src/blocks/application/action_panel/action_panel_with_well.rs",
    demo_class: "blocks-action-panel-with-well",
    parts: &[
        Part {
            label: "Card",
            path: "/themes/card/",
        },
        Part {
            label: "Heading",
            path: "/themes/heading/",
        },
        Part {
            label: "Text",
            path: "/themes/text/",
        },
        Part {
            label: "Icon",
            path: "/themes/icon/",
        },
        Part {
            label: "Button",
            path: "/themes/button/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `action_panel_with_well` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節と同型）。狭幅では `flex-wrap` で
/// 折り返すのみで、編集ボタンを非表示にはしない（モジュール doc 参照）。
///
/// `.blocks-action-panel-with-well-row` は `card::body`（well 内側カードの
/// body）に付与するクラスだが、`card` recipe の `[data-scope="card"]
/// [data-part="body"]` セレクタが `flex-direction: column` を
/// 詳細度（0,2,0）で先に固定しているため、クラス単体（詳細度 0,1,0）の
/// `flex-direction: row` 指定は打ち消される。本セレクタは同じ属性 2 つ
/// （`data-scope`/`data-part`）にクラスを重ねて詳細度 (0,3,0) にし、確実に
/// row を上書きする。
const LAYOUT_CSS: &str = "\
[data-blocks-action-panel-with-well-panel] {\n  max-inline-size: 40rem;\n}\n\
[data-scope=\"card\"][data-part=\"body\"].blocks-action-panel-with-well-row {\n  display: flex;\n  flex-direction: row;\n  flex-wrap: wrap;\n  align-items: center;\n  gap: var(--fandhe-space-3);\n}\n\
.blocks-action-panel-with-well-summary {\n  display: flex;\n  flex: 1 1 12rem;\n  flex-direction: column;\n  gap: var(--fandhe-space-1);\n  min-width: 0;\n}\n\
[data-blocks-action-panel-with-well-well] [data-scope=\"icon\"] {\n  flex-shrink: 0;\n}\n\
[data-blocks-action-panel-with-well-well] [data-scope=\"button\"] {\n  margin-inline-start: auto;\n}\n";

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
            "data-scope=\"heading\"",
            "data-scope=\"text\"",
            "data-scope=\"icon\"",
            "data-scope=\"button\"",
        ] {
            assert!(html.contains(scope), "demo should contain {scope}");
        }
    }

    #[test]
    fn outer_and_inner_card_variants_both_present() {
        let html = demo_html();
        assert!(html.contains("fd-card--variant-outline"));
        assert!(html.contains("fd-card--variant-subtle"));
    }

    #[test]
    fn no_form_semantics_or_dead_links() {
        let html = demo_html();
        assert!(!html.contains("<form"));
        assert!(!html.contains("href=\"#\""));
        assert!(!html.contains("src=\"data:"));
    }

    #[test]
    fn all_buttons_are_type_button() {
        let html = demo_html();
        let count_open = html.matches("<button").count();
        let count_typed = html.matches("type=\"button\"").count();
        assert!(count_open > 0);
        assert!(count_typed >= count_open, "html={html}");
    }

    #[test]
    fn layout_css_is_safe_and_reflows_without_hiding() {
        assert!(!LAYOUT_CSS.contains('<'));
        assert!(LAYOUT_CSS.contains("flex-wrap: wrap;"));
        // 狭幅でも編集ボタンへ到達できることの回帰ガード（`page_heading_avatar.rs`
        // と同型の意図的判断）。
        assert!(!LAYOUT_CSS.contains("display: none"));
    }

    #[test]
    fn row_selector_outranks_card_body_column_specificity() {
        // 回帰ガード: `card::body` の
        // `[data-scope="card"][data-part="body"]`（詳細度 0,2,0）に
        // `flex-direction: column` が先に固定されているため、行レイアウト
        // 側のセレクタは同じ 2 属性 + クラスの詳細度 (0,3,0) で
        // `flex-direction: row` を持たなければ打ち消される。
        assert!(LAYOUT_CSS.contains(
            "[data-scope=\"card\"][data-part=\"body\"].blocks-action-panel-with-well-row {\n  display: flex;\n  flex-direction: row;"
        ));
    }

    #[test]
    fn summary_class_is_not_stripped() {
        // `div` は core のノード木 API を直接使うため `drop_class_attr` の
        // 対象外である回帰ガード。
        let html = demo_html();
        assert!(html.contains("class=\"blocks-action-panel-with-well-summary\""));
    }

    #[test]
    fn demo_is_deterministic() {
        assert_eq!(demo_html(), demo_html());
    }

    #[test]
    fn no_real_brand_names_or_full_card_numbers() {
        let html = demo_html();
        assert!(!html.to_ascii_lowercase().contains("visa"));
        assert!(!html.to_ascii_lowercase().contains("mastercard"));
        assert!(html.contains("末尾 0187"));
    }
}
