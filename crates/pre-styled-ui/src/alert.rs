//! Alert: root/indicator/content/title/description/action の 6 パーツの通知バナー。`root` は全ステータス共通で
//! `role="alert"` に固定する（ステータスごとの切り替えはしない）。
//!
//! # 参考サイト基準への調整（イシュー #1553）
//!
//! 色は [`crate::recipe::palette_scale_declarations`]（[`AlertStatus`] → [`ColorPalette`] は `status_palette` に固定し、
//! 公開 API に `ColorPalette` は出さない）。`variant`（[`AlertVariant`]、既定 `Subtle`）・`size`（既定 `Md`、root の
//! `--fandhe-alert-*` 経由）を持つ。表示専用のため hover/disabled/transition/フォーカスリング、chakra `inline`、Radix `highContrast` は見送り。
//!
//! # イシュー #2043（shadcn/ui 突合、`docs/design/shadcn-reference-adoption-policy.md` §8）
//!
//! - `default` は `Neutral` + `Surface`/`Outline`、`destructive` は `Error` + `Outline` で再現する。description の文字色
//!   （muted-foreground）と title の `line-clamp-1` には追随しない（既存 golden の変更と `role="alert"` の本文欠落を避ける）。
//! - [`action`] は pre-styled-only のレイアウト専用パート（headless に対応 anatomy なし、`wrap_state.rs` の `PRE_STYLED_ONLY`
//!   登録、`docs/policy/intentional-non-adoption.md` §3.25）。`position: absolute` ではなく root 末尾の flex 兄弟
//!   （`margin-inline-start: auto`）にし、[`content`] と重ならず `:has()` にも依存しない。

use crate::class_attr::drop_class_attr;
use crate::css::decl;
use crate::recipe::{palette_scale_declarations, ColorPalette, Size, SlotRecipe, VariantValue};
use fandhe_frontend_headless_ui::fandhe_frontend_core::Node;
use fandhe_frontend_headless_ui::{anatomy, role, Anatomy};

/// `data-scope="alert"` を固定した本コンポーネントの anatomy。
const ANATOMY: Anatomy = anatomy("alert");

/// [`SlotRecipe::new`] に渡す slot 一覧。
const SLOTS: &[&str] = &[
    "root",
    "indicator",
    "content",
    "title",
    "description",
    "action",
];

/// Alert のステータス（既定 `Info`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlertStatus {
    /// 情報提供（既定）。
    #[default]
    Info,
    /// 成功。
    Success,
    /// 警告。
    Warning,
    /// エラー。
    Error,
    /// 中立（イシュー #1553 で追加、chakra `status="neutral"` 相当）。
    Neutral,
}

impl VariantValue for AlertStatus {
    fn axis(self) -> &'static str {
        "status"
    }

    fn value(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Success => "success",
            Self::Warning => "warning",
            Self::Error => "error",
            Self::Neutral => "neutral",
        }
    }
}

/// [`AlertStatus`] に対応する [`ColorPalette`]（イシュー #1553）。
///
/// `Error` のみ `ColorPalette::Danger` へ写像し、他は名前どおり 1:1 対応する。
/// 公開 API としては [`AlertStatus`] のみを露出し `ColorPalette` 軸自体は
/// 公開しない（イシュー #606 の境界、`root` はクラス
/// `fd-alert--status-*` のみを出力し `fd-alert--color-palette-*` は出さない）。
#[must_use]
fn status_palette(status: AlertStatus) -> ColorPalette {
    match status {
        AlertStatus::Info => ColorPalette::Info,
        AlertStatus::Success => ColorPalette::Success,
        AlertStatus::Warning => ColorPalette::Warning,
        AlertStatus::Error => ColorPalette::Danger,
        AlertStatus::Neutral => ColorPalette::Neutral,
    }
}

/// Alert の見た目 variant（既定 `Subtle`）。
///
/// chakra-ui `Alert` の `subtle`/`surface`/`solid`/`outline` に対応する
/// （`inline` は既存 slot 構成を超える追加軸のため不採用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlertVariant {
    /// 淡色背景（既定）。
    #[default]
    Subtle,
    /// 淡色背景 + 枠線（[`crate::callout::CalloutVariant::Surface`] と同型）。
    Surface,
    /// 塗りつぶし。
    Solid,
    /// 輪郭のみ。
    Outline,
    /// 淡色背景 + inline-start 側の太いアクセント罫線・角丸なし
    /// （イシュー #3131）。`border-inline-start` を使う論理プロパティのため
    /// `dir="rtl"` の祖先下では罫線が右側に出る（[`crate::blockquote`] の
    /// Plain variant と同型）。角丸は `0` へ上書きし、他 variant と異なり
    /// 矩形のバナーになる。
    AccentBorder,
}

