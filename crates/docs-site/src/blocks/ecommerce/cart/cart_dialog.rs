//! `cart-dialog` block（Ecommerce / Cart）。カートを開くボタンと、画面中央のダイアログ（タイトル・閉じるボタン・数量選択/削除付き商品行・淡い面の集計・右寄せの次へボタン）を無 JS の静的開状態で示す。
//! 主参照は対応表 ID R1251（集約元 R0680）。レイアウトは issue の仕様に従って独自に組み、原稿・コメントには対応表 ID のみを記す（`cart_two_column_summary.rs` と同じ扱い）。
//! 使用部品は `dialog` / `button` / `image` / `text` / `native-select` / `separator` / `data-list` の 7 部品（[`BLOCK`] の `parts` に一致させる契約）。
//!
//! # 開く・閉じる・削除・レジに進むは無 JS で no-op のため `disabled`
//! 無 JS では [`fandhe_frontend_pre_styled_ui::dialog::trigger`]/[`close_trigger`] を押しても開閉しない。issue が「開く」「閉じる」ボタンの明示を求めるため、`contact_dialog_form.rs`（置かない判断）ではなく
//! `store_nav_centered_logo.rs` の判断で両ボタンを置き、ネイティブ `disabled` + `data-disabled` で押せないことを示す。「削除」「レジに進む」も送信先・削除処理を持たないため同じく `disabled`。
//! # 数量 `select` も `disabled`（集計再計算を持たないため）
//! 操作可能だと選択を変えても [`SUMMARY_ROWS`] の小計・合計が追随せず表示が矛盾する。`cart_two_column_summary.rs::qty_control` が入荷待ち商品で `FieldProps::disabled = true` にするのと同型で、全行を `disabled` にする。
//! # `aria-modal` を false にする理由
//! 静的なデモは閉じる機構を持たず、ダイアログの外側に説明・コード・ナビゲーションがあるため、表示の実態に合わせて `aria-modal` は false（`contact_dialog_form.rs`/`game_ui_modal.rs` と同じ）。
//! `<form>` は出さず、ボタンは既定 `type="button"`、リンクは置かず `href="#"` も使わない。数量 `select` は `FieldProps::id` を行ごとに一意（`.../qty-<n>`）にし `aria-label` に商品名を含める（実際の `id` は `field` の派生規則で `"{id}-control"`）。
//! 商品名・属性・価格は架空データ（実在のブランド・商品・PII なし）、画像は同梱 SVG（[`dummy_assets::PRODUCT_SRC`]。外部 URL・`data:` URI は使わない）で `alt=""`（隣接する商品名テキストがアクセシブルネームを担う）。
//! 集計は淡い背景面の `data_list::root`（小計・送料・合計。合計行は `data-blocks-cart-dialog-total` で罫線 + 太字、面は `[data-blocks-cart-dialog-summary]` の淡色・角丸）。
//! 狭幅は `@container`: `.blocks-cart-dialog-stack` の `container-type: inline-size` で、幅 `36rem` 未満は `positioner` の padding を縮め `content` の `max-width` を全幅へ近づけ、商品行コントロールと次へボタンを縦積み・全幅にする。
//! # 固定オーバーレイのデモ枠内中和
//! `dialog::backdrop`/`positioner` は本来 `position: fixed; inset: 0` のビューポート全体オーバーレイだが、Blocks の掲示は `.blocks-demo` 枠内へ収める必要がある。
//! 本 block スコープ（`.blocks-cart-dialog` 配下）に限定した属性セレクタで中和する（`contact_dialog_form.rs` と同型。`positioner` の高さで共通の位置指定祖先の高さを決め `backdrop` を追随させる構成も同型）。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use crate::blocks::dummy_assets;
use fandhe_frontend_core::{div, el, text, Node};
use fandhe_frontend_pre_styled_ui::button::{button, ButtonProps, ButtonVariant};
use fandhe_frontend_pre_styled_ui::data_list::{self, DataListOrientation, DataListProps};
use fandhe_frontend_pre_styled_ui::dialog::{self, ContentIds, DialogRole, OpenState};
use fandhe_frontend_pre_styled_ui::image::{image, ImageProps, ImageShape};
use fandhe_frontend_pre_styled_ui::native_select::{
    native_select, FieldIds, FieldProps, NativeSelectProps,
};
use fandhe_frontend_pre_styled_ui::recipe::Size;
use fandhe_frontend_pre_styled_ui::separator::{separator, SeparatorProps};
use fandhe_frontend_pre_styled_ui::text::{
    self as styled_text, TextProps, TextSize, TextVariant, TextWeight,
};

