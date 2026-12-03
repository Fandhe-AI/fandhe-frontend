//! マウスカーソル・プレースホルダー部品（`Cursor`）。
//!
//! 画面設計上の「マウスカーソル（矢印・手のひら）」を、任意の名前タグを添えて示す非インタラクティブな
//! ローファイ・プレースホルダー。共同編集カーソル（名前チップ付きポインタ）の配置イメージを静的に示す。
//! ラベルは `fandhe_frontend_core::text` のみで流し込み、既定エスケープ（REQ-1）は core 側の契約に委譲する。
//!
//! # アイコンは新規追加（`link`/`file_drop` とは異なる判断）
//!
//! `link`・`tag`・`file_drop` は既存 [`crate::icon`] から呼び出し側が選んで渡す `Option<Node>` スロット規約を
//! 採るが、本部品はグリフそのもの（矢印・手のひら）が本体で代用できる既存アイコンが無い。そのため
//! [`crate::icon::cursor_arrow`]/[`crate::icon::cursor_hand`] を追加し（`icon::ALL` へ登録済み、
//! `docs/design/wireframe-ui-architecture.md` §11.7）、[`cursor`] が [`CursorKind`] に応じてどちらかを呼ぶ。
//!
//! # API 設計の由来
//!
//! 同文書 §2 の保留に従い、blocks.pm の Figma プロパティ構成は参照・書き写していない。`CursorKind` は
//! 矢印・手のひらの 2 種だけを持つ部品ローカルの列挙型で、`crate::props` へは昇格させない（部品をまたぐ
//! 再利用が見えないため）。`Active`/`Disabled` は持たない（hover 相当は `CursorKind::Hand` で表せ、
//! `Active` 軸を足すと意味が重複する）。詳細は `site/wireframes/cursor.md` の「原案差分メモ」節も参照。

use fandhe_frontend_core::{el_owned, span, text, Node};

use crate::class::class_list;
use crate::icon;
use crate::size::Size;

/// カーソルの見た目の種類。
///
/// 既定は [`CursorKind::Arrow`]。blocks.pm の Figma「Type」プロパティの
/// 値を転写したものではなく、本イシューの要求範囲（矢印・手のひら）から
/// 独立に設計した最小構成である（他の種類が必要になった場合は variant を
/// 追加するだけで拡張できる）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CursorKind {
    /// 矢印カーソル（既定）。
    #[default]
    Arrow,
    /// 手のひら（ポインタ）カーソル。
    Hand,
}

impl CursorKind {
    /// 全種類を宣言順で列挙する。テスト・showcase が走査に使う。
    pub const ALL: [CursorKind; 2] = [CursorKind::Arrow, CursorKind::Hand];

    /// 種類名の文字列表現（`"arrow"`/`"hand"`）。
    pub const fn as_str(self) -> &'static str {
        match self {
            CursorKind::Arrow => "arrow",
            CursorKind::Hand => "hand",
        }
    }

    /// この種類に対応する修飾 class（`fw-wire-cursor-<種類>`）。
    pub const fn class(self) -> &'static str {
        match self {
            CursorKind::Arrow => "fw-wire-cursor-arrow",
            CursorKind::Hand => "fw-wire-cursor-hand",
        }
    }
}

/// 名前タグのパート class（部品ルートなしで単独使用しない、[`cursor`] 専用）。
const LABEL_CLASS: &str = "fw-wire-cursor-label";

/// カーソル CSS（3 セレクタ）。[`crate::css::PARTS`] へ登録される。
///
/// グリフは [`crate::icon::ICON_GLYPH_CSS`] の `currentColor` 描画（線画の
/// み）を、`.fw-wire-cursor .fw-wire-icon-glyph` で塗り（`fill`）だけ上書き
/// してモノクロの立体感を出す。`size::SCALE` の値は書き写さず `var()` を
/// 参照する（`docs/design/wireframe-ui-architecture.md` §10「値を書き写さ
/// ない」）。
pub const CURSOR_CSS: &str = "\
.fw-wire-cursor {
  display: inline-flex;
  align-items: flex-start;
  gap: 0.25em;
  color: var(--fw-wire-ink);
  font-family: var(--fw-wire-font-family);
  font-size: var(--fw-wire-font-size, 1rem);
  line-height: 1.4;
}
.fw-wire-cursor .fw-wire-icon-glyph {
  fill: var(--fw-wire-paper);
}
.fw-wire-cursor-label {
  margin-top: 0.75em;
  padding: 0.125em 0.5em;
  border-radius: var(--fw-wire-radius);
  background: var(--fw-wire-ink);
  color: var(--fw-wire-paper);
  font-size: 0.75em;
  line-height: 1.4;
  white-space: nowrap;
}
";

/// マウスカーソルを組み立てる。
///
/// - `kind`: [`CursorKind`]。`Arrow`（既定）/`Hand` のいずれかのグリフを
///   選ぶ（内部で [`crate::icon::cursor_arrow`]/[`crate::icon::cursor_hand`]
///   を呼ぶ）。
/// - `label`: 省略可能な名前タグ。`Some` のときのみ `fw-wire-cursor-label`
///   パート要素を出力する（共同編集者名のチップのような用途）。`None` の
///   ときは要素自体を出力しない。
/// - `size`: [`Size`] 5 段。ルート class・グリフの両方に反映する。
///
/// ラベルは [`fandhe_frontend_core::text`] のみで流し込み（REQ-1 既定
/// エスケープ）、`role`/`aria-*`/`tabindex`/`style`/`href`/`on*` は一切
/// 付与しない。`<a>`/`<button>` も出力しない（`docs/design/wireframe-ui-architecture.md`
/// §7）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::render;
/// use fandhe_frontend_wireframe_ui::{cursor, CursorKind, Size};
///
/// let node = cursor(CursorKind::Hand, Some("にゃんこ"), Size::Md);
/// let html = render(&node);
/// assert!(html.contains(r#"class="fw-wire-cursor fw-wire-cursor-hand fw-wire-size-md""#));
/// assert!(html.contains(r#"data-icon="cursor-hand""#));
/// assert!(html.contains(r#"class="fw-wire-cursor-label""#));
/// assert!(html.contains("にゃんこ"));
///
/// // label を省略すると要素自体を出力しない。
/// let minimal = cursor(CursorKind::Arrow, None, Size::Md);
/// let minimal_html = render(&minimal);
/// assert!(minimal_html.contains(r#"data-icon="cursor-arrow""#));
/// assert!(!minimal_html.contains("fw-wire-cursor-label"));
///
/// // XSS 回帰: ラベルは既定エスケープを経由する。
/// let escaped = cursor(CursorKind::Arrow, Some("<script>alert(1)</script>"), Size::Md);
/// let escaped_html = render(&escaped);
/// assert!(!escaped_html.contains("<script>"));
/// assert!(escaped_html.contains("&lt;script&gt;"));
/// ```
#[must_use]
pub fn cursor(kind: CursorKind, label: Option<&str>, size: Size) -> Node {
    let class = class_list("fw-wire-cursor", &[Some(kind.class()), Some(size.class())]);

    let glyph = match kind {
        CursorKind::Arrow => icon::cursor_arrow(size),
        CursorKind::Hand => icon::cursor_hand(size),
    };

    let mut children: Vec<Node> = vec![glyph];
    if let Some(label) = label {
        children.push(span(vec![("class", LABEL_CLASS)], vec![text(label)]));
    }

    el_owned("span", vec![("class".to_string(), class)], children)
}
