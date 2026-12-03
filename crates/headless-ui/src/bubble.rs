//! Bubble（shadcn/ui `Bubble` 相当）headless コンポーネント。状態機械を持たない静的部品で [`root`]/[`content`]/[`reactions`]/[`reaction`]/
//! [`collapse_trigger`]/[`collapse_content`] の 6 パーツ。`data-align` は [`crate::message::MessageAlign`] を再利用する（共通語彙の正は message）。
//! 折りたたみは `data-scope` を `bubble` に保つため [`crate::collapsible`] へ委譲せず属性の組み立て方だけ再利用し、`disabled` は持たない。
//!
//! # `data-variant`（shadcn の 7 色調を 3 形態へ縮約）
//! [`BubbleVariant`]（`solid`/`outline`/`plain`）は見た目の形態だけを表し、色調選択は pre-styled-ui の `ColorPalette` の責務。
//!
//! # `data-group-position`（算出は利用者責務）
//! [`BubbleGroupPosition`]（`single`/`first`/`middle`/`last`）は表示状態のみで、どれを選ぶかの算出は呼び出し側が行う。
//!
//! # `reactions`/`reaction`（`role="group"` を採用、`role="img"` は不採用）
//! `role="img"` は子の `data-selected` を読み上げ対象外にするため不採用。[`reaction`] は非インタラクティブな `span` で押下・集計は内包せず、
//! shadcn `BubbleReactions` の `side`/`align` も持ち込まない。
//!
//! # wasm-full 未配線（スコープ外）
//! `MAPPING_TABLE` に `(bubble, collapse-trigger)` → `"toggle"` が無く hydration 後のクリックは inert。CSR は呼び出し側が [`crate::collapsible::Collapsible`] か [`crate::state::Disclosure`] の `state()` を注入する。
//!
//! # セキュリティ不変条件
//! 属性名は `&'static str` 固定、動的値は既定エスケープ経由（REQ-1）。`drop_reserved` が固定付与キーを除去し、hydration 属性は出さない。

use crate::anatomy::{anatomy, Anatomy};
use crate::aria::{aria_controls, aria_expanded, aria_label, role};
use crate::data_attrs::data_state;
use crate::message::MessageAlign;
use crate::state::OpenState;
use fandhe_frontend_core::Node;

/// Bubble の anatomy（`data-scope="bubble"`）。
const ANATOMY: Anatomy = anatomy("bubble");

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

/// [`root`] の見た目の形態（`data-variant`）。モジュール doc 参照。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BubbleVariant {
    /// 塗りつぶし（既定）。
    Solid,
    /// 枠線のみ。
    Outline,
    /// 無装飾（背景・枠線なし）。
    Plain,
}

impl BubbleVariant {
    /// `data-variant` の属性値文字列を返す。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Outline => "outline",
            Self::Plain => "plain",
        }
    }
}

impl Default for BubbleVariant {
    /// 既定は `Solid`（shadcn/ui `Bubble` の既定色調 `default` に対応する
    /// 「最も単純な塗りつぶし表示」を選ぶ判断軸に従った）。
    fn default() -> Self {
        Self::Solid
    }
}

/// 連続発言中の [`root`] の位置（`data-group-position`）。モジュール doc 参照。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BubbleGroupPosition {
    /// 単独（前後に連続する同一発言者の発言がない）。
    Single,
    /// 連続発言の先頭。
    First,
    /// 連続発言の中間。
    Middle,
    /// 連続発言の末尾。
    Last,
}

impl BubbleGroupPosition {
    /// `data-group-position` の属性値文字列を返す。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Single => "single",
            Self::First => "first",
            Self::Middle => "middle",
            Self::Last => "last",
        }
    }
}

impl Default for BubbleGroupPosition {
    /// 既定は `Single`（1 個の吹き出しを単体で描画する最小構成のとき、
    /// 連続発言の判定を必要としない状態を既定とみなす）。
    fn default() -> Self {
        Self::Single
    }
}

/// [`root`] の描画引数。将来の非破壊的拡張に備えた props 構造体
/// （[`crate::message::MessageRootProps`] と同型）。
#[derive(Debug, Clone, Copy, Default)]
pub struct BubbleRootProps {
    /// 見た目の形態。
    pub variant: BubbleVariant,
    /// 水平整列（[`crate::message::MessageAlign`] を再利用。モジュール doc 参照）。
    pub align: MessageAlign,
    /// 連続発言中の位置。
    pub group_position: BubbleGroupPosition,
}

