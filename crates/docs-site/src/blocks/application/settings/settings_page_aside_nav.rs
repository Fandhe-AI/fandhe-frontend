//! `settings-page-aside-nav` block（Application / Settings）。上段にナビバー、その下にページ見出し（アバター +
//! 氏名/メール + プランバッジ）、下段を「左ナビ + 本文」の 2 カラムへ分割する設定ページの骨格を組み立てる。
//!
//! - 使用部品: `navigation-menu` / `nav-list` / `avatar` / `heading` / `text` / `badge` / `card` / `field` / `input` /
//!   `input-group` / `native-select` / `toggle-group` / `table` / `button` / `checkbox` / `separator` の 16 部品
//!   （[`BLOCK`] の `parts` に一致させる契約、`blocks_contract.rs` が検証）。
//! - `class` と `data-*`: `card::root`/`field::root`/`button::button`/`avatar::root`/`toggle_group::root_with_props`/
//!   `native_select::native_select`/`input_group::root`/`table::root`/`nav_list::root` は `drop_class_attr` で `class` を
//!   除去するため、CSS フックは `data-blocks-settings-page-aside-nav-*`（左ナビは `-aside`）。`navigation_menu` の各パーツと
//!   素の `div`/`card::header|body|footer` は `class="blocks-settings-page-aside-nav-*"` が効く。
//! - 狭幅: `.blocks-settings-page-aside-nav-stack` に `container-type: inline-size` を宣言し、`@container` でコンテナ幅
//!   `36rem` 未満なら 2 カラム grid を 1 列へ、左ナビ（`nav_list::list`）を横並び（折り返し）へ切り替える。Demo 枠の幅は約
//!   `43rem` が上限（`.docs-content` `max-width: 46rem` − `.blocks-demo` の左右 padding 各 `1.5rem`）で、これを超える閾値では
//!   2 カラムに到達できない。
//! - 氏名の `heading(HeadingLevel::H2, ...)` は `.docs-content h2`（`site_theme.rs`）の罫線を継承しないよう、
//!   `.blocks-settings-page-aside-nav-identity h2` へ `border-top: none; padding-top: 0; letter-spacing: normal;` を当てる。
//! - 請求周期の `toggle-group` は無 JS で選択が変わらないため `ToggleGroupProps.disabled: true`。タイムゾーンの
//!   `native_select` は JS 無しでも機能するため `disabled` を付けない。
//! - `<form>` を使わない（保存・変更ボタンは既定 `type="button"`）。リンク先は `href="#"` を使わず、ラベルに対応する実在 URL
//!   （[`NAVBAR_LINKS`]/[`ASIDE_NAV_LINKS`]）を個別に張る（全項目を [`REPO`] へ揃えるとラベルと遷移先が食い違う）。
//! - ダミー素材: 氏名は `dummy_assets::PERSON_NAMES`、メールは `example.com`、アバターは [`dummy_assets::AVATAR_SRC`]。
//!   実在の人物・企業・PII・クレデンシャルを含まない。
//!
//! # 版 A / 版 B と集約元の対応
//!
//! 単一 [`demo`] 内に版 A・版 B を縦に並記し、版見出しは `heading` H2 + [`version_title`] の
//! `data-blocks-settings-page-aside-nav-version-title` 属性で TOC 混入を回避する（H2 の理由は「版見出しは H2」節）。
//!
//! - **版 A（R0656 + R0661 + R0662）**: 左ナビ + 本文 2 カラムの本文を、プロフィール / プラン / 通知 / 危険な操作の 4 カード
//!   （積み上げ 4 カード + 削除、R0662）へ拡張する。通知カードは配信先 `checkbox` 3 件を checked 2 + unchecked 1 で静的表示する（R0661）。
//! - **版 B（R0657）**: カード枠を持たず、プロフィール / 通知 / 危険な操作の 3 セクションを `separator::separator` 2 本で区切る。
//!   左ナビは再掲しない（`nav` ランドマーク `aria-label="設定項目"` の重複と現在項目マーカーの二重化を避ける）。
//!   各セクションの中身（[`profile_fields`]/[`notification_fields`]/[`danger_body`]）は版 A と共有する。
//!
//! # id の一意化（版 A / 版 B で同じフィールドを再利用するため）
//!
//! [`profile_fields`]/[`notification_checkbox`] は `id_prefix: &str` を取り、フィールド `id`（[`field_id`]）・checkbox `id` へ
//! `-a-`/`-b-` を埋め込んで版間の `id` 重複を防ぐ（`blocks_contract.rs` の id 重複禁止検査）。
//!
//! # 通知 checkbox をネイティブ disabled にする理由
//!
//! 有効な `checkbox::hidden_input` は JS なしでもブラウザが `checked` を切り替えるが、`control`/`indicator` の見た目は SSR の
//! `checked` から固定生成され追従しない（`settings_notification_matrix` と同型）。[`CheckboxProps`] の `disabled: true` を全
//! checkbox で共有する。既定の `opacity: 0.5` + `cursor: not-allowed` は中和しない（中和すると操作可能に見えて反応しない不整合になる）。
//!
//! # `separator` は版 B のみで使う
//!
//! [`variant_b_main`] だけが `separator::separator`（既定 `Horizontal`/`Solid`）を 2 本使う。版 A はカード枠（`card::root`）が区切りを兼ねる。
//!
//! # 版見出しは H2（子見出しとの階層整合）
//!
//! [`version_title`] は H2 を使う（`settings_integrations_list::version_title` は H3 だが、あちらは版の下に固定見出しを持たない）。
//! 版 A の各カード見出し（`card::title`、`<h3>` 固定）と版 B の各セクション見出し（[`plain_section`] 内の H3）が版見出し直下の
//! 子見出しになるため、版見出しを H3 にすると階層に表れない。
//!
//! # 構成
//!
//! 1. **ナビバー**: `navigation_menu::root`（リンク項目のみで `item` + `link` を使う。[`header_mega_menu`] の閉じた `trigger` 回避と同じ理由）
//! 2. **ページ見出し**: `avatar`（`Size::Lg`）+ 氏名（`heading` H2）/ メール（`text`）+ プランバッジ
//! 3. **左ナビ**: `nav_list`（[`footer_inline_nav::primary_nav`] と同型。現在項目の扱いは次節）
//! 4. **本文（版 A）**: プロフィール（表示名・ユーザー名・タイムゾーン・アバター変更）+ プラン（請求周期 toggle-group + 利用状況 table）
//!    + 通知（配信先 `checkbox` 3 件）+ 危険な操作（説明 + 削除ボタン）
//!
//! [`header_mega_menu`]: super::super::super::marketing::header::header_mega_menu
//! [`footer_inline_nav::primary_nav`]: super::super::super::marketing::footer::footer_inline_nav
//!
//! # 左ナビの現在項目は `aria-current` を実在外部リンクへ付けない
//!
//! 「プロフィール」のリンク先は実在する GitHub のプロフィール設定ページで、閲覧者が見ているのは docs サイトのデモページのため、
//! `aria-current="page"` も非表示の現在地テキスト（"(current)"）も遷移先と矛盾した情報を支援技術に与える。`nav_list::link` へは
//! 常に `current: false` を渡し、強調は `data-blocks-settings-page-aside-nav-current` 属性（[`LAYOUT_CSS`]、見た目だけの装飾）で表す。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use crate::blocks::dummy_assets;
use fandhe_frontend_core::{div, text, Node};
use fandhe_frontend_pre_styled_ui::avatar::{self, AvatarProps, ImageStatus};
use fandhe_frontend_pre_styled_ui::badge::{badge, BadgeProps, BadgeVariant};
use fandhe_frontend_pre_styled_ui::button::{button, ButtonProps, ButtonVariant};
use fandhe_frontend_pre_styled_ui::card::{self, CardProps};
use fandhe_frontend_pre_styled_ui::checkbox::{self, CheckboxProps, CheckedState};
use fandhe_frontend_pre_styled_ui::field::{
    self, FieldIds, FieldOrientation, FieldProps, FieldRootProps,
};
use fandhe_frontend_pre_styled_ui::heading::{heading, HeadingLevel, HeadingProps, HeadingSize};
use fandhe_frontend_pre_styled_ui::input::{self, InputProps};
use fandhe_frontend_pre_styled_ui::input_group::{self, InputGroupAlign, InputGroupProps};
use fandhe_frontend_pre_styled_ui::native_select::{self, NativeSelectProps};
use fandhe_frontend_pre_styled_ui::nav_list;
use fandhe_frontend_pre_styled_ui::navigation_menu::{self, NavigationMenuProps, OpenState};
use fandhe_frontend_pre_styled_ui::recipe::Size;
use fandhe_frontend_pre_styled_ui::separator::{separator, SeparatorProps};
use fandhe_frontend_pre_styled_ui::table::{self, TableProps, TableVariant};
use fandhe_frontend_pre_styled_ui::text::{self as styled_text, TextProps, TextSize, TextVariant};
use fandhe_frontend_pre_styled_ui::toggle_group::{self, ToggleGroupProps, ToggleGroupVariant};
use fandhe_frontend_pre_styled_ui::ColorPalette;

