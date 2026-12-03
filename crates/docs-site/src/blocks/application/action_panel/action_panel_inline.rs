//! `action-panel-inline` block。タイトル・説明文の右側に操作（ボタン/トグルスイッチ）を横並び
//! で置く区画。3 インスタンスを静的に併記する（主 R0733・R0734・R0735）。`inline-button`
//! （R0733）、`top-right-button`（R0734。`card` の `data-has-action`/`action` スロットを再利用し
//! 独自 CSS なし）、`inline-switch`（R0735。右側をトグルスイッチへ差し替え）。
//!
//! # 使用部品
//!
//! `card` / `heading` / `text` / `button` / `switch` の 5 部品のみ（[`BLOCK`] の `parts` に一致させる契約）。
//! 行は既定で縦積みで、ルート `.blocks-action-panel-inline-layout` の幅が `40rem` 以上で左右配置。
//! 判定は `container-type: inline-size` + `@container`（breakpoint トークンは条件式で解決できず
//! リテラル直書き）。行セレクタは `card::body`（0,2,0）の `flex-direction: column` を上回る
//! 詳細度 0,3,0 にし、`!important` は使わない。
//!
//! # switch は `disabled: true` の `checked` 初期状態で固定する
//!
//! 無 JS では native checkbox だけが切り替わり `data-state` が更新されず、支援技術の状態と
//! 食い違うため（`pricing_seats_split` の年払い switch と同じ）。styled の `text` は
//! `styled_text` として取り込む。`<form>` を持たない静的な合成例で、文言は独自の架空ダミー。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use fandhe_frontend_core::{div, text, Node};
use fandhe_frontend_pre_styled_ui::button::{self, ButtonProps, ButtonVariant};
use fandhe_frontend_pre_styled_ui::card::{self, CardProps, CardVariant};
use fandhe_frontend_pre_styled_ui::heading::{heading, HeadingLevel, HeadingProps, HeadingSize};
use fandhe_frontend_pre_styled_ui::switch::{self, SwitchProps};
use fandhe_frontend_pre_styled_ui::text::{self as styled_text, TextProps, TextVariant};
use fandhe_frontend_pre_styled_ui::{ColorPalette, Size};

/// 見出し（`<h3>`）。3 インスタンス共通で使う。
fn panel_heading(title: &'static str) -> Node {
    heading(
        HeadingLevel::H3,
        &HeadingProps {
            size: HeadingSize::Lg,
            ..HeadingProps::default()
        },
        vec![],
        vec![text(title)],
    )
}

/// 説明文（ミュート）。3 インスタンス共通で使う。
fn description(body: &'static str) -> Node {
    styled_text::text(
        &TextProps {
            variant: TextVariant::Muted,
            ..TextProps::default()
        },
        vec![],
        vec![text(body)],
    )
}

/// `inline-button`（R0733 代表構成）: 見出し＋説明文の右側にボタン 1 個。
fn panel_inline_button() -> Node {
    card::root(
        CardProps::from(CardVariant::Outline),
        vec![("data-blocks-action-panel-inline-panel", "inline-button")],
        vec![
            card::header(vec![], vec![panel_heading("二要素認証")]),
            card::body(
                vec![("class", "blocks-action-panel-inline-row")],
                vec![
                    description("サインイン時にワンタイムコードの入力を求めます。"),
                    div(
                        vec![("data-blocks-action-panel-inline-action", "")],
                        vec![button::button(
                            &ButtonProps {
                                variant: ButtonVariant::Outline,
                                size: Size::Sm,
                                ..ButtonProps::default()
                            },
                            vec![],
                            vec![text("有効にする")],
                        )],
                    ),
                ],
            ),
        ],
    )
}

/// `top-right-button`（R0734 ボタン右上固定）: card の `data-has-action`/
/// `action` スロットをそのまま再利用する（本 block 側は独自 CSS を持たない、
/// モジュール doc「使用部品」節参照）。
fn panel_top_right_button() -> Node {
    card::root(
        CardProps::from(CardVariant::Outline),
        vec![("data-blocks-action-panel-inline-panel", "top-right-button")],
        vec![
            card::header(
                vec![("data-has-action", "")],
                vec![
                    panel_heading("請求先メールアドレス"),
                    card::action(
                        vec![],
                        vec![button::button(
                            &ButtonProps {
                                variant: ButtonVariant::Outline,
                                size: Size::Sm,
                                ..ButtonProps::default()
                            },
                            vec![],
                            vec![text("変更する")],
                        )],
                    ),
                ],
            ),
            card::body(
                vec![],
                vec![description("請求書と領収書の送付先を変更します。")],
            ),
        ],
    )
}

