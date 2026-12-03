//! Attachment（shadcn/ui `Attachment` 相当）headless コンポーネント。状態機械を持たない静的部品で、削除等は呼び出し側が配線する。pre-styled-ui 側の recipe は本モジュールのスコープ外（#2112）。
//!
//! # イシュータイトルとの差分（`action` パーツの追加）
//! タイトルの 7 パーツ（`root`/`media`/`content`/`name`/`meta`/`progress`/`actions`）に、削除用の `button` として `action` を足した 8 パーツ。
//!
//! # 会話系 4 部品の共通語彙への不追随（意図的）
//! `data-role`/`data-align` は持たない（整列は外側の message/bubble から継承）。`data-variant`（`file` | `image`）は [`root`] だけに付ける。
//!
//! # `progress` は attachment scope のスロット（[`crate::progress::Progress`] を委譲しない）
//! 委譲すると `data-scope` が切り替わるため `div` スロットとし、呼び出し側が [`crate::progress::Progress`] のパーツを入れ子にする。
//!
//! # `actions`/`action`（削除等の個別アクション）
//! [`action`] は `type="button"` 固定、`label` が空でなければ `aria-label`、`disabled` はネイティブ属性 + `data-disabled`。アイコンのみなら必ず `label` を渡す。
//!
//! # shadcn/ui 実 API との意図的差分
//! `data-state` は `idle` | `uploading` | `error` のみ。`size`/`orientation`/trigger/group は持たない。[`name`]/[`meta`] は整形済み文字列のみ（`docs/policy/intentional-non-adoption.md` §3.25/§3.23）。
//!
//! # セキュリティ不変条件
//! 属性名は `&'static str` 固定、動的値は [`fandhe_frontend_core::render`] の既定エスケープ経由（REQ-1）。`drop_reserved` が固定付与キーを除去し、hydration 属性は出さない。

use crate::anatomy::{anatomy, Anatomy};
use crate::aria::aria_label;
use crate::data_attrs::{data_disabled, data_state};
use fandhe_frontend_core::Node;

/// Attachment の anatomy（`data-scope="attachment"`）。
const ANATOMY: Anatomy = anatomy("attachment");

/// 呼び出し側 `attrs` から予約キー（本モジュールが固定付与する属性名）を
/// 除去する（ASCII 大文字小文字無視の完全一致）。`fandhe_frontend_core::el`
/// は属性の重複除去をしないため、これを経由しない呼び出しは状態属性の
/// なりすましを許してしまう（[`crate::message::drop_reserved`] と同型）。
fn drop_reserved<'a>(
    attrs: Vec<(&'a str, &'a str)>,
    reserved: &'static [&'static str],
) -> Vec<(&'a str, &'a str)> {
    attrs
        .into_iter()
        .filter(|(k, _)| !reserved.iter().any(|r| k.eq_ignore_ascii_case(r)))
        .collect()
}

/// [`root`] の表示形態（`data-variant`）。モジュール doc 参照。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentVariant {
    /// 種別アイコン表示（既定）。
    File,
    /// 画像プレビュー表示。
    Image,
}

impl AttachmentVariant {
    /// `data-variant` の属性値文字列を返す。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Image => "image",
        }
    }
}

impl Default for AttachmentVariant {
    /// 既定は `File`（画像プレビューが取得できない添付が最も単純な
    /// 構成であるため。他 props 既定と同じ判断軸）。
    fn default() -> Self {
        Self::File
    }
}

/// [`root`] のアップロード状態（`data-state`）。モジュール doc 参照。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentState {
    /// 通常表示（アップロード完了・待機中を含む、既定）。
    Idle,
    /// アップロード進行中。[`progress`] スロットと併用する想定。
    Uploading,
    /// アップロード失敗。
    Error,
}

impl AttachmentState {
    /// `data-state` の属性値文字列を返す。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Uploading => "uploading",
            Self::Error => "error",
        }
    }
}

