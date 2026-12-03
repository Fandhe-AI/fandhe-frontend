//! styled Attachment（shadcn/ui `Attachment` 相当）。`fandhe_frontend_headless_ui::attachment` の 8 パーツ（`root`/`media`/`content`/
//! `name`/`meta`/`progress`/`actions`/`action`）へ、`file`（横並び）と `image`（縦積みサムネイル）の意匠を重ねる薄い委譲層（状態機械なし）。
//!
//! # headless の `data-*` を参照する
//!
//! 8 パーツを同名再定義して `class` を `drop_class_attr` で除去し、[`AttachmentRootProps`]/[`AttachmentVariant`]/[`AttachmentState`]
//! だけ再エクスポートする。`data-variant`/`data-state`/`data-disabled` は [`StateCondition::AttrEq`]/[`StateCondition::Attr`] で参照するのみ。
//!
//! - `image` の `media` は `aspect-ratio: 1 / 1` のため `width: 100%` と `height: auto` を両方明示する。`progress` は `flex-basis: 100%` +
//!   `order: 1`、`root` は `flex-wrap: wrap`、`content` は `flex: 1 1 0%`（uploading 時も `actions` は 1 行目末尾、長い名前でも折り返さない）。
//! - `data-disabled` は `root` に [`crate::recipe::disabled_declarations`]、`action` は二重減衰を避け `cursor: not-allowed` のみ。
//! - `ColorPalette` 軸（必要になれば非破壊的に追加提案）・`prefers-reduced-motion` 規則は持たない。`fandhe-frontend-wasm-full` の配線と
//!   `examples/headless-pre-styled-ui` への追加は対象外。
//! - セキュリティ: 全出力は headless → `render` の既定エスケープ（REQ-1）経由で `raw_html()` は使わず、CSS 宣言は raw CSS 追記部分を含め
//!   静的リテラルで [`crate::css::decl`] の検証を通る。
//!
//! # `actions` の hover 表示とタッチ端末対策
//!
//! `image` の `actions` の既定 `opacity: 0` は `@media (hover: hover)` 配下に限定し、hover 機構のない端末では常時表示にする
//! （`root:hover`/`root:focus-within` で再表示）。別 slot の組み合わせのため raw CSS で集約する。

use crate::class_attr::drop_class_attr;
use crate::css::{decl, serialize_rule};
use crate::recipe::{
    disabled_declarations, focus_ring_declarations, hover_bg_muted, hover_surface_declarations,
    transition_declarations, FocusRingColor, FocusRingOffset, MotionDuration, SlotRecipe,
    StateCondition,
};
use fandhe_frontend_headless_ui::fandhe_frontend_core::Node;

// headless 型のうち見た目クラスを付与しない本モジュールが必要とするのは
// props/variant/state 型のみ（`crate::bubble` と同型の規約）。パーツ関数
// 8 件は呼び出し側 `class` の除去を担うため同名再定義する。
pub use fandhe_frontend_headless_ui::attachment::{
    AttachmentRootProps, AttachmentState, AttachmentVariant,
};

/// slot 一覧（headless [`fandhe_frontend_headless_ui::attachment`](mod@fandhe_frontend_headless_ui::attachment) の
/// anatomy と 1:1、8 パーツ）。
const SLOTS: &[&str] = &[
    "root", "media", "content", "name", "meta", "progress", "actions", "action",
];