/// `inline-switch`（R0735 トグルスイッチ版）: `inline-button` と同じ行構造
/// で、右側をトグルスイッチへ差し替える。
fn panel_inline_switch() -> Node {
    let switch_props = SwitchProps {
        // モジュール doc「switch は `disabled: true` の `checked` 初期状態で
        // 固定する」節参照。native checkbox の操作を実際に抑止し、
        // 操作後の状態不一致（AT が伝える状態と `data-state` 固定表示の
        // 食い違い）を構造的に防ぐ。
        disabled: true,
        ..SwitchProps::default()
    };
    card::root(
        CardProps::from(CardVariant::Outline),
        vec![("data-blocks-action-panel-inline-panel", "inline-switch")],
        vec![
            card::header(vec![], vec![panel_heading("メール通知")]),
            card::body(
                vec![("class", "blocks-action-panel-inline-row")],
                vec![
                    description("週次レポートと重要なお知らせをメールで受け取ります。"),
                    div(
                        vec![("data-blocks-action-panel-inline-action", "")],
                        vec![switch::root(
                            Size::Md,
                            ColorPalette::Accent,
                            true,
                            &switch_props,
                            vec![],
                            vec![
                                switch::label(
                                    true,
                                    &switch_props,
                                    vec![],
                                    vec![text("通知を受け取る")],
                                ),
                                switch::hidden_input(
                                    "blocks-action-panel-inline-notify",
                                    "on",
                                    true,
                                    &switch_props,
                                    vec![],
                                ),
                                switch::control(
                                    true,
                                    &switch_props,
                                    vec![],
                                    vec![switch::thumb(true, &switch_props, vec![], vec![])],
                                ),
                            ],
                        )],
                    ),
                ],
            ),
        ],
    )
}