/// 実在の GitHub リポジトリへの固定外部 URL（`href="#"` 等の非実在リンクを
/// 避けるための方針、`navbar_two_row`/`footer_inline_nav` と同型）。
const REPO: &str = "https://github.com/Fandhe-AI/fandhe-frontend";

/// アプリのナビバー 4 項目のラベルと遷移先。全項目が `REPO` 直下へ揃うと
/// ラベルと遷移先が食い違う（Codex レビュー指摘、`footer_inline_nav::
/// NAV_LINKS` と同じ是正）ため、ラベルの意味に対応する実在サブパスへ
/// 個別に張る。「設定」は当初リポジトリの `/settings`（管理権限を持つ
/// メンバーのみ閲覧できる）を指していたが、管理権限のない閲覧者には機能
/// しない（Codex レビュー指摘）ため、常にアクセス可能な GitHub 個人設定の
/// ランディングページへ変更した（`ASIDE_NAV_LINKS` の「プロフィール」と
/// 同一 URL になるが、両者は別ナビ内の別項目であり、いずれも「閲覧者
/// 自身が実際に開ける設定系ページ」という意味は保たれる）。
const NAVBAR_LINKS: &[(&str, &str, &str)] = &[
    ("home", "ホーム", REPO),
    (
        "projects",
        "プロジェクト",
        "https://github.com/Fandhe-AI/fandhe-frontend/projects",
    ),
    (
        "reports",
        "レポート",
        "https://github.com/Fandhe-AI/fandhe-frontend/pulse",
    ),
    ("settings", "設定", "https://github.com/settings/profile"),
];

