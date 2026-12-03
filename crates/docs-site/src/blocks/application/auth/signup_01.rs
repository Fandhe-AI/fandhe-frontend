//! `signup-01` block（イシュー #2094）。shadcn/ui `signup-01` 相当のカード型サインアップフォームを
//! 合成する。`login-01`（#2092）と同じ規約を継承する。
//!
//! - 使用部品: `card` / `field`（`group`/`root`/`label`/`helper_text`）+ `input`（氏名・メール・
//!   パスワード・確認）/ `button`（Solid 送信・Outline SSO 代替登録・リンク風アクション）の 4 部品
//!   （`crate::blocks::Block::parts` に一致させる契約。`blocks_nav.rs`/`blocks_contract.rs` が検証）。
//! - `<form>` を使わず認証処理を持たない: 送信ボタンは既定 `type="button"`。遷移先の無い「Sign in」は
//!   `href="#"` の `link::root` ではなく `button::ButtonVariant::Link`。
//! - プレースホルダは `John Doe` / `m@example.com`（shadcn 実物と一致）。
//! - SSO 登録ボタンは Outline の全幅ボタン「Sign up with SSO」。実企業名・実ブランドは持ち込まない
//!   （`docs/design/docs-site-blocks-section.md` §8。`login-01` と同じ規則）。
//! - `field::group`（shadcn `FieldGroup` 相当）で 4 つの `field::root` とアクション領域
//!   （`.blocks-signup-01-actions`）を包む。アクション領域は `card::body` 内（`card::footer` は使わない）。
//! - `field::error_text` は出力しない（`invalid: false` では常に `hidden` で、shadcn 構成にも無い）。
//! - Email / Password / Confirm Password は `FieldDescription` 相当を `field::helper_text` で描画し、
//!   `FieldProps::has_helper_text: true` で `aria-describedby` を関連付ける。Full Name は `false`。
use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use fandhe_frontend_core::{div, text, Node};
use fandhe_frontend_pre_styled_ui::button::{self, ButtonProps, ButtonVariant};
use fandhe_frontend_pre_styled_ui::card::{self, CardProps};
use fandhe_frontend_pre_styled_ui::field::{self, FieldOrientation, FieldRootProps};
use fandhe_frontend_pre_styled_ui::input::{self, FieldIds, FieldProps, InputProps};