/// [`dialog::content`] の `id`（[`dialog::trigger`] の `controls` と対）。
const CONTENT_ID: &str = "blocks-cart-dialog-content";

/// [`dialog::title`] の `id`（[`dialog::content`] の `labelledby` と対）。
const TITLE_ID: &str = "blocks-cart-dialog-title";

/// 架空の商品行データ（商品名, 属性表示, 価格表示, 初期選択数量）。
/// 実在のブランド・商品・PII は含まない。
const CART_ITEMS: &[(&str, &str, &str, u8)] = &[
    (
        "エルゴノミック メッシュチェア",
        "カラー: グレー / サイズ: M",
        "¥24,800",
        1,
    ),
    (
        "ノイズキャンセリング ヘッドホン",
        "カラー: ブラック",
        "¥18,200",
        1,
    ),
];

/// 集計行（ラベル, 値）。最終行（合計）だけ [`summary`] 側で強調用の
/// `data-*` を追加する。
const SUMMARY_ROWS: &[(&str, &str)] = &[("小計", "¥43,000"), ("送料", "¥600"), ("合計", "¥43,600")];

/// 指定した初期選択数量 `selected` の 1〜5 の `<option>` 列を組み立てる
/// （`cart_two_column_summary.rs::qty_options` と同型）。
fn qty_options(selected: u8) -> Vec<Node> {
    (1..=5u8)
        .map(|n| {
            let mut attrs = vec![("value", n.to_string())];
            if n == selected {
                attrs.push(("selected", String::new()));
            }
            el(
                "option",
                attrs.iter().map(|(k, v)| (*k, v.as_str())).collect(),
                vec![text(n.to_string())],
            )
        })
        .collect()
}

/// 商品行 1 件（サムネイル + 名称/属性 + 価格/数量選択/削除）。`index` は
/// 0 始まりで、数量 `select` の一意な `id` の派生に使う
/// （`cart_two_column_summary.rs::item_row` と同型）。
fn item_row(index: usize, name: &str, attrs: &str, price: &str, qty: u8) -> Node {
    let field_id = format!("blocks-cart-dialog-qty-{}", index + 1);
    let qty_aria_label = format!("{name} の数量");
    let field = FieldProps {
        id: &field_id,
        ids: FieldIds::default(),
        disabled: true,
        invalid: false,
        required: false,
        readonly: false,
        has_helper_text: false,
    };
    div(
        vec![("class", "blocks-cart-dialog-item")],
        vec![
            image(
                &ImageProps {
                    shape: ImageShape::Rounded,
                    ..ImageProps::new(dummy_assets::PRODUCT_SRC, "")
                },
                vec![("data-blocks-cart-dialog-thumb", "")],
            ),
            div(
                vec![("class", "blocks-cart-dialog-item-body")],
                vec![
                    styled_text::text(
                        &TextProps {
                            weight: TextWeight::Medium,
                            ..TextProps::default()
                        },
                        vec![],
                        vec![text(name)],
                    ),
                    styled_text::text(
                        &TextProps {
                            variant: TextVariant::Muted,
                            size: TextSize::Sm,
                            ..TextProps::default()
                        },
                        vec![],
                        vec![text(attrs)],
                    ),
                ],
            ),
            div(
                vec![("class", "blocks-cart-dialog-item-controls")],
                vec![
                    styled_text::text(
                        &TextProps {
                            weight: TextWeight::Medium,
                            ..TextProps::default()
                        },
                        vec![],
                        vec![text(price)],
                    ),
                    native_select(
                        &NativeSelectProps::default(),
                        &field,
                        vec![("aria-label", qty_aria_label.as_str())],
                        qty_options(qty),
                    ),
                    button(
                        &ButtonProps {
                            variant: ButtonVariant::Ghost,
                            size: Size::Sm,
                            ..ButtonProps::default()
                        },
                        vec![("disabled", ""), ("data-disabled", "")],
                        vec![text("削除")],
                    ),
                ],
            ),
        ],
    )
}

