//! `settings-share-members` block。共有範囲・共有リンク（QR 版を並記）・メール招待・メンバー一覧の静的 Demo。部品 11 件は [`BLOCK`] の `parts` と一致させる契約。
//! `<form>`・送信先は持たない。`drop_class_attr` が `class` を除く部品の CSS フックは `data-blocks-settings-share-members-*`、素の `div` は `class`。
//! ダミー素材は [`dummy_assets::PERSON_NAMES`]・[`dummy_assets::AVATAR_SRC`]・`example.com`・`share.example.com`（実在情報なし）。
//! # 2 版と集約元 ID の対応
//! - 版 A（[`version_invited`]）: R0323。「招待したメンバーのみ」選択済みで、リンク領域は `clipboard` のみ。
//! - 版 B（[`version_link_qr`]）: R0322 と R0031 を集約（両者とも「リンクを知っている全員」の状態でしか意味を持たないため。
//!   3 版並記は規模過剰として採らない）。「リンクを知っている全員」で QR + リンク + 「リンクの権限」select の 2 列。
//! - 招待・メンバー一覧は両版で共有。静的表示にコピー完了を出すと誤解を招くため `copied: true` は並記しない。
//! # 狭幅ではレイアウトを縦積みへ回す（`@container`）
//! Demo 枠の幅はビューポート幅と一致しないため `@media` でなく `@container`（`.blocks-settings-share-members-stack` に `container-type: inline-size`）。
//! 36rem 未満でメンバー行を 3 列から 2 列（権限 select を氏名の下）に、版 B の QR とリンクを 1 列にする（`profile_detail_datalist` と同型）。
//! # 2 版の並記と見出し階層
//! [`caption`]（`heading` の `h2`）→ `card::title`（`h3`）。フックは `data-blocks-settings-share-members-caption`。
//! # `id`/ARIA の一意性（版接頭辞方式）
//! 版 A/B が同じ section 関数を再利用するため `version: &str`（`"a"`/`"b"`）で `id` を `blocks-settings-share-members-{version}-...` にする。
//! # QR コードの組み立て
//! [`qr_frame`] が [`fandhe_frontend_pre_styled_ui::qr_code::encode`] を呼び `match` で処理する。`Err` なら muted テキストを出して要素を黙って欠落させない。
//! `frame` に `aria-label="共有リンクの QR コード"` を付ける。
//! # select を閉じた状態の固定表示で置く理由
//! 無 JS では開閉が追従しないため `OpenState::Closed` 固定 + `SelectProps { disabled: true, .. }`。`positioner`/`content` は `hidden`
//! のまま出し参照先を残す。
//! # 招待ボタン・コピー配線の範囲
//! 「招待」は `clipboard` scope 外の addon で `disabled: true`。共有リンクの `clipboard::trigger` にネイティブ `disabled` は付けない（`click` が発火せず、
//! 実アプリへ組み込んでも押せなくなるため）。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use crate::blocks::dummy_assets;
use fandhe_frontend_core::{div, text, Node};
use fandhe_frontend_pre_styled_ui::avatar::{self, AvatarProps, ImageStatus};
use fandhe_frontend_pre_styled_ui::card::{self, CardProps, CardVariant};
use fandhe_frontend_pre_styled_ui::clipboard;
use fandhe_frontend_pre_styled_ui::field::{self, FieldIds, FieldProps, FieldRootProps};
use fandhe_frontend_pre_styled_ui::heading::{heading, HeadingLevel, HeadingProps, HeadingSize};
use fandhe_frontend_pre_styled_ui::input::{self, InputProps};
use fandhe_frontend_pre_styled_ui::input_group::{self, InputGroupAlign, InputGroupProps};
use fandhe_frontend_pre_styled_ui::qr_code;
use fandhe_frontend_pre_styled_ui::select::{self, OpenState, SelectProps};
use fandhe_frontend_pre_styled_ui::separator::{separator, SeparatorProps};
use fandhe_frontend_pre_styled_ui::Size;

/// 共有リンク・QR コードの値（RFC 2606 予約ドメイン、両版で共有）。
const SHARE_LINK: &str = "https://share.example.com/d/9f3a1c";