/// `action-panel-inline` の Demo 本体（3 レイアウトを縦積みで並記する。
/// 呼び出しごとに同一の `Node` を返す純関数）。
pub fn demo() -> Node {
    div(
        vec![("class", "blocks-action-panel-inline-layout")],
        vec![
            panel_inline_button(),
            panel_top_right_button(),
            panel_inline_switch(),
        ],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの
/// `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/action-panel-inline/",
    title: "action-panel-inline",
    category: BlockCategory::ActionPanel,
    rust_source: "crates/docs-site/src/blocks/application/action_panel/action_panel_inline.rs",
    demo_class: "blocks-action-panel-inline",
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
            label: "Button",
            path: "/themes/button/",
        },
        Part {
            label: "Switch",
            path: "/themes/switch/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `action_panel_inline` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節と同型で、本ファイル内 private 定数として
/// `super::stylesheet` 経由の `push_css` で連結される）。
///
/// セレクタは `.blocks-action-panel-inline-*` と
/// `[data-blocks-action-panel-inline-*]` を基本とするが、行セレクタのみ
/// `card::body` の recipe（`[data-scope="card"][data-part="body"]`）より
/// 詳細度を上げるため `[data-scope="card"][data-part="body"].blocks-
/// action-panel-inline-row` を用いる（モジュール doc 参照）。
/// （`top-right-button` は card 自身の recipe に委譲するため対象外）。
///
/// # ルート class を `demo_class` と別名にする理由
///
/// [`Block::demo_class`] は `blocks-action-panel-inline` だが、`demo()`
/// が返すルート `div` の class は `blocks-action-panel-inline-layout`
/// という別名にする（`card_heading_toolbar` 等と同じ）。
const LAYOUT_CSS: &str = "\
.blocks-action-panel-inline-layout {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-8);\n  container-type: inline-size;\n  container-name: blocks-action-panel-inline;\n}\n\
[data-scope=\"card\"][data-part=\"body\"].blocks-action-panel-inline-row {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-4);\n}\n\
[data-blocks-action-panel-inline-action] {\n  display: flex;\n  flex-shrink: 0;\n  align-items: center;\n}\n\
@container blocks-action-panel-inline (min-width: 40rem) {\n  [data-scope=\"card\"][data-part=\"body\"].blocks-action-panel-inline-row {\n    flex-direction: row;\n    justify-content: space-between;\n    align-items: center;\n  }\n}\n";

#[cfg(test)]
mod tests {
    use super::{demo, LAYOUT_CSS};
    use fandhe_frontend_core::render;

    /// Demo が使用部品（card/heading/text/button/switch）の anatomy を
    /// すべて実際に出力していること。
    #[test]
    fn demo_composes_expected_parts() {
        let html = render(&demo());
        for scope in [
            "data-scope=\"card\"",
            "data-scope=\"heading\"",
            "data-scope=\"text\"",
            "data-scope=\"button\"",
            "data-scope=\"switch\"",
        ] {
            assert!(html.contains(scope), "demo output should contain {scope}");
        }
    }

    /// パネルはちょうど 3 件（inline-button / top-right-button /
    /// inline-switch）。
    #[test]
    fn demo_panel_count() {
        let html = render(&demo());
        assert_eq!(
            html.matches("data-blocks-action-panel-inline-panel")
                .count(),
            3
        );
    }

    /// `top-right-button` バリアントが card の `data-has-action`/`action`
    /// スロットを再利用していること（本 block 側で独自 CSS を持たない
    /// 契約、モジュール doc 参照）。
    #[test]
    fn top_right_variant_uses_card_action_slot() {
        let html = render(&demo());
        assert_eq!(html.matches("data-has-action=\"\"").count(), 1);
        assert_eq!(html.matches("data-part=\"action\"").count(), 1);
    }

    /// switch は `checked`・`disabled` の初期状態で固定され、
    /// `role="switch"` を持つ（モジュール doc 参照。操作後の状態不一致を防ぐため
    /// native checkbox の操作自体を抑止する契約を固定する）。
    #[test]
    fn switch_is_checked_initial_state() {
        let html = render(&demo());
        assert_eq!(html.matches("role=\"switch\"").count(), 1);
        assert!(html.contains("checked=\"\""));
        assert!(html.contains("data-state=\"checked\""));
        assert!(html.contains("disabled=\"\""));
    }

    /// `<form>` を出力しない・XSS 回帰の不変条件を固定する
    /// （`crate::blocks` モジュール doc）。
    #[test]
    fn demo_has_no_form_or_unsafe_output() {
        let html = render(&demo());
        for absent in ["<form", "type=\"submit\"", "href=\"#\"", "src=\"data:"] {
            assert!(!html.contains(absent), "demo should never contain {absent}");
        }
    }

    /// [`LAYOUT_CSS`] が想定するブレークポイントを持ち、`<` を含まない
    /// （REQ-1: `</style>` によるスタイル脱出を防ぐ）。
    #[test]
    fn layout_css_declares_breakpoint_and_no_angle_bracket() {
        assert!(!LAYOUT_CSS.contains('<'));
        assert!(LAYOUT_CSS.contains("container-type: inline-size;"));
        assert!(LAYOUT_CSS.contains("@container blocks-action-panel-inline (min-width: 40rem)"));
    }

    /// 行セレクタが `card::body`（`[data-scope="card"][data-part="body"]`、
    /// 詳細度 0,2,0）より詳細度の高いセレクタ（0,3,0）で `@container` 内外の
    /// 両方に出現していること（回帰防止。本モジュール doc 参照）。
    #[test]
    fn row_selector_outranks_card_body_specificity() {
        let selector = "[data-scope=\"card\"][data-part=\"body\"].blocks-action-panel-inline-row";
        assert_eq!(
            LAYOUT_CSS.matches(selector).count(),
            2,
            "row selector should appear once outside and once inside the @container block"
        );
        // 詳細度不足で上書きに失敗していた旧セレクタ（クラスのみ）が
        // 再導入されないこと。
        assert!(!LAYOUT_CSS.contains("\n.blocks-action-panel-inline-row {"));
    }

    /// ルート class（`demo_class` とは別名）が `demo()` の出力へ実際に
    /// 現れること。
    #[test]
    fn layout_root_class_differs_from_demo_class() {
        let html = render(&demo());
        assert!(html.contains("class=\"blocks-action-panel-inline-layout\""));
        assert_ne!(super::BLOCK.demo_class, "blocks-action-panel-inline-layout");
    }
}
