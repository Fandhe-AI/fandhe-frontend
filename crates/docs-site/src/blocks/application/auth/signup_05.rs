//! `signup-05` block（イシュー #2095）。shadcn/ui Blocks の `signup-05`（ソーシャルプロバイダ付きサインアップフォーム）に相当する合成例。
//!
//! - 使用部品: `field`（`group`/`root`/`label`/`separator`）+ `input` / `button` / `heading` / `icon` の 5 部品（[`BLOCK`] の `parts` に一致させる契約）。
//! - Issue 見立てからの差し替え（shadcn 実物に合わせる）: 実物に Card は無く入力欄は Email 1 個のみのため `card` は使わず外枠は素の `div`、
//!   区切りは `FieldSeparator`、リンクは `<a href="#">` の死リンクのため `separator`/`link` も使わない。
//! - ブランド見出しは `heading::heading`（H3）: shadcn 実物は `<h1>` だが Demo 内の `h1` はページ本体の H1 と重複する。`heading` は
//!   `data-scope="heading"` を持つため `with_heading_anchors` の TOC 収集対象外（`login_01`/`dashboard_01` の card `title`〔h3〕と同じ機構）。
//! - ロゴは非リンクの `div` + `icon`: 死リンク不使用方針（`crate::blocks` モジュール doc「`<form>` を使わない」節と同型）のため `<a href="#">` を
//!   出さず、`icon::IconProps.label` に `Some("Acme Inc.")` を渡して `role="img"` + `aria-label` で sr-only span 相当のアクセシブルネームを代替する。
//! - Sign in 行 / Terms 行は素の `div` + `ButtonVariant::Link`: `field::helper_text` は `FieldProps` と aria 配線を要求し用途が異なるため、
//!   `login_01` と同じ判断でリンク風ボタン（`href` を持たない）。`<form>` を使わず送信ボタンは既定 `type="button"`。
//! - 「Or」区切りは `separator::group`/`label` ではなく `field::separator`（shadcn `FieldSeparator` の対応物。イシュー #2276）。
//! - CSS フック: `class` が除去される部品は `data-blocks-signup-05-*` 属性、`field::group`/`field::separator` と素の `div` は class セレクタ。
//!
//! # Apple/Google ロゴ + ラベル
//!
//! 実企業名・商標ロゴは持ち込まない方針（§8）のため、ラベルは「Continue with provider A/B」、アイコンは `sidebar_03`/`sidebar_07` と同型の
//! 自作幾何図形（[`geo_icon`]）。`link` は使わず、遷移先の無いアクションはすべて `ButtonVariant::Link` に統一する。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use fandhe_frontend_core::{div, el, text, Node};
use fandhe_frontend_pre_styled_ui::button::{self, icon_size_for, ButtonProps, ButtonVariant};
use fandhe_frontend_pre_styled_ui::field::{self, FieldOrientation, FieldRootProps};
use fandhe_frontend_pre_styled_ui::heading::{
    heading, HeadingLevel, HeadingProps, HeadingSize, HeadingWeight,
};
use fandhe_frontend_pre_styled_ui::icon::{icon, IconProps};
use fandhe_frontend_pre_styled_ui::input::{self, FieldIds, FieldProps, InputProps};
use fandhe_frontend_pre_styled_ui::Size;

/// 自作の単純な矩形アイコン（著作物を複製しない、`sidebar_03`/`sidebar_07`
/// と同型。モジュール doc「Apple/Google ロゴ + ラベル」節参照）。
fn geo_icon(path_d: &'static str, size: Size) -> Node {
    icon(
        &IconProps {
            size,
            ..IconProps::default()
        },
        vec![],
        vec![el("path", vec![("d", path_d)], vec![])],
    )
}

/// ブランド行（ロゴ枠 + 見出し + Sign in 導線）。
fn brand() -> Node {
    let logo = div(
        vec![("class", "blocks-signup-05-logo")],
        vec![icon(
            &IconProps {
                size: Size::Lg,
                label: Some("Acme Inc."),
                ..IconProps::default()
            },
            vec![],
            vec![el("path", vec![("d", "M4 4h16v16H4z")], vec![])],
        )],
    );
    let title = heading(
        HeadingLevel::H3,
        &HeadingProps {
            size: HeadingSize::Xl,
            weight: HeadingWeight::Bold,
        },
        vec![],
        vec![text("Welcome to Acme Inc.")],
    );
    let signin_row = div(
        vec![("class", "blocks-signup-05-signin-row")],
        vec![
            text("Already have an account? "),
            button::button(
                &ButtonProps {
                    variant: ButtonVariant::Link,
                    ..ButtonProps::default()
                },
                vec![],
                vec![text("Sign in")],
            ),
        ],
    );
    div(
        vec![("class", "blocks-signup-05-brand")],
        vec![logo, title, signin_row],
    )
}

