//! Breadcrumb（パンくずナビゲーション）headless コンポーネント。
//!
//! `nav[aria-label="breadcrumb"]` + `ol`/`li` + `aria-current="page"`/`data-current` の静的意味論マークアップ（chakra-ui が参照実体。
//! `docs/internal/headless-ui-implementation-notes.md` §4b.3）。`root`（`nav`）/`list`（`ol`）/`item`（`li`）/`link`（`a`）/`current-link`（`span`）/
//! `separator`（`li`）/`ellipsis`（`li`）の 7 パーツで、状態機械はなく自由関数のみ。キーボード操作は持たず、対話要素は [`link`] のネイティブ `<a href>` だけ。
//!
//! - [`breadcrumb`] は [`BreadcrumbItem`] 列から `nav > ol > (li + li)*` を組み立て、末尾の項目のみ [`current_link`]（非対話 `span`）にする。
//! - `data-current` は [`crate::link`]/[`crate::nav_list`]/[`crate::pagination`] と共有する語彙で、削除は pre-styled-ui の CSS へ波及する。
//! - [`current_link`] は shadcn `BreadcrumbPage` の `role="link"`/`aria-disabled` を付けない。APG の `<a aria-current="page">` との差分は意図的
//!   （APG は現在ページが非リンクでもよいとし、chakra-ui も同じ。参照軸は `docs/design/shadcn-reference-adoption-policy.md` §8 第 4 項）。
//!   再評価のトリガー: §8 の参照軸方針の改訂、スクリーンリーダーで非対話 `span` が末尾として認識されない実測報告、
//!   chakra-ui / ark-ui の `CurrentLink` が `role="link"`/`aria-disabled` を採用したとき。
//!
//! # セキュリティ不変条件
//!
//! - 動的値（`href`・ラベル・`attrs`）は [`fandhe_frontend_core::render`] の既定エスケープ経由（REQ-1、`raw_html()` 不使用）。属性名は
//!   `&'static str` 固定。`href` のスキーム検証は render 側の deny-by-default が担い、本モジュールは URL 検証を足さない。
//! - `aria-current`/`data-current` は [`crate::aria::AriaCurrent`] と固定 bool 存在属性のみ。`aria-label`/`href`/`aria-current`/
//!   `data-current`/`role`/`aria-hidden` の呼び出し側による上書きは `drop_reserved` が除去する。

use crate::anatomy::{anatomy, Anatomy};
use crate::aria::{aria_current, aria_hidden, aria_label, role, AriaCurrent};
use crate::data_attrs::data_current;
use fandhe_frontend_core::{text, Node};

/// `data-scope="breadcrumb"` を固定した本コンポーネントの anatomy。
const ANATOMY: Anatomy = anatomy("breadcrumb");

/// [`root`] の `aria-label` 既定値（WAI-ARIA APG の Breadcrumb パターン準拠）。
const DEFAULT_ARIA_LABEL: &str = "breadcrumb";

/// [`ellipsis`] パーツの固定テキスト。
const ELLIPSIS_TEXT: &str = "…";

/// [`root`] が固定付与する予約キー。呼び出し側 `attrs` からのなりすましを
/// [`drop_reserved`] で除去する（イシュー #1648、`crate::checkbox` と同型）。
const ROOT_RESERVED: &[&str] = &["aria-label"];

/// [`link`] が固定付与する予約キー。
const LINK_RESERVED: &[&str] = &["href"];

/// [`current_link`] が固定付与する予約キー。
const CURRENT_LINK_RESERVED: &[&str] = &["aria-current", "data-current"];

/// [`separator`]/[`ellipsis`] が共通して固定付与する予約キー。
const PRESENTATION_RESERVED: &[&str] = &["role", "aria-hidden"];

/// 呼び出し側 `attrs` から予約キー（本モジュールが固定付与する属性名）を
/// 除去する（ASCII 大文字小文字無視の完全一致）。`fandhe_frontend_core::el`
/// は属性の重複除去をしないため、これを経由しない呼び出しは同名属性の
/// 重複出力・状態属性のなりすましを許してしまう（`crate::checkbox::drop_reserved`
/// と同型、イシュー #1648）。
fn drop_reserved<'a>(
    attrs: Vec<(&'a str, &'a str)>,
    reserved: &'static [&'static str],
) -> Vec<(&'a str, &'a str)> {
    attrs
        .into_iter()
        .filter(|(k, _)| !reserved.iter().any(|r| k.eq_ignore_ascii_case(r)))
        .collect()
}

