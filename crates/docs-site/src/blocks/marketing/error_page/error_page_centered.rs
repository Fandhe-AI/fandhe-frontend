//! `error-page-centered` block（対応表 ID R1103 を主参照とし、R0581 を
//! 集約元とする合成例。中央寄せの 404 ページ）。取得手段・ファイル名・
//! 内部コンポーネント識別子は記載しない（`docs/design/motion-reference-
//! adoption-policy.md` §9 と同じライセンス上の転記制限）。
//!
//! # 使用部品
//!
//! `empty-state` / `heading` / `text` / `link` の 4 部品（[`BLOCK`] の `parts` に一致させる契約、
//! `crates/docs-site/tests/blocks_nav.rs`/`blocks_contract.rs` が検証する）。[`fandhe_frontend_pre_styled_ui::empty_state`] は
//! 本部品を最初に消費する block である。`button` は使わず `link` へ一本化している
//! （次項「死んだ操作要素にしない」節参照）。
//!
//! # 構成（indicator を持たない理由）
//!
//! `empty_state::root` の直下に `content`（コード表示・見出し・説明・`actions`）のみを置き、
//! `indicator`（アイコン等の大型装飾グリフ）は使わない。要件（イシュー本文）が求める構成は
//! 「エラーコードの小ラベル → 大見出し → 説明文」で、`indicator` に相当する装飾要素を持たないため。
//!
//! # 集約元の差分（R1103 と R0581）
//!
//! R1103（主参照）は小ラベル・見出し・説明に、主アクション（ボタン）+ 矢印付きのサポートリンクの
//! 2 アクションを並べる。R0581（集約元）は同じ構成に CTA ボタン 1 個だけの最小形で、R1103 から
//! サポートリンクを除いた部分集合にあたる。差分の詳細は原稿（`site/blocks/error-page-centered.md`）の
//! 「原案差分メモ」に記載する。
//!
//! # 死んだ操作要素にしない
//!
//! 「ホームへ戻る」を [`fandhe_frontend_pre_styled_ui::button`] の `href` を持たない
//! `<button type="button">` にすると、押しても何も起きない dead control になり 404 ページの主導線として
//! 操作契約に反する。`button` は `href` を受け取れないため別部品への差し替えが必須で、
//! [`link::root`] を使う（`blog_split_header_grid.rs` の「すべての記事を見る」と同型）。
//!
//! # 「ホームへ戻る」の遷移先
//!
//! 遷移先をリポジトリのトップページ（GitHub URL）にすると、表示文言「Back to home」に対しサイトを離れて
//! 文言と動作が食い違うため、`error_page_background_image.rs` と同じ方式（docs サイトのホームへ戻る
//! 相対パス `"../../"`。本 block のページ `/blocks/error-page-centered/` から見た `/` への相対参照）にする。
//!
//! サポートへの導線（[`link::root`]）も、表示文言「Contact support」に対し遷移先がリポジトリのトップページ
//! （サポート窓口ではない）だと食い違う。実在するサポート窓口 URL は作り込めない（架空 URL の捏造は
//! 行わない）ため、遷移先は GitHub の Issues ページ（[`ISSUES`]。実際に「サポートを求める」導線として
//! 機能する）とし、文言は「Contact support」のまま維持する（遷移先が文言の意味を裏切らない）。
//!
//! # `id` を出力しない
//!
//! 他の block（`careers_card_grid` 等）と同じく、宙に浮いた ARIA 参照・id 重複を構造的に避けるため
//! `id` 属性は一切出力しない。
//!
//! # `<form>` を持たない・送信処理を行わない
//!
//! `crate::blocks` モジュール doc「`<form>` を使わない」節・「セキュリティ不変条件」節に従う。
//! ホームへ戻る導線は `link::root` + `"../../"`、サポートへの導線は `link::root` + 固定 URL
//! （[`ISSUES`]。`careers_card_grid` 等と同型の判断）で表し、フォーム送信・XHR は一切行わない。
//! 文言はすべて架空のダミーで、実企業名・実クレデンシャル・PII を含まない。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
const ISSUES: &str = "https://github.com/Fandhe-AI/fandhe-frontend/issues";

