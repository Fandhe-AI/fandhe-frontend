//! Button Group（shadcn/ui Button Group 相当）headless コンポーネント。`root`/`separator`/`text` の 3 パーツで、状態機械を持たない静的部品（pre-styled-ui 側の recipe は本モジュールのスコープ外、#2060）。
//!
//! # `role="group"` の静的グループであり `toolbar` と異なる
//! [`root`] は `role="group"`。[`crate::toolbar`](mod@crate::toolbar) の roving tabindex は持たず、フォーカス順序はネイティブの Tab 順に委ねる。
//! `aria-orientation` は `group` に許可されないため付けず、向きは `data-orientation` だけで表す。
//!
//! # ネスト
//! [`root`] はネスト可で、内側の `root` は自身の `data-orientation` だけを持つ。先頭・末尾ボタンの角丸連結用 `data-*` は追加しない
//! （`:first-child`/`:last-child` で表現でき、装飾は `docs/policy/intentional-non-adoption.md` §3.25 により pre-styled-ui の責務）。
//!
//! # `separator` と `text`
//! [`separator`] はグループの向きと直交する `aria-orientation`/`data-orientation` を出す（[`crate::toolbar::separator`]/
//! [`crate::action_bar::separator`] と同じ）。[`text`] はラベル用の `<div>`。hydration 属性は出力しない。
//!
//! # セキュリティ不変条件
//! 属性名は `&'static str` 固定、動的値は [`fandhe_frontend_core::render`] の既定エスケープ経由（REQ-1、`raw_html()` 不使用）。`drop_reserved` が
//! パート別の `*_RESERVED` で固定付与キーを除去し、`data-scope`/`data-part` の偽装は [`crate::anatomy::Anatomy::part`] が除去する。

use crate::anatomy::{anatomy, Anatomy};
use crate::aria::{aria_label, aria_orientation, role};
use crate::data_attrs::{data_orientation, Orientation};
use fandhe_frontend_core::Node;

/// Button Group の anatomy（`data-scope="button-group"`）。
const ANATOMY: Anatomy = anatomy("button-group");

/// [`root`] が固定付与する予約キー。
const ROOT_RESERVED: &[&str] = &["role", "data-orientation", "aria-label"];

/// [`separator`] が固定付与する予約キー。
const SEPARATOR_RESERVED: &[&str] = &["role", "aria-orientation", "data-orientation"];

/// [`text`] は現状固定属性を持たないが、将来の追加に備え対称性のため
/// 空の予約キー定数を用意する（[`drop_reserved`] は空スライスでも安全に
/// 動作する）。
const TEXT_RESERVED: &[&str] = &[];

/// 呼び出し側 `attrs` から予約キー（本モジュールが固定付与する属性名）を
/// 除去する（ASCII 大文字小文字無視の完全一致）。`fandhe_frontend_core::el`
/// は属性の重複除去をしないため、これを経由しない呼び出しは状態属性の
/// なりすましを許してしまう（[`crate::toolbar::drop_reserved`] と同型）。
fn drop_reserved<'a>(
    attrs: Vec<(&'a str, &'a str)>,
    reserved: &'static [&'static str],
) -> Vec<(&'a str, &'a str)> {
    attrs
        .into_iter()
        .filter(|(k, _)| !reserved.iter().any(|r| k.eq_ignore_ascii_case(r)))
        .collect()
}

/// Root パーツ（`div`）。`role="group"` + `data-orientation` を固定出力
/// する（`aria-orientation` は付与しない、モジュール doc 参照）。`label`
/// は動的値であり [`fandhe_frontend_core::render`] の既定エスケープを
/// 経由して `aria-label` へ出力する（空文字列のときは省略する。
/// `aria-labelledby` を使いたい場合は呼び出し側が `attrs` 経由で渡す）。
/// ネスト（`root` の子に別の `root`）を許容する。
#[must_use]
pub fn root<'a>(
    orientation: Orientation,
    label: &'a str,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let attrs = drop_reserved(attrs, ROOT_RESERVED);
    let mut merged: Vec<(&'a str, &'a str)> = vec![role("group"), data_orientation(orientation)];
    if !label.is_empty() {
        merged.push(aria_label(label));
    }
    merged.extend(attrs);
    ANATOMY.part("root", "div", merged, children)
}

/// Separator パーツ（`div`）。`role="separator"` + グループ自身の向きと
/// **直交**する `aria-orientation`/`data-orientation` を固定出力する
/// （横並びグループのセパレータは縦線になるため `vertical`、
/// [`crate::toolbar::separator`] と同じ判断）。
#[must_use]
pub fn separator<'a>(
    group_orientation: Orientation,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let orthogonal = match group_orientation {
        Orientation::Horizontal => Orientation::Vertical,
        Orientation::Vertical => Orientation::Horizontal,
    };
    let attrs = drop_reserved(attrs, SEPARATOR_RESERVED);
    let mut merged: Vec<(&'a str, &'a str)> = vec![
        role("separator"),
        aria_orientation(orthogonal),
        data_orientation(orthogonal),
    ];
    merged.extend(attrs);
    ANATOMY.part("separator", "div", merged, children)
}