/// この styled Attachment の既定 CSS を組み立てる（内部ヘルパ、
/// [`stylesheet`] のみが呼ぶ）。
fn recipe() -> SlotRecipe {
    let root_base = vec![
        decl("display", "flex"),
        decl("align-items", "center"),
        decl("flex-wrap", "wrap"),
        decl("gap", "var(--fandhe-space-2)"),
        decl("padding", "var(--fandhe-space-2) var(--fandhe-space-3)"),
        decl("border", "1px solid var(--fandhe-color-border)"),
        decl("border-radius", "var(--fandhe-radius-lg)"),
        decl("background", "var(--fandhe-color-bg)"),
        decl("color", "var(--fandhe-color-fg)"),
    ];

    let media_base = vec![
        decl("display", "flex"),
        decl("align-items", "center"),
        decl("justify-content", "center"),
        decl("flex-shrink", "0"),
        decl("width", "var(--fandhe-space-10)"),
        decl("height", "var(--fandhe-space-10)"),
        decl("border-radius", "var(--fandhe-radius-md)"),
        decl("background", "var(--fandhe-color-bg-muted)"),
        decl("overflow", "hidden"),
    ];

    let content_base = vec![
        decl("display", "flex"),
        decl("flex-direction", "column"),
        decl("gap", "var(--fandhe-space-0-5)"),
        decl("flex", "1 1 0%"),
        decl("min-width", "0"),
    ];

    let name_base = vec![
        decl("font-weight", "var(--fandhe-font-font-weight-medium)"),
        decl("white-space", "nowrap"),
        decl("overflow", "hidden"),
        decl("text-overflow", "ellipsis"),
        decl("color", "var(--fandhe-color-fg)"),
    ];

    let meta_base = vec![
        decl("font-size", "var(--fandhe-font-font-size-xs)"),
        decl("color", "var(--fandhe-color-fg-muted)"),
    ];

    let progress_base = vec![
        decl("width", "100%"),
        decl("flex-basis", "100%"),
        // `actions` を常に末尾行へ固定する。DOM 順は media/content/
        // progress/actions だが、`order` で視覚順を media/content/
        // actions/progress へ変え、`progress` の有無によらず `actions` が
        // 1 行目の末尾を維持するようにする。
        decl("order", "1"),
    ];

    let actions_base = vec![
        decl("display", "flex"),
        decl("align-items", "center"),
        decl("gap", "var(--fandhe-space-1)"),
        decl("margin-inline-start", "auto"),
    ];

    let action_base = vec![
        decl("display", "inline-flex"),
        decl("align-items", "center"),
        decl("justify-content", "center"),
        decl("box-sizing", "border-box"),
        decl("width", "var(--fandhe-space-6)"),
        decl("height", "var(--fandhe-space-6)"),
        decl("padding", "0"),
        decl("border", "none"),
        decl("border-radius", "var(--fandhe-radius-sm)"),
        decl("background", "transparent"),
        decl("color", "inherit"),
        decl("cursor", "pointer"),
        decl("line-height", "1"),
        hover_bg_muted(),
    ];

    SlotRecipe::new("attachment", SLOTS)
        .base("root", root_base)
        .base("media", media_base)
        .base("content", content_base)
        .base("name", name_base)
        .base("meta", meta_base)
        .base("progress", progress_base)
        .base("actions", actions_base)
        .base(
            // image 形態の絶対配置 actions のフェード（`data-variant="file"`
            // では opacity が変化しないため実質 no-op）。
            "actions",
            transition_declarations("opacity", MotionDuration::Fast),
        )
        .base("action", action_base)
        .base(
            "action",
            transition_declarations("background", MotionDuration::Fast),
        )
        // `data-variant="image"`: 縦積みのサムネイルカード。
        .state(
            "root",
            StateCondition::AttrEq("data-variant", "image"),
            vec![
                decl("flex-direction", "column"),
                decl("align-items", "stretch"),
                decl("position", "relative"),
                decl("width", "var(--fandhe-attachment-image-width, 12rem)"),
            ],
        )
        // `data-state="error"`: root の枠色（`meta` 側は別 slot のため
        // `stylesheet` 内の raw CSS で追記）。
        .state(
            "root",
            StateCondition::AttrEq("data-state", "error"),
            vec![decl("border-color", "var(--fandhe-color-danger)")],
        )
        // `data-disabled`。
        .state(
            "root",
            StateCondition::Attr("data-disabled"),
            disabled_declarations(),
        )
        .state(
            "action",
            StateCondition::Hover,
            hover_surface_declarations(),
        )
        // `Token`: `ColorPalette` 軸を持たない。`Outside`: `action` の祖先に
        // `overflow: hidden` の slot がない。
        .state(
            "action",
            StateCondition::FocusVisible,
            focus_ring_declarations(FocusRingColor::Token, FocusRingOffset::Outside),
        )
        // `action` 自身の `disabled`（root とは独立。二重減衰を避け
        // `cursor: not-allowed` のみ）。
        .state(
            "action",
            StateCondition::Attr("data-disabled"),
            vec![decl("cursor", "not-allowed")],
        )
}

