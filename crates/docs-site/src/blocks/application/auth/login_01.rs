//! `login-01` block（Blocks セクションの雛形実例。shadcn/ui `login-01` 相当の合成例）。
//!
//! # 使用部品
//!
//! `card` / `field`（`group`/`root`/`label`）+ `input` / `button`（Solid 送信・Outline SSO 代替ログイン・リンク風アクション）の
//! 4 部品（`Block::parts` に一致させる契約。`blocks_nav.rs`/`blocks_contract.rs` が検証）。`link`/`card::action` は使わない。
//!
//! # `<form>` を使わない・認証処理を持たない
//!
//! `<form>` を出さず送信ボタンは既定 `type="button"`。遷移先の無い「パスワードを忘れた」「サインアップ」は
//! `href="#"` の `link::root` ではなく `button::ButtonVariant::Link`（`crate::blocks` モジュール doc・実装計画 §2.7）。
//!
//! # shadcn 側との構成上の判断
//!
//! - **プレースホルダは `m@example.com`**（shadcn 実物と一致させる）。
//! - **ソーシャルログインボタン**: 実企業名・実ブランドは持ち込まない方針（`docs/design/docs-site-blocks-section.md` §8）のため、
//!   ラベルを一般名詞「Login with SSO」へ置換した `ButtonVariant::Outline` の全幅ボタンとして追加する（signup-05 も踏襲）。
//! - **`field::group` を採用**: shadcn `FieldGroup` 相当として、2 つの `field::root` とアクション領域（`.blocks-login-01-actions`）を包む。
//! - **アクション領域は `card::body` 内**（`card::footer` は使わない）: shadcn の login-01 の構造に合わせる。
//! - **`field::error_text` は出力しない**: `invalid: false` では常に `hidden` で shadcn 構成にも無いノードのため、DOM から省く。
use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use fandhe_frontend_core::{div, text, Node};
use fandhe_frontend_pre_styled_ui::button::{self, ButtonProps, ButtonVariant};
use fandhe_frontend_pre_styled_ui::card::{self, CardProps};
use fandhe_frontend_pre_styled_ui::field::{self, FieldOrientation, FieldRootProps};
use fandhe_frontend_pre_styled_ui::input::{self, FieldIds, FieldProps, InputProps};

/// `login-01` の Demo 本体。呼び出しごとに同一の `Node` を返す純関数。
pub fn demo() -> Node {
    let email_field = FieldProps {
        id: "blocks-login-01-email",
        ids: FieldIds::default(),
        disabled: false,
        invalid: false,
        required: true,
        readonly: false,
        has_helper_text: false,
    };
    let password_field = FieldProps {
        id: "blocks-login-01-password",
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

    card::root(
        CardProps::default(),
        vec![("data-blocks-login-01-card", "")],
        vec![
            card::header(
                vec![],
                vec![
                    card::title(vec![], vec![text("Login to your account")]),
                    card::description(
                        vec![],
                        vec![text("Enter your email below to login to your account")],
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
                            &email_field,
                            vec![("data-blocks-login-01-field", "")],
                            vec![
                                field::label(&email_field, vec![], vec![text("Email")]),
                                input::input(
                                    &InputProps::default(),
                                    &email_field,
                                    vec![("type", "email"), ("placeholder", "m@example.com")],
                                ),
                            ],
                        ),
                        field::root(
                            &orientation,
                            &password_field,
                            vec![("data-blocks-login-01-field", "")],
                            vec![
                                div(
                                    vec![("class", "blocks-login-01-password-row")],
                                    vec![
                                        field::label(
                                            &password_field,
                                            vec![],
                                            vec![text("Password")],
                                        ),
                                        button::button(
                                            &link_button,
                                            vec![],
                                            vec![text("Forgot your password?")],
                                        ),
                                    ],
                                ),
                                input::input(
                                    &InputProps::default(),
                                    &password_field,
                                    vec![("type", "password")],
                                ),
                            ],
                        ),
                        div(
                            vec![("class", "blocks-login-01-actions")],
                            vec![
                                button::button(
                                    &ButtonProps::default(),
                                    vec![("data-blocks-login-01-submit", "")],
                                    vec![text("Login")],
                                ),
                                button::button(
                                    &ButtonProps {
                                        variant: ButtonVariant::Outline,
                                        ..ButtonProps::default()
                                    },
                                    vec![("data-blocks-login-01-submit", "")],
                                    vec![text("Login with SSO")],
                                ),
                                div(
                                    vec![("class", "blocks-login-01-signup-row")],
                                    vec![
                                        text("Don't have an account? "),
                                        button::button(&link_button, vec![], vec![text("Sign up")]),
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
    path: "/blocks/login-01/",
    title: "login-01",
    category: BlockCategory::Auth,
    rust_source: "crates/docs-site/src/blocks/application/auth/login_01.rs",
    demo_class: "blocks-login-01",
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

/// `login_01` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節。2 件目以降と同型で `pub(super)` として
/// `super::stylesheet` から連結される）。
const LAYOUT_CSS: &str = "\
.blocks-login-01 {\n  display: flex;\n  justify-content: center;\n  align-items: center;\n  min-height: 24rem;\n}\n\
[data-blocks-login-01-card] {\n  width: 100%;\n  max-width: 24rem;\n}\n\
[data-blocks-login-01-field] {\n  display: flex;\n  flex-direction: column;\n  gap: 0.5rem;\n}\n\
.blocks-login-01-password-row {\n  display: flex;\n  align-items: baseline;\n  justify-content: space-between;\n  gap: 0.5rem;\n}\n\
.blocks-login-01-actions {\n  display: flex;\n  flex-direction: column;\n  gap: 0.75rem;\n}\n\
[data-blocks-login-01-submit] {\n  width: 100%;\n}\n\
.blocks-login-01-signup-row {\n  font-size: 0.875rem;\n  text-align: center;\n  color: var(--fandhe-color-fg-muted);\n}\n";