/// 商品行と行間の `separator` を束ねたリスト。
fn item_list() -> Node {
    let mut children = Vec::new();
    for (index, (name, attrs, price, qty)) in CART_ITEMS.iter().enumerate() {
        if index > 0 {
            children.push(separator(&SeparatorProps::default(), vec![]));
        }
        children.push(item_row(index, name, attrs, price, *qty));
    }
    div(vec![("class", "blocks-cart-dialog-items")], children)
}

/// 集計行 1 件（`data_list::item` + `item-label` + `item-value`）。最終行
/// （合計）だけ強調用の `data-blocks-cart-dialog-total` を付与する
/// （`cart_two_column_summary.rs::summary_row` と同型）。
fn summary_row(label: &str, value: &str, emphasize: bool) -> Node {
    let attrs = if emphasize {
        vec![("data-blocks-cart-dialog-total", "")]
    } else {
        vec![]
    };
    data_list::item(
        attrs,
        vec![
            data_list::item_label(vec![], vec![text(label)]),
            data_list::item_value(vec![], vec![text(value)]),
        ],
    )
}

/// 淡い背景面の集計（小計・送料・合計）。
fn summary() -> Node {
    let last = SUMMARY_ROWS.len() - 1;
    let rows = SUMMARY_ROWS
        .iter()
        .enumerate()
        .map(|(i, (label, value))| summary_row(label, value, i == last))
        .collect();
    div(
        vec![("data-blocks-cart-dialog-summary", "")],
        vec![data_list::root(
            DataListProps {
                orientation: DataListOrientation::Horizontal,
                ..DataListProps::default()
            },
            vec![],
            rows,
        )],
    )
}