use fandhe_frontend_core::{div, span, text, Node};
use fandhe_frontend_pre_styled_ui::empty_state::{self, EmptyStateProps};
use fandhe_frontend_pre_styled_ui::heading::{heading, HeadingLevel, HeadingProps, HeadingSize};
use fandhe_frontend_pre_styled_ui::link::{self, LinkProps, LinkVariant};
use fandhe_frontend_pre_styled_ui::text::{
    self as styled_text, TextProps, TextVariant, TextWeight,
};

/// `error-page-centered` の Demo 本体（エラーコードの小ラベル → 大見出し →
/// 説明文 → ホームへ戻るリンク + サポートへのリンクの 2 アクション）。
/// 呼び出しごとに同一の `Node` を返す純関数。
pub fn demo() -> Node {
    let actions = empty_state::actions(
        vec![("class", "blocks-error-page-centered-actions")],
        vec![
            link::root(
                "../../",
                &LinkProps::default(),
                vec![("data-blocks-error-page-centered-home", "")],
                vec![text("Back to home")],
            ),
            link::root(
                ISSUES,
                &LinkProps {
                    variant: LinkVariant::Underline,
                    ..LinkProps::default()
                },
                vec![("data-blocks-error-page-centered-support", "")],
                vec![
                    text("Contact support"),
                    span(vec![("aria-hidden", "true")], vec![text(" →")]),
                ],
            ),
        ],
    );

    let content = empty_state::content(
        vec![("class", "blocks-error-page-centered-content")],
        vec![
            styled_text::text(
                &TextProps {
                    weight: TextWeight::Semibold,
                    ..TextProps::default()
                },
                vec![("data-blocks-error-page-centered-code", "")],
                vec![text("404")],
            ),
            empty_state::title(
                vec![],
                vec![heading(
                    HeadingLevel::H3,
                    &HeadingProps {
                        size: HeadingSize::Xl3,
                        ..HeadingProps::default()
                    },
                    vec![("data-blocks-error-page-centered-title", "")],
                    vec![text("We couldn't find that page")],
                )],
            ),
            empty_state::description(
                vec![],
                vec![styled_text::text(
                    &TextProps {
                        variant: TextVariant::Muted,
                        ..TextProps::default()
                    },
                    vec![("data-blocks-error-page-centered-description", "")],
                    vec![text(
                        "The page you're looking for may have been moved or no longer exists.",
                    )],
                )],
            ),
            actions,
        ],
    );

    div(
        vec![("class", "blocks-error-page-centered-root")],
        vec![empty_state::root(
            &EmptyStateProps::default(),
            vec![("data-blocks-error-page-centered-message", "")],
            vec![content],
        )],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/error-page-centered/",
    title: "error-page-centered",
    category: BlockCategory::ErrorPage,
    rust_source: "crates/docs-site/src/blocks/marketing/error_page/error_page_centered.rs",
    demo_class: "blocks-error-page-centered",
    parts: &[
        Part {
            label: "Empty State",
            path: "/themes/empty-state/",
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
            label: "Link",
            path: "/themes/link/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `error_page_centered` 固有のレイアウト規則（`crate::blocks` モジュール
/// doc「CSS の置き場」節。本ファイル内 private 定数として
/// `super::stylesheet` 経由の `push_css` で連結される）。
///
/// セレクタは `.blocks-error-page-centered-*` と
/// `[data-blocks-error-page-centered-*]` のみを用い、他 block や部品の
/// 素のセレクタへ影響させない（`careers_card_grid` と同じ名前空間分離）。
/// `.blocks-error-page-centered-actions` の `flex-wrap: wrap` が「狭い幅
/// でも中央寄せを保ち、アクション列は折り返す」という要件（イシュー本文）
/// を満たす。
///
/// `actions` セレクタは `[data-scope="empty-state"][data-part="actions"]`
/// （2 属性、詳細度 (0,2,0)）と組み合わせて `[data-scope=\"empty-state\"]
/// [data-part=\"actions\"].blocks-error-page-centered-actions`
/// （詳細度 (0,3,0)）にする。単独の
/// `.blocks-error-page-centered-actions`（詳細度 (0,1,0)）のままだと
/// `empty_state::actions` recipe の `gap`（`var(--fandhe-space-2)`）に
/// 詳細度で負け、意図した広い間隔が適用されない
/// （`contact_form_testimonial.rs`/`feature_split_image.rs` 等の
/// `[data-scope=...][data-part=...].blocks-*` パターンと同型の判断）。
const LAYOUT_CSS: &str = "\
.blocks-error-page-centered-root {\n  display: grid;\n  place-items: center;\n  min-height: 22rem;\n  padding: var(--fandhe-space-16) var(--fandhe-space-6);\n  text-align: center;\n}\n\
[data-blocks-error-page-centered-message] {\n  max-width: 36rem;\n  width: 100%;\n}\n\
.blocks-error-page-centered-content {\n  align-items: center;\n}\n\
[data-blocks-error-page-centered-code] {\n  color: var(--fandhe-color-accent);\n  text-transform: uppercase;\n  letter-spacing: 0.05em;\n}\n\
[data-blocks-error-page-centered-description] {\n  color: var(--fandhe-color-fg-muted);\n}\n\
[data-scope=\"empty-state\"][data-part=\"actions\"].blocks-error-page-centered-actions {\n  display: flex;\n  flex-wrap: wrap;\n  justify-content: center;\n  align-items: center;\n  gap: var(--fandhe-space-4);\n}\n";

#[cfg(test)]
mod tests {
    use super::{demo, ISSUES, LAYOUT_CSS};
    use fandhe_frontend_core::render;

    /// Demo が期待するフック・文言・非対話制約を満たしていることの単体
    /// 回帰（`crates/docs-site/tests/blocks_contract.rs` の横断検査と重複
    /// し過ぎない範囲での個別固定）。ホームへ戻る導線・サポートへの導線ともに
    /// 実際に遷移するリンクであり `<button>` は出力しないことを固定する。
    #[test]
    fn demo_renders_expected_markup_and_avoids_disallowed_patterns() {
        let html = render(&demo());
        for hook in [
            "data-blocks-error-page-centered-message",
            "data-blocks-error-page-centered-code",
            "data-blocks-error-page-centered-title",
            "data-blocks-error-page-centered-description",
            "data-blocks-error-page-centered-home",
            "data-blocks-error-page-centered-support",
        ] {
            assert!(html.contains(hook), "demo output should contain {hook}");
        }
        assert!(html.contains("404"));
        assert!(html.contains("href=\"../../\""));
        assert!(html.contains(&format!("href=\"{ISSUES}\"")));
        for absent in [
            "<form",
            "href=\"#\"",
            "src=\"data:",
            "<script",
            "id=\"",
            "<button",
        ] {
            assert!(
                !html.contains(absent),
                "demo output should not contain {absent}"
            );
        }
    }

    /// [`LAYOUT_CSS`] が全セレクタを宣言し、トークン参照のみでリテラル色
    /// を持ち込まないこと。
    #[test]
    fn layout_css_declares_all_selectors_and_uses_tokens_not_literals() {
        for selector in [
            ".blocks-error-page-centered-root",
            "[data-blocks-error-page-centered-message]",
            ".blocks-error-page-centered-content",
            "[data-blocks-error-page-centered-code]",
            "[data-blocks-error-page-centered-description]",
            "[data-scope=\"empty-state\"][data-part=\"actions\"].blocks-error-page-centered-actions",
        ] {
            assert!(
                LAYOUT_CSS.contains(selector),
                "LAYOUT_CSS should declare a rule for {selector}"
            );
        }
        assert!(LAYOUT_CSS.contains("flex-wrap: wrap"));
        assert!(!LAYOUT_CSS.contains('#'));
        assert!(!LAYOUT_CSS.contains("white"));
    }

    /// [`LAYOUT_CSS`] の `actions` セレクタが `[data-scope="empty-state"]
    /// [data-part="actions"]`（詳細度 (0,2,0)）を含む複合セレクタになって
    /// おり、単独クラス（(0,1,0)）へ後退していないことを固定する
    /// （詳細度の後退は recipe 側の `gap` に負けるリグレッションになるため）。
    #[test]
    fn actions_selector_outranks_empty_state_recipe_specificity() {
        assert!(LAYOUT_CSS.contains(
            "[data-scope=\"empty-state\"][data-part=\"actions\"].blocks-error-page-centered-actions {"
        ));
        assert!(!LAYOUT_CSS.contains("\n.blocks-error-page-centered-actions {"));
    }
}