/// この styled Attachment が生成する静的 CSS 全量を返す（決定的。
/// [`crate::bubble::stylesheet`] と同じ契約）。`data-variant="image"` の
/// `media`/`img`/`actions` 配置、`data-state="error"` 時の `meta` 文字色、
/// `actions` の hover 表示（タッチ端末対策込み）は `root`/`media`/`meta`/
/// `actions` にまたがる組み合わせセレクタのため
/// [`crate::recipe::SlotRecipe::state`]（単一 slot 前提）では表現できず、
/// raw CSS として追記する（モジュール doc「`actions` の hover 表示と
/// タッチ端末対策」節参照）。
#[must_use]
pub fn stylesheet() -> String {
    let mut out = recipe().css();

    const ROOT: &str = r#"[data-scope="attachment"][data-part="root"]"#;
    const MEDIA: &str = r#"[data-scope="attachment"][data-part="media"]"#;
    const ACTIONS: &str = r#"[data-scope="attachment"][data-part="actions"]"#;
    const META: &str = r#"[data-scope="attachment"][data-part="meta"]"#;

    let image_root = format!(r#"{ROOT}[data-variant="image"]"#);

    let append = |rule: Option<String>, out: &mut String| {
        if let Some(css) = rule {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&css);
        }
    };

    // image 形態: media を正方形サムネイルへ。
    let media_selector = format!("{image_root} > {MEDIA}");
    append(
        serialize_rule(
            &media_selector,
            &[
                decl("aspect-ratio", "1 / 1"),
                decl("width", "100%"),
                decl("height", "auto"),
            ],
        ),
        &mut out,
    );

    let media_img_selector = format!("{image_root} > {MEDIA} img");
    append(
        serialize_rule(
            &media_img_selector,
            &[
                decl("width", "100%"),
                decl("height", "100%"),
                decl("object-fit", "cover"),
            ],
        ),
        &mut out,
    );

    // image 形態: actions を右上へ絶対配置（既定表示。hover 機構がある
    // 端末でのみ後段の `@media (hover: hover)` が非表示へ上書きする）。
    let actions_position_selector = format!("{image_root} > {ACTIONS}");
    append(
        serialize_rule(
            &actions_position_selector,
            &[
                decl("position", "absolute"),
                decl("top", "var(--fandhe-space-2)"),
                decl("right", "var(--fandhe-space-2)"),
                decl("margin-inline-start", "0"),
            ],
        ),
        &mut out,
    );

    // `data-state="error"` 時の `meta` 文字色（root とは別 slot のため raw
    // CSS）。
    let error_meta_selector = format!(r#"{ROOT}[data-state="error"] {META}"#);
    append(
        serialize_rule(
            &error_meta_selector,
            &[decl("color", "var(--fandhe-color-danger)")],
        ),
        &mut out,
    );

    // タッチ端末対策（モジュール doc「`actions` の hover 表示とタッチ
    // 端末対策」参照）: `opacity: 0` の既定非表示規則そのものを `@media
    // (hover: hover)` 配下へ限定する。hover 機構を持たない端末では規則が
    // 適用されず、CSS の初期値 `opacity: 1`（常時表示）のまま残る。
    let hidden_selector = format!("{image_root} > {ACTIONS}");
    let reveal_selector =
        format!("{image_root}:hover > {ACTIONS}, {image_root}:focus-within > {ACTIONS}");
    let mut hover_block = String::new();
    let append_hover = |rule: Option<String>, block: &mut String| {
        if let Some(css) = rule {
            if !block.is_empty() {
                block.push('\n');
            }
            block.push_str(&css);
        }
    };
    append_hover(
        serialize_rule(&hidden_selector, &[decl("opacity", "0")]),
        &mut hover_block,
    );
    append_hover(
        serialize_rule(&reveal_selector, &[decl("opacity", "1")]),
        &mut hover_block,
    );
    if !hover_block.is_empty() {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str("@media (hover: hover) {\n");
        for line in hover_block.trim_end_matches('\n').lines() {
            if line.is_empty() {
                out.push('\n');
            } else {
                out.push_str("  ");
                out.push_str(line);
                out.push('\n');
            }
        }
        out.push_str("}\n");
    }

    out
}

/// styled `root` パーツを組み立てる。見た目クラスは付与せず（headless の
/// `data-*` を参照するのみ）、呼び出し側 `class` を
/// `drop_class_attr` で除去してから
/// [`fandhe_frontend_headless_ui::attachment::root`] へそのまま委譲する。
#[must_use]
pub fn root<'a>(
    props: AttachmentRootProps,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    fandhe_frontend_headless_ui::attachment::root(props, drop_class_attr(attrs), children)
}

/// styled `media` パーツを組み立てる。
#[must_use]
pub fn media<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    fandhe_frontend_headless_ui::attachment::media(drop_class_attr(attrs), children)
}

/// styled `content` パーツを組み立てる。
#[must_use]
pub fn content<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    fandhe_frontend_headless_ui::attachment::content(drop_class_attr(attrs), children)
}

/// styled `name` パーツを組み立てる。
#[must_use]
pub fn name<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    fandhe_frontend_headless_ui::attachment::name(drop_class_attr(attrs), children)
}

/// styled `meta` パーツを組み立てる。
#[must_use]
pub fn meta<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    fandhe_frontend_headless_ui::attachment::meta(drop_class_attr(attrs), children)
}

/// styled `progress` パーツを組み立てる。呼び出し側が中身へ
/// [`crate::progress`] の styled パーツ群を入れ子にする契約。
#[must_use]
pub fn progress<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    fandhe_frontend_headless_ui::attachment::progress(drop_class_attr(attrs), children)
}

