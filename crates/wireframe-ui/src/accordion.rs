//! アコーディオン部品（`Accordion`）。
//!
//! 見出し + 開閉キャレット + 本文からなる項目の並びの配置イメージだけを示す、非インタラクティブな
//! ローファイ・プレースホルダー。開閉動作・`<details>`/`<summary>`・`aria-expanded` は実装しない。
//! blocks.pm に対応部品を持たない独自追加部品（`docs/design/wireframe-ui-architecture.md` §7）。
//!
//! # API 設計の由来
//!
//! - 項目: 「見出しテキスト・本文 [`Node`] スロット・展開済みフラグ」の組の `Vec` を所有で受ける
//!   （借用スライスだと項目ごとに `Node::clone()` が要る）。項目数に上限なし、空 `Vec` はルートのみ出力。
//! - 展開状態: 既存の [`crate::props::Active`] を再利用し、項目ルートへ `data-active=""` を付けるだけ。
//! - 折りたたみ項目は本文 [`Node`] を出力しない（隠しコンテンツを持たず出力を決定的にする。`hidden`/CSS は不使用）。
//! - 見出しは `fandhe_frontend_core::text` のみで流し込む（REQ-1）。本文スロットは再加工せず 1 子として包む。
//! - `Bold`/`Primary`/`Disabled`/[`crate::props::Orientation`]・先頭アイコンスロットは持たない。
//!
//! # 対話セマンティクスは出力しない
//!
//! 非対話制約（同 §7）に従い全体を `div`/`span` で組み、`<details>`/`<summary>`/`<button>`/`<a>`/`<input>`/
//! `role`/`aria-*`（アイコンの装飾用 `aria-hidden="true"` を除く）/`tabindex`/`style`/`on*` は出力しない。
//! 開閉が要る利用者には Themes（`/themes/accordion/`）/Primitives（`/primitives/accordion/`）を案内する。

use fandhe_frontend_core::{div, el_owned, text, Node};

use crate::class::class_list;
use crate::icon;
use crate::props::Active;
use crate::size::Size;

/// 項目ルートのパート class（部品ルートなしで単独使用しない、[`accordion`] 専用）。
const ITEM_CLASS: &str = "fw-wire-accordion-item";
/// 見出し行のパート class。
const HEADER_CLASS: &str = "fw-wire-accordion-header";
/// 見出しテキストのパート class。
const TITLE_CLASS: &str = "fw-wire-accordion-title";
/// 開閉キャレットを包むラッパ class。
const INDICATOR_CLASS: &str = "fw-wire-accordion-indicator";
/// 本文のパート class（展開済み項目のみ出力する）。
const BODY_CLASS: &str = "fw-wire-accordion-body";

