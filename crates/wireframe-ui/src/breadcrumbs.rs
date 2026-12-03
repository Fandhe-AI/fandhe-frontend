//! パンくずリスト部品（`Breadcrumbs`）。
//!
//! 上位階層 → 現在ページへ至る経路の配置イメージだけを示す、非インタラクティブなローファイ・プレースホルダー。
//! リンク遷移・`nav`/`ol`/`li`/`a[href]`/`aria-current` は実装しない表示専用部品。ラベルは
//! `fandhe_frontend_core::text` のみで流し込む（REQ-1 の既定エスケープは core 側の契約）。
//!
//! # API 設計の由来
//!
//! `docs/design/wireframe-ui-architecture.md` §6 と先行部品（[`crate::tabs`]/[`crate::nav_item`]）から独立設計した
//! （`site/wireframes/breadcrumbs.md` の「原案差分メモ」節も参照）。blocks.pm の Figma 構成（固定スロット）は書き写さず（同文書 §2）、ラベルは `&[&str]` で受け上限なし。
//!
//! - 現在階層: [`crate::props::Active`] を再利用。引数は持たず、`items` が空でない限り最後の項目へ常に
//!   `data-active=""` を付ける（現在項目は常に末尾という不変条件を構造で保証）。
//! - 区切り: CSS 擬似要素のみで描き DOM へ出さない（[`crate::stepper`] と同じ。SVG は非対話テストを複雑にするため不採用）。
//! - 持たないもの: [`crate::props::Orientation`]（水平専用）、`Disabled`/`Bold`/`Primary`、ホームアイコン、中間階層の省略。
//!
//! # 対話セマンティクスは出力しない
//!
//! 非対話制約（同 §7）に従い、ルートは `div` とし `role`/`aria-*`/`tabindex`/`on*`/`style` と
//! `<nav>`/`<ol>`/`<li>`/`<a>`/`<button>`/`<input>`/`<select>` を出力しない。操作可能なパンくずは Primitives/Themes を案内する。

use fandhe_frontend_core::{el_owned, text, Node};

use crate::class::class_list;
use crate::props::Active;
use crate::size::Size;

/// パンくず項目 1 件のパート class（部品ルートなしで単独使用しない、
/// [`breadcrumbs`] 専用）。
const ITEM_CLASS: &str = "fw-wire-breadcrumbs-item";

/// パンくずリスト CSS（グレースケール、`ColorPalette` 非依存）。
/// [`crate::css::PARTS`] へ登録される。
///
/// `[data-active]` 単独セレクタは `crates/wireframe-ui/tests/common_api.rs`
/// の「`.` で始まる行はすべて `.fw-wire-` プレフィックス」走査に引っかから
/// ないよう `.fw-wire-breadcrumbs-item[data-active]` の形で書く
/// （`docs/design/wireframe-ui-architecture.md` §10.4）。区切り記号は
/// 隣接項目の `::before` 擬似要素にのみ存在し、DOM のテキストノードとは
/// 無関係（利用者入力と混ざらない）。
///
/// 行は折り返さない（`flex-wrap: nowrap` + `overflow-x: auto`）。区切りは
/// 直前項目の隣接セレクタ（`+`）で「次の項目の前」にのみ描くため、
/// 折り返しを許すと折り返し後の行頭にも区切りが出現してしまう
/// （区切りは行の境界ではなく DOM 順の隣接関係にのみ従うため）。深い階層は
/// 折り返しではなく横スクロールで示す。
/// `.fw-wire-breadcrumbs-item[data-active]::before` へ `font-weight: normal`
/// を明示するのは、区切り記号（`::before`）が現在項目（常に最後の項目、
/// `data-active` 付き）の太字を継承して区切りまで太くなるのを防ぐため
/// （擬似要素は既定でホスト要素の `font-weight` を継承する）。
pub const BREADCRUMBS_CSS: &str = "\
.fw-wire-breadcrumbs {
  display: flex;
  flex-wrap: nowrap;
  overflow-x: auto;
  align-items: center;
  box-sizing: border-box;
  font-family: var(--fw-wire-font-family);
  font-size: var(--fw-wire-font-size, 1rem);
  color: var(--fw-wire-ink-muted);
}
.fw-wire-breadcrumbs-item {
  box-sizing: border-box;
  white-space: nowrap;
  color: var(--fw-wire-ink-muted);
}
.fw-wire-breadcrumbs-item + .fw-wire-breadcrumbs-item {
  margin-left: 0.4em;
}
.fw-wire-breadcrumbs-item + .fw-wire-breadcrumbs-item::before {
  content: \"/\";
  display: inline-block;
  margin-right: 0.4em;
  color: var(--fw-wire-line);
}
.fw-wire-breadcrumbs-item[data-active] {
  color: var(--fw-wire-ink);
  font-weight: 600;
}
.fw-wire-breadcrumbs-item[data-active]::before {
  font-weight: normal;
}
";