/// 閉じた状態の styled select 1 件（モジュール doc「select を閉じた状態の
/// 固定表示で置く理由」節。`card_form_footer::closed_select` と同型）。
/// `options` は `(value, label, selected)` の組。
fn closed_select(
    label_id: &str,
    content_id: &str,
    options: &[(&'static str, &'static str, bool)],
) -> Node {
    let props = SelectProps {
        disabled: true,
        ..SelectProps::default()
    };
    let selected_label = options
        .iter()
        .find(|(_, _, selected)| *selected)
        .map(|(_, label, _)| *label)
        .unwrap_or_default();
    let items: Vec<Node> = options
        .iter()
        .map(|(value, label, selected)| {
            let state = if *selected {
                OpenState::Open
            } else {
                OpenState::Closed
            };
            select::item(
                state,
                &props,
                false,
                false,
                value,
                None,
                vec![],
                vec![select::item_text(
                    state,
                    &props,
                    false,
                    false,
                    None,
                    vec![],
                    vec![text(*label)],
                )],
            )
        })
        .collect();
    select::root(
        Size::Md,
        OpenState::Closed,
        &props,
        vec![],
        vec![
            select::control(
                OpenState::Closed,
                &props,
                vec![],
                vec![select::trigger(
                    OpenState::Closed,
                    &props,
                    false,
                    Some(content_id),
                    Some(label_id),
                    vec![("data-blocks-settings-share-members-select", "")],
                    vec![
                        select::value_text(false, &props, vec![], vec![text(selected_label)]),
                        select::indicator(OpenState::Closed, &props, vec![], vec![]),
                    ],
                )],
            ),
            select::positioner(
                OpenState::Closed,
                vec![],
                vec![select::content(
                    OpenState::Closed,
                    Some(content_id),
                    Some(label_id),
                    None,
                    vec![],
                    items,
                )],
            ),
        ],
    )
}

/// 共有範囲の選択領域（`field` ラベル + 閉じた `select`）。`link_open` が
/// `true` のとき「リンクを知っている全員」（版 B）、`false` のとき
/// 「招待したメンバーのみ」（版 A）を初期選択にする（モジュール doc
/// 「2 版と集約元 ID の対応」節参照）。`version` は `id` の一意化に使う
/// （モジュール doc「`id`/ARIA の一意性」節）。
fn share_scope_section(version: &str, link_open: bool) -> Node {
    let label_id = format!("blocks-settings-share-members-{version}-scope-label");
    let content_id = format!("blocks-settings-share-members-{version}-scope-content");
    div(
        vec![("class", "blocks-settings-share-members-section")],
        vec![
            select::label(
                &SelectProps {
                    disabled: true,
                    ..SelectProps::default()
                },
                Some(label_id.as_str()),
                vec![],
                vec![text("共有範囲")],
            ),
            closed_select(
                &label_id,
                &content_id,
                &[
                    ("anyone", "リンクを知っている全員", link_open),
                    ("org", "組織内のメンバー", false),
                    ("invited", "招待したメンバーのみ", !link_open),
                ],
            ),
        ],
    )
}

/// メール招待の入力欄（`field` ラベル、`input-group`（`input type="email"`
/// と末尾 addon の「招待」ボタン）で構成する）。addon ボタンは送信先を
/// 持たないため `disabled: true`（モジュール doc「招待ボタン・コピー配線の
/// 範囲」節）。両版で共有するため `version` で `id` を一意化する。
fn invite_section(version: &str) -> Node {
    let field_id = format!("blocks-settings-share-members-{version}-invite-input");
    let field_props = FieldProps {
        id: field_id.as_str(),
        ids: FieldIds::default(),
        disabled: false,
        invalid: false,
        required: false,
        readonly: false,
        has_helper_text: false,
    };
    let group_props = InputGroupProps {
        disabled: false,
        invalid: false,
    };
    div(
        vec![("class", "blocks-settings-share-members-section")],
        vec![field::root(
            &FieldRootProps::default(),
            &field_props,
            vec![],
            vec![
                field::label(&field_props, vec![], vec![text("メールで招待")]),
                input_group::root(
                    &group_props,
                    vec![],
                    vec![
                        input::input(
                            &InputProps::default(),
                            &field_props,
                            vec![("type", "email"), ("placeholder", "you@example.com")],
                        ),
                        input_group::addon(
                            InputGroupAlign::InlineEnd,
                            &group_props,
                            vec![],
                            vec![input_group::button(
                                &InputGroupProps {
                                    disabled: true,
                                    ..group_props
                                },
                                vec![],
                                vec![text("招待")],
                            )],
                        ),
                    ],
                ),
            ],
        )],
    )
}

