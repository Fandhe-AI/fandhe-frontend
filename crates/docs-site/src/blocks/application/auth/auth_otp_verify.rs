//! `auth-otp-verify` block（イシュー #2964、親 #2951）。6 桁コードの確認画面を合成する。
//!
//! - 使用部品: `pin-input` / `field` / `button` / `link` / `heading` / `text` の 6 部品（[`BLOCK`] の `parts` に一致させる契約）。
//! - 参照: 主参照 R0144（差分なし）。`_/blocks-intake/` が無くレイアウトはイシュー本文のみで確定。
//! - `<form>` を使わず送信処理を持たない: 確認ボタンは既定 `type="button"`、桁入力欄は `name` を持たず `pin_input::hidden_input` も使わない（§3.25）。
//! - 固定表示: 6 桁のうち先頭 3 桁のみ値を持つ部分入力状態（ダミー値）。
//! - `field` との配線: `field::label` の `for`（`"{id}-control"` を自動導出）に合わせて先頭桁の `input` にのみ同じ値を `id` として付け、
//!   `field::helper_text` の `"{id}-helper-text"` は全桁の `aria-describedby` に手動で付ける（桁入力は `field::root` の子で自動配線の対象外）。
//! - 各桁の `aria-labelledby`: headless 側の固定 `aria-label`（`PIN digit N of M`）は「Verification code」を含まないため、全桁に
//!   `aria-labelledby="{field label id} {桁位置の visually-hidden id}"` を渡す（両方ある場合は `aria-labelledby` が優先）。桁ごとの
//!   「digit N of M」は [`fandhe_frontend_pre_styled_ui::visually_hidden::root`] で `input` 直後に置く。`field::label` の `id` は
//!   `FieldProps` の既定導出（`"{FIELD_ID}-label"`）に追随し、`FieldIds` は渡さない。
//! - 「戻る」は実在する `../login-01/` への `link::root`、「再送信」は `ButtonVariant::Link`。
//! - CSS フック: `class` が除去される部品は `data-blocks-auth-otp-verify-*` 属性、素の `div` は `blocks-auth-otp-verify-*` class
//!   （`crate::blocks` の `LAYOUT_CSS` doc「セレクタが `class` と `[data-*]` で混在する理由」節）。桁枠の中央寄せは `pin_input::control` の
//!   既定 CSS を変えず、block 側スコープ限定セレクタで行う。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use fandhe_frontend_core::{div, text, Node};
use fandhe_frontend_pre_styled_ui::button::{self, ButtonProps, ButtonVariant};
use fandhe_frontend_pre_styled_ui::field::{self, FieldOrientation, FieldRootProps};
use fandhe_frontend_pre_styled_ui::heading::{
    heading, HeadingLevel, HeadingProps, HeadingSize, HeadingWeight,
};
use fandhe_frontend_pre_styled_ui::input::{FieldIds, FieldProps};
use fandhe_frontend_pre_styled_ui::link::{self, LinkProps};
use fandhe_frontend_pre_styled_ui::pin_input::{self, PinInputKind, PinInputProps};
use fandhe_frontend_pre_styled_ui::text::{self as styled_text, TextProps, TextSize, TextVariant};
use fandhe_frontend_pre_styled_ui::visually_hidden;
use fandhe_frontend_pre_styled_ui::Size;

/// `field` の `id` 派生元（`"{FIELD_ID}-control"`/`"{FIELD_ID}-helper-text"`
/// を [`field::label`]/[`field::helper_text`] が自動導出し、桁入力側は
/// リテラルで同じ値を明示配線する、モジュール doc「`field` との配線」節参照）。
const FIELD_ID: &str = "blocks-auth-otp-verify-code";
const CONTROL_ID: &str = "blocks-auth-otp-verify-code-control";
const HELPER_TEXT_ID: &str = "blocks-auth-otp-verify-code-helper-text";
/// `field::label` の既定 `id` 導出（`"{FIELD_ID}-label"`）と同じ値
/// （モジュール doc「各桁の `aria-labelledby`」節参照）。
const LABEL_ID: &str = "blocks-auth-otp-verify-code-label";

/// 部分入力状態（先頭 3 桁のみ値を持つ）で固定した 6 桁の pin-input 入力群。
/// 各桁 `input` の直後に、桁位置を読み上げる visually-hidden テキストを
/// 並べて出力する（`aria-labelledby` の参照先、モジュール doc 参照）。
fn pin_digits(props: &PinInputProps) -> Vec<Node> {
    let values = ["4", "2", "7", "", "", ""];
    values
        .into_iter()
        .enumerate()
        .flat_map(|(index, value)| {
            let digit_id = format!("{FIELD_ID}-digit-{}", index + 1);
            let labelledby = format!("{LABEL_ID} {digit_id}");
            let mut attrs: Vec<(&str, &str)> = vec![
                ("aria-describedby", HELPER_TEXT_ID),
                ("aria-labelledby", labelledby.as_str()),
            ];
            if index == 0 {
                attrs.push(("id", CONTROL_ID));
            }
            let input = pin_input::input(
                index,
                values.len(),
                value,
                PinInputKind::Numeric,
                false,
                true,
                props,
                false,
                attrs,
            );
            let digit_text = visually_hidden::root(
                vec![("id", digit_id.as_str())],
                vec![text(format!("digit {} of {}", index + 1, values.len()))],
            );
            vec![input, digit_text]
        })
        .collect()
}