/// パンくずリストを組み立てる。
///
/// - `items`: 階層ラベル列。上位階層から現在ページの順で渡す。固定
///   スロットの bool 列ではなくスライスで受け、要素数の上限は設けない。
///   空スライスのときは項目を持たないルート要素だけを出力する
///   （panic しない）。
/// - `size`: [`Size`] 5 段。ルート class `fw-wire-size-<段階>` として
///   付与し、フォントサイズは [`crate::size::css`] が定義する
///   `--fw-wire-font-size` を `em` 基準で参照する（本モジュールは値を
///   書き写さない）。
///
/// 現在階層は選択専用の引数を持たず、`items` が空でない限り常に最後の
/// 項目へ [`Active`]（`data-active=""`）を付与する（モジュール doc
/// 参照）。区切り記号は CSS の `::before` 擬似要素のみで描き、DOM へ
/// 区切りノードを出力しない。テキストは [`fandhe_frontend_core::text`]
/// のみで流し込み（REQ-1 既定エスケープ）、`role`/`aria-*`/`tabindex`/
/// `style`/`on*`/`href` は一切出力しない。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::render;
/// use fandhe_frontend_wireframe_ui::{breadcrumbs, Size};
///
/// let node = breadcrumbs(&["ホーム", "商品", "詳細"], Size::Md);
/// let html = render(&node);
/// assert!(html.contains(r#"class="fw-wire-breadcrumbs fw-wire-size-md""#));
/// assert_eq!(html.matches(r#"class="fw-wire-breadcrumbs-item""#).count(), 3);
/// assert_eq!(html.matches(r#"data-active="""#).count(), 1);
/// assert!(html.contains("詳細"));
///
/// // 現在階層（data-active）は常に最後の項目。
/// let idx_active = html.find(r#"data-active="""#).unwrap();
/// let idx_last_label = html.rfind("詳細").unwrap();
/// assert!(idx_active < idx_last_label);
///
/// // 区切り文字はテキストノードとして出力しない。
/// assert!(!html.contains(">/<"));
///
/// // 1 項目のみでもその項目が現在階層になる。
/// let single = breadcrumbs(&["ホーム"], Size::Md);
/// assert_eq!(render(&single).matches(r#"data-active="""#).count(), 1);
///
/// // 空スライスは panic せず項目 0 件になる。
/// let empty = breadcrumbs(&[], Size::Md);
/// assert!(!render(&empty).contains("fw-wire-breadcrumbs-item"));
///
/// // XSS 回帰: ラベルは既定エスケープを経由する。
/// let escaped = breadcrumbs(&["<script>alert(1)</script>"], Size::Md);
/// let escaped_html = render(&escaped);
/// assert!(!escaped_html.contains("<script>alert(1)</script>"));
/// assert!(escaped_html.contains("&lt;script&gt;"));
///
/// // 対話セマンティクスは一切出力しない。
/// assert!(!html.contains(" role=\""));
/// assert!(!html.contains(" aria-"));
/// assert!(!html.contains("<a "));
/// assert!(!html.contains("href="));
/// ```
#[must_use]
pub fn breadcrumbs(items: &[&str], size: Size) -> Node {
    let class = class_list("fw-wire-breadcrumbs", &[Some(size.class())]);

    let children: Vec<Node> = items
        .iter()
        .enumerate()
        .map(|(index, label)| {
            let is_current = index + 1 == items.len();
            let mut attrs: Vec<(String, String)> =
                vec![("class".to_string(), ITEM_CLASS.to_string())];
            if let Some(attr) = Active(is_current).attr() {
                attrs.push(attr);
            }
            el_owned("span", attrs, vec![text(*label)])
        })
        .collect();

    el_owned("div", vec![("class".to_string(), class)], children)
}