/// [`root`] が固定付与する予約キー。
const ROOT_RESERVED: &[&str] = &["data-variant", "data-align", "data-group-position"];

/// `root` パーツ（`div`）。`data-variant`/`data-align`/`data-group-position`
/// を出力する（モジュール doc 参照）。
#[must_use]
pub fn root<'a>(
    props: BubbleRootProps,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let attrs = drop_reserved(attrs, ROOT_RESERVED);
    let mut merged: Vec<(&'a str, &'a str)> = vec![
        ("data-variant", props.variant.as_str()),
        ("data-align", props.align.as_str()),
        ("data-group-position", props.group_position.as_str()),
    ];
    merged.extend(attrs);
    ANATOMY.part("root", "div", merged, children)
}

/// パーツが固定属性を持たない場合の空の予約キー定数
/// （[`crate::message::NO_RESERVED`] と同型）。
const NO_RESERVED: &[&str] = &[];

/// `content` パーツ（`div`）。本文スロット（Markdown レンダリング結果等は
/// 利用者責務、[`crate::message::content`] と同じ判断軸）。
#[must_use]
pub fn content<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    let attrs = drop_reserved(attrs, NO_RESERVED);
    ANATOMY.part("content", "div", attrs, children)
}

/// [`reactions`] が固定付与する予約キー。
const REACTIONS_RESERVED: &[&str] = &["role", "aria-label"];

/// `reactions` パーツ（`div`）。`role="group"` を固定出力し、`label` は
/// 動的値であり [`fandhe_frontend_core::render`] の既定エスケープを経由して
/// `aria-label` へ出力する（空文字列のときは省略する。モジュール doc 参照）。
#[must_use]
pub fn reactions<'a>(label: &'a str, attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    let attrs = drop_reserved(attrs, REACTIONS_RESERVED);
    let mut merged: Vec<(&'a str, &'a str)> = vec![role("group")];
    if !label.is_empty() {
        merged.push(aria_label(label));
    }
    merged.extend(attrs);
    ANATOMY.part("reactions", "div", merged, children)
}

/// [`reaction`] が固定付与する予約キー。
const REACTION_RESERVED: &[&str] = &["data-selected"];

/// `reaction` パーツ（`span`）。非インタラクティブな表示用パーツであり、
/// 押下・集計・トグルは内包しない（モジュール doc 参照）。`selected` は「存在で真を表す」存在属性として
/// `data-selected` へ反映する。
#[must_use]
pub fn reaction<'a>(selected: bool, attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    let attrs = drop_reserved(attrs, REACTION_RESERVED);
    let mut merged: Vec<(&'a str, &'a str)> = vec![];
    if selected {
        merged.push(("data-selected", ""));
    }
    merged.extend(attrs);
    ANATOMY.part("reaction", "span", merged, children)
}

/// [`collapse_trigger`] が固定付与する予約キー。
const COLLAPSE_TRIGGER_RESERVED: &[&str] =
    &["type", "aria-expanded", "aria-controls", "data-state"];

/// `collapse-trigger` パーツ（`button`）。フォーム内配置時の意図しない
/// submit を防ぐため `type="button"` を固定で付与する（A05 セキュリティ
/// 設定ミス対策、[`crate::collapsible::trigger`] と同型）。`controls` が
/// `Some` のとき `aria-controls` で [`collapse_content`] と関連付ける。
/// `disabled` は持たない（モジュール doc 参照）。
#[must_use]
pub fn collapse_trigger<'a>(
    state: OpenState,
    controls: Option<&'a str>,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let attrs = drop_reserved(attrs, COLLAPSE_TRIGGER_RESERVED);
    let mut merged: Vec<(&'a str, &'a str)> = vec![
        ("type", "button"),
        aria_expanded(state.is_open()),
        data_state(state.as_data_state()),
    ];
    if let Some(id) = controls {
        merged.push(aria_controls(id));
    }
    merged.extend(attrs);
    ANATOMY.part("collapse-trigger", "button", merged, children)
}

/// [`collapse_content`] が固定付与する予約キー。
const COLLAPSE_CONTENT_RESERVED: &[&str] = &["data-state", "id", "hidden"];