/// `signup-01` の Demo 本体。呼び出しごとに同一の `Node` を返す純関数。
pub fn demo() -> Node {
    let name_field = FieldProps {
        id: "blocks-signup-01-name",
        ids: FieldIds::default(),
        disabled: false,
        invalid: false,
        required: true,
        readonly: false,
        has_helper_text: false,
    };
    let email_field = FieldProps {
        id: "blocks-signup-01-email",
        ids: FieldIds::default(),
        disabled: false,
        invalid: false,
        required: true,
        readonly: false,
        has_helper_text: true,
    };
    let password_field = FieldProps {
        id: "blocks-signup-01-password",
        ids: FieldIds::default(),
        disabled: false,
        invalid: false,
        required: true,
        readonly: false,
        has_helper_text: true,
    };
    let confirm_field = FieldProps {
        id: "blocks-signup-01-confirm-password",
        ids: FieldIds::default(),
        disabled: false,
        invalid: false,
        required: true,
        readonly: false,
        has_helper_text: true,
    };
    let orientation = FieldRootProps {
        orientation: FieldOrientation::Vertical,
    };
    let link_button = ButtonProps {
        variant: ButtonVariant::Link,
        ..ButtonProps::default()
    };

    card::root(
        CardProps::default(),
        vec![("data-blocks-signup-01-card", "")],
        vec![
            card::header(
                vec![],
                vec![
                    card::title(vec![], vec![text("Create an account")]),
                    card::description(
                        vec![],
                        vec![text("Enter your information below to create your account")],
                    ),
                ],
            ),
            card::body(
                vec![],
                vec![field::group(
                    vec![],
                    vec![
                        field::root(
                            &orientation,
                            &name_field,
                            vec![("data-blocks-signup-01-field", "")],
                            vec![
                                field::label(&name_field, vec![], vec![text("Full Name")]),
                                input::input(
                                    &InputProps::default(),
                                    &name_field,
                                    vec![("type", "text"), ("placeholder", "John Doe")],
                                ),
                            ],
                        ),
                        field::root(
                            &orientation,
                            &email_field,
                            vec![("data-blocks-signup-01-field", "")],
                            vec![
                                field::label(&email_field, vec![], vec![text("Email")]),
                                input::input(
                                    &InputProps::default(),
                                    &email_field,
                                    vec![("type", "email"), ("placeholder", "m@example.com")],
                                ),
                                field::helper_text(
                                    &email_field,
                                    vec![],
                                    vec![text(
                                        "We'll use this to contact you. \
                                         We will not share your email with anyone else.",
                                    )],
                                ),
                            ],
                        ),
                        field::root(
                            &orientation,
                            &password_field,
                            vec![("data-blocks-signup-01-field", "")],
                            vec![
                                field::label(&password_field, vec![], vec![text("Password")]),
                                input::input(
                                    &InputProps::default(),
                                    &password_field,
                                    vec![("type", "password")],
                                ),
                                field::helper_text(
                                    &password_field,
                                    vec![],
                                    vec![text("Must be at least 8 characters long.")],
                                ),
                            ],
                        ),
                        field::root(
                            &orientation,
                            &confirm_field,
                            vec![("data-blocks-signup-01-field", "")],
                            vec![
                                field::label(
                                    &confirm_field,
                                    vec![],
                                    vec![text("Confirm Password")],
                                ),
                                input::input(
                                    &InputProps::default(),
                                    &confirm_field,
                                    vec![("type", "password")],
                                ),
                                field::helper_text(
                                    &confirm_field,
                                    vec![],
                                    vec![text("Please confirm your password.")],
                                ),
                            ],
                        ),
                        div(
                            vec![("class", "blocks-signup-01-actions")],
                            vec![
                                button::button(
                                    &ButtonProps::default(),
                                    vec![("data-blocks-signup-01-submit", "")],
                                    vec![text("Create Account")],
                                ),
                                button::button(
                                    &ButtonProps {
                                        variant: ButtonVariant::Outline,
                                        ..ButtonProps::default()
                                    },
                                    vec![("data-blocks-signup-01-submit", "")],
                                    vec![text("Sign up with SSO")],
                                ),
                                div(
                                    vec![("class", "blocks-signup-01-signin-row")],
                                    vec![
                                        text("Already have an account? "),
                                        button::button(&link_button, vec![], vec![text("Sign in")]),
                                    ],
                                ),
                            ],
                        ),
                    ],
                )],
            ),
        ],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/signup-01/",
    title: "signup-01",
    category: BlockCategory::Auth,
    rust_source: "crates/docs-site/src/blocks/application/auth/signup_01.rs",
    demo_class: "blocks-signup-01",
    parts: &[
        Part {
            label: "Card",
            path: "/themes/card/",
        },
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
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `signup_01` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節。`login_01` と同型で `pub(super)` として
/// `super::stylesheet` から連結される）。
const LAYOUT_CSS: &str = "\
.blocks-signup-01 {\n  display: flex;\n  justify-content: center;\n  align-items: center;\n  min-height: 32rem;\n}\n\
[data-blocks-signup-01-card] {\n  width: 100%;\n  max-width: 24rem;\n}\n\
[data-blocks-signup-01-field] {\n  display: flex;\n  flex-direction: column;\n  gap: 0.5rem;\n}\n\
.blocks-signup-01-actions {\n  display: flex;\n  flex-direction: column;\n  gap: 0.75rem;\n}\n\
[data-blocks-signup-01-submit] {\n  width: 100%;\n}\n\
.blocks-signup-01-signin-row {\n  font-size: 0.875rem;\n  text-align: center;\n  color: var(--fandhe-color-fg-muted);\n}\n";