/// 左ナビ（設定項目）5 件のラベルと遷移先。GitHub の実在する設定系ページ
/// （`github.com/settings/*`）へラベルの意味を合わせる。「危険な操作」は
/// 当初リポジトリの `/settings`（管理権限を持つメンバーのみ閲覧できる）を
/// 指していたが、管理権限のない閲覧者には機能しない（Codex レビュー指摘）
/// ため、GitHub 個人アカウント設定のうち誰でも自分のアカウントで開ける
/// `/settings/admin`（Account ページ、末尾に Delete account = Danger Zone
/// を含む）へ変更した。「プロフィール」の `/settings/profile` とは別の
/// 実在 URL であり、ラベルと遷移先が対応する（2 度目の Codex レビュー
/// 指摘: 「プロフィール」と同一 URL のままではラベルに対応する遷移先が
/// 無い）。現在項目（「プロフィール」）に `aria-current` を付けない理由・
/// 視覚的な現在地強調の方法は「左ナビの現在項目は `aria-current` を実在
/// 外部リンクへ付けない」節参照。
const ASIDE_NAV_LINKS: &[(&str, &str, bool)] = &[
    ("プロフィール", "https://github.com/settings/profile", true),
    ("アカウント", "https://github.com/settings/security", false),
    ("プラン", "https://github.com/settings/billing", false),
    ("通知", "https://github.com/settings/notifications", false),
    ("危険な操作", "https://github.com/settings/admin", false),
];

/// フィールド id の共通接頭辞を付ける小さなヘルパ（綴り間違い防止、
/// `contact_centered_form::field_id` と同型）。`id_prefix` は版 A/版 B の
/// `id` 衝突を避けるための追加接頭辞（モジュール doc「id の一意化」節
/// 参照）。
fn field_id(id_prefix: &str, suffix: &str) -> String {
    format!("settings-page-aside-nav-{id_prefix}-{suffix}")
}

/// 縦積み（label 上・control 下）の共通 orientation。
fn vertical() -> FieldRootProps {
    FieldRootProps {
        orientation: FieldOrientation::Vertical,
    }
}

/// ユーザー名 `input_group` の共通 props（無効化・不正値なし）。
/// [`InputGroupProps`] は `Default` を実装しないため、明示構築する
/// （`hero_install_command::instance_b` と同型の判断）。
fn username_group_props() -> InputGroupProps {
    InputGroupProps {
        disabled: false,
        invalid: false,
    }
}

/// アプリのナビバー（`navigation_menu`、trigger を持たないリンク項目
/// 4 件のみ。モジュール doc「構成」節 1.）。
fn app_navbar() -> Node {
    let props = NavigationMenuProps::default();
    let children: Vec<Node> = NAVBAR_LINKS
        .iter()
        .map(|(value, label, href)| {
            navigation_menu::item(
                OpenState::Closed,
                false,
                &props,
                value,
                vec![],
                vec![navigation_menu::link(
                    href,
                    false,
                    vec![],
                    vec![text(*label)],
                )],
            )
        })
        .collect();
    navigation_menu::root(
        &props,
        "アプリケーション",
        vec![("class", "blocks-settings-page-aside-nav-navbar")],
        vec![navigation_menu::list(&props, vec![], children)],
    )
}

/// ページ見出し（アバター + 氏名/メール + プランバッジ、モジュール doc
/// 「構成」節 2.）。
fn page_heading(name: &'static str, email: &'static str) -> Node {
    div(
        vec![("class", "blocks-settings-page-aside-nav-heading")],
        vec![
            avatar::root(
                &AvatarProps {
                    size: Size::Lg,
                    ..AvatarProps::default()
                },
                vec![],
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
                vec![("class", "blocks-settings-page-aside-nav-identity")],
                vec![
                    heading(
                        HeadingLevel::H2,
                        &HeadingProps::default(),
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
                        vec![text(email)],
                    ),
                ],
            ),
            badge(
                &BadgeProps {
                    variant: BadgeVariant::Subtle,
                    ..BadgeProps::default()
                },
                vec![],
                vec![text("Pro プラン")],
            ),
        ],
    )
}

/// 左ナビ（設定項目、モジュール doc「構成」節 3.）。「プロフィール」だけ
/// 現在項目とする（`footer_inline_nav::primary_nav` と同型のリンク列
/// 組み立て）が、`nav_list::link` の `current` 引数には常に `false` を渡し
/// `aria-current` は付けない。ここでの `highlighted` は「プロフィール」を
/// 視覚的に目立たせるだけの装飾フラグであり、`data-blocks-settings-page-
/// aside-nav-current` 属性（[`LAYOUT_CSS`]）のみに反映する。支援技術向け
/// の現在地ラベルは付けない（理由は「左ナビの現在項目は `aria-current` を
/// 実在外部リンクへ付けない」節参照。非表示テキストによる代替も同節の
/// 2 度目の指摘により不採用）。
fn aside_nav() -> Node {
    let children: Vec<Node> = ASIDE_NAV_LINKS
        .iter()
        .map(|(label, href, highlighted)| {
            let link_attrs = if *highlighted {
                vec![("data-blocks-settings-page-aside-nav-current", "")]
            } else {
                vec![]
            };
            nav_list::item(
                vec![],
                vec![nav_list::link(href, false, link_attrs, vec![text(*label)])],
            )
        })
        .collect();
    nav_list::root(
        "設定項目",
        vec![("data-blocks-settings-page-aside-nav-aside", "")],
        vec![nav_list::list(vec![], children)],
    )
}