impl Default for AttachmentState {
    /// 既定は `Idle`（アップロード動作を伴わない最も単純な表示）。
    fn default() -> Self {
        Self::Idle
    }
}

/// [`root`] の描画引数。将来の非破壊的拡張に備えた props 構造体
/// （[`crate::bubble::BubbleRootProps`] と同型）。
#[derive(Debug, Clone, Copy, Default)]
pub struct AttachmentRootProps {
    /// 表示形態。
    pub variant: AttachmentVariant,
    /// アップロード状態。
    pub state: AttachmentState,
    /// `true` なら `data-disabled` 存在属性を付与する。
    pub disabled: bool,
}

/// [`root`] が固定付与する予約キー。
const ROOT_RESERVED: &[&str] = &["data-variant", "data-state", "data-disabled"];

/// `root` パーツ（`div`）。`data-variant`/`data-state`/`data-disabled` を
/// 出力する（モジュール doc 参照）。
#[must_use]
pub fn root<'a>(
    props: AttachmentRootProps,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let attrs = drop_reserved(attrs, ROOT_RESERVED);
    let mut merged: Vec<(&'a str, &'a str)> = vec![
        ("data-variant", props.variant.as_str()),
        data_state(props.state.as_str()),
    ];
    merged.extend(data_disabled(props.disabled));
    merged.extend(attrs);
    ANATOMY.part("root", "div", merged, children)
}

/// パーツが固定属性を持たない場合の空の予約キー定数
/// （[`crate::message::NO_RESERVED`] と同型）。
const NO_RESERVED: &[&str] = &[];

/// `media` パーツ（`div`）。画像プレビュー（`img`）または種別アイコンを
/// children として受けるスロット（モジュール doc 参照）。
#[must_use]
pub fn media<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    let attrs = drop_reserved(attrs, NO_RESERVED);
    ANATOMY.part("media", "div", attrs, children)
}

/// `content` パーツ（`div`）。[`name`]/[`meta`] を束ねるスロット。
#[must_use]
pub fn content<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    let attrs = drop_reserved(attrs, NO_RESERVED);
    ANATOMY.part("content", "div", attrs, children)
}

/// `name` パーツ（`span`）。ファイル名を children
/// （[`fandhe_frontend_core::text`]）で受け取るスロット。
#[must_use]
pub fn name<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    let attrs = drop_reserved(attrs, NO_RESERVED);
    ANATOMY.part("name", "span", attrs, children)
}

/// `meta` パーツ（`span`）。種別・サイズ・進捗率等の**整形済み文字列**を
/// children で受け取るスロット（モジュール doc 参照）。
#[must_use]
pub fn meta<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    let attrs = drop_reserved(attrs, NO_RESERVED);
    ANATOMY.part("meta", "span", attrs, children)
}

/// `progress` パーツ（`div`）。attachment scope の単純なスロットであり、
/// 呼び出し側が中身へ [`crate::progress::Progress`] のパーツ群を入れ子に
/// する契約とする（モジュール doc 参照）。
#[must_use]
pub fn progress<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    let attrs = drop_reserved(attrs, NO_RESERVED);
    ANATOMY.part("progress", "div", attrs, children)
}

/// `actions` パーツ（`div`）。[`action`] 群を束ねるコンテナ。
#[must_use]
pub fn actions<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    let attrs = drop_reserved(attrs, NO_RESERVED);
    ANATOMY.part("actions", "div", attrs, children)
}

/// [`action`] が固定付与する予約キー。
const ACTION_RESERVED: &[&str] = &["type", "aria-label", "disabled", "data-disabled"];