/// `auth-otp-verify` の Demo 本体。呼び出しごとに同一の `Node` を返す純関数。
pub fn demo() -> Node {
    let field_props = FieldProps {
        id: FIELD_ID,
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
    let pin_props = PinInputProps {
        required: true,
        ..PinInputProps::default()
    };
    let link_button = ButtonProps {
        variant: ButtonVariant::Link,
        ..ButtonProps::default()
    };

    let header = div(
        vec![("class", "blocks-auth-otp-verify-header")],
        vec![
            heading(
                HeadingLevel::H3,
                &HeadingProps {
                    size: HeadingSize::Xl,
                    weight: HeadingWeight::Bold,
                },
                vec![],
                vec![text("Check your inbox")],
            ),
            styled_text::text(
                &TextProps {
                    size: TextSize::Sm,
                    variant: TextVariant::Muted,
                    ..TextProps::default()
                },
                vec![("data-blocks-auth-otp-verify-lead", "")],
                vec![text("Enter the 6-digit code we sent to m•••@example.com.")],
            ),
        ],
    );

    let code_field = field::root(
        &orientation,
        &field_props,
        vec![],
        vec![
            field::label(&field_props, vec![], vec![text("Verification code")]),
            pin_input::root(
                Size::Lg,
                false,
                false,
                vec![("data-blocks-auth-otp-verify-pin", "")],
                vec![pin_input::control(vec![], pin_digits(&pin_props))],
            ),
            field::helper_text(
                &field_props,
                vec![],
                vec![text("The code expires in 10 minutes.")],
            ),
        ],
    );

    let submit = button::button(
        &ButtonProps::default(),
        vec![("data-blocks-auth-otp-verify-submit", "")],
        vec![text("Verify code")],
    );

    let footer = div(
        vec![("class", "blocks-auth-otp-verify-footer")],
        vec![
            div(
                vec![("class", "blocks-auth-otp-verify-resend")],
                vec![
                    text("Didn't get the code? "),
                    button::button(&link_button, vec![], vec![text("Resend code")]),
                ],
            ),
            link::root(
                "../login-01/",
                &LinkProps::default(),
                vec![("data-blocks-auth-otp-verify-back", "")],
                vec![text("Back to sign in")],
            ),
        ],
    );

    div(
        vec![("data-blocks-auth-otp-verify-stack", "")],
        vec![header, code_field, submit, footer],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/auth-otp-verify/",
    title: "auth-otp-verify",
    category: BlockCategory::Auth,
    rust_source: "crates/docs-site/src/blocks/application/auth/auth_otp_verify.rs",
    demo_class: "blocks-auth-otp-verify",
    parts: &[
        Part {
            label: "Pin Input",
            path: "/themes/pin-input/",
        },
        Part {
            label: "Field",
            path: "/themes/field/",
        },
        Part {
            label: "Button",
            path: "/themes/button/",
        },
        Part {
            label: "Link",
            path: "/themes/link/",
        },
        Part {
            label: "Heading",
            path: "/themes/heading/",
        },
        Part {
            label: "Text",
            path: "/themes/text/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `auth_otp_verify` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節。`signup_05` と同型で `pub(super)` として
/// `super::stylesheet` から連結される）。
///
/// `[data-scope="pin-input"][data-part="control"]` の `justify-content`
/// 上書きは桁枠を中央寄せするためのもので、`pin_input::control` 自体の
/// 既定 CSS（`crates/pre-styled-ui/src/pin_input.rs`）は変更せず、本 block
/// のスコープ限定セレクタでのみ適用する。
const LAYOUT_CSS: &str = "\
.blocks-auth-otp-verify {\n  display: flex;\n  justify-content: center;\n  align-items: center;\n  min-height: 24rem;\n}\n\
[data-blocks-auth-otp-verify-stack] {\n  display: flex;\n  flex-direction: column;\n  gap: 1.5rem;\n  width: 100%;\n  max-width: 22rem;\n  margin: 0 auto;\n}\n\
.blocks-auth-otp-verify-header {\n  display: flex;\n  flex-direction: column;\n  gap: 0.5rem;\n  text-align: center;\n}\n\
[data-blocks-auth-otp-verify-pin] [data-scope=\"pin-input\"][data-part=\"control\"] {\n  justify-content: center;\n}\n\
[data-blocks-auth-otp-verify-submit] {\n  width: 100%;\n}\n\
.blocks-auth-otp-verify-footer {\n  display: flex;\n  flex-direction: column;\n  gap: 0.5rem;\n  align-items: center;\n  font-size: 0.875rem;\n  color: var(--fandhe-color-fg-muted);\n}\n\
@media (max-width: 39.99rem) {\n  [data-blocks-auth-otp-verify-stack] {\n    max-width: 100%;\n  }\n}\n";