/// `cart-dialog` の Demo 本体。カートを開くボタン（右寄せ）+ 中央に開いた
/// 静的なダイアログで構成する。呼び出しごとに同一の `Node` を返す純関数。
pub fn demo() -> Node {
    div(
        vec![("class", "blocks-cart-dialog-stack")],
        vec![
            div(
                vec![("class", "blocks-cart-dialog-bar")],
                vec![dialog::trigger(
                    OpenState::Open,
                    Some(CONTENT_ID),
                    vec![
                        ("disabled", ""),
                        ("data-disabled", ""),
                        ("data-blocks-cart-dialog-open", ""),
                    ],
                    vec![text("カート（2）")],
                )],
            ),
            dialog::root(
                Size::Lg,
                OpenState::Open,
                vec![("data-blocks-cart-dialog-root", "")],
                vec![
                    dialog::backdrop(OpenState::Open, vec![], vec![]),
                    dialog::positioner(
                        OpenState::Open,
                        vec![],
                        vec![dialog::content(
                            OpenState::Open,
                            DialogRole::Dialog,
                            false,
                            ContentIds {
                                id: Some(CONTENT_ID),
                                labelledby: Some(TITLE_ID),
                                describedby: None,
                            },
                            vec![],
                            vec![
                                dialog::close_trigger(
                                    vec![
                                        ("aria-label", "閉じる"),
                                        ("disabled", ""),
                                        ("data-disabled", ""),
                                    ],
                                    vec![text("×")],
                                ),
                                dialog::title(
                                    Some(TITLE_ID),
                                    vec![],
                                    vec![text("ショッピングカート")],
                                ),
                                dialog::body(
                                    vec![("data-blocks-cart-dialog-body", "")],
                                    vec![item_list()],
                                ),
                                summary(),
                                dialog::footer(
                                    vec![],
                                    vec![button(
                                        &ButtonProps::default(),
                                        vec![
                                            ("data-blocks-cart-dialog-next", ""),
                                            ("disabled", ""),
                                            ("data-disabled", ""),
                                        ],
                                        vec![text("レジに進む")],
                                    )],
                                ),
                            ],
                        )],
                    ),
                ],
            ),
        ],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの
/// `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/cart-dialog/",
    title: "cart-dialog",
    category: BlockCategory::Cart,
    rust_source: "crates/docs-site/src/blocks/ecommerce/cart/cart_dialog.rs",
    demo_class: "blocks-cart-dialog",
    parts: &[
        Part {
            label: "Dialog",
            path: "/themes/dialog/",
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
            label: "Text",
            path: "/themes/text/",
        },
        Part {
            label: "Native Select",
            path: "/themes/native-select/",
        },
        Part {
            label: "Separator",
            path: "/themes/separator/",
        },
        Part {
            label: "Data List",
            path: "/themes/data-list/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `cart_dialog` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節と同型、`contact_dialog_form.rs` の
/// 固定オーバーレイ中和パターンを踏襲）。
const LAYOUT_CSS: &str = "\
.blocks-cart-dialog.blocks-demo {\n  overflow: visible;\n}\n\
.blocks-cart-dialog-stack {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-4);\n  container-type: inline-size;\n  container-name: blocks-cart-dialog;\n}\n\
.blocks-cart-dialog-bar {\n  display: flex;\n  justify-content: flex-end;\n}\n\
[data-blocks-cart-dialog-root] {\n  position: relative;\n}\n\
.blocks-cart-dialog [data-scope=\"dialog\"] h2 {\n  border-top: none;\n  padding-top: 0;\n  letter-spacing: normal;\n}\n\
.blocks-cart-dialog [data-scope=\"dialog\"][data-part=\"backdrop\"] {\n  position: absolute;\n  inset: 0;\n  z-index: auto;\n  border-radius: var(--fandhe-radius-lg);\n  background: var(--fandhe-color-bg-subtle);\n}\n\
.blocks-cart-dialog [data-scope=\"dialog\"][data-part=\"positioner\"] {\n  position: relative;\n  inset: auto;\n  z-index: auto;\n  width: 100%;\n  min-height: 24rem;\n  display: flex;\n  align-items: center;\n  justify-content: center;\n  padding: var(--fandhe-space-6);\n}\n\
.blocks-cart-dialog [data-scope=\"dialog\"][data-part=\"body\"] {\n  max-height: none;\n  overflow: visible;\n}\n\
.blocks-cart-dialog-items {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-4);\n}\n\
.blocks-cart-dialog-item {\n  display: flex;\n  gap: var(--fandhe-space-4);\n  align-items: flex-start;\n}\n\
[data-blocks-cart-dialog-thumb] {\n  width: 5rem;\n  height: 5rem;\n  flex: none;\n}\n\
.blocks-cart-dialog-item-body {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-1);\n  flex: 1 1 auto;\n  min-width: 0;\n}\n\
.blocks-cart-dialog-item-controls {\n  display: flex;\n  flex-direction: column;\n  align-items: flex-end;\n  gap: var(--fandhe-space-2);\n}\n\
[data-blocks-cart-dialog-summary] {\n  background: var(--fandhe-color-bg-subtle);\n  border-radius: var(--fandhe-radius-md);\n  padding: var(--fandhe-space-4);\n  margin-block-start: var(--fandhe-space-4);\n}\n\
[data-blocks-cart-dialog-summary] [data-blocks-cart-dialog-total] {\n  border-top: 1px solid var(--fandhe-color-border);\n  padding-top: var(--fandhe-space-2);\n  font-weight: var(--fandhe-font-weight-bold, 700);\n}\n\
@container blocks-cart-dialog (max-width: 36rem) {\n  \
.blocks-cart-dialog [data-scope=\"dialog\"][data-part=\"positioner\"] {\n    padding: var(--fandhe-space-2);\n  }\n  \
.blocks-cart-dialog [data-scope=\"dialog\"][data-part=\"content\"] {\n    max-width: 100%;\n  }\n  \
.blocks-cart-dialog-item {\n    flex-wrap: wrap;\n  }\n  \
.blocks-cart-dialog-item-controls {\n    align-items: flex-start;\n    width: 100%;\n  }\n  \
[data-blocks-cart-dialog-next] {\n    width: 100%;\n  }\n\
}\n";

#[cfg(test)]
mod tests {
    use super::{demo, CART_ITEMS, LAYOUT_CSS};
    use fandhe_frontend_core::render;

    fn demo_html() -> String {
        render(&demo())
    }

    #[test]
    fn demo_composes_expected_parts() {
        let html = demo_html();
        for scope in [
            "data-scope=\"dialog\" data-part=\"trigger\"",
            "data-scope=\"dialog\" data-part=\"backdrop\"",
            "data-scope=\"dialog\" data-part=\"positioner\"",
            "data-scope=\"dialog\" data-part=\"content\"",
            "data-scope=\"dialog\" data-part=\"title\"",
            "data-scope=\"dialog\" data-part=\"close-trigger\"",
            "data-scope=\"dialog\" data-part=\"body\"",
            "data-scope=\"dialog\" data-part=\"footer\"",
            "data-scope=\"image\"",
            "data-scope=\"text\"",
            "data-scope=\"field\"",
            "data-scope=\"separator\"",
            "data-scope=\"data-list\"",
            "data-scope=\"button\"",
        ] {
            assert!(html.contains(scope), "demo should contain {scope}");
        }
        assert_eq!(html.matches("<select").count(), 2);
        assert_eq!(html.matches("<option").count(), 10);
        assert_eq!(html.matches("selected=\"\"").count(), 2);
        assert_eq!(html.matches("data-scope=\"separator\"").count(), 1);
        // 削除ボタン 2 + 次へボタン 1 = 3（trigger/close-trigger は dialog スコープ）。
        assert_eq!(html.matches("data-scope=\"button\"").count(), 3);
    }

    #[test]
    fn no_form_submit_or_dead_links() {
        let html = demo_html();
        assert!(!html.contains("<form"));
        assert!(!html.contains("type=\"submit\""));
        assert!(!html.contains("src=\"data:"));
        assert!(!html.contains("<script"));
        assert!(!html.contains("href=\"#\""));
        assert!(html.contains("../../assets/blocks-demo-product.svg"));
    }

    #[test]
    fn buttons_are_type_button() {
        let html = demo_html();
        let button_count = html.matches("<button").count();
        let type_button_count = html.matches("type=\"button\"").count();
        assert_eq!(button_count, type_button_count);
        // trigger + close-trigger + 削除 2 + 次へ = 5。
        assert_eq!(button_count, 5);
    }

    #[test]
    fn all_interactive_controls_are_disabled_noop() {
        let html = demo_html();
        assert_eq!(
            html.matches("aria-controls=\"blocks-cart-dialog-content\"")
                .count(),
            1
        );
        assert_eq!(html.matches("id=\"blocks-cart-dialog-content\"").count(), 1);
        // trigger + close-trigger + 数量 select 2 + 削除 2 + レジに進む 1 = 7。
        // いずれも送信先・集計再計算を持たない静的デモのため、操作可能な
        // まま無反応にしないよう全て disabled にする（モジュール doc参照）。
        assert_eq!(html.matches(" disabled=\"\"").count(), 7);
    }

    #[test]
    fn dialog_is_open_static_and_non_modal() {
        let html = demo_html();
        assert!(html.contains("aria-modal=\"false\""));
        assert!(html.contains("data-state=\"open\""));
        assert!(!html.contains(" hidden>"));
        assert!(!html.contains(" hidden "));
    }

    #[test]
    fn select_ids_are_unique_and_labelled() {
        let html = demo_html();
        for n in 1..=2 {
            let needle = format!("id=\"blocks-cart-dialog-qty-{n}-control\"");
            assert_eq!(
                html.matches(needle.as_str()).count(),
                1,
                "expected exactly one {needle}"
            );
        }
        for (name, ..) in CART_ITEMS {
            let needle = format!("aria-label=\"{name} の数量\"");
            assert_eq!(
                html.matches(needle.as_str()).count(),
                1,
                "expected exactly one {needle}"
            );
        }
    }

    #[test]
    fn layout_css_is_safe_and_goes_full_width_on_narrow_container() {
        assert!(!LAYOUT_CSS.contains('<'));
        assert!(LAYOUT_CSS.contains("container-type: inline-size;"));
        assert!(LAYOUT_CSS.contains("@container blocks-cart-dialog (max-width: 36rem)"));
        assert!(LAYOUT_CSS.contains("position: relative;\n  inset: auto;"));
        assert!(LAYOUT_CSS.contains("max-height: none;"));
    }
}