/// プロフィールフィールド一式（表示名・ユーザー名・タイムゾーン・
/// アバター変更、モジュール doc「構成」節 4.）。版 A（`profile_card`）・
/// 版 B（[`variant_b_main`]）の双方から `id_prefix` を変えて呼ばれる
/// （モジュール doc「id の一意化」節参照）。
fn profile_fields(id_prefix: &str) -> Vec<Node> {
    let display_name_id = field_id(id_prefix, "display-name");
    let username_id = field_id(id_prefix, "username");
    let timezone_id = field_id(id_prefix, "timezone");
    let display_name = FieldProps {
        id: &display_name_id,
        ids: FieldIds::default(),
        disabled: false,
        invalid: false,
        required: true,
        readonly: false,
        has_helper_text: false,
    };
    let username = FieldProps {
        id: &username_id,
        ids: FieldIds::default(),
        disabled: false,
        invalid: false,
        required: true,
        readonly: false,
        has_helper_text: false,
    };
    let timezone = FieldProps {
        id: &timezone_id,
        ids: FieldIds::default(),
        disabled: false,
        invalid: false,
        required: false,
        readonly: false,
        has_helper_text: false,
    };

    vec![
        field::root(
            &vertical(),
            &display_name,
            vec![],
            vec![
                field::label(&display_name, vec![], vec![text("表示名")]),
                input::input(
                    &InputProps::default(),
                    &display_name,
                    vec![("type", "text"), ("value", "Kwame Boateng")],
                ),
            ],
        ),
        field::root(
            &vertical(),
            &username,
            vec![],
            vec![
                field::label(&username, vec![], vec![text("ユーザー名")]),
                input_group::root(
                    &username_group_props(),
                    vec![],
                    vec![
                        input_group::addon(
                            InputGroupAlign::InlineStart,
                            &username_group_props(),
                            vec![],
                            vec![input_group::text(vec![], vec![text("@")])],
                        ),
                        input::input(
                            &InputProps::default(),
                            &username,
                            vec![("type", "text"), ("value", "kwame-boateng")],
                        ),
                    ],
                ),
            ],
        ),
        field::root(
            &vertical(),
            &timezone,
            vec![],
            vec![
                field::label(&timezone, vec![], vec![text("タイムゾーン")]),
                native_select::native_select(
                    &NativeSelectProps::default(),
                    &timezone,
                    vec![],
                    vec![
                        // Asia/Tokyo は夏時間を持たないため固定オフセット表記で
                        // 通年正しいが、Europe/London・America/New_York は夏時間で
                        // オフセットが変動する（London: UTC+0/+1、New_York:
                        // UTC-5/-4）ため固定オフセットを付けない
                        // （Codex レビュー指摘: 通年不正確な固定表記の是正）。
                        select_option("Asia/Tokyo", "Asia/Tokyo（UTC+9）"),
                        select_option("Europe/London", "Europe/London"),
                        select_option("America/New_York", "America/New_York"),
                    ],
                ),
            ],
        ),
        div(
            vec![("class", "blocks-settings-page-aside-nav-avatar-row")],
            vec![
                avatar::root(
                    &AvatarProps {
                        size: Size::Sm,
                        ..AvatarProps::default()
                    },
                    vec![],
                    vec![
                        avatar::image(
                            ImageStatus::Loaded,
                            dummy_assets::AVATAR_SRC,
                            "Kwame Boateng",
                            vec![],
                        ),
                        avatar::fallback(ImageStatus::Loaded, vec![], vec![text("K")]),
                    ],
                ),
                button(
                    &ButtonProps {
                        variant: ButtonVariant::Outline,
                        size: Size::Sm,
                        ..ButtonProps::default()
                    },
                    vec![],
                    vec![text("画像を変更")],
                ),
            ],
        ),
    ]
}

/// プロフィールカード（版 A、モジュール doc「構成」節 4.）。
fn profile_card() -> Node {
    card::root(
        CardProps::default(),
        vec![("data-blocks-settings-page-aside-nav-card", "")],
        vec![
            card::header(
                vec![],
                vec![
                    card::title(vec![], vec![text("プロフィール")]),
                    card::description(
                        vec![],
                        vec![text("表示名・ユーザー名・タイムゾーンを設定します。")],
                    ),
                ],
            ),
            card::body(
                vec![],
                vec![div(
                    vec![("class", "blocks-settings-page-aside-nav-fields")],
                    profile_fields("a"),
                )],
            ),
            card::footer(
                vec![("class", "blocks-settings-page-aside-nav-actions")],
                vec![
                    button(&ButtonProps::default(), vec![], vec![text("保存")]),
                    button(
                        &ButtonProps {
                            variant: ButtonVariant::Ghost,
                            ..ButtonProps::default()
                        },
                        vec![],
                        vec![text("キャンセル")],
                    ),
                ],
            ),
        ],
    )
}