/// styled `actions` パーツを組み立てる。
#[must_use]
pub fn actions<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    fandhe_frontend_headless_ui::attachment::actions(drop_class_attr(attrs), children)
}

/// styled `action` パーツを組み立てる。`label` は headless
/// [`fandhe_frontend_headless_ui::attachment::action`] が既定エスケープを
/// 経由して `aria-label` へ出力する（本モジュールは再エスケープしない）。
#[must_use]
pub fn action<'a>(
    label: &'a str,
    disabled: bool,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    fandhe_frontend_headless_ui::attachment::action(
        label,
        disabled,
        drop_class_attr(attrs),
        children,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::{render, text as core_text};

    #[test]
    fn stylesheet_is_deterministic_and_targets_data_scope_selectors() {
        let a = stylesheet();
        let b = stylesheet();
        assert_eq!(a, b);
        assert!(a.contains(r#"[data-scope="attachment"][data-part="root"]"#));
    }

    #[test]
    fn stylesheet_never_contains_style_breakout_sequences() {
        let out = stylesheet();
        assert!(!out.contains("</style"));
        assert!(!out.contains('<'));
    }

    #[test]
    fn stylesheet_declares_variant_state_disabled_and_hover_rules() {
        let out = stylesheet();
        assert!(out.contains(r#"[data-variant="image"]"#));
        assert!(out.contains(r#"[data-state="error"]"#));
        assert!(out.contains("[data-disabled]"));
        assert!(out.contains(":hover"));
        assert!(out.contains(":focus-within"));
        assert!(out.contains("object-fit: cover;"));
        assert!(out.contains("@media (hover: hover)"));
        // class ベースの variant/state クラス（`fd-attachment--` 等）は
        // 生成しない。
        assert!(!out.contains("fd-attachment--"));
    }

    #[test]
    fn stylesheet_hides_image_actions_only_inside_hover_media() {
        // モジュール doc「`actions` の hover 表示とタッチ端末対策」節の
        // 回帰: `opacity: 0` は `@media (hover: hover)` 配下にのみ現れ、
        // hover 機構を持たない端末では `opacity: 1`（CSS 初期値）のまま
        // 残ることを固定する。
        let out = stylesheet();
        let media_start = out
            .find("@media (hover: hover)")
            .expect("hover media block");
        let before_media = &out[..media_start];
        assert!(!before_media.contains("opacity: 0;"));
        assert!(out[media_start..].contains("opacity: 0;"));
        assert!(out[media_start..].contains("opacity: 1;"));
    }

    #[test]
    fn root_connects_to_headless_attachment_scope() {
        let html = render(&root(AttachmentRootProps::default(), vec![], vec![]));
        assert!(html.contains(r#"data-scope="attachment" data-part="root""#));
        assert!(html.starts_with("<div"));
    }

    #[test]
    fn all_parts_connect_to_headless_attachment_scope() {
        let media_html = render(&media(vec![], vec![core_text("icon")]));
        assert!(media_html.contains(r#"data-scope="attachment" data-part="media""#));

        let content_html = render(&content(vec![], vec![]));
        assert!(content_html.contains(r#"data-scope="attachment" data-part="content""#));

        let name_html = render(&name(vec![], vec![core_text("report.pdf")]));
        assert!(name_html.contains(r#"data-scope="attachment" data-part="name""#));

        let meta_html = render(&meta(vec![], vec![core_text("PDF · 128 KB")]));
        assert!(meta_html.contains(r#"data-scope="attachment" data-part="meta""#));

        let progress_html = render(&progress(vec![], vec![core_text("64%")]));
        assert!(progress_html.contains(r#"data-scope="attachment" data-part="progress""#));

        let actions_html = render(&actions(vec![], vec![]));
        assert!(actions_html.contains(r#"data-scope="attachment" data-part="actions""#));

        let action_html = render(&action("Delete", false, vec![], vec![]));
        assert!(action_html.contains(r#"data-scope="attachment" data-part="action""#));
        assert!(action_html.contains(r#"aria-label="Delete""#));
    }

    #[test]
    fn caller_class_is_dropped_on_every_part() {
        let html = render(&root(
            AttachmentRootProps::default(),
            vec![("class", "evil")],
            vec![
                media(vec![("class", "evil")], vec![]),
                content(
                    vec![("class", "evil")],
                    vec![
                        name(vec![("class", "evil")], vec![]),
                        meta(vec![("class", "evil")], vec![]),
                    ],
                ),
                progress(vec![("class", "evil")], vec![]),
                actions(
                    vec![("class", "evil")],
                    vec![action("Delete", false, vec![("class", "evil")], vec![])],
                ),
            ],
        ));
        assert!(!html.contains("evil"));
        assert_eq!(html.matches("class=\"").count(), 0);
    }
}