/// Root パーツ（`nav`）。`aria_label_value` が `None` のとき既定値
/// `DEFAULT_ARIA_LABEL` を使う。
#[must_use]
pub fn root<'a>(
    aria_label_value: Option<&'a str>,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let attrs = drop_reserved(attrs, ROOT_RESERVED);
    let label = aria_label_value.unwrap_or(DEFAULT_ARIA_LABEL);
    let mut merged: Vec<(&str, &str)> = vec![aria_label(label)];
    merged.extend(attrs);
    ANATOMY.part("root", "nav", merged, children)
}

/// `list` パーツ（`ol`）。
#[must_use]
pub fn list(attrs: Vec<(&str, &str)>, children: Vec<Node>) -> Node {
    ANATOMY.part("list", "ol", attrs, children)
}

/// `item` パーツ（`li`）。
#[must_use]
pub fn item(attrs: Vec<(&str, &str)>, children: Vec<Node>) -> Node {
    ANATOMY.part("item", "li", attrs, children)
}

/// `link` パーツ（`a`）。遷移可能な中間項目に使う。`href` の URL スキーム
/// 検証は本モジュール冒頭の rustdoc「セキュリティ不変条件」を参照。
#[must_use]
pub fn link<'a>(href: &'a str, attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    let attrs = drop_reserved(attrs, LINK_RESERVED);
    let mut merged: Vec<(&str, &str)> = vec![("href", href)];
    merged.extend(attrs);
    ANATOMY.part("link", "a", merged, children)
}

/// `current-link` パーツ（`span`）。現在ページ（末尾項目）に使う非対話要素
/// （chakra-ui 準拠、遷移先を持たないため `a` ではなく `span`）。
/// `aria-current="page"` + `data-current` を常に付与する。
/// `role="link"`/`aria-disabled="true"`（shadcn/ui `BreadcrumbPage` 相当）は
/// 意図的に付与しない（根拠はモジュール doc 参照）。
#[must_use]
pub fn current_link(attrs: Vec<(&str, &str)>, children: Vec<Node>) -> Node {
    let attrs = drop_reserved(attrs, CURRENT_LINK_RESERVED);
    let mut merged: Vec<(&str, &str)> = vec![aria_current(AriaCurrent::Page)];
    merged.extend(data_current(true));
    merged.extend(attrs);
    ANATOMY.part("current-link", "span", merged, children)
}

/// `separator` パーツ（`li`）。`role="presentation"` + `aria-hidden="true"`
/// で装飾扱いとし、スクリーンリーダーの読み上げから除外する（chakra-ui
/// Notes 準拠）。区切り表現は呼び出し側が `children` で与える（固定文言を
/// 持たず、カスタム separator を許す設計）。
#[must_use]
pub fn separator(attrs: Vec<(&str, &str)>, children: Vec<Node>) -> Node {
    let attrs = drop_reserved(attrs, PRESENTATION_RESERVED);
    let mut merged: Vec<(&str, &str)> = vec![role("presentation"), aria_hidden(true)];
    merged.extend(attrs);
    ANATOMY.part("separator", "li", merged, children)
}

/// `ellipsis` パーツ（`li`）。折り畳み表現（中間項目の省略）用の装飾要素。
/// [`separator`] と同じく `role="presentation"` + `aria-hidden="true"` を持ち、
/// 固定テキスト `"…"` を子ノードとして持つ。
#[must_use]
pub fn ellipsis(attrs: Vec<(&str, &str)>) -> Node {
    let attrs = drop_reserved(attrs, PRESENTATION_RESERVED);
    let mut merged: Vec<(&str, &str)> = vec![role("presentation"), aria_hidden(true)];
    merged.extend(attrs);
    ANATOMY.part("ellipsis", "li", merged, vec![text(ELLIPSIS_TEXT)])
}

/// [`breadcrumb`] が受け取るパンくず 1 項目（ラベルと遷移先）。
#[derive(Debug, Clone, Copy)]
pub struct BreadcrumbItem<'a> {
    /// 表示ラベル（[`link`]/[`current_link`] の子テキストとして描画）。
    pub label: &'a str,
    /// 遷移先 URL。[`breadcrumb`] は末尾項目を [`current_link`]（非対話要素）
    /// として描画するため、末尾項目の `href` は出力に使われない。
    pub href: &'a str,
}