impl VariantValue for AlertVariant {
    fn axis(self) -> &'static str {
        "variant"
    }

    fn value(self) -> &'static str {
        match self {
            Self::Subtle => "subtle",
            Self::Surface => "surface",
            Self::Solid => "solid",
            Self::Outline => "outline",
            Self::AccentBorder => "accent-border",
        }
    }
}

/// [`root`] の設定（イシュー #1553 で `status` 単独引数から拡張）。
#[derive(Debug, Clone, Copy)]
pub struct AlertProps {
    /// 見た目の状態色（既定 `Info`）。
    pub status: AlertStatus,
    /// 見た目 variant（既定 `Subtle`）。
    pub variant: AlertVariant,
    /// サイズ variant（既定 `Md`）。
    pub size: Size,
}

impl Default for AlertProps {
    fn default() -> Self {
        AlertProps {
            status: AlertStatus::Info,
            variant: AlertVariant::Subtle,
            size: Size::Md,
        }
    }
}

/// Alert の recipe（scope `"alert"`、[`SLOTS`] の 5 パーツ）。
///
/// axis 登録順を status → variant → size に固定する（[`crate::badge`] の
/// recipe と同型。[`SlotRecipe::variant_classes`] は axis の登録順でクラスを
/// 連結するため、この順序が既定出力
/// `"fd-alert--status-info fd-alert--variant-subtle fd-alert--size-md"` を
/// 決定する）。
///
/// `border: 1px solid transparent` を base 側に置き、`Surface`/`Outline`
/// variant は `border-color` のみを上書きする（variant 切替でボックス高さが
/// ±1px ぶれないようにするため。イシュー #1787 の button box-sizing 是正と
/// 同じ動機）。
fn recipe() -> SlotRecipe {
    let mut recipe = SlotRecipe::new("alert", SLOTS);

    // status 軸を最初に登録する（axis 登録順が variant_classes のクラス出力順を
    // 決めるため。`.variant()` の最初の呼び出しが status であることが
    // `"fd-alert--status-* fd-alert--variant-* fd-alert--size-*"` の順序を
    // 決定する契約）。
    for status in [
        AlertStatus::Info,
        AlertStatus::Success,
        AlertStatus::Warning,
        AlertStatus::Error,
        AlertStatus::Neutral,
    ] {
        recipe = recipe.variant(
            status,
            "root",
            palette_scale_declarations(status_palette(status)),
        );
    }
    recipe = recipe
        .default_variant(AlertStatus::Info)
        .base(
            "root",
            vec![
                decl("display", "flex"),
                decl("align-items", "flex-start"),
                decl("width", "100%"),
                // `width: 100%` を `box-sizing: border-box` なしで指定すると
                // content-box のため padding/border 分が親幅に加算され、
                // 狭いコンテナで横スクロール・はみ出しが発生する
                // （`crate::button`/`crate::dialog` 等と同型）。
                decl("box-sizing", "border-box"),
                decl("position", "relative"),
                decl("gap", "var(--fandhe-alert-gap, var(--fandhe-space-3))"),
                decl(
                    "padding",
                    "var(--fandhe-alert-padding, var(--fandhe-space-4))",
                ),
                decl("border", "1px solid transparent"),
                decl("border-radius", "var(--fandhe-radius-md)"),
                decl(
                    "font-size",
                    "var(--fandhe-alert-font-size, var(--fandhe-font-font-size-sm))",
                ),
                decl("line-height", "var(--fandhe-font-line-height-normal)"),
            ],
        )
        .base(
            "indicator",
            vec![
                decl("display", "inline-flex"),
                decl("align-items", "center"),
                decl("justify-content", "center"),
                decl("flex-shrink", "0"),
                decl(
                    "width",
                    "var(--fandhe-alert-indicator-size, var(--fandhe-font-font-size-xl))",
                ),
                decl(
                    "height",
                    "var(--fandhe-alert-indicator-size, var(--fandhe-font-font-size-xl))",
                ),
            ],
        )
        .base(
            "content",
            vec![
                decl("display", "flex"),
                decl("flex-direction", "column"),
                decl("flex", "1"),
                decl("gap", "var(--fandhe-space-1)"),
                decl("min-width", "0"),
            ],
        )
        .base(
            "title",
            vec![decl("font-weight", "var(--fandhe-font-font-weight-medium)")],
        )
        // pre-styled-only `action` パート。root は既に
        // `display: flex` なので、`margin-inline-start: auto` のみで右側
        // （RTL では左側）へ押し出せる。`position: absolute` は採らない
        // （`content` と重ならず `:has()` にも依存しないため）。
        .base(
            "action",
            vec![
                decl("display", "inline-flex"),
                decl("align-items", "center"),
                decl("flex-shrink", "0"),
                decl("margin-inline-start", "auto"),
                decl("gap", "var(--fandhe-space-2)"),
            ],
        )
        // イシュー #1553: `size` 軸新設に伴い、description 固有の
        // `font-size-sm` 直書きは削除し root の `font-size` へ一本化した
        // （継承のみで実現するため description 自体は base 宣言を持たない）。
        .variant(
            AlertVariant::Subtle,
            "root",
            vec![
                decl("background", "var(--fandhe-palette-subtle)"),
                decl("color", "var(--fandhe-palette-fg-subtle)"),
            ],
        )
        .variant(
            AlertVariant::Surface,
            "root",
            vec![
                decl("background", "var(--fandhe-palette-subtle)"),
                decl("color", "var(--fandhe-palette-fg-subtle)"),
                decl("border-color", "var(--fandhe-palette-muted)"),
            ],
        )
        .variant(
            AlertVariant::Solid,
            "root",
            vec![
                // `--fandhe-palette`（素の status 色）+ `--fandhe-palette-fg` は
                // `LARGE_TEXT_UI_PAIRS`（3:1 保証、`crate::theme` 参照）
                // でのみ検証済みで、Alert 本文の既定サイズ（Md =
                // font-size-sm）には 4.5:1 の本文コントラスト契約が必要
                // なため満たさない。`--fandhe-palette-emphasized`
                // （`Surface`/`Outline` の border-color で既に使用済みの
                // 同一トークン）を背景に採用し、`-fg` との組を 4.5:1 以上へ
                // 引き上げる（実測は `crate::theme` の
                // `alert_solid_variant_pairs_meet_wcag_4_5_to_1_in_light_and_dark`
                // が固定する）。
                decl("background", "var(--fandhe-palette-emphasized)"),
                decl("color", "var(--fandhe-palette-fg)"),
            ],
        )
        .variant(
            AlertVariant::Outline,
            "root",
            vec![
                decl("background", "transparent"),
                decl("color", "var(--fandhe-palette-fg-subtle)"),
                decl("border-color", "var(--fandhe-palette-muted)"),
            ],
        )
        .variant(
            AlertVariant::AccentBorder,
            "root",
            vec![
                decl("background", "var(--fandhe-palette-subtle)"),
                decl("color", "var(--fandhe-palette-fg-subtle)"),
                decl("border-inline-start", "4px solid var(--fandhe-palette)"),
                decl("border-radius", "0"),
            ],
        )
        .default_variant(AlertVariant::Subtle)
        // イシュー #1553: size 軸（Xs〜Xl、既定 Md）。indicator-size は
        // font-size の 1 段上（Md=font-size-xl）を既定基準に、他段も同じ
        // 「本文サイズより 1 段大きい」比率で外挿する。
        .size_variants(
            "root",
            &[
                (
                    Size::Xs,
                    vec![
                        decl("--fandhe-alert-padding", "var(--fandhe-space-2)"),
                        decl("--fandhe-alert-gap", "var(--fandhe-space-2)"),
                        decl(
                            "--fandhe-alert-font-size",
                            "var(--fandhe-font-font-size-xs)",
                        ),
                        decl(
                            "--fandhe-alert-indicator-size",
                            "var(--fandhe-font-font-size-md)",
                        ),
                    ],
                ),
                (
                    Size::Sm,
                    vec![
                        decl("--fandhe-alert-padding", "var(--fandhe-space-3)"),
                        decl("--fandhe-alert-gap", "var(--fandhe-space-2)"),
                        decl(
                            "--fandhe-alert-font-size",
                            "var(--fandhe-font-font-size-xs)",
                        ),
                        decl(
                            "--fandhe-alert-indicator-size",
                            "var(--fandhe-font-font-size-lg)",
                        ),
                    ],
                ),
                (
                    Size::Md,
                    vec![
                        decl("--fandhe-alert-padding", "var(--fandhe-space-4)"),
                        decl("--fandhe-alert-gap", "var(--fandhe-space-3)"),
                        decl(
                            "--fandhe-alert-font-size",
                            "var(--fandhe-font-font-size-sm)",
                        ),
                        decl(
                            "--fandhe-alert-indicator-size",
                            "var(--fandhe-font-font-size-xl)",
                        ),
                    ],
                ),
                (
                    Size::Lg,
                    vec![
                        // chakra 準拠: lg の padding は md と同値。
                        decl("--fandhe-alert-padding", "var(--fandhe-space-4)"),
                        decl("--fandhe-alert-gap", "var(--fandhe-space-3)"),
                        decl(
                            "--fandhe-alert-font-size",
                            "var(--fandhe-font-font-size-md)",
                        ),
                        decl(
                            "--fandhe-alert-indicator-size",
                            "var(--fandhe-font-font-size-2xl)",
                        ),
                    ],
                ),
                (
                    Size::Xl,
                    vec![
                        decl("--fandhe-alert-padding", "var(--fandhe-space-5)"),
                        decl("--fandhe-alert-gap", "var(--fandhe-space-4)"),
                        decl(
                            "--fandhe-alert-font-size",
                            "var(--fandhe-font-font-size-lg)",
                        ),
                        decl(
                            "--fandhe-alert-indicator-size",
                            "var(--fandhe-font-font-size-3xl)",
                        ),
                    ],
                ),
            ],
        );
    recipe
}