/// アコーディオン CSS（グレースケール、`ColorPalette` 非依存）。
/// [`crate::css::PARTS`] へ登録される。
///
/// 値は `--fw-wire-*` トークンと [`crate::size::css`] が定義するカスタム
/// プロパティを `var()` で参照するのみで書き写さない。`[data-active]`
/// 単独セレクタは `crates/wireframe-ui/tests/common_api.rs` の「`.` で
/// 始まる行はすべて `.fw-wire-` プレフィックス」走査に引っかからないよう
/// `.fw-wire-accordion-item[data-active]` の形で書く
/// （`docs/design/wireframe-ui-architecture.md` §10.4）。展開中の項目は
/// `--fw-wire-fill-subtle` 背景と `--fw-wire-ink` の強調で示し、黒塗りの
/// 二値表現は使わずグレースケールで読みやすさを優先する（§3 の配色方針）。
pub const ACCORDION_CSS: &str = "\
.fw-wire-accordion {
  display: flex;
  flex-direction: column;
  box-sizing: border-box;
  width: 100%;
  max-width: 32em;
  border: var(--fw-wire-line-width) solid var(--fw-wire-line);
  border-radius: var(--fw-wire-radius);
  font-family: var(--fw-wire-font-family);
  font-size: var(--fw-wire-font-size, 1rem);
  color: var(--fw-wire-ink);
}
.fw-wire-accordion-item {
  box-sizing: border-box;
  border-bottom: var(--fw-wire-line-width) solid var(--fw-wire-line);
}
.fw-wire-accordion-item:last-child {
  border-bottom: none;
}
.fw-wire-accordion-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.5em;
  box-sizing: border-box;
  min-height: var(--fw-wire-control-size, 2rem);
  padding: 0.5em 0.75em;
}
.fw-wire-accordion-title {
  flex: 1 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.fw-wire-accordion-indicator {
  display: inline-flex;
  flex: 0 0 auto;
  color: var(--fw-wire-ink-muted);
}
.fw-wire-accordion-body {
  box-sizing: border-box;
  padding: 0 0.75em 0.75em;
  color: var(--fw-wire-ink-muted);
}
.fw-wire-accordion-item[data-active] {
  background: var(--fw-wire-fill-subtle);
}
.fw-wire-accordion-item[data-active] .fw-wire-accordion-title {
  color: var(--fw-wire-ink);
  font-weight: 600;
}
.fw-wire-accordion-item[data-active] .fw-wire-accordion-indicator {
  color: var(--fw-wire-ink);
}
";

/// アコーディオンを組み立てる。
///
/// - `items`: 「見出しテキスト・本文スロット・展開済みか」の組の列。
///   `Vec` の所有で受ける（モジュール doc の「API 設計の由来」参照）。
///   要素数の上限は設けず、空 `Vec` のときは項目を持たないルート要素
///   だけを出力する（panic しない）。
/// - `size`: [`Size`] 5 段。ルート class `fw-wire-size-<段階>` として付与
///   する。
///
/// 展開済み（`expanded == true`）の項目は `data-active=""` を付与し
/// （[`crate::props::Active`] 再利用、モジュール doc参照）、本文スロット
/// を [`BODY_CLASS`] で包んで出力する。折りたたみ（`expanded == false`）の
/// 項目は本文スロットを出力しない（渡された [`Node`] は捨てる）。見出しは
/// [`fandhe_frontend_core::text`] のみで流し込み（REQ-1 既定エスケープ）、
/// `<details>`/`<summary>`/`<button>`/`role`/`aria-*`（アイコン基盤の装飾用
/// `aria-hidden` を除く）/`tabindex`/`style`/`on*`/`aria-expanded` は一切
/// 出力しない。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::{div, render, text};
/// use fandhe_frontend_wireframe_ui::{accordion, Size};
///
/// let body_a = div(vec![("class", "probe-a")], vec![text("本文A")]);
/// let body_b = div(vec![("class", "probe-b")], vec![text("本文B")]);
/// let node = accordion(
///     vec![("項目1", body_a, true), ("項目2", body_b, false)],
///     Size::Md,
/// );
/// let html = render(&node);
/// assert!(html.contains(r#"class="fw-wire-accordion fw-wire-size-md""#));
/// assert_eq!(html.matches(r#"class="fw-wire-accordion-item""#).count(), 2);
/// assert_eq!(html.matches("data-active").count(), 1);
/// assert!(html.contains("項目1"));
/// assert!(html.contains("項目2"));
/// assert!(html.contains("probe-a"));
/// assert!(!html.contains("probe-b"));
/// assert!(html.contains(r#"data-icon="caret-up""#));
/// assert!(html.contains(r#"data-icon="caret-down""#));
///
/// // 空 Vec は panic せず項目 0 件になる。
/// let empty = accordion(vec![], Size::Md);
/// assert!(!render(&empty).contains("fw-wire-accordion-item"));
///
/// // XSS 回帰: 見出しは既定エスケープを経由する。
/// let payload_body = div(vec![], vec![text("c")]);
/// let escaped = accordion(
///     vec![("<script>alert(1)</script>", payload_body, false)],
///     Size::Md,
/// );
/// let escaped_html = render(&escaped);
/// assert!(!escaped_html.contains("<script>alert(1)</script>"));
/// assert!(escaped_html.contains("&lt;script&gt;"));
///
/// // 対話セマンティクスは一切出力しない。
/// assert!(!html.contains("<details"));
/// assert!(!html.contains("<summary"));
/// assert!(!html.contains("<button"));
/// assert!(!html.contains(" role=\""));
/// assert!(!html.contains(" tabindex=\""));
/// assert!(!html.contains("aria-expanded"));
/// ```
#[must_use]
pub fn accordion(items: Vec<(&str, Node, bool)>, size: Size) -> Node {
    let class = class_list("fw-wire-accordion", &[Some(size.class())]);

    let children: Vec<Node> = items
        .into_iter()
        .map(|(title, body, expanded)| {
            let mut item_attrs: Vec<(String, String)> =
                vec![("class".to_string(), ITEM_CLASS.to_string())];
            if let Some(attr) = Active(expanded).attr() {
                item_attrs.push(attr);
            }

            let indicator_icon = if expanded {
                icon::caret_up(size)
            } else {
                icon::caret_down(size)
            };

            let mut item_children: Vec<Node> = vec![div(
                vec![("class", HEADER_CLASS)],
                vec![
                    div(vec![("class", TITLE_CLASS)], vec![text(title)]),
                    div(vec![("class", INDICATOR_CLASS)], vec![indicator_icon]),
                ],
            )];
            if expanded {
                item_children.push(div(vec![("class", BODY_CLASS)], vec![body]));
            }

            el_owned("div", item_attrs, item_children)
        })
        .collect();

    el_owned("div", vec![("class".to_string(), class)], children)
}
