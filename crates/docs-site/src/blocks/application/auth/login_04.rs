//! `login-04` block（shadcn/ui Blocks の `login-04`〔フォーム + 画像の 2 カラムログインページ〕に相当。`login_01` に続く 2 件目）。
//!
//! # 使用部品
//!
//! `card` / `field`（`group`/`root`/`separator`）+ `input` / `button`（Solid 送信・リンク風・Outline アイコンボタン 3 個）/ `image` /
//! `icon`（自作の幾何アイコン）の 6 部品（[`BLOCK`] の `parts` に一致させる契約。`blocks_nav.rs`/`blocks_contract.rs` が検証）。
//!
//! # `<form>` を使わない・認証処理を持たない
//!
//! 送信ボタンは既定 `type="button"`。遷移先の無い各リンク（パスワードを忘れた・サインアップ・利用規約・プライバシーポリシー）は
//! `href="#"` ではなく `ButtonVariant::Link`（`login_01` と同一判断）。
//!
//! # shadcn 側との構成上の判断
//!
//! - 見出しは `card::title`（`<h3>`）+ `card::description` で表現する: `with_heading_anchors` は Card の `title`（`<h3>`）を含む部品内部の見出しを
//!   部分木ごと走査対象外とするため、右目次・折りたたみ目次を汚染しない。`login_01` も同じ判断（`h1`/`h2` は使わない）。
//! - 右列画像は `showcase::image_demo_svg` のビルド時アセット（`../../assets/image-demo.svg`）を相対参照（`data:` URI は `is_safe_url` が拒否）。
//! - プロバイダボタン 3 個は実ブランドロゴを複製せず（§8）、`sidebar_03::geo_icon` と同型の幾何図形の `icon_button`（`ButtonVariant::Outline`）。
//!   `aria-label` は「Login with provider A/B/C」。区切りは `field::separator`、見出し「Acme Inc」は §8 の架空プレースホルダー規則に従う。
//! - 補足文（サインアップ行・規約行）は素の `div`（`field::helper_text` は aria 配線を要求するため使わない）。
use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use fandhe_frontend_core::{div, el, text, Node};
use fandhe_frontend_pre_styled_ui::button::{self, icon_button, ButtonProps, ButtonVariant};
use fandhe_frontend_pre_styled_ui::card::{self, CardProps};
use fandhe_frontend_pre_styled_ui::field::{self, FieldOrientation, FieldRootProps};
use fandhe_frontend_pre_styled_ui::icon::{icon, IconProps};
use fandhe_frontend_pre_styled_ui::image::{image, ImageFit, ImageProps};
use fandhe_frontend_pre_styled_ui::input::{self, FieldIds, FieldProps, InputProps};

/// 右列プレースホルダー画像のパス（`crate::showcase::image_demo_svg` が
/// ビルド時に生成する `assets/image-demo.svg` への block ページからの
/// 相対参照。`showcase::IMAGE_DEMO_SRC` は `pub(crate)` のため参照できず、
/// Markdown 原稿へ転記するコード例としても自己完結させる必要があるため
/// ここでローカルに宣言する）。
const IMAGE_SRC: &str = "../../assets/image-demo.svg";

/// 自作の単純な矩形アイコン（実ブランドロゴを複製しない、モジュール doc
/// 「shadcn 側との構成上の判断」参照。`super::sidebar_03::geo_icon` と
/// 同型だが `pub(super)` で共有されていないためローカルに定義する）。
fn geo_icon(path_d: &'static str) -> Node {
    icon(
        &IconProps::default(),
        vec![],
        vec![el("path", vec![("d", path_d)], vec![])],
    )
}