/// Alert の静的 CSS 全文。
#[must_use]
pub fn css() -> String {
    recipe().css()
}

/// root パーツを組み立てる。`role="alert"` + `status`/`variant`/`size` に
/// 応じたクラスを付与する唯一のパーツ（`class_attr::drop_class_attr` により
/// 呼び出し側の `class` は除去してから合成する）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::render;
/// use fandhe_frontend_pre_styled_ui::alert::{self, AlertProps, AlertStatus};
///
/// let props = AlertProps {
///     status: AlertStatus::Error,
///     ..AlertProps::default()
/// };
/// let node = alert::root(&props, vec![], vec![]);
/// let html = render(&node);
/// assert!(html.contains(r#"role="alert""#));
/// assert!(html.contains("fd-alert--status-error"));
/// ```
#[must_use]
pub fn root<'a>(props: &AlertProps, attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    let recipe = recipe();
    let class = recipe.variant_classes(&[
        ("status", props.status.value()),
        ("variant", props.variant.value()),
        ("size", props.size.value()),
    ]);
    let mut merged: Vec<(&str, &str)> = vec![role("alert"), ("class", class.as_str())];
    merged.extend(drop_class_attr(attrs));
    ANATOMY.part("root", "div", merged, children)
}

/// indicator パーツ（`<span>`。アイコン等の装飾要素）を組み立てる。
#[must_use]
pub fn indicator<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    ANATOMY.part("indicator", "span", attrs, children)
}