/// 複数の [`BreadcrumbItem`] から `nav > ol > (li + li)*` を決定的に組み立てる
/// 利便ビルダー（[`crate::tabs::tabs`] と同型の位置付け）。
///
/// 末尾の項目のみ [`current_link`] として描画し、それ以外は [`link`]
/// （`href` 遷移可能）として描画する。項目間には `separator_children`（毎回
/// 呼び出す子ノード生成クロージャ）を子ノードに持つ [`separator`] を挿入する
/// （既定の `"/"` 等、呼び出し側が自由な区切り表現を選べる）。`items` が
/// 空のときは空の [`list`] を持つ [`root`] を返す（panic しない fail-closed）。
#[must_use]
pub fn breadcrumb<'a>(
    aria_label_value: Option<&'a str>,
    items: &[BreadcrumbItem<'a>],
    separator_children: impl Fn() -> Vec<Node>,
) -> Node {
    let last_index = items.len().checked_sub(1);
    let mut list_children: Vec<Node> = Vec::with_capacity(items.len() * 2);
    for (index, entry) in items.iter().enumerate() {
        let inner = if Some(index) == last_index {
            current_link(vec![], vec![text(entry.label)])
        } else {
            link(entry.href, vec![], vec![text(entry.label)])
        };
        list_children.push(item(vec![], vec![inner]));
        if Some(index) != last_index {
            list_children.push(separator(vec![], separator_children()));
        }
    }
    root(aria_label_value, vec![], vec![list(vec![], list_children)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::render;

    // --- anatomy ---

    #[test]
    fn root_outputs_nav_with_default_aria_label() {
        let html = render(&root(None, vec![], vec![]));
        assert!(html.starts_with("<nav"));
        assert!(html.contains(r#"aria-label="breadcrumb""#));
        assert!(html.contains(r#"data-scope="breadcrumb""#));
        assert!(html.contains(r#"data-part="root""#));
    }

    #[test]
    fn root_accepts_custom_aria_label() {
        let html = render(&root(Some("パンくず"), vec![], vec![]));
        assert!(html.contains(r#"aria-label="パンくず""#));
    }

    #[test]
    fn list_and_item_output_expected_tags() {
        let html = render(&list(vec![], vec![item(vec![], vec![])]));
        assert!(html.starts_with("<ol"));
        assert!(html.contains(r#"data-part="list""#));
        assert!(html.contains("<li"));
        assert!(html.contains(r#"data-part="item""#));
    }

    #[test]
    fn link_outputs_anchor_with_href() {
        let html = render(&link("/docs", vec![], vec![text("Docs")]));
        assert!(html.starts_with("<a"));
        assert!(html.contains(r#"href="/docs""#));
        assert!(html.contains(r#"data-part="link""#));
        assert!(html.contains(">Docs<"));
    }

    #[test]
    fn current_link_has_aria_current_and_data_current_but_link_does_not() {
        let current_html = render(&current_link(vec![], vec![text("Breadcrumb")]));
        assert!(current_html.starts_with("<span"));
        assert!(current_html.contains(r#"aria-current="page""#));
        assert!(current_html.contains("data-current"));
        assert!(current_html.contains(r#"data-part="current-link""#));

        let link_html = render(&link("/docs", vec![], vec![]));
        assert!(!link_html.contains("aria-current"));
        assert!(!link_html.contains("data-current"));
    }

    #[test]
    fn separator_and_ellipsis_are_presentation_and_hidden() {
        let sep_html = render(&separator(vec![], vec![text("/")]));
        assert!(sep_html.contains(r#"role="presentation""#));
        assert!(sep_html.contains(r#"aria-hidden="true""#));
        assert!(sep_html.contains(r#"data-part="separator""#));

        let ellipsis_html = render(&ellipsis(vec![]));
        assert!(ellipsis_html.contains(r#"role="presentation""#));
        assert!(ellipsis_html.contains(r#"aria-hidden="true""#));
        assert!(ellipsis_html.contains(r#"data-part="ellipsis""#));
        assert!(ellipsis_html.contains(ELLIPSIS_TEXT));
    }

    // --- 属性偽装除去（Anatomy fail-closed 回帰） ---

    #[test]
    fn caller_data_scope_and_part_spoofing_is_dropped() {
        let html = render(&root(
            None,
            vec![("data-scope", "attacker"), ("data-part", "attacker")],
            vec![],
        ));
        assert!(html.contains(r#"data-scope="breadcrumb""#));
        assert!(html.contains(r#"data-part="root""#));
        assert!(!html.contains("attacker"));
    }

    // --- 予約キーなりすまし除去（イシュー #1648） ---

    #[test]
    fn root_aria_label_spoofing_is_dropped() {
        let html = render(&root(None, vec![("aria-label", "attacker")], vec![]));
        assert_eq!(html.matches("aria-label").count(), 1);
        assert!(html.contains(r#"aria-label="breadcrumb""#));
        assert!(!html.contains("attacker"));
    }

    #[test]
    fn link_href_spoofing_is_dropped() {
        let html = render(&link(
            "/docs",
            vec![("href", "javascript:alert(1)")],
            vec![],
        ));
        assert_eq!(html.matches("href=").count(), 1);
        assert!(html.contains(r#"href="/docs""#));
    }

    #[test]
    fn current_link_aria_current_and_data_current_spoofing_is_dropped() {
        let html = render(&current_link(
            vec![("aria-current", "false"), ("data-current", "false")],
            vec![],
        ));
        assert_eq!(html.matches("aria-current").count(), 1);
        assert_eq!(html.matches("data-current").count(), 1);
        assert!(html.contains(r#"aria-current="page""#));
    }

    #[test]
    fn separator_and_ellipsis_role_and_aria_hidden_spoofing_is_dropped() {
        let sep_html = render(&separator(
            vec![("role", "attacker"), ("aria-hidden", "false")],
            vec![],
        ));
        assert_eq!(sep_html.matches("role=").count(), 1);
        assert_eq!(sep_html.matches("aria-hidden").count(), 1);
        assert!(sep_html.contains(r#"role="presentation""#));
        assert!(sep_html.contains(r#"aria-hidden="true""#));

        let ellipsis_html = render(&ellipsis(vec![
            ("role", "attacker"),
            ("aria-hidden", "false"),
        ]));
        assert_eq!(ellipsis_html.matches("role=").count(), 1);
        assert_eq!(ellipsis_html.matches("aria-hidden").count(), 1);
        assert!(ellipsis_html.contains(r#"role="presentation""#));
        assert!(ellipsis_html.contains(r#"aria-hidden="true""#));
    }

    // --- breadcrumb 利便ビルダー ---

    #[test]
    fn breadcrumb_builder_marks_only_last_item_as_current() {
        let items = [
            BreadcrumbItem {
                label: "Docs",
                href: "/docs",
            },
            BreadcrumbItem {
                label: "Components",
                href: "/docs/components",
            },
            BreadcrumbItem {
                label: "Breadcrumb",
                href: "/docs/components/breadcrumb",
            },
        ];
        let html = render(&breadcrumb(None, &items, || vec![text("/")]));
        assert!(html.contains(r#"href="/docs""#));
        assert!(html.contains(r#"href="/docs/components""#));
        // 末尾項目は current_link（span）として描画され、href を持たない。
        assert!(!html.contains(r#"href="/docs/components/breadcrumb""#));
        assert_eq!(html.matches(r#"aria-current="page""#).count(), 1);
        assert_eq!(html.matches("data-current").count(), 1);
        assert_eq!(html.matches(r#"data-part="separator""#).count(), 2);
    }

    #[test]
    fn breadcrumb_builder_handles_empty_items_without_panicking() {
        let items: [BreadcrumbItem<'_>; 0] = [];
        let html = render(&breadcrumb(None, &items, || vec![text("/")]));
        assert!(html.contains("<nav"));
        assert!(html.contains("<ol"));
        assert!(!html.contains("<li"));
    }

    // --- XSS 回帰 ---

    #[test]
    fn label_children_script_payload_is_escaped() {
        let html = render(&link(
            "/docs",
            vec![],
            vec![text("<script>alert(1)</script>")],
        ));
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    }

    #[test]
    fn href_attribute_breakout_payload_is_escaped() {
        let html = render(&link("\" onmouseover=\"alert(1)", vec![], vec![]));
        assert!(!html.contains("onmouseover=\"alert(1)\""));
        assert!(html.contains("&quot;"));
    }

    #[test]
    fn javascript_scheme_href_is_dropped_by_core_url_validation() {
        let html = render(&link("javascript:alert(1)", vec![], vec![]));
        assert!(!html.contains("javascript:"));
        assert!(!html.contains("href="));
    }
}