/// メンバー 1 行（アバター + 氏名・メール + 権限 `select`）。`version` +
/// `index` で `id` を一意化する（モジュール doc「`id`/ARIA の一意性」
/// 節）。
fn member_row(
    version: &str,
    index: usize,
    name: &'static str,
    email: String,
    perm_selected: usize,
) -> Node {
    let label_id = format!("blocks-settings-share-members-{version}-perm-{index}-label");
    let content_id = format!("blocks-settings-share-members-{version}-perm-{index}-content");
    let perms = [
        ("editor", "編集可"),
        ("viewer", "閲覧のみ"),
        ("owner", "オーナー"),
    ];
    let options: Vec<(&str, &str, bool)> = perms
        .iter()
        .enumerate()
        .map(|(i, (value, label))| (*value, *label, i == perm_selected))
        .collect();
    div(
        vec![("class", "blocks-settings-share-members-member")],
        vec![
            avatar::root(
                &AvatarProps {
                    size: Size::Md,
                    ..AvatarProps::default()
                },
                vec![("data-blocks-settings-share-members-avatar", "")],
                vec![
                    avatar::image(ImageStatus::Loaded, dummy_assets::AVATAR_SRC, name, vec![]),
                    avatar::fallback(
                        ImageStatus::Loaded,
                        vec![],
                        vec![text(name.chars().take(1).collect::<String>())],
                    ),
                ],
            ),
            div(
                vec![("class", "blocks-settings-share-members-identity")],
                vec![
                    fandhe_frontend_pre_styled_ui::text::text(
                        &fandhe_frontend_pre_styled_ui::text::TextProps::default(),
                        vec![],
                        vec![text(name)],
                    ),
                    fandhe_frontend_pre_styled_ui::text::text(
                        &fandhe_frontend_pre_styled_ui::text::TextProps {
                            variant: fandhe_frontend_pre_styled_ui::text::TextVariant::Muted,
                            size: fandhe_frontend_pre_styled_ui::text::TextSize::Sm,
                            ..fandhe_frontend_pre_styled_ui::text::TextProps::default()
                        },
                        vec![],
                        vec![text(email)],
                    ),
                ],
            ),
            div(
                vec![("data-blocks-settings-share-members-perm", "")],
                vec![
                    fandhe_frontend_pre_styled_ui::visually_hidden::root(
                        vec![],
                        vec![select::label(
                            &SelectProps {
                                disabled: true,
                                ..SelectProps::default()
                            },
                            Some(label_id.as_str()),
                            vec![],
                            vec![text("権限")],
                        )],
                    ),
                    closed_select(&label_id, &content_id, &options),
                ],
            ),
        ],
    )
}

/// メンバー一覧領域（[`member_row`] を 3 件並べる）。両版で共有する。
fn members_section(version: &str) -> Node {
    let members: Vec<Node> = dummy_assets::PERSON_NAMES[..3]
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let email = format!(
                "{}@example.com",
                name.to_lowercase()
                    .replace(' ', ".")
                    .replace(['\'', '-'], "")
            );
            member_row(version, i, name, email, if i == 0 { 2 } else { 0 })
        })
        .collect();
    div(
        vec![("class", "blocks-settings-share-members-section")],
        std::iter::once(fandhe_frontend_pre_styled_ui::text::text(
            &fandhe_frontend_pre_styled_ui::text::TextProps {
                size: fandhe_frontend_pre_styled_ui::text::TextSize::Sm,
                variant: fandhe_frontend_pre_styled_ui::text::TextVariant::Muted,
                ..fandhe_frontend_pre_styled_ui::text::TextProps::default()
            },
            vec![],
            vec![text("メンバー")],
        ))
        .chain(members)
        .collect(),
    )
}

