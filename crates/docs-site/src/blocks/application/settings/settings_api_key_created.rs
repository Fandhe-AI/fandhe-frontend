//! `settings-api-key-created` block（Application / Settings）。API キー発行直後に「一度しか表示しない」注意と
//! キー値・コピー操作を提示するカード。主参照 R0241（単一キー）に R0242（複数キー行表示）を集約する（対応表 ID のみ記す）。
//!
//! - 部品: `card`/`callout`/`clipboard`/`input-group`/`field`/`input`/`button` の 7 部品（[`BLOCK`] の `parts` と一致）。
//! - 版 A（R0241）: 単一キーを 1 個の `clipboard` で提示。`mount`/`hydrate` 時に `navigator.clipboard.writeText` を
//!   配線し、`copied: false`（idle）で初期化する。無 JS の docs サイトは静的表示のみ。
//! - 版 B（R0242）: 3 キーを行ごとに `field` + `input_group`（`input` は `readonly`・`addon` は `InlineEnd`・`button`）で表示。
//!   コピー状態は持たず、ボタンは `disabled: true`。キー値は選択して手動コピーする。
//! - 「完了」ボタンは遷移先・クリック処理を持たず既定 `type="button"`（`disabled` にしない）。`<form>` は使わない。
//! - フック: `drop_class_attr` が `class` を除去するため `data-blocks-settings-api-key-created-*` で渡す（素の `div` はクラス）。
//!
//! # Demo 内の `clipboard` root は 1 個に限る
//! `wasm-full` の `headless_clipboard` は 1 root : 1 状態機械契約で、`data-copied` と indicator をマウントルート
//! 配下の全 `clipboard` パーツへ及ぼす。版 B の各行を root にすると 1 キーのコピーで他の行も連動するため、root は
//! 版 A の 1 個だけにし、版 B は scope 外のボタンを `disabled: true` にする。実アプリで行ごとにコピーさせる場合は、
//! 版 A の `clipboard` を行ごとに別々のマウントルートへ置き、個別に `mount`/`hydrate` する。契約変更は本 block のスコープ外。
//!
//! # ダミー値は明白な架空パターン
//! キー値は `fd_demo_` + 規則的な 16 進風で、`sk_live_`/`ghp_`/`AKIA`/`xoxb` 等の実在形式を模さない（誤検知回避）。
//! pre-styled-ui の `clipboard` モジュール doc「セキュリティ不変条件」を継承し、コピー対象値を CSS・ログへ出力しない。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use fandhe_frontend_core::{div, text, Node};
use fandhe_frontend_pre_styled_ui::button::{button, ButtonProps};
use fandhe_frontend_pre_styled_ui::callout::{self, CalloutProps};
use fandhe_frontend_pre_styled_ui::card::{self, CardProps, CardVariant};
use fandhe_frontend_pre_styled_ui::clipboard;
use fandhe_frontend_pre_styled_ui::field::{
    self, FieldIds, FieldOrientation, FieldProps, FieldRootProps,
};
use fandhe_frontend_pre_styled_ui::input::{self, InputProps};
use fandhe_frontend_pre_styled_ui::input_group::{self, InputGroupAlign, InputGroupProps};
use fandhe_frontend_pre_styled_ui::visually_hidden;

/// 版 A（単一キー、R0241）で提示するダミーキー値。実在サービスの
/// シークレット形式を避けた明白な架空パターン（モジュール doc「ダミー値は
/// 明白な架空パターン」節参照）。
const KEY_A: &str = "fd_demo_0000-1111-2222-3333";

/// 版 B（複数キー、R0242）で提示するダミーキー値 3 件（用途ラベルと対）。
const KEYS_B: &[(&str, &str)] = &[
    ("本番用", "fd_demo_4444-5555-6666-7777"),
    ("ステージング用", "fd_demo_8888-9999-aaaa-bbbb"),
    ("読み取り専用", "fd_demo_cccc-dddd-eeee-ffff"),
];