/// `<option>` 1 件（`native_select` の子 `Node`）。
fn select_option(value: &str, label: &str) -> Node {
    fandhe_frontend_core::el("option", vec![("value", value)], vec![text(label)])
}

/// プランカード（請求周期 toggle-group + 利用状況 table、モジュール doc
/// 「構成」節 4.）。
fn plan_card() -> Node {
    let toggle_props = ToggleGroupProps {
        disabled: true,
        ..ToggleGroupProps::default()
    };
    let toggle = toggle_group::root_with_props(
        Size::Sm,
        ToggleGroupVariant::Outline,
        ColorPalette::Accent,
        &toggle_props,
        None,
        vec![("aria-label", "請求周期")],
        vec![
            toggle_group::item(
                &toggle_props,
                true,
                false,
                false,
                "monthly",
                vec![],
                vec![text("月払い")],
            ),
            toggle_group::item(
                &toggle_props,
                false,
                false,
                false,
                "yearly",
                vec![],
                vec![text("年払い")],
            ),
        ],
    );

    let usage_table = table::root(
        TableProps {
            variant: TableVariant::Outline,
            ..TableProps::default()
        },
        vec![("data-blocks-settings-page-aside-nav-table", "")],
        vec![
            table::caption(vec![], vec![text("利用状況")]),
            table::header(
                vec![],
                vec![table::row(
                    vec![],
                    vec![
                        table::column_header(vec![], vec![text("項目")]),
                        table::column_header(vec![], vec![text("現在")]),
                        table::column_header(vec![], vec![text("上限")]),
                    ],
                )],
            ),
            table::body(
                vec![],
                vec![
                    usage_row("プロジェクト数", "12", "50"),
                    usage_row("メンバー数", "6", "20"),
                    usage_row("ストレージ", "18 GB", "100 GB"),
                ],
            ),
        ],
    );

    card::root(
        CardProps::default(),
        vec![("data-blocks-settings-page-aside-nav-card", "")],
        vec![
            card::header(
                vec![("data-has-action", "")],
                vec![
                    card::title(vec![], vec![text("プラン")]),
                    card::action(
                        vec![],
                        vec![badge(
                            &BadgeProps {
                                variant: BadgeVariant::Outline,
                                ..BadgeProps::default()
                            },
                            vec![],
                            vec![text("現在: Pro")],
                        )],
                    ),
                ],
            ),
            card::body(
                vec![],
                vec![div(
                    vec![("class", "blocks-settings-page-aside-nav-fields")],
                    vec![toggle, usage_table],
                )],
            ),
            card::footer(
                vec![("class", "blocks-settings-page-aside-nav-actions")],
                vec![button(
                    &ButtonProps::default(),
                    vec![],
                    vec![text("プランを変更")],
                )],
            ),
        ],
    )
}

/// 利用状況 table の 1 行（項目名 + 現在値 + 上限値）。
fn usage_row(label: &'static str, current: &'static str, limit: &'static str) -> Node {
    table::row(
        vec![],
        vec![
            table::row_header(vec![], vec![text(label)]),
            table::cell(vec![], vec![text(current)]),
            table::cell(vec![], vec![text(limit)]),
        ],
    )
}

/// 版見出し（H2、`heading` 部品。モジュール doc「版見出しは H2（子見出し
/// との階層整合）」節参照。TOC 混入回避のため専用 `data-*` 属性を付ける）。
fn version_title(label: &str) -> Node {
    heading(
        HeadingLevel::H2,
        &HeadingProps {
            size: HeadingSize::Sm,
            ..HeadingProps::default()
        },
        vec![("data-blocks-settings-page-aside-nav-version-title", "")],
        vec![text(label)],
    )
}

/// 通知配信先 checkbox 1 件（モジュール doc「通知 checkbox をネイティブ
/// disabled にする理由」節参照）。`id_prefix` は版 A/版 B の `id` 一意化用。
fn notification_checkbox(
    id_prefix: &str,
    suffix: &str,
    label: &'static str,
    checked: bool,
) -> Node {
    let props = CheckboxProps {
        checked: if checked {
            CheckedState::Checked
        } else {
            CheckedState::Unchecked
        },
        disabled: true,
        ..CheckboxProps::default()
    };
    let id = format!("settings-page-aside-nav-{id_prefix}-notification-{suffix}");
    checkbox::root(
        Size::Md,
        ColorPalette::Accent,
        &props,
        vec![("data-blocks-settings-page-aside-nav-checkbox", "")],
        vec![
            checkbox::hidden_input(
                &props,
                "notification-channel",
                "on",
                vec![("id", id.as_str())],
            ),
            checkbox::control(
                &props,
                vec![],
                vec![checkbox::indicator(&props, vec![], vec![])],
            ),
            checkbox::label(&props, vec![], vec![text(label)]),
        ],
    )
}