/// 共有リンクの `clipboard` 本体（版 A の単純な共有リンク領域
/// [`share_link_section`]、版 B の QR 版共有リンク領域
/// [`share_link_qr_section`] の双方から呼ばれる共通部分。モジュール doc
/// 「招待ボタン・コピー配線の範囲」節参照。実アプリへ組み込めばコピー
/// 操作は機能する）。
fn clipboard_block(version: &str) -> Node {
    let input_id = format!("blocks-settings-share-members-{version}-link-input");
    clipboard::root(
        SHARE_LINK,
        false,
        vec![],
        vec![
            clipboard::label(
                false,
                Some(input_id.as_str()),
                vec![],
                vec![text("共有リンク")],
            ),
            clipboard::control(
                false,
                vec![],
                vec![
                    clipboard::input(SHARE_LINK, false, vec![("id", input_id.as_str())]),
                    // ネイティブ `disabled` は付与しない（モジュール doc「招待ボタン・
                    // コピー配線の範囲」節参照。実アプリへ組み込んだ際にクリック
                    // イベント自体が発火しなくなるのを避けるため）。
                    clipboard::trigger(
                        false,
                        vec![],
                        vec![
                            clipboard::indicator(false, false, vec![], vec![text("コピー")]),
                            clipboard::indicator(true, false, vec![], vec![text("コピー済み")]),
                        ],
                    ),
                ],
            ),
        ],
    )
}

/// 共有リンクとコピー操作の領域（版 A、単純な `clipboard` のみ）。
fn share_link_section(version: &str) -> Node {
    div(
        vec![("class", "blocks-settings-share-members-section")],
        vec![clipboard_block(version)],
    )
}

/// 「リンクの権限」select（版 B のみ、R0031 差分）。可視ラベル付きの
/// 閉じた select 1 件（初期選択「閲覧のみ」）。
fn link_permission_select(version: &str) -> Node {
    let label_id = format!("blocks-settings-share-members-{version}-link-perm-label");
    let content_id = format!("blocks-settings-share-members-{version}-link-perm-content");
    div(
        vec![],
        vec![
            select::label(
                &SelectProps {
                    disabled: true,
                    ..SelectProps::default()
                },
                Some(label_id.as_str()),
                vec![],
                vec![text("リンクの権限")],
            ),
            closed_select(
                &label_id,
                &content_id,
                &[("viewer", "閲覧のみ", true), ("editor", "編集可", false)],
            ),
        ],
    )
}

/// 共有リンクの QR コード（モジュール doc「QR コードの組み立て」節参照）。
/// `encode` が失敗した場合は muted テキストへ差し替え、黙って要素を
/// 欠落させない。
fn qr_frame() -> Node {
    match qr_code::encode(SHARE_LINK, qr_code::ErrorCorrectionLevel::M) {
        Ok(matrix) => qr_code::root(
            Size::Md,
            vec![("data-blocks-settings-share-members-qr", "")],
            vec![qr_code::frame(
                &matrix,
                qr_code::DEFAULT_QUIET_ZONE,
                Some("共有リンクの QR コード"),
                vec![],
                vec![qr_code::pattern(
                    &matrix,
                    qr_code::DEFAULT_QUIET_ZONE,
                    vec![],
                )],
            )],
        ),
        Err(_) => fandhe_frontend_pre_styled_ui::text::text(
            &fandhe_frontend_pre_styled_ui::text::TextProps {
                variant: fandhe_frontend_pre_styled_ui::text::TextVariant::Muted,
                size: fandhe_frontend_pre_styled_ui::text::TextSize::Sm,
                ..fandhe_frontend_pre_styled_ui::text::TextProps::default()
            },
            vec![],
            vec![text("QR コードを生成できませんでした。")],
        ),
    }
}

/// 共有リンクとコピー操作の領域（版 B、QR コード + `clipboard` + リンクの
/// 権限 select の 2 列。モジュール doc「2 版と集約元 ID の対応」節参照）。
fn share_link_qr_section(version: &str) -> Node {
    div(
        vec![("class", "blocks-settings-share-members-section")],
        vec![div(
            vec![("class", "blocks-settings-share-members-link-row")],
            vec![
                qr_frame(),
                div(
                    vec![("class", "blocks-settings-share-members-link-fields")],
                    vec![clipboard_block(version), link_permission_select(version)],
                ),
            ],
        )],
    )
}

/// 版のキャプション（見出し）。`h2`（カード表題 `h3` の親階層）として
/// 構造化する（`settings_integration_detail.rs::caption` と同型のパターン、
/// モジュール doc「2 版の並記と見出し階層」節参照）。`heading` は `class`
/// を `drop_class_attr` 経由で除去するため、スタイルフックには
/// `data-blocks-settings-share-members-caption` を使う。
fn caption(label: &'static str) -> Node {
    heading(
        HeadingLevel::H2,
        &HeadingProps {
            size: HeadingSize::Sm,
            ..HeadingProps::default()
        },
        vec![("data-blocks-settings-share-members-caption", "")],
        vec![text(label)],
    )
}