/// content パーツ（`<div>`。title/description をまとめる）を組み立てる。
#[must_use]
pub fn content<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    ANATOMY.part("content", "div", attrs, children)
}

/// title パーツ（`<div>`）を組み立てる。
#[must_use]
pub fn title<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    ANATOMY.part("title", "div", attrs, children)
}

/// description パーツ（`<div>`）を組み立てる。
#[must_use]
pub fn description<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    ANATOMY.part("description", "div", attrs, children)
}

/// pre-styled-only `action` パート（`<div>`、イシュー #2043）を組み立てる。
///
/// root の最後の子として置くとアクション（`button` 等）が右側（RTL では
/// 左側）へ押し出される。headless-ui に対応する anatomy を持たない
/// pre-styled 独自パート。クリック配線・送信処理は内包せず、呼び出し側が children に
/// 渡すノードへ配線する。
#[must_use]
pub fn action<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    ANATOMY.part("action", "div", attrs, children)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::{render, text};

    #[test]
    fn default_props_render_info_subtle_md() {
        let html = render(&root(&AlertProps::default(), vec![], vec![]));
        assert!(html.contains(r#"role="alert""#));
        assert_eq!(
            html,
            r#"<div data-scope="alert" data-part="root" role="alert" class="fd-alert--status-info fd-alert--variant-subtle fd-alert--size-md"></div>"#
        );
    }

    #[test]
    fn status_enumeration_maps_to_expected_classes() {
        for (status, class) in [
            (AlertStatus::Info, "fd-alert--status-info"),
            (AlertStatus::Success, "fd-alert--status-success"),
            (AlertStatus::Warning, "fd-alert--status-warning"),
            (AlertStatus::Error, "fd-alert--status-error"),
            (AlertStatus::Neutral, "fd-alert--status-neutral"),
        ] {
            let props = AlertProps {
                status,
                ..AlertProps::default()
            };
            let html = render(&root(&props, vec![], vec![]));
            assert!(
                html.contains(&format!(
                    "class=\"{class} fd-alert--variant-subtle fd-alert--size-md\""
                )),
                "status={status:?} -> {html}"
            );
        }
    }

    #[test]
    fn variant_enumeration_maps_to_expected_classes() {
        for (variant, class) in [
            (AlertVariant::Subtle, "fd-alert--variant-subtle"),
            (AlertVariant::Surface, "fd-alert--variant-surface"),
            (AlertVariant::Solid, "fd-alert--variant-solid"),
            (AlertVariant::Outline, "fd-alert--variant-outline"),
            (
                AlertVariant::AccentBorder,
                "fd-alert--variant-accent-border",
            ),
        ] {
            let props = AlertProps {
                variant,
                ..AlertProps::default()
            };
            let html = render(&root(&props, vec![], vec![]));
            assert!(
                html.contains(&format!(
                    "class=\"fd-alert--status-info {class} fd-alert--size-md\""
                )),
                "variant={variant:?} -> {html}"
            );
        }
    }

    #[test]
    fn size_enumeration_maps_to_expected_classes() {
        for (size, class) in [
            (Size::Xs, "fd-alert--size-xs"),
            (Size::Sm, "fd-alert--size-sm"),
            (Size::Md, "fd-alert--size-md"),
            (Size::Lg, "fd-alert--size-lg"),
            (Size::Xl, "fd-alert--size-xl"),
        ] {
            let props = AlertProps {
                size,
                ..AlertProps::default()
            };
            let html = render(&root(&props, vec![], vec![]));
            assert!(
                html.contains(&format!(
                    "class=\"fd-alert--status-info fd-alert--variant-subtle {class}\""
                )),
                "size={size:?} -> {html}"
            );
        }
    }

    #[test]
    fn parts_use_expected_tags_and_data_part() {
        assert!(render(&indicator(vec![], vec![]))
            .starts_with(r#"<span data-scope="alert" data-part="indicator""#));
        assert!(render(&content(vec![], vec![]))
            .starts_with(r#"<div data-scope="alert" data-part="content""#));
        assert!(render(&title(vec![], vec![]))
            .starts_with(r#"<div data-scope="alert" data-part="title""#));
        assert!(render(&description(vec![], vec![]))
            .starts_with(r#"<div data-scope="alert" data-part="description""#));
        assert!(render(&action(vec![], vec![]))
            .starts_with(r#"<div data-scope="alert" data-part="action""#));
    }

    #[test]
    fn composed_alert_snapshot() {
        let props = AlertProps {
            status: AlertStatus::Warning,
            ..AlertProps::default()
        };
        let node = root(
            &props,
            vec![],
            vec![content(
                vec![],
                vec![
                    title(vec![], vec![text("Heads up")]),
                    description(vec![], vec![text("Something needs attention")]),
                ],
            )],
        );
        let html = render(&node);
        assert_eq!(
            html,
            concat!(
                r#"<div data-scope="alert" data-part="root" role="alert" class="fd-alert--status-warning fd-alert--variant-subtle fd-alert--size-md">"#,
                r#"<div data-scope="alert" data-part="content">"#,
                r#"<div data-scope="alert" data-part="title">Heads up</div>"#,
                r#"<div data-scope="alert" data-part="description">Something needs attention</div>"#,
                r#"</div>"#,
                r#"</div>"#,
            )
        );
    }

    #[test]
    fn caller_class_attr_on_root_is_dropped_not_duplicated() {
        let html = render(&root(
            &AlertProps::default(),
            vec![("class", "attacker-controlled")],
            vec![],
        ));
        assert_eq!(html.matches("class=\"").count(), 1);
        assert!(!html.contains("attacker-controlled"));
    }

    #[test]
    fn xss_payload_in_title_children_is_escaped() {
        let html = render(&title(vec![], vec![text("<script>alert(1)</script>")]));
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    }

    /// イシュー #2043: 新設 [`action`] も他パートと同じく `text()` を経由した
    /// children が既定エスケープを通ることを固定する。
    #[test]
    fn xss_payload_in_action_children_is_escaped() {
        let html = render(&action(vec![], vec![text("<script>alert(1)</script>")]));
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    }

    /// イシュー #2043: root + indicator + content + action の合成
    /// （shadcn `AlertAction` 相当）が右端の兄弟パートとして描画されることを
    /// 固定する。
    #[test]
    fn composed_alert_with_action_snapshot() {
        let node = root(
            &AlertProps::default(),
            vec![],
            vec![
                indicator(vec![], vec![text("!")]),
                content(
                    vec![],
                    vec![
                        title(vec![], vec![text("Update available")]),
                        description(vec![], vec![text("A new version is ready.")]),
                    ],
                ),
                action(vec![], vec![text("Update")]),
            ],
        );
        let html = render(&node);
        assert_eq!(
            html,
            concat!(
                r#"<div data-scope="alert" data-part="root" role="alert" class="fd-alert--status-info fd-alert--variant-subtle fd-alert--size-md">"#,
                r#"<span data-scope="alert" data-part="indicator">!</span>"#,
                r#"<div data-scope="alert" data-part="content">"#,
                r#"<div data-scope="alert" data-part="title">Update available</div>"#,
                r#"<div data-scope="alert" data-part="description">A new version is ready.</div>"#,
                r#"</div>"#,
                r#"<div data-scope="alert" data-part="action">Update</div>"#,
                r#"</div>"#,
            )
        );
    }

    /// イシュー #1553: 公開 API（[`AlertStatus`]）のクラス出力は不変のまま、
    /// 内部で status ごとに 6 役割の `--fandhe-palette-*` を対応する
    /// セマンティック色へ束ね、radii トークンを参照することを固定する。
    #[test]
    fn css_output_declares_status_palette_mapping_and_radius_token() {
        let out = css();
        assert!(out.contains("border-radius: var(--fandhe-radius-md);"));
        assert!(out.contains("--fandhe-palette: var(--fandhe-color-info)"));
        assert!(out.contains("--fandhe-palette: var(--fandhe-color-success)"));
        assert!(out.contains("--fandhe-palette: var(--fandhe-color-warning)"));
        assert!(out.contains("--fandhe-palette: var(--fandhe-color-danger)"));
        assert!(out.contains("--fandhe-palette: var(--fandhe-color-neutral)"));
        assert!(out.contains("--fandhe-palette-subtle: var(--fandhe-color-info-subtle)"));
        assert!(out.contains("color: var(--fandhe-palette-fg-subtle);"));
    }

    /// イシュー #1553: size 軸が root へ `--fandhe-alert-*` custom property を
    /// 登録し、既定 `Md` が構造的に保証されることを固定する
    /// （[`crate::recipe::SlotRecipe::size_variants`] の契約）。
    #[test]
    fn css_output_declares_size_custom_properties() {
        let out = css();
        assert!(out.contains("--fandhe-alert-padding: var(--fandhe-space-2);"));
        assert!(out.contains("--fandhe-alert-padding: var(--fandhe-space-4);"));
        assert!(out.contains("--fandhe-alert-indicator-size: var(--fandhe-font-font-size-3xl);"));
    }

    /// イシュー #3131: `AccentBorder` variant の inline-start 罫線・角丸解除
    /// 宣言が CSS 出力に含まれることを固定する（RTL では右側になる論理
    /// プロパティ契約）。
    #[test]
    fn css_output_declares_accent_border_variant_declarations() {
        let out = css();
        assert!(out.contains("border-inline-start: 4px solid var(--fandhe-palette);"));
        assert!(out.contains(".fd-alert--variant-accent-border"));
    }
}