/// `login-04` の Demo 本体。呼び出しごとに同一の `Node` を返す純関数。
pub fn demo() -> Node {
    let email_field = FieldProps {
        id: "blocks-login-04-email",
        ids: FieldIds::default(),
        disabled: false,
        invalid: false,
        required: true,
        readonly: false,
        has_helper_text: false,
    };
    let password_field = FieldProps {
        id: "blocks-login-04-password",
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
    let outline_button = ButtonProps {
        variant: ButtonVariant::Outline,
        ..ButtonProps::default()
    };

    let form = div(
        vec![("data-blocks-login-04-form", "")],
        vec![field::group(
            vec![],
            vec![
                div(
                    vec![("class", "blocks-login-04-intro")],
                    vec![
                        card::title(vec![], vec![text("Welcome back")]),
                        card::description(vec![], vec![text("Login to your Acme Inc account")]),
                    ],
                ),
                field::root(
                    &orientation,
                    &email_field,
                    vec![("data-blocks-login-04-field", "")],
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
                    vec![("data-blocks-login-04-field", "")],
                    vec![
                        div(
                            vec![("class", "blocks-login-04-password-row")],
                            vec![
                                field::label(&password_field, vec![], vec![text("Password")]),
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
                button::button(
                    &ButtonProps::default(),
                    vec![("data-blocks-login-04-submit", "")],
                    vec![text("Login")],
                ),
                field::separator(
                    vec![("data-blocks-login-04-separator", "")],
                    vec![text("Or continue with")],
                ),
                div(
                    vec![("data-blocks-login-04-providers", "")],
                    vec![
                        icon_button(
                            &outline_button,
                            "Login with provider A",
                            vec![("data-blocks-login-04-provider", "")],
                            vec![geo_icon("M4 4h16v16H4z")],
                        ),
                        icon_button(
                            &outline_button,
                            "Login with provider B",
                            vec![("data-blocks-login-04-provider", "")],
                            vec![geo_icon("M12 3l9 18H3z")],
                        ),
                        icon_button(
                            &outline_button,
                            "Login with provider C",
                            vec![("data-blocks-login-04-provider", "")],
                            vec![geo_icon("M12 2a10 10 0 100 20 10 10 0 000-20z")],
                        ),
                    ],
                ),
                div(
                    vec![("class", "blocks-login-04-signup-row")],
                    vec![
                        text("Don't have an account? "),
                        button::button(&link_button, vec![], vec![text("Sign up")]),
                    ],
                ),
            ],
        )],
    );

    let image_column = div(
        vec![("data-blocks-login-04-image", "")],
        vec![image(
            &ImageProps {
                fit: ImageFit::Cover,
                ..ImageProps::new(IMAGE_SRC, "")
            },
            vec![("data-blocks-login-04-img", "")],
        )],
    );

    div(
        vec![("data-blocks-login-04-stack", "")],
        vec![
            card::root(
                CardProps::default(),
                vec![("data-blocks-login-04-card", "")],
                vec![card::body(
                    vec![("data-blocks-login-04-body", "")],
                    vec![form, image_column],
                )],
            ),
            div(
                vec![("class", "blocks-login-04-terms")],
                vec![
                    text("By clicking continue, you agree to our "),
                    button::button(&link_button, vec![], vec![text("Terms of Service")]),
                    text(" and "),
                    button::button(&link_button, vec![], vec![text("Privacy Policy")]),
                    text("."),
                ],
            ),
        ],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/login-04/",
    title: "login-04",
    category: BlockCategory::Auth,
    rust_source: "crates/docs-site/src/blocks/application/auth/login_04.rs",
    demo_class: "blocks-login-04",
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
        Part {
            label: "Image",
            path: "/themes/image/",
        },
        Part {
            label: "Icon",
            path: "/themes/icon/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `login_04` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節。`pub(super)` として `super::stylesheet` から連結される）。
///
/// # `@media` の初使用
/// 既存 block は `@media` を持たないが、`StyleSheet::push_css` の検証は `<`・NUL のみを拒否するため通る。`< 768px` で右列画像を隠し
/// 1 カラムへ切り替える（shadcn 側の `hidden md:block` 相当。目視確認は実装計画 §4 手順 11）。
/// # `[data-blocks-login-04-body]` の詳細度を Card recipe 以上にする
/// `card::body` は `[data-scope="card"][data-part="body"]`（(0,2,0)）を持つため、単独セレクタ（(0,1,0)）では Card recipe の
/// `display: flex`/`padding` に負け 2 カラムの grid が成立しない。`[data-scope="card"][data-part="body"][data-blocks-login-04-body]`
/// （(0,3,0)）へ結合して上書きし、`@media (max-width: 47.99rem)` 側の再定義も同じ詳細度に揃える。
/// # `[data-blocks-login-04-img]` の詳細度を Image recipe 以上にする
/// Image recipe の `[data-scope="image"][data-part="root"]`（(0,2,0)）の `height: auto` に勝つよう同様に結合し `height: 100%` を効かせる。
/// # `.blocks-login-04-intro` の見出し/説明文の間隔
/// `card::title`/`card::description` は `card::header` の `gap` に依存するため、素の `div` で包む本 block は
/// `display: flex; flex-direction: column; gap: var(--fandhe-space-1-5);` を明示する。
/// # `[data-blocks-login-04-provider]` の詳細度を Button recipe 以上にする
/// `icon_button` は `.fd-button--icon-only`（(0,3,0)）で `aspect-ratio: 1 / 1`・`padding: 0`、size ごとの `compound_variant`（(0,4,0)）で
/// `height` を固定する（`crates/pre-styled-ui/src/button.rs`）。`[data-scope="button"][data-part="root"][data-blocks-login-04-provider]`
/// （(0,3,0)）へ結合して `width: 100%` を足す（block CSS は後段連結で同詳細度は後勝ち）。`height` は固定値のままで width/height が
/// 確定するため `aspect-ratio` は実効しないが、念のため `aspect-ratio: auto` も明示する。
const LAYOUT_CSS: &str = "\
.blocks-login-04 {\n  display: flex;\n  justify-content: center;\n  align-items: center;\n  min-height: 28rem;\n}\n\
[data-blocks-login-04-stack] {\n  display: flex;\n  flex-direction: column;\n  align-items: center;\n  gap: 1.5rem;\n  width: 100%;\n}\n\
[data-blocks-login-04-card] {\n  width: 100%;\n  max-width: 56rem;\n  overflow: hidden;\n}\n\
[data-scope=\"card\"][data-part=\"body\"][data-blocks-login-04-body] {\n  padding: 0;\n  display: grid;\n  grid-template-columns: 1fr 1fr;\n}\n\
[data-blocks-login-04-form] {\n  padding: 2rem;\n  display: flex;\n  flex-direction: column;\n}\n\
[data-blocks-login-04-field] {\n  display: flex;\n  flex-direction: column;\n  gap: 0.5rem;\n}\n\
.blocks-login-04-intro {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-1-5);\n  text-align: center;\n  margin: 0 0 0.5rem;\n}\n\
.blocks-login-04-password-row {\n  display: flex;\n  align-items: baseline;\n  justify-content: space-between;\n  gap: 0.5rem;\n}\n\
[data-blocks-login-04-submit] {\n  width: 100%;\n}\n\
[data-blocks-login-04-providers] {\n  display: grid;\n  grid-template-columns: repeat(3, 1fr);\n  gap: 1rem;\n}\n\
[data-scope=\"button\"][data-part=\"root\"][data-blocks-login-04-provider] {\n  width: 100%;\n  aspect-ratio: auto;\n}\n\
.blocks-login-04-signup-row {\n  font-size: 0.875rem;\n  text-align: center;\n  color: var(--fandhe-color-fg-muted);\n}\n\
[data-blocks-login-04-image] {\n  position: relative;\n  background: var(--fandhe-color-bg-subtle);\n  min-height: 100%;\n}\n\
[data-scope=\"image\"][data-part=\"root\"][data-blocks-login-04-img] {\n  position: absolute;\n  inset: 0;\n  width: 100%;\n  height: 100%;\n}\n\
.blocks-login-04-terms {\n  font-size: 0.75rem;\n  text-align: center;\n  color: var(--fandhe-color-fg-muted);\n  max-width: 56rem;\n}\n\
@media (max-width: 47.99rem) {\n  [data-scope=\"card\"][data-part=\"body\"][data-blocks-login-04-body] {\n    grid-template-columns: 1fr;\n  }\n  [data-blocks-login-04-image] {\n    display: none;\n  }\n}\n";