/// `action` パーツ（`button`）。削除等の個別アクション（shadcn
/// `AttachmentAction` 相当、モジュール doc 参照）。
/// `type="button"` を固定付与し、`label` が空文字列でないときのみ
/// `aria-label` を出力する。`disabled` はネイティブ `disabled` +
/// `data-disabled` の両方に反映する
/// （[`crate::file_upload::item_delete_trigger`] と同型のパターン）。
#[must_use]
pub fn action<'a>(
    label: &'a str,
    disabled: bool,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let attrs = drop_reserved(attrs, ACTION_RESERVED);
    let mut merged: Vec<(&'a str, &'a str)> = vec![("type", "button")];
    if !label.is_empty() {
        merged.push(aria_label(label));
    }
    if disabled {
        merged.push(("disabled", ""));
    }
    merged.extend(data_disabled(disabled));
    merged.extend(attrs);
    ANATOMY.part("action", "button", merged, children)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::{render, text};

    #[test]
    fn root_defaults_are_file_idle_enabled() {
        let node = root(AttachmentRootProps::default(), vec![], vec![]);
        let html = render(&node);
        assert!(html.starts_with("<div"));
        assert!(html.contains(r#"data-scope="attachment""#));
        assert!(html.contains(r#"data-part="root""#));
        assert!(html.contains(r#"data-variant="file""#));
        assert!(html.contains(r#"data-state="idle""#));
        assert!(!html.contains("data-disabled"));
    }

    #[test]
    fn root_variant_vocabulary_is_fixed() {
        for (variant, expected) in [
            (AttachmentVariant::File, "file"),
            (AttachmentVariant::Image, "image"),
        ] {
            let props = AttachmentRootProps {
                variant,
                ..Default::default()
            };
            let html = render(&root(props, vec![], vec![]));
            assert!(html.contains(&format!(r#"data-variant="{expected}""#)));
        }
    }

    #[test]
    fn root_state_vocabulary_is_fixed() {
        for (state, expected) in [
            (AttachmentState::Idle, "idle"),
            (AttachmentState::Uploading, "uploading"),
            (AttachmentState::Error, "error"),
        ] {
            let props = AttachmentRootProps {
                state,
                ..Default::default()
            };
            let html = render(&root(props, vec![], vec![]));
            assert!(html.contains(&format!(r#"data-state="{expected}""#)));
        }
    }

    #[test]
    fn root_disabled_is_a_presence_attribute() {
        let disabled = render(&root(
            AttachmentRootProps {
                disabled: true,
                ..Default::default()
            },
            vec![],
            vec![],
        ));
        assert!(disabled.contains(r#"data-disabled="""#));

        let enabled = render(&root(AttachmentRootProps::default(), vec![], vec![]));
        assert!(!enabled.contains("data-disabled"));
    }

    #[test]
    fn root_drops_reserved_attrs_case_insensitively() {
        let node = root(
            AttachmentRootProps::default(),
            vec![
                ("Data-Variant", "spoofed"),
                ("DATA-STATE", "error"),
                ("data-disabled", "spoofed"),
                ("data-testid", "kept"),
            ],
            vec![],
        );
        let html = render(&node);
        assert!(html.contains(r#"data-variant="file""#));
        assert!(html.contains(r#"data-state="idle""#));
        assert!(!html.contains("spoofed"));
        assert!(html.contains(r#"data-testid="kept""#));
    }

    #[test]
    fn media_content_name_meta_are_plain_slots() {
        let media_html = render(&media(vec![], vec![text("icon")]));
        assert!(media_html.contains(r#"data-part="media""#));
        assert!(media_html.contains("icon"));

        let content_html = render(&content(vec![], vec![text("wrap")]));
        assert!(content_html.contains(r#"data-part="content""#));

        let name_html = render(&name(vec![], vec![text("report.pdf")]));
        assert!(name_html.starts_with("<span"));
        assert!(name_html.contains(r#"data-part="name""#));
        assert!(name_html.contains("report.pdf"));

        let meta_html = render(&meta(vec![], vec![text("PDF · 128 KB")]));
        assert!(meta_html.starts_with("<span"));
        assert!(meta_html.contains(r#"data-part="meta""#));
        assert!(meta_html.contains("128 KB"));
    }

    #[test]
    fn progress_is_a_plain_slot() {
        let html = render(&progress(vec![], vec![text("64%")]));
        assert!(html.starts_with("<div"));
        assert!(html.contains(r#"data-scope="attachment""#));
        assert!(html.contains(r#"data-part="progress""#));
        assert!(html.contains("64%"));
    }

    #[test]
    fn progress_nesting_crate_progress_keeps_scopes_independent() {
        // attachment::progress スロットへ crate::progress::Progress のパーツを
        // 入れ子にしても、それぞれの scope が独立して固定されることを固定
        // する（モジュール doc 参照）。
        let inner = crate::progress::Progress::new(
            0.0,
            100.0,
            Some(64.0),
            crate::data_attrs::Orientation::Horizontal,
        );
        let node = progress(
            vec![],
            vec![inner.root(
                None,
                vec![],
                vec![inner.track(vec![], vec![inner.range(vec![], vec![])])],
            )],
        );
        let html = render(&node);
        assert!(html.contains(r#"data-scope="attachment""#));
        assert!(html.contains(r#"data-part="progress""#));
        assert!(html.contains(r#"data-scope="progress""#));
        assert!(html.contains(r#"data-part="root""#));
        assert!(html.contains(r#"data-part="track""#));
        assert!(html.contains(r#"data-part="range""#));
    }

    #[test]
    fn actions_is_a_plain_container() {
        let html = render(&actions(
            vec![],
            vec![action("Delete", false, vec![], vec![])],
        ));
        assert!(html.contains(r#"data-part="actions""#));
        assert!(html.contains(r#"data-part="action""#));
    }

    #[test]
    fn action_has_type_button_and_optional_aria_label() {
        let without_label = render(&action("", false, vec![], vec![]));
        assert!(without_label.contains(r#"type="button""#));
        assert!(!without_label.contains("aria-label"));
        assert!(!without_label.contains("disabled"));

        let with_label = render(&action("Delete report.pdf", false, vec![], vec![]));
        assert!(with_label.contains(r#"aria-label="Delete report.pdf""#));
    }

    #[test]
    fn action_disabled_sets_native_and_data_attrs() {
        let html = render(&action("Delete", true, vec![], vec![]));
        assert!(html.contains(r#"disabled="""#));
        assert!(html.contains(r#"data-disabled="""#));

        let enabled = render(&action("Delete", false, vec![], vec![]));
        assert!(!enabled.contains("disabled"));
    }

    #[test]
    fn action_drops_reserved_attrs_case_insensitively() {
        let html = render(&action(
            "Delete",
            false,
            vec![
                ("Type", "submit"),
                ("ARIA-LABEL", "spoofed"),
                ("Disabled", "true"),
                ("Data-Disabled", "true"),
            ],
            vec![],
        ));
        assert!(html.contains(r#"type="button""#));
        assert!(!html.contains(r#"type="submit""#));
        assert!(html.contains(r#"aria-label="Delete""#));
        assert!(!html.contains("spoofed"));
        assert!(!html.contains("disabled"));
    }

    #[test]
    fn no_part_emits_hydration_attributes() {
        let html = render(&root(
            AttachmentRootProps::default(),
            vec![],
            vec![
                media(vec![], vec![]),
                content(vec![], vec![name(vec![], vec![]), meta(vec![], vec![])]),
                progress(vec![], vec![]),
                actions(vec![], vec![action("Delete", false, vec![], vec![])]),
            ],
        ));
        assert!(!html.contains("data-hydrate-"));
    }

    #[test]
    fn nesting_message_content_does_not_leak_attachment_scope() {
        // message::content スロット内へ attachment を入れ子にしても、
        // それぞれの scope が独立して固定されることを固定する（会話 1 発言
        // 内に添付ファイルを並べる想定の回帰）。
        let node = crate::message::content(
            vec![],
            vec![root(AttachmentRootProps::default(), vec![], vec![])],
        );
        let html = render(&node);
        assert!(html.contains(r#"data-scope="message""#));
        assert!(html.contains(r#"data-scope="attachment""#));
        assert!(html.contains(r#"data-part="content""#));
        assert!(html.contains(r#"data-part="root""#));
    }
}