/// Text パーツ（`div`）。shadcn/ui の `ButtonGroupText` 相当のラベル用
/// 非ボタン要素（モジュール doc 参照）。固定付与属性を持たない。
#[must_use]
pub fn text<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    let attrs = drop_reserved(attrs, TEXT_RESERVED);
    ANATOMY.part("text", "div", attrs, children)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::render;

    #[test]
    fn root_horizontal_has_group_role_and_no_aria_orientation() {
        let node = root(Orientation::Horizontal, "Actions", vec![], vec![]);
        let html = render(&node);
        assert!(html.contains(r#"data-scope="button-group""#));
        assert!(html.contains(r#"data-part="root""#));
        assert!(html.contains(r#"role="group""#));
        assert!(html.contains(r#"data-orientation="horizontal""#));
        assert!(html.contains(r#"aria-label="Actions""#));
        assert!(!html.contains("aria-orientation"));
    }

    #[test]
    fn root_vertical_sets_data_orientation() {
        let node = root(Orientation::Vertical, "", vec![], vec![]);
        let html = render(&node);
        assert!(html.contains(r#"data-orientation="vertical""#));
        assert!(!html.contains("aria-label"));
    }

    #[test]
    fn root_empty_label_omits_aria_label() {
        let node = root(Orientation::Horizontal, "", vec![], vec![]);
        let html = render(&node);
        assert!(!html.contains("aria-label"));
    }

    #[test]
    fn separator_orientation_is_orthogonal_to_group() {
        let horizontal_group_sep = render(&separator(Orientation::Horizontal, vec![], vec![]));
        assert!(horizontal_group_sep.contains(r#"role="separator""#));
        assert!(horizontal_group_sep.contains(r#"aria-orientation="vertical""#));
        assert!(horizontal_group_sep.contains(r#"data-orientation="vertical""#));

        let vertical_group_sep = render(&separator(Orientation::Vertical, vec![], vec![]));
        assert!(vertical_group_sep.contains(r#"aria-orientation="horizontal""#));
        assert!(vertical_group_sep.contains(r#"data-orientation="horizontal""#));
    }

    #[test]
    fn text_part_has_no_fixed_attrs() {
        let node = text(vec![("data-testid", "label")], vec![]);
        let html = render(&node);
        assert!(html.contains(r#"data-scope="button-group""#));
        assert!(html.contains(r#"data-part="text""#));
        assert!(html.contains(r#"data-testid="label""#));
    }

    #[test]
    fn nested_root_keeps_independent_orientation() {
        let inner = root(Orientation::Vertical, "", vec![], vec![]);
        let outer = root(Orientation::Horizontal, "", vec![], vec![inner]);
        let html = render(&outer);
        // 外側の data-orientation="horizontal" が先に、内側の
        // data-orientation="vertical" が後に出現し、双方が独立して
        // 保持されていることを確認する。
        let horizontal_idx = html.find(r#"data-orientation="horizontal""#).unwrap();
        let vertical_idx = html.find(r#"data-orientation="vertical""#).unwrap();
        assert!(horizontal_idx < vertical_idx);
    }

    #[test]
    fn root_drops_impersonated_reserved_keys_case_insensitively() {
        let node = root(
            Orientation::Horizontal,
            "Actions",
            vec![
                ("Role", "toolbar"),
                ("DATA-ORIENTATION", "vertical"),
                ("aria-label", "Fake"),
                ("data-testid", "kept"),
            ],
            vec![],
        );
        let html = render(&node);
        assert!(html.contains(r#"role="group""#));
        assert!(!html.contains("toolbar"));
        assert!(html.contains(r#"data-orientation="horizontal""#));
        assert!(html.contains(r#"aria-label="Actions""#));
        assert!(!html.contains("Fake"));
        assert!(html.contains(r#"data-testid="kept""#));
    }

    #[test]
    fn separator_drops_impersonated_reserved_keys() {
        let node = separator(
            Orientation::Horizontal,
            vec![("role", "button"), ("aria-orientation", "horizontal")],
            vec![],
        );
        let html = render(&node);
        assert!(html.contains(r#"role="separator""#));
        assert!(html.contains(r#"aria-orientation="vertical""#));
        assert!(!html.contains(r#"role="button""#));
    }

    #[test]
    fn anatomy_scope_and_part_spoofing_is_removed() {
        let node = root(
            Orientation::Horizontal,
            "",
            vec![("data-scope", "evil"), ("data-part", "evil")],
            vec![],
        );
        let html = render(&node);
        assert!(html.contains(r#"data-scope="button-group""#));
        assert!(html.contains(r#"data-part="root""#));
        assert!(!html.contains("evil"));
    }

    #[test]
    fn xss_payload_in_label_and_children_is_escaped_on_render() {
        let payload = "\"><script>alert(1)</script>";
        let node = root(
            Orientation::Horizontal,
            payload,
            vec![("id", payload)],
            vec![text(vec![], vec![fandhe_frontend_core::text(payload)])],
        );
        let html = render(&node);
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;"));
    }
}