/// 「発行完了」見出し + 注意 + コピー欄 + 完了ボタンを束ねるカード骨格。
/// `key_area` は版ごとに異なるキー表示領域（A: 単一 clipboard、B: 複数行）。
fn card_with(key_area: Node) -> Node {
    card::root(
        CardProps::from(CardVariant::Outline),
        vec![],
        vec![
            card::header(
                vec![],
                vec![
                    card::title(vec![], vec![text("API キーを発行しました")]),
                    card::description(
                        vec![],
                        vec![text(
                            "この API キーはアプリケーションが外部サービスへ認証するために使います。",
                        )],
                    ),
                ],
            ),
            card::body(
                vec![("class", "blocks-settings-api-key-created-body")],
                vec![
                    callout::root(
                        &CalloutProps::default(),
                        vec![],
                        vec![callout::text(
                            vec![],
                            vec![text(
                                "このキーは今回のみ表示されます。閉じる前に安全な場所へ保管してください。",
                            )],
                        )],
                    ),
                    key_area,
                ],
            ),
            card::footer(
                vec![("class", "blocks-settings-api-key-created-footer")],
                vec![button(&ButtonProps::default(), vec![], vec![text("完了")])],
            ),
        ],
    )
}

/// A: 代表構成（R0241）。単一キーを `clipboard` で提示する。
fn version_single_key() -> Node {
    let input_id = "blocks-settings-api-key-created-a-input";
    let key_area = clipboard::root(
        KEY_A,
        false,
        vec![
            ("id", "blocks-settings-api-key-created-a"),
            ("data-blocks-settings-api-key-created-clipboard", ""),
        ],
        vec![
            visually_hidden::root(
                vec![],
                vec![clipboard::label(
                    false,
                    Some(input_id),
                    vec![],
                    vec![text("API キー")],
                )],
            ),
            clipboard::control(
                false,
                vec![],
                vec![
                    clipboard::input(KEY_A, false, vec![("id", input_id)]),
                    clipboard::trigger(
                        false,
                        vec![],
                        vec![
                            clipboard::indicator(false, false, vec![], vec![text("コピー")]),
                            clipboard::indicator(true, false, vec![], vec![text("コピーしました")]),
                        ],
                    ),
                ],
            ),
        ],
    );
    card_with(key_area)
}

/// B の 1 行分（`label`・キー値）を組み立てる。`clipboard` root を使わない
/// 理由はモジュール doc「Demo 内の `clipboard` root は 1 個に限る」節参照。
/// `row_index` は `id` 一意性のための連番（0 始まり）。
fn key_row(row_index: usize, label: &'static str, value: &'static str) -> Node {
    let input_id = format!("blocks-settings-api-key-created-b-{row_index}-input");
    let field_props = FieldProps {
        id: input_id.as_str(),
        ids: FieldIds::default(),
        disabled: false,
        invalid: false,
        required: false,
        readonly: true,
        has_helper_text: false,
    };
    let group_props = InputGroupProps {
        disabled: false,
        invalid: false,
    };
    field::root(
        &FieldRootProps {
            orientation: FieldOrientation::Vertical,
        },
        &field_props,
        vec![],
        vec![
            field::label(&field_props, vec![], vec![text(label)]),
            input_group::root(
                &group_props,
                vec![("data-blocks-settings-api-key-created-key", "")],
                vec![
                    input::input(&InputProps::default(), &field_props, vec![("value", value)]),
                    input_group::addon(
                        InputGroupAlign::InlineEnd,
                        &group_props,
                        vec![],
                        vec![input_group::button(
                            // `clipboard` scope の外側にあり `headless_clipboard`
                            // 配線が届かないため、押しても何も起きないことを
                            // `disabled: true` で明示する（`hero_install_command`
                            // の版 B と同型の判断）。
                            &InputGroupProps {
                                disabled: true,
                                ..group_props
                            },
                            vec![],
                            vec![text("コピー")],
                        )],
                    ),
                ],
            ),
        ],
    )
}

/// B: 複数キー行表示版（R0242）。3 行のキー欄を縦に積む（コピー状態は
/// 持たない）。
fn version_multiple_keys() -> Node {
    let rows: Vec<Node> = KEYS_B
        .iter()
        .enumerate()
        .map(|(i, (label, value))| key_row(i, label, value))
        .collect();
    let key_area = div(
        vec![("class", "blocks-settings-api-key-created-rows")],
        rows,
    );
    card_with(key_area)
}