/// 通知の配信先 checkbox 3 件（メール・ブラウザ通知はチェック済み、
/// モバイルプッシュは未チェック。状態並記の意図は `checked: bool` 引数に
/// 明示する）。`role="group"` + `aria-label` で checkbox 群をひとまとまりの
/// フォームコントロール群として支援技術へ伝える（`fieldset` は本 block の
/// 使用部品外のため使わない）。
fn notification_fields(id_prefix: &str) -> Node {
    div(
        vec![
            ("class", "blocks-settings-page-aside-nav-checkboxes"),
            ("role", "group"),
            ("aria-label", "通知の配信先"),
        ],
        vec![
            notification_checkbox(id_prefix, "email", "メール", true),
            notification_checkbox(id_prefix, "browser", "ブラウザ通知", true),
            notification_checkbox(id_prefix, "push", "モバイルプッシュ", false),
        ],
    )
}

/// 通知カード（版 A、モジュール doc「構成」節 4.）。
fn notification_card() -> Node {
    card::root(
        CardProps::default(),
        vec![("data-blocks-settings-page-aside-nav-card", "")],
        vec![
            card::header(
                vec![],
                vec![
                    card::title(vec![], vec![text("通知")]),
                    card::description(vec![], vec![text("通知を受け取る配信先を選択します。")]),
                ],
            ),
            card::body(vec![], vec![notification_fields("a")]),
            card::footer(
                vec![("class", "blocks-settings-page-aside-nav-actions")],
                vec![button(&ButtonProps::default(), vec![], vec![text("保存")])],
            ),
        ],
    )
}

/// 危険な操作の説明 + 削除ボタン（版 A・版 B 共有。`id` を持たないため
/// `id_prefix` は不要）。削除ボタンは `ButtonVariant::Outline` +
/// `ColorPalette::Danger` で危険操作であることを視覚的に示す。
fn danger_body() -> Vec<Node> {
    vec![
        styled_text::text(
            &TextProps {
                variant: TextVariant::Muted,
                size: TextSize::Sm,
                ..TextProps::default()
            },
            vec![],
            vec![text(
                "アカウントを削除すると、すべてのデータが完全に失われ元に戻せません。",
            )],
        ),
        button(
            &ButtonProps {
                variant: ButtonVariant::Outline,
                palette: ColorPalette::Danger,
                ..ButtonProps::default()
            },
            vec![("data-blocks-settings-page-aside-nav-danger", "")],
            vec![text("アカウントを削除")],
        ),
    ]
}

/// 危険な操作カード（版 A、モジュール doc「構成」節 4.）。
fn danger_card() -> Node {
    card::root(
        CardProps::default(),
        vec![("data-blocks-settings-page-aside-nav-card", "")],
        vec![
            card::header(vec![], vec![card::title(vec![], vec![text("危険な操作")])]),
            card::body(
                vec![("class", "blocks-settings-page-aside-nav-fields")],
                danger_body(),
            ),
        ],
    )
}

/// 版 B（区切り線 3 セクション版）の 1 セクション（見出し + 本文）。
/// カード枠を持たない素の `div`/`heading` で組み立てる（モジュール doc
/// 「版 A / 版 B と集約元の対応」節参照）。
fn plain_section(title: &str, body: Vec<Node>) -> Node {
    let mut children = vec![heading(
        HeadingLevel::H3,
        &HeadingProps {
            size: HeadingSize::Sm,
            ..HeadingProps::default()
        },
        vec![],
        vec![text(title)],
    )];
    children.extend(body);
    div(
        vec![("class", "blocks-settings-page-aside-nav-plain-section")],
        children,
    )
}

/// 版 B の本文一式（プロフィール / 通知 / 危険な操作の 3 セクションを
/// `separator` 2 本で区切る、モジュール doc「`separator` は版 B のみで
/// 使う」節参照）。
fn variant_b_main() -> Vec<Node> {
    vec![
        plain_section(
            "プロフィール",
            vec![div(
                vec![("class", "blocks-settings-page-aside-nav-fields")],
                profile_fields("b"),
            )],
        ),
        separator(&SeparatorProps::default(), vec![]),
        plain_section("通知", vec![notification_fields("b")]),
        separator(&SeparatorProps::default(), vec![]),
        plain_section(
            "危険な操作",
            vec![div(
                vec![("class", "blocks-settings-page-aside-nav-fields")],
                danger_body(),
            )],
        ),
    ]
}