/// `collapse-content` パーツ（`div`）。closed のとき `hidden` 存在属性を
/// 付与し、JS なしの SSR でも閉状態を表現する（[`crate::collapsible::content`]
/// と同型）。`id` が `Some` のとき [`collapse_trigger`] の `controls` と対で
/// `aria-controls` 関連付けを成立させる。
#[must_use]
pub fn collapse_content<'a>(
    state: OpenState,
    id: Option<&'a str>,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let attrs = drop_reserved(attrs, COLLAPSE_CONTENT_RESERVED);
    let mut merged: Vec<(&'a str, &'a str)> = vec![data_state(state.as_data_state())];
    if let Some(id) = id {
        merged.push(("id", id));
    }
    if !state.is_open() {
        merged.push(("hidden", ""));
    }
    merged.extend(attrs);
    ANATOMY.part("collapse-content", "div", merged, children)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::{render, text};

    #[test]
    fn root_defaults_are_solid_start_single() {
        let node = root(BubbleRootProps::default(), vec![], vec![]);
        let html = render(&node);
        assert!(html.starts_with("<div"));
        assert!(html.contains(r#"data-scope="bubble""#));
        assert!(html.contains(r#"data-part="root""#));
        assert!(html.contains(r#"data-variant="solid""#));
        assert!(html.contains(r#"data-align="start""#));
        assert!(html.contains(r#"data-group-position="single""#));
    }

    #[test]
    fn root_variant_vocabulary_is_fixed() {
        for (variant, expected) in [
            (BubbleVariant::Solid, "solid"),
            (BubbleVariant::Outline, "outline"),
            (BubbleVariant::Plain, "plain"),
        ] {
            let props = BubbleRootProps {
                variant,
                ..Default::default()
            };
            let html = render(&root(props, vec![], vec![]));
            assert!(html.contains(&format!(r#"data-variant="{expected}""#)));
        }
    }

    #[test]
    fn root_align_vocabulary_is_fixed() {
        for (align, expected) in [(MessageAlign::Start, "start"), (MessageAlign::End, "end")] {
            let props = BubbleRootProps {
                align,
                ..Default::default()
            };
            let html = render(&root(props, vec![], vec![]));
            assert!(html.contains(&format!(r#"data-align="{expected}""#)));
        }
    }

    #[test]
    fn root_group_position_vocabulary_is_fixed() {
        for (position, expected) in [
            (BubbleGroupPosition::Single, "single"),
            (BubbleGroupPosition::First, "first"),
            (BubbleGroupPosition::Middle, "middle"),
            (BubbleGroupPosition::Last, "last"),
        ] {
            let props = BubbleRootProps {
                group_position: position,
                ..Default::default()
            };
            let html = render(&root(props, vec![], vec![]));
            assert!(html.contains(&format!(r#"data-group-position="{expected}""#)));
        }
    }

    #[test]
    fn root_align_is_independent_from_variant_and_group_position() {
        // data-align は variant/group-position から自動導出しない独立軸で
        // あることを固定する（モジュール doc 参照）。
        let props = BubbleRootProps {
            variant: BubbleVariant::Outline,
            align: MessageAlign::End,
            group_position: BubbleGroupPosition::Last,
        };
        let html = render(&root(props, vec![], vec![]));
        assert!(html.contains(r#"data-variant="outline""#));
        assert!(html.contains(r#"data-align="end""#));
        assert!(html.contains(r#"data-group-position="last""#));
    }

    #[test]
    fn root_drops_reserved_attrs_case_insensitively() {
        let node = root(
            BubbleRootProps::default(),
            vec![
                ("Data-Variant", "spoofed"),
                ("DATA-ALIGN", "end"),
                ("data-group-position", "spoofed"),
                ("data-testid", "kept"),
            ],
            vec![],
        );
        let html = render(&node);
        assert!(html.contains(r#"data-variant="solid""#));
        assert!(html.contains(r#"data-align="start""#));
        assert!(html.contains(r#"data-group-position="single""#));
        assert!(!html.contains("spoofed"));
        assert!(html.contains(r#"data-testid="kept""#));
    }

    #[test]
    fn content_is_a_plain_slot() {
        let html = render(&content(vec![], vec![text("hello")]));
        assert!(html.starts_with("<div"));
        assert!(html.contains(r#"data-scope="bubble""#));
        assert!(html.contains(r#"data-part="content""#));
        assert!(html.contains("hello"));
    }

    #[test]
    fn reactions_has_role_group_and_optional_aria_label() {
        let without_label = render(&reactions("", vec![], vec![]));
        assert!(without_label.contains(r#"role="group""#));
        assert!(!without_label.contains("aria-label"));

        let with_label = render(&reactions("3 reactions", vec![], vec![]));
        assert!(with_label.contains(r#"role="group""#));
        assert!(with_label.contains(r#"aria-label="3 reactions""#));
    }

    #[test]
    fn reactions_drops_reserved_attrs_case_insensitively() {
        let html = render(&reactions(
            "Reactions",
            vec![("Role", "presentation"), ("ARIA-LABEL", "spoofed")],
            vec![],
        ));
        assert!(html.contains(r#"role="group""#));
        assert!(html.contains(r#"aria-label="Reactions""#));
        assert!(!html.contains("spoofed"));
    }

    #[test]
    fn reaction_selected_is_a_presence_attribute() {
        let selected = render(&reaction(true, vec![], vec![]));
        assert!(selected.contains(r#"data-selected="""#));

        let unselected = render(&reaction(false, vec![], vec![]));
        assert!(!unselected.contains("data-selected"));
    }

    #[test]
    fn reaction_drops_reserved_attrs_case_insensitively() {
        let html = render(&reaction(false, vec![("Data-Selected", "spoofed")], vec![]));
        assert!(!html.contains("data-selected"));
        assert!(!html.contains("spoofed"));
    }

    #[test]
    fn collapse_trigger_reflects_open_state_and_optional_controls() {
        let open = render(&collapse_trigger(
            OpenState::Open,
            Some("bubble-collapse-1"),
            vec![],
            vec![],
        ));
        assert!(open.contains(r#"type="button""#));
        assert!(open.contains(r#"aria-expanded="true""#));
        assert!(open.contains(r#"data-state="open""#));
        assert!(open.contains(r#"aria-controls="bubble-collapse-1""#));

        let closed = render(&collapse_trigger(OpenState::Closed, None, vec![], vec![]));
        assert!(closed.contains(r#"aria-expanded="false""#));
        assert!(closed.contains(r#"data-state="closed""#));
        assert!(!closed.contains("aria-controls"));
    }

    #[test]
    fn collapse_trigger_drops_reserved_attrs_case_insensitively() {
        let html = render(&collapse_trigger(
            OpenState::Closed,
            None,
            vec![
                ("Type", "submit"),
                ("ARIA-EXPANDED", "true"),
                ("Data-State", "open"),
            ],
            vec![],
        ));
        assert!(html.contains(r#"type="button""#));
        assert!(!html.contains(r#"type="submit""#));
        assert!(html.contains(r#"aria-expanded="false""#));
        assert!(html.contains(r#"data-state="closed""#));
    }

    #[test]
    fn collapse_content_hides_when_closed_and_exposes_id() {
        let open = render(&collapse_content(
            OpenState::Open,
            Some("bubble-collapse-1"),
            vec![],
            vec![text("detail")],
        ));
        assert!(open.contains(r#"data-state="open""#));
        assert!(open.contains(r#"id="bubble-collapse-1""#));
        assert!(!open.contains("hidden"));
        assert!(open.contains("detail"));

        let closed = render(&collapse_content(OpenState::Closed, None, vec![], vec![]));
        assert!(closed.contains(r#"data-state="closed""#));
        assert!(closed.contains("hidden"));
        assert!(!closed.contains("id="));
    }

    #[test]
    fn collapse_content_drops_reserved_attrs_case_insensitively() {
        let html = render(&collapse_content(
            OpenState::Closed,
            None,
            vec![("Data-State", "open"), ("Hidden", "spoofed"), ("ID", "x")],
            vec![],
        ));
        assert!(html.contains(r#"data-state="closed""#));
        assert!(html.contains("hidden"));
        assert!(!html.contains(r#"id="x""#));
    }

    #[test]
    fn no_part_emits_hydration_attributes() {
        let html = render(&root(
            BubbleRootProps::default(),
            vec![],
            vec![
                content(vec![], vec![]),
                reactions("", vec![], vec![reaction(true, vec![], vec![])]),
                collapse_trigger(OpenState::Closed, Some("c1"), vec![], vec![]),
                collapse_content(OpenState::Closed, Some("c1"), vec![], vec![]),
            ],
        ));
        assert!(!html.contains("data-hydrate-"));
    }

    #[test]
    fn nesting_message_content_does_not_leak_bubble_scope() {
        // message::content スロット内へ bubble を入れ子にしても、それぞれの
        // scope が独立して固定されることを固定する（メッセージ内に複数
        // 吹き出しを並べる想定の回帰）。
        let node = crate::message::content(
            vec![],
            vec![root(BubbleRootProps::default(), vec![], vec![])],
        );
        let html = render(&node);
        assert!(html.contains(r#"data-scope="message""#));
        assert!(html.contains(r#"data-scope="bubble""#));
        assert!(html.contains(r#"data-part="content""#));
        assert!(html.contains(r#"data-part="root""#));
    }
}