/// 版 A/B 共通のカード骨格（ヘッダー + 4 領域の縦積み、`separator` 区切り）。
/// `link_section` に版ごとの共有リンク領域（[`share_link_section`] または
/// [`share_link_qr_section`]）を渡す。
fn share_card(version: &str, link_open: bool, link_section: Node) -> Node {
    card::root(
        CardProps::from(CardVariant::Outline),
        vec![("data-blocks-settings-share-members-card", "")],
        vec![
            card::header(
                vec![],
                vec![
                    card::title(vec![], vec![text("共有設定")]),
                    card::description(
                        vec![],
                        vec![text("このファイルを共有する範囲とメンバーを管理します。")],
                    ),
                ],
            ),
            card::body(
                vec![],
                vec![
                    share_scope_section(version, link_open),
                    separator(&SeparatorProps::default(), vec![]),
                    invite_section(version),
                    separator(&SeparatorProps::default(), vec![]),
                    members_section(version),
                    separator(&SeparatorProps::default(), vec![]),
                    link_section,
                ],
            ),
        ],
    )
}

/// 版 A（招待制、R0323 主参照）。
fn version_invited() -> Node {
    div(
        vec![("class", "blocks-settings-share-members-version")],
        vec![
            caption("招待したメンバーのみ"),
            share_card("a", false, share_link_section("a")),
        ],
    )
}

/// 版 B（リンク公開制、R0322 の QR コード + R0031 の読み取りリンク権限）。
fn version_link_qr() -> Node {
    div(
        vec![("class", "blocks-settings-share-members-version")],
        vec![
            caption("リンクを知っている全員（QR コード付き）"),
            share_card("b", true, share_link_qr_section("b")),
        ],
    )
}