/// `settings-page-aside-nav` の Demo 本体。呼び出しごとに同一の `Node` を
/// 返す純関数。版 A（積み上げ 4 カード）・版 B（区切り線 3 セクション）を
/// 縦に並記する（モジュール doc「版 A / 版 B と集約元の対応」節参照）。
pub fn demo() -> Node {
    div(
        vec![("class", "blocks-settings-page-aside-nav-stack")],
        vec![
            app_navbar(),
            page_heading("Kwame Boateng", "kwame.boateng@example.com"),
            version_title("版 A: 積み上げ 4 カード（R0656 / R0661 / R0662）"),
            div(
                vec![("class", "blocks-settings-page-aside-nav-layout")],
                vec![
                    aside_nav(),
                    div(
                        vec![("class", "blocks-settings-page-aside-nav-main")],
                        vec![
                            profile_card(),
                            plan_card(),
                            notification_card(),
                            danger_card(),
                        ],
                    ),
                ],
            ),
            version_title("版 B: 区切り線 3 セクション（R0657）"),
            div(
                vec![("class", "blocks-settings-page-aside-nav-variant-b")],
                variant_b_main(),
            ),
        ],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの
/// `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/settings-page-aside-nav/",
    title: "settings-page-aside-nav",
    category: BlockCategory::Settings,
    rust_source: "crates/docs-site/src/blocks/application/settings/settings_page_aside_nav.rs",
    demo_class: "blocks-settings-page-aside-nav",
    parts: &[
        Part {
            label: "Navigation Menu",
            path: "/themes/navigation-menu/",
        },
        Part {
            label: "Nav List",
            path: "/themes/nav-list/",
        },
        Part {
            label: "Avatar",
            path: "/themes/avatar/",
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
            label: "Badge",
            path: "/themes/badge/",
        },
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
            label: "Input Group",
            path: "/themes/input-group/",
        },
        Part {
            label: "Native Select",
            path: "/themes/native-select/",
        },
        Part {
            label: "Toggle Group",
            path: "/themes/toggle-group/",
        },
        Part {
            label: "Table",
            path: "/themes/table/",
        },
        Part {
            label: "Button",
            path: "/themes/button/",
        },
        Part {
            label: "Checkbox",
            path: "/themes/checkbox/",
        },
        Part {
            label: "Separator",
            path: "/themes/separator/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `settings_page_aside_nav` 固有のレイアウト規則（`crate::blocks::mod`
/// モジュール doc「CSS の置き場」節と同型）。
const LAYOUT_CSS: &str = "\
.blocks-settings-page-aside-nav-stack {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-8);\n  container-type: inline-size;\n  container-name: blocks-settings-page-aside-nav;\n}\n\
.blocks-settings-page-aside-nav-navbar {\n  display: flex;\n}\n\
.blocks-settings-page-aside-nav-navbar [data-scope=\"navigation-menu\"][data-part=\"list\"] {\n  display: flex;\n  flex-wrap: wrap;\n  gap: var(--fandhe-space-4);\n  list-style: none;\n  margin: 0;\n  padding: 0;\n}\n\
.blocks-settings-page-aside-nav-heading {\n  display: flex;\n  align-items: center;\n  gap: var(--fandhe-space-4);\n  flex-wrap: wrap;\n}\n\
.blocks-settings-page-aside-nav-identity {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-1);\n  min-width: 0;\n}\n\
.blocks-settings-page-aside-nav-identity h2 {\n  border-top: none;\n  padding-top: 0;\n  letter-spacing: normal;\n}\n\
.blocks-settings-page-aside-nav-layout {\n  display: grid;\n  grid-template-columns: 14rem minmax(0, 1fr);\n  gap: var(--fandhe-space-8);\n  align-items: start;\n}\n\
[data-blocks-settings-page-aside-nav-aside] [data-scope=\"nav-list\"][data-part=\"list\"] {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-1);\n}\n\
[data-blocks-settings-page-aside-nav-aside] [data-scope=\"nav-list\"][data-part=\"link\"][data-blocks-settings-page-aside-nav-current] {\n  color: var(--fandhe-color-accent, var(--fandhe-color-fg));\n  font-weight: var(--fandhe-font-font-weight-medium);\n}\n\
.blocks-settings-page-aside-nav-main {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-6);\n  min-width: 0;\n}\n\
.blocks-settings-page-aside-nav-fields {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-4);\n}\n\
.blocks-settings-page-aside-nav-avatar-row {\n  display: flex;\n  align-items: center;\n  gap: var(--fandhe-space-3);\n}\n\
.blocks-settings-page-aside-nav-actions {\n  display: flex;\n  gap: var(--fandhe-space-2);\n  flex-wrap: wrap;\n}\n\
.blocks-settings-page-aside-nav-checkboxes {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-3);\n}\n\
.blocks-settings-page-aside-nav-plain-section {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-4);\n}\n\
.blocks-settings-page-aside-nav-variant-b {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-6);\n}\n\
[data-scope=\"heading\"][data-blocks-settings-page-aside-nav-version-title] {\n  margin: 0 0 var(--fandhe-space-3);\n  border-top: none;\n  padding-top: 0;\n  letter-spacing: normal;\n}\n\
@container blocks-settings-page-aside-nav (max-width: 36rem) {\n  \
.blocks-settings-page-aside-nav-layout {\n    grid-template-columns: minmax(0, 1fr);\n  }\n  \
[data-blocks-settings-page-aside-nav-aside] [data-scope=\"nav-list\"][data-part=\"list\"] {\n    flex-direction: row;\n    flex-wrap: wrap;\n    gap: var(--fandhe-space-2);\n  }\n\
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
            "data-scope=\"navigation-menu\"",
            "data-scope=\"nav-list\"",
            "data-scope=\"avatar\"",
            "data-scope=\"badge\"",
            "data-scope=\"card\"",
            "data-scope=\"field\"",
            "data-scope=\"input-group\"",
            "data-scope=\"toggle-group\"",
            "data-scope=\"table\"",
            "data-scope=\"button\"",
            "data-scope=\"checkbox\"",
            "data-scope=\"separator\"",
        ] {
            assert!(html.contains(scope), "demo should contain {scope}");
        }
        // ページ見出し（氏名）1 + 版見出し 2（版 A/版 B、モジュール doc
        // 「版見出しは H2（子見出しとの階層整合）」節参照）= 3。
        assert_eq!(html.matches("<h2").count(), 3);
        // 版 A カード title 4（プロフィール/プラン/通知/危険な操作）+ 版 B
        // セクション見出し 3（プロフィール/通知/危険な操作）= 7。
        assert_eq!(html.matches("<h3").count(), 7);
    }

    #[test]
    fn checkboxes_are_natively_disabled_with_mixed_states() {
        let html = demo_html();
        // 版 A 3 件 + 版 B 3 件 = 6 件。全件ネイティブ disabled。
        assert_eq!(html.matches("type=\"checkbox\"").count(), 6);
        // `" disabled=\"\""` は checkbox 6 件 + プランカードの請求周期
        // toggle-group 2 件（月払い/年払い、既存の `ToggleGroupProps.
        // disabled: true`）の合計 8 件。
        assert_eq!(html.matches(" disabled=\"\"").count(), 8);
        // メール・ブラウザ通知はチェック済み（版ごとに 2 件）= 4 件。
        assert_eq!(html.matches("checked=\"\"").count(), 4);
        assert!(html.contains("data-state=\"checked\""));
        assert!(html.contains("data-state=\"unchecked\""));
    }

    #[test]
    fn separator_appears_only_in_variant_b() {
        let html = demo_html();
        assert_eq!(html.matches("data-scope=\"separator\"").count(), 2);
    }

    #[test]
    fn element_ids_are_unique() {
        let html = demo_html();
        let mut ids: Vec<&str> = Vec::new();
        let mut rest = html.as_str();
        while let Some(start) = rest.find("id=\"") {
            let after = &rest[start + 4..];
            let end = after.find('"').expect("unterminated id attribute");
            ids.push(&after[..end]);
            rest = &after[end + 1..];
        }
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(ids.len(), sorted.len(), "duplicate id found among: {ids:?}");
    }

    #[test]
    fn danger_action_is_outline_danger_button() {
        let html = demo_html();
        assert_eq!(
            html.matches("data-blocks-settings-page-aside-nav-danger")
                .count(),
            2
        );
        assert!(html.contains("アカウントを削除"));
    }

    #[test]
    fn no_form_submit_or_dead_links() {
        let html = demo_html();
        assert!(!html.contains("<form"));
        assert!(!html.contains("type=\"submit\""));
        assert!(!html.contains("href=\"#\""));
        assert!(!html.contains("src=\"data:"));
        assert!(!html.contains("<script"));
        assert!(html.contains("../../assets/blocks-demo-avatar.svg"));
    }

    #[test]
    fn layout_css_is_safe_and_stacks_on_narrow_container() {
        assert!(!LAYOUT_CSS.contains('<'));
        assert!(LAYOUT_CSS.contains("container-type: inline-size;"));
        assert!(LAYOUT_CSS.contains("@container blocks-settings-page-aside-nav (max-width: 36rem)"));
        // checkbox の既定 `opacity: 0.5` + `cursor: not-allowed`
        // （disabled_declarations()）を中和しない（モジュール doc「通知
        // checkbox をネイティブ disabled にする理由」節参照。中和すると
        // 無効状態が視覚的に分からなくなる）。
        assert!(!LAYOUT_CSS.contains(
            "[data-scope=\"checkbox\"][data-part=\"root\"][data-blocks-settings-page-aside-nav-checkbox][data-disabled]"
        ));
    }

    #[test]
    fn page_heading_resets_docs_content_h2_rule() {
        assert!(LAYOUT_CSS.contains(".blocks-settings-page-aside-nav-identity h2"));
        assert!(LAYOUT_CSS.contains("border-top: none;"));
    }

    #[test]
    fn version_title_resets_docs_content_h2_rule() {
        // 版見出し（H2）が `.docs-content h2`（site_theme.rs）由来の
        // `border-top`/`padding-top` を継承しないことを固定する。
        let rule_start = LAYOUT_CSS
            .find("[data-scope=\"heading\"][data-blocks-settings-page-aside-nav-version-title]")
            .expect("version-title rule must exist");
        let rule = &LAYOUT_CSS[rule_start..];
        assert!(rule.starts_with(
            "[data-scope=\"heading\"][data-blocks-settings-page-aside-nav-version-title] {\n  margin: 0 0 var(--fandhe-space-3);\n  border-top: none;\n  padding-top: 0;\n  letter-spacing: normal;\n}"
        ));
    }

    #[test]
    fn aside_nav_marks_current_item_without_aria_current() {
        let html = demo_html();
        // `aria-current` は実在外部リンクへ付けない。強調
        // 表示は視覚専用の `data-*` 属性のみで行い、支援技術向けの現在地
        // ラベル（非表示テキスト含む）は付けない。
        assert!(!html.contains("aria-current=\"page\""));
        assert_eq!(
            html.matches("data-blocks-settings-page-aside-nav-current")
                .count(),
            1
        );
        assert!(!html.contains("(current)"));
    }

    #[test]
    fn toggle_group_is_static() {
        let html = demo_html();
        assert!(html.contains("data-scope=\"toggle-group\" data-part=\"root\""));
        assert!(html.contains("data-disabled=\"\""));
    }
}