/// `settings-api-key-created` の Demo 本体。呼び出しごとに同一の `Node` を
/// 返す純関数。版 A・B を縦に並記する。
pub fn demo() -> Node {
    div(
        vec![("class", "blocks-settings-api-key-created-stack")],
        vec![version_single_key(), version_multiple_keys()],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの
/// `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/settings-api-key-created/",
    title: "settings-api-key-created",
    category: BlockCategory::Settings,
    rust_source: "crates/docs-site/src/blocks/application/settings/settings_api_key_created.rs",
    demo_class: "blocks-settings-api-key-created",
    parts: &[
        Part {
            label: "Card",
            path: "/themes/card/",
        },
        Part {
            label: "Callout",
            path: "/themes/callout/",
        },
        Part {
            label: "Clipboard",
            path: "/themes/clipboard/",
        },
        Part {
            label: "Input Group",
            path: "/themes/input-group/",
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

/// `settings_api_key_created` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節と同型）。
const LAYOUT_CSS: &str = "\
.blocks-settings-api-key-created-stack {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-10);\n}\n\
.blocks-settings-api-key-created-body {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-4);\n}\n\
.blocks-settings-api-key-created-rows {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-3);\n}\n\
[data-blocks-settings-api-key-created-clipboard] {\n  display: flex;\n  flex-direction: column;\n  width: 100%;\n}\n\
[data-blocks-settings-api-key-created-clipboard] [data-scope=\"clipboard\"][data-part=\"control\"] {\n  width: 100%;\n}\n\
[data-blocks-settings-api-key-created-key] {\n  width: 100%;\n  font-family: var(--fandhe-font-font-mono);\n}\n\
.blocks-settings-api-key-created-footer {\n  display: flex;\n  justify-content: flex-end;\n}\n";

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
            "data-scope=\"callout\"",
            "data-scope=\"clipboard\"",
            "data-scope=\"input-group\"",
            "data-scope=\"button\"",
        ] {
            assert!(html.contains(scope), "demo should contain {scope}");
        }
        // trigger: A 1 + B 3 = 4、完了ボタン: A + B = 2、合計 6 個の <button>。
        assert_eq!(html.matches("<button").count(), 6);
        assert_eq!(
            html.matches(r#"data-scope="input-group" data-part="root""#)
                .count(),
            3
        );
        assert_eq!(
            html.matches("data-blocks-settings-api-key-created-clipboard=\"\"")
                .count(),
            1
        );
    }

    #[test]
    fn no_form_submit_or_dead_links() {
        let html = demo_html();
        assert!(!html.contains("<form"));
        assert!(!html.contains("src=\"data:"));
        assert!(!html.contains("href=\"#\""));
        assert!(!html.contains("<script"));
        assert!(!html.contains("type=\"submit\""));
    }

    #[test]
    fn inputs_are_readonly_and_ids_are_unique() {
        let html = demo_html();
        assert_eq!(html.matches(" readonly=\"\"").count(), 4);
        let mut ids = std::collections::HashSet::new();
        let mut rest = html.as_str();
        while let Some(pos) = rest.find("id=\"") {
            rest = &rest[pos + 4..];
            let end = rest.find('"').expect("id attribute must be closed");
            let id = &rest[..end];
            assert!(ids.insert(id.to_string()), "duplicate id: {id}");
            rest = &rest[end..];
        }
    }

    #[test]
    fn layout_css_is_safe() {
        assert!(!LAYOUT_CSS.contains('<'));
        assert!(LAYOUT_CSS.contains("--fandhe-space-"));
    }

    /// 回帰テスト: Demo 内の `clipboard` root は版 A の 1 個だけで、版 B の 3 行の
    /// コピーボタンは `disabled` であること（1 root : 1 状態機械契約による
    /// 表示連動を避ける）。
    #[test]
    fn only_one_clipboard_root_and_row_buttons_disabled() {
        let html = demo_html();
        assert_eq!(
            html.matches(r#"data-scope="clipboard" data-part="root""#)
                .count(),
            1
        );
        assert_eq!(html.matches(" disabled=\"\"").count(), 3);
    }

    #[test]
    fn dummy_keys_are_obviously_fake() {
        let html = demo_html();
        assert!(html.contains("fd_demo_"));
        for forbidden in ["sk_live_", "ghp_", "AKIA", "xoxb"] {
            assert!(
                !html.contains(forbidden),
                "must not resemble real secret: {forbidden}"
            );
        }
    }
}