/// `signup-05` の Demo 本体。呼び出しごとに同一の `Node` を返す純関数。
pub fn demo() -> Node {
    let email_field = FieldProps {
        id: "blocks-signup-05-email",
        ids: FieldIds::default(),
        disabled: false,
        invalid: false,
        required: true,
        readonly: false,
        has_helper_text: false,
    };
    let orientation = FieldRootProps {
        orientation: FieldOrientation::Vertical,
    };
    let link_button = ButtonProps {
        variant: ButtonVariant::Link,
        ..ButtonProps::default()
    };
    let provider_icon_size = icon_size_for(Size::Md);

    let field_group = field::group(
        vec![],
        vec![
            brand(),
            field::root(
                &orientation,
                &email_field,
                vec![("data-blocks-signup-05-field", "")],
                vec![
                    field::label(&email_field, vec![], vec![text("Email")]),
                    input::input(
                        &InputProps::default(),
                        &email_field,
                        vec![("type", "email"), ("placeholder", "m@example.com")],
                    ),
                ],
            ),
            button::button(
                &ButtonProps::default(),
                vec![("data-blocks-signup-05-submit", "")],
                vec![text("Create Account")],
            ),
            field::separator(vec![], vec![text("Or")]),
            div(
                vec![("data-blocks-signup-05-providers", "")],
                vec![
                    button::button(
                        &ButtonProps {
                            variant: ButtonVariant::Outline,
                            ..ButtonProps::default()
                        },
                        vec![("data-blocks-signup-05-provider", "")],
                        vec![
                            geo_icon("M12 3l9 8h-3v9H6v-9H3z", provider_icon_size),
                            text("Continue with provider A"),
                        ],
                    ),
                    button::button(
                        &ButtonProps {
                            variant: ButtonVariant::Outline,
                            ..ButtonProps::default()
                        },
                        vec![("data-blocks-signup-05-provider", "")],
                        vec![
                            geo_icon("M4 4h16v16H4z", provider_icon_size),
                            text("Continue with provider B"),
                        ],
                    ),
                ],
            ),
        ],
    );

    let terms = div(
        vec![("class", "blocks-signup-05-terms")],
        vec![
            text("By clicking continue, you agree to our "),
            button::button(&link_button, vec![], vec![text("Terms of Service")]),
            text(" and "),
            button::button(&link_button, vec![], vec![text("Privacy Policy")]),
            text("."),
        ],
    );

    div(
        vec![("data-blocks-signup-05-stack", "")],
        vec![field_group, terms],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/signup-05/",
    title: "signup-05",
    category: BlockCategory::Auth,
    rust_source: "crates/docs-site/src/blocks/application/auth/signup_05.rs",
    demo_class: "blocks-signup-05",
    parts: &[
        Part {
            label: "Field",
            path: "/themes/field/",
        },
        Part {
            label: "Input",
            path: "/themes/input/",
        },
        Part {
            label: "Button",
            path: "/themes/button/",
        },
        Part {
            label: "Heading",
            path: "/themes/heading/",
        },
        Part {
            label: "Icon",
            path: "/themes/icon/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `signup_05` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節。`login_01`/`sidebar_03`/`sidebar_07`/
/// `dashboard_01` と同型で `pub(super)` として `super::stylesheet` から
/// 連結される）。
///
/// `[data-scope="field"][data-part="separator-content"]` の背景色上書きは
/// `crates/pre-styled-ui/src/field.rs` の `separator-content` 既定
/// （`--fandhe-color-bg`）が、本 block を包む `.blocks-demo` 共通枠の
/// 背景（`--fandhe-color-bg-subtle`、`crate::blocks::LAYOUT_CSS`）と
/// 食い違い、「Or」ラベル周囲にコントラストのある箱が出る不整合を
/// block 側のスコープ限定セレクタで是正するもの（`field::separator`
/// 自体の既定色は他クレート・他 block からの利用契約に影響するため
/// 変更しない。block 内で唯一 `field::separator` を使うのは本 block のみ）。
const LAYOUT_CSS: &str = "\
.blocks-signup-05 {\n  display: flex;\n  justify-content: center;\n  align-items: center;\n  min-height: 24rem;\n}\n\
[data-blocks-signup-05-stack] {\n  display: flex;\n  flex-direction: column;\n  gap: 1.5rem;\n  width: 100%;\n  max-width: 24rem;\n  margin: 0 auto;\n}\n\
.blocks-signup-05-brand {\n  display: flex;\n  flex-direction: column;\n  align-items: center;\n  gap: 0.5rem;\n  text-align: center;\n}\n\
.blocks-signup-05-logo {\n  display: flex;\n  align-items: center;\n  justify-content: center;\n  width: 2rem;\n  height: 2rem;\n  border-radius: 0.375rem;\n}\n\
.blocks-signup-05-signin-row {\n  font-size: 0.875rem;\n  text-align: center;\n  color: var(--fandhe-color-fg-muted);\n}\n\
[data-blocks-signup-05-field] {\n  display: flex;\n  flex-direction: column;\n  gap: 0.5rem;\n}\n\
[data-blocks-signup-05-submit] {\n  width: 100%;\n}\n\
.blocks-signup-05 [data-scope=\"field\"][data-part=\"separator-content\"] {\n  background-color: var(--fandhe-color-bg-subtle);\n}\n\
[data-blocks-signup-05-providers] {\n  display: grid;\n  grid-template-columns: repeat(2, 1fr);\n  gap: 1rem;\n}\n\
[data-blocks-signup-05-provider] {\n  width: 100%;\n}\n\
.blocks-signup-05-terms {\n  font-size: 0.75rem;\n  text-align: center;\n  color: var(--fandhe-color-fg-muted);\n  padding: 0 1.5rem;\n}\n\
@media (max-width: 39.99rem) {\n  [data-blocks-signup-05-providers] {\n    grid-template-columns: 1fr;\n  }\n}\n";