/// `settings-share-members` の Demo 本体（版 A/B を並記。呼び出しごとに
/// 同一の `Node` を返す純関数、モジュール doc「2 版と集約元 ID の対応」
/// 節参照）。
pub fn demo() -> Node {
    div(
        vec![("class", "blocks-settings-share-members-stack")],
        vec![version_invited(), version_link_qr()],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの
/// `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/settings-share-members/",
    title: "settings-share-members",
    category: BlockCategory::Settings,
    rust_source: "crates/docs-site/src/blocks/application/settings/settings_share_members.rs",
    demo_class: "blocks-settings-share-members",
    parts: &[
        Part {
            label: "Card",
            path: "/themes/card/",
        },
        Part {
            label: "Select",
            path: "/themes/select/",
        },
        Part {
            label: "Input Group",
            path: "/themes/input-group/",
        },
        Part {
            label: "Input",
            path: "/themes/input/",
        },
        Part {
            label: "Text",
            path: "/themes/text/",
        },
        Part {
            label: "Avatar",
            path: "/themes/avatar/",
        },
        Part {
            label: "Clipboard",
            path: "/themes/clipboard/",
        },
        Part {
            label: "Separator",
            path: "/themes/separator/",
        },
        Part {
            label: "Field",
            path: "/themes/field/",
        },
        Part {
            label: "Heading",
            path: "/themes/heading/",
        },
        Part {
            label: "QR Code",
            path: "/themes/qr-code/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `settings_share_members` 固有のレイアウト規則（`--fandhe-*` トークンの
/// み使用）。
const LAYOUT_CSS: &str = "\
.blocks-settings-share-members-stack {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-12);\n  container-type: inline-size;\n  container-name: blocks-settings-share-members;\n}\n\
.blocks-settings-share-members-version {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-4);\n}\n\
.blocks-settings-share-members-section {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-3);\n}\n\
.blocks-settings-share-members-member {\n  display: grid;\n  grid-template-columns: auto 1fr auto;\n  align-items: center;\n  gap: var(--fandhe-space-3);\n}\n\
.blocks-settings-share-members-identity {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-1);\n  min-width: 0;\n}\n\
.blocks-settings-share-members-link-row {\n  display: grid;\n  grid-template-columns: auto 1fr;\n  align-items: start;\n  gap: var(--fandhe-space-4);\n}\n\
.blocks-settings-share-members-link-fields {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-3);\n  min-width: 0;\n}\n\
[data-scope=\"heading\"][data-blocks-settings-share-members-caption] {\n  border-top: none;\n  padding-top: 0;\n  margin: 0;\n  font-size: var(--fandhe-font-font-size-sm);\n  color: var(--fandhe-color-fg-muted);\n}\n\
[data-scope=\"select\"][data-part=\"trigger\"][data-blocks-settings-share-members-select][data-disabled] {\n  opacity: 1;\n  cursor: default;\n}\n\
@container blocks-settings-share-members (max-width: 36rem) {\n  \
.blocks-settings-share-members-member {\n    grid-template-columns: auto 1fr;\n  }\n  \
[data-blocks-settings-share-members-perm] {\n    grid-column: 2;\n  }\n  \
.blocks-settings-share-members-link-row {\n    grid-template-columns: 1fr;\n  }\n\
}\n";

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
            "data-scope=\"select\"",
            "data-scope=\"input-group\"",
            "data-scope=\"avatar\"",
            "data-scope=\"clipboard\"",
            "data-scope=\"separator\"",
            "data-scope=\"field\"",
            "data-scope=\"text\"",
            "data-scope=\"heading\"",
            "data-scope=\"qr-code\"",
        ] {
            assert!(html.contains(scope), "demo should contain {scope}");
        }
        assert!(html.contains("data-part=\"input\""));
        // メンバー行 3 件 x 版 2 件分の権限 select フック。
        assert_eq!(
            html.matches("data-blocks-settings-share-members-perm=")
                .count(),
            6
        );
    }

    #[test]
    fn demo_has_two_versions_with_distinct_ids() {
        let html = demo_html();
        assert!(html.contains(r#"id="blocks-settings-share-members-a-scope-label""#));
        assert!(html.contains(r#"id="blocks-settings-share-members-b-scope-label""#));
        assert!(html.contains(r#"id="blocks-settings-share-members-a-link-input""#));
        assert!(html.contains(r#"id="blocks-settings-share-members-b-link-input""#));
    }

    #[test]
    fn qr_version_renders_qr_frame_with_label_and_no_copied_state() {
        let html = demo_html();
        assert!(html.contains("data-scope=\"qr-code\" data-part=\"frame\""));
        assert_eq!(
            html.matches("aria-label=\"共有リンクの QR コード\"")
                .count(),
            1
        );
        assert_eq!(html.matches("data-copied").count(), 0);
    }

    #[test]
    fn link_qr_version_selects_anyone_and_viewer_link_permission() {
        let html = demo_html();
        assert!(html.contains("リンクを知っている全員"));
        assert!(html.contains("リンクの権限"));
        assert!(html.contains("閲覧のみ"));
    }

    #[test]
    fn no_form_submit_or_dead_links() {
        let html = demo_html();
        assert!(!html.contains("<form"));
        assert!(!html.contains("type=\"submit\""));
        assert!(!html.contains("<script"));
        assert!(!html.contains("href=\"#\""));
        assert!(!html.contains("src=\"data:"));
        assert!(html.contains("../../assets/blocks-demo-avatar.svg"));
    }

    #[test]
    fn layout_css_is_safe_and_stacks_on_narrow_container() {
        assert!(!LAYOUT_CSS.contains('<'));
        assert!(LAYOUT_CSS.contains("container-type: inline-size;"));
        assert!(LAYOUT_CSS.contains("@container blocks-settings-share-members (max-width: 36rem)"));
        assert!(LAYOUT_CSS.contains(
            ".blocks-settings-share-members-link-row {\n    grid-template-columns: 1fr;"
        ));
    }

    #[test]
    fn selects_are_closed_and_disabled() {
        let html = demo_html();
        // 版 A: 共有範囲 1 + 権限 3 = 4 個。版 B: 共有範囲 1 + 権限 3 +
        // リンクの権限 1 = 5 個。合計 9 個の select trigger がすべて disabled。
        assert_eq!(
            html.matches("data-blocks-settings-share-members-select")
                .count(),
            9
        );
        assert!(html.contains(r#"aria-expanded="false""#));
    }

    #[test]
    fn share_link_uses_reserved_example_domain() {
        let html = demo_html();
        assert!(html.contains("share.example.com"));
    }

    #[test]
    fn layout_root_class_differs_from_demo_class() {
        let html = demo_html();
        assert!(html.contains("class=\"blocks-settings-share-members-stack\""));
        assert_ne!(
            super::BLOCK.demo_class,
            "blocks-settings-share-members-stack"
        );
    }
}
