//! 部品横断で使う最小 SVG ラインアートアイコンセット。
//!
//! ノード木は [`fandhe_frontend_core::el`] のみで組み、`format!` 組み立て・`raw_html` は使わない（`docs/design/wireframe-ui-architecture.md` §1）。
//!
//! # 出力契約
//!
//! 各アイコンは固定属性の `<svg>` を返す（値は `&'static str` で利用者入力を含まない）: `class="fw-wire-icon-glyph
//! fw-wire-size-<段階>"`（§10.1）・`data-icon`（[`ALL`] の名前。識別子であり表示状態ではない）・`viewBox="0 0 24 24"`・
//! `width`/`height="1em"`・`fill="none"`・`stroke="currentColor"`・`stroke-width="1.5"`・`stroke-linecap`/`stroke-linejoin="round"`・
//! `aria-hidden="true"`・`focusable="false"`（§7）。`href`/`xlink:href`/`on*`/`style` は出力せず、子要素は `path`/`circle`/`line`/
//! `polyline`/`polygon`/`rect` のみ（属性は固定リテラル。`fill` は付けず、ルートの `fill="none"` を継承する）。
//!
//! # 設計上の前提
//!
//! - サイズ: [`ICON_GLYPH_CSS`] が `1em` と `var(--fw-wire-font-size, 1rem)` を宣言し、実寸は `<svg>` 自身の `fw-wire-size-<段階>`
//!   （[`crate::size::css`]）が決める。`size::SCALE` の値は書き写さない（§10）。
//! - 出自: 24×24 グリッドに独自に描く。blocks.pm（§2）・Lucide / Feather / Heroicons 等のパスはコピーしない（帰属表示付きライセンスの受け入れ方針の記録が無いため fail-closed）。
//! - スロット: 差し替えを受ける部品は `Option<Node>` 引数（`leading`/`trailing` 等）で本モジュールの関数の戻り値をそのまま受け、
//!   ホストは非対話要素（`div`/`span`）にする（§7）。例:
//!
//! ```
//! use fandhe_frontend_core::{div, render, text, Node};
//! use fandhe_frontend_wireframe_ui::{icon, Size};
//!
//! // アイコン差し替えスロットを取る最小の部品もどき。
//! fn labeled_row(leading: Option<Node>, label: &str) -> Node {
//!     let mut children: Vec<Node> = Vec::new();
//!     if let Some(icon) = leading {
//!         children.push(icon);
//!     }
//!     children.push(text(label));
//!     div(vec![("class", "fw-wire-row")], children)
//! }
//!
//! // 呼び出し側は `icon::<name>(size)` を `Some` で渡すだけでよい。
//! let with_icon = labeled_row(Some(icon::search(Size::Md)), "<script>x</script>");
//! assert!(render(&with_icon).contains("<svg"));
//! assert!(render(&with_icon).contains("&lt;script&gt;"));
//!
//! // `None` を渡せばアイコンなしで描画される（テキストのエスケープは不変）。
//! let without_icon = labeled_row(None, "plain");
//! assert!(!render(&without_icon).contains("<svg"));
//! ```

use fandhe_frontend_core::{el, el_owned, Node};

use crate::class::class_list;
use crate::size::Size;

/// グリフの基盤 class（部品ルートなしで単独使用する唯一の例外的パート
/// class）に対する CSS。`.fw-wire-` で始まるトップレベルセレクタ 1 行のみ
/// を持ち、`--fw-wire-font-size`（[`crate::size::css`]）を `var()` で参照
/// するだけで自身は値を書き写さない。[`crate::css::PARTS`] へ登録される。
pub const ICON_GLYPH_CSS: &str = ".fw-wire-icon-glyph { display: inline-block; width: 1em; height: 1em; font-size: var(--fw-wire-font-size, 1rem); vertical-align: -0.125em; flex-shrink: 0; }\n";

/// [`ALL`] の要素型。アイコン名とコンストラクタ関数ポインタの組。
pub type IconEntry = (&'static str, fn(Size) -> Node);

/// 全アイコンのレジストリ（名前 → コンストラクタ、宣言順）。
///
/// docs サイトの showcase・`icon` 部品の一覧表示、および
/// 本クレートの契約テスト（`tests/icon.rs`）が全アイコン × 全 [`Size`] を
/// 走査するために使う。新規アイコンはここへの登録を追記契約とする。
pub const ALL: &[IconEntry] = &[
    ("plus", plus),
    ("minus", minus),
    ("search", search),
    ("cog", cog),
    ("house", house),
    ("ellipsis", ellipsis),
    ("caret-up", caret_up),
    ("caret-down", caret_down),
    ("caret-left", caret_left),
    ("caret-right", caret_right),
    ("check", check),
    ("x", x),
    ("play", play),
    ("external", external),
    ("at", at),
    ("star", star),
    ("user", user),
    ("image", image),
    ("calendar", calendar),
    ("menu", menu),
    ("bell", bell),
    ("cursor-arrow", cursor_arrow),
    ("cursor-hand", cursor_hand),
    ("brand", brand),
];

/// [`el`] の所有属性値版で `<line>` 子要素を組み立てる内部ヘルパ。
fn line(x1: &'static str, y1: &'static str, x2: &'static str, y2: &'static str) -> Node {
    el(
        "line",
        vec![("x1", x1), ("y1", y1), ("x2", x2), ("y2", y2)],
        vec![],
    )
}

/// `<circle>` 子要素を組み立てる内部ヘルパ。
fn circle(cx: &'static str, cy: &'static str, r: &'static str) -> Node {
    el("circle", vec![("cx", cx), ("cy", cy), ("r", r)], vec![])
}

/// `<polyline>` 子要素を組み立てる内部ヘルパ。
fn polyline(points: &'static str) -> Node {
    el("polyline", vec![("points", points)], vec![])
}

/// `<polygon>` 子要素を組み立てる内部ヘルパ。
fn polygon(points: &'static str) -> Node {
    el("polygon", vec![("points", points)], vec![])
}

/// `<path>` 子要素を組み立てる内部ヘルパ。
fn path(d: &'static str) -> Node {
    el("path", vec![("d", d)], vec![])
}

/// `<rect>` 子要素を組み立てる内部ヘルパ。
fn rect(
    x: &'static str,
    y: &'static str,
    width: &'static str,
    height: &'static str,
    rx: &'static str,
) -> Node {
    el(
        "rect",
        vec![
            ("x", x),
            ("y", y),
            ("width", width),
            ("height", height),
            ("rx", rx),
        ],
        vec![],
    )
}

/// §2.3 の `<svg>` ルート出力契約を組み立てる非公開ヘルパ。
///
/// 公開すると利用者が任意の子ノードを線画契約外で流し込めてしまうため
/// `pub` にしない（本モジュール内の各アイコン関数のみが呼ぶ）。
fn glyph(name: &'static str, size: Size, children: Vec<Node>) -> Node {
    el_owned(
        "svg",
        vec![
            (
                "class".to_string(),
                class_list("fw-wire-icon-glyph", &[Some(size.class())]),
            ),
            ("data-icon".to_string(), name.to_string()),
            ("viewBox".to_string(), "0 0 24 24".to_string()),
            ("width".to_string(), "1em".to_string()),
            ("height".to_string(), "1em".to_string()),
            ("fill".to_string(), "none".to_string()),
            ("stroke".to_string(), "currentColor".to_string()),
            ("stroke-width".to_string(), "1.5".to_string()),
            ("stroke-linecap".to_string(), "round".to_string()),
            ("stroke-linejoin".to_string(), "round".to_string()),
            ("aria-hidden".to_string(), "true".to_string()),
            ("focusable".to_string(), "false".to_string()),
        ],
        children,
    )
}

/// 追加（プラス）アイコン。
#[must_use]
pub fn plus(size: Size) -> Node {
    glyph(
        "plus",
        size,
        vec![line("12", "5", "12", "19"), line("5", "12", "19", "12")],
    )
}

/// 削除・折りたたみ（マイナス）アイコン。
#[must_use]
pub fn minus(size: Size) -> Node {
    glyph("minus", size, vec![line("5", "12", "19", "12")])
}

/// 検索（虫眼鏡）アイコン。
#[must_use]
pub fn search(size: Size) -> Node {
    glyph(
        "search",
        size,
        vec![circle("10.5", "10.5", "6"), line("15", "15", "20", "20")],
    )
}

/// 設定（歯車）アイコン。
#[must_use]
pub fn cog(size: Size) -> Node {
    glyph(
        "cog",
        size,
        vec![
            circle("12", "12", "3.5"),
            path(
                "M12 3v3M12 18v3M21 12h-3M6 12H3M18.4 5.6l-2.1 2.1M7.7 16.3l-2.1 2.1M18.4 18.4l-2.1-2.1M7.7 7.7L5.6 5.6",
            ),
        ],
    )
}

/// ホーム（家）アイコン。
#[must_use]
pub fn house(size: Size) -> Node {
    glyph(
        "house",
        size,
        vec![
            polyline("4,11 12,4 20,11"),
            path("M6 10V20H18V10"),
            path("M10 20V14H14V20"),
        ],
    )
}

/// その他（横 3 点）アイコン。
#[must_use]
pub fn ellipsis(size: Size) -> Node {
    glyph(
        "ellipsis",
        size,
        vec![
            circle("6", "12", "1.25"),
            circle("12", "12", "1.25"),
            circle("18", "12", "1.25"),
        ],
    )
}

/// 上向きキャレット（開閉・並び替え等に使う）。
#[must_use]
pub fn caret_up(size: Size) -> Node {
    glyph("caret-up", size, vec![polyline("6,15 12,9 18,15")])
}

/// 下向きキャレット。
#[must_use]
pub fn caret_down(size: Size) -> Node {
    glyph("caret-down", size, vec![polyline("6,9 12,15 18,9")])
}

/// 左向きキャレット。
#[must_use]
pub fn caret_left(size: Size) -> Node {
    glyph("caret-left", size, vec![polyline("15,6 9,12 15,18")])
}

/// 右向きキャレット。
#[must_use]
pub fn caret_right(size: Size) -> Node {
    glyph("caret-right", size, vec![polyline("9,6 15,12 9,18")])
}

/// 完了（チェック）アイコン。
#[must_use]
pub fn check(size: Size) -> Node {
    glyph("check", size, vec![polyline("5,12.5 10,17.5 19,7.5")])
}

/// 閉じる（バツ）アイコン。
#[must_use]
pub fn x(size: Size) -> Node {
    glyph(
        "x",
        size,
        vec![line("6", "6", "18", "18"), line("18", "6", "6", "18")],
    )
}

/// 再生（三角）アイコン。
#[must_use]
pub fn play(size: Size) -> Node {
    glyph("play", size, vec![polygon("8,5 19,12 8,19")])
}

/// 外部リンクアイコン。
#[must_use]
pub fn external(size: Size) -> Node {
    glyph(
        "external",
        size,
        vec![
            path("M14 4h6v6"),
            line("20", "4", "11", "13"),
            path("M18 13v6H5V6h6"),
        ],
    )
}

/// メール（アットマーク）アイコン。
#[must_use]
pub fn at(size: Size) -> Node {
    glyph(
        "at",
        size,
        vec![
            circle("12", "12", "4"),
            path("M16 12v1.5a2.5 2.5 0 0 0 5 0V12a9 9 0 1 0-3.5 7.1"),
        ],
    )
}

/// お気に入り（星）アイコン。
#[must_use]
pub fn star(size: Size) -> Node {
    glyph(
        "star",
        size,
        vec![polygon(
            "12,3.5 14.4,9.5 20.8,9.9 15.8,13.9 17.5,20.1 12,16.5 6.5,20.1 8.2,13.9 3.2,9.9 9.6,9.5",
        )],
    )
}

/// 単一ユーザーアイコン。
#[must_use]
pub fn user(size: Size) -> Node {
    glyph(
        "user",
        size,
        vec![circle("12", "8", "4"), path("M4 20a8 8 0 0 1 16 0")],
    )
}

/// 画像プレースホルダーアイコン。
#[must_use]
pub fn image(size: Size) -> Node {
    glyph(
        "image",
        size,
        vec![
            rect("4", "5", "16", "14", "1.5"),
            circle("9", "10", "1.5"),
            polyline("4,17 10,12 14,15 17,13 20,16"),
        ],
    )
}

/// カレンダーアイコン。
#[must_use]
pub fn calendar(size: Size) -> Node {
    glyph(
        "calendar",
        size,
        vec![
            rect("4", "6", "16", "14", "1.5"),
            line("4", "10", "20", "10"),
            line("8", "4", "8", "8"),
            line("16", "4", "16", "8"),
        ],
    )
}

/// ハンバーガーメニューアイコン。
#[must_use]
pub fn menu(size: Size) -> Node {
    glyph(
        "menu",
        size,
        vec![
            line("4", "7", "20", "7"),
            line("4", "12", "20", "12"),
            line("4", "17", "20", "17"),
        ],
    )
}

/// 通知（ベル）アイコン。
#[must_use]
pub fn bell(size: Size) -> Node {
    glyph(
        "bell",
        size,
        vec![
            path("M6 16V11a6 6 0 0 1 12 0v5l1.5 2h-15z"),
            path("M10 20a2 2 0 0 0 4 0"),
        ],
    )
}

/// マウスカーソル（矢印）アイコン。イシュー #2642 で [`crate::cursor`] のため
/// 追加。24×24 グリッド上で独自に描いた閉じた輪郭（`path` 1 個、単一 `Z`
/// 閉路）で、Lucide/Feather/Heroicons 等の既存アイコンセットのパスデータは
/// コピーしていない（本モジュール doc「設計上の前提」節）。
#[must_use]
pub fn cursor_arrow(size: Size) -> Node {
    glyph(
        "cursor-arrow",
        size,
        vec![path(
            "M5,3 L5,19 L9.2,15.3 L12,21.5 L15,20 L12.2,13.8 L18,13.8 Z",
        )],
    )
}

/// マウスカーソル（手のひら）アイコン。イシュー #2642 で [`crate::cursor`]
/// のため追加。外形は 1 本の閉じた `path`（丸みを持つグローブ状の輪郭）で
/// 描き、指の区切りは内部の `line` 3 本で表現する（`docs/design/wireframe-ui-architecture.md`
/// §11.7 の追記どおり、外形と区切り線を分離する構成）。
#[must_use]
pub fn cursor_hand(size: Size) -> Node {
    glyph(
        "cursor-hand",
        size,
        vec![
            path("M7,21 L7,10 Q7,4 12,4 Q17,4 17,10 L17,21 Z"),
            line("9.5", "6", "9.5", "11"),
            line("12", "4.5", "12", "11"),
            line("14.5", "6", "14.5", "11"),
        ],
    )
}

/// 汎用ブランドマークアイコン。イシュー #2653 で [`crate::brand`] の既定
/// フォールバックのため追加。六角形の外形（`polygon` 1 個）の中心に円
/// （`circle` 1 個）を置いた、実在ブランドを想起させない抽象的な
/// バッジ状の図形で独自に描いた（本モジュール doc「設計上の前提」
/// 節、Lucide/Feather/Heroicons 等のパスデータはコピーしていない）。
#[must_use]
pub fn brand(size: Size) -> Node {
    glyph(
        "brand",
        size,
        vec![
            polygon("12,3 20,7.5 20,16.5 12,21 4,16.5 4,7.5"),
            circle("12", "12", "3"),
        ],
    )
}

/// `icon` 部品ルート CSS（`.fw-wire-icon` 1 セレクタ）。[`ICON_GLYPH_CSS`]
/// はグリフ自身の寸法を担うためここでは複製しない（本モジュール doc
/// 「設計上の前提」節のサイズ）。色リテラル（`#`・`rgb(`）は持たず、
/// `--fw-wire-ink`（`crate::tokens`）を `var()` で参照する。
/// [`crate::css::PARTS`] へ登録される。
pub const ICON_CSS: &str = ".fw-wire-icon { display: inline-flex; align-items: center; justify-content: center; line-height: 1; vertical-align: middle; color: var(--fw-wire-ink); }\n";

/// アイコン単体を示すワイヤーフレーム部品。
///
/// `fandhe-frontend-docs-site` の `wireframes::icon` showcase（`/wireframes/icon/`）から呼ばれ、[`ALL`] 全種の
/// 一覧表示元を兼ねる（`docs/design/wireframe-ui-architecture.md` §12 D8）。
///
/// - `glyph`: 表示するアイコンのコンストラクタ（[`IconEntry`] の要素型と同じ `fn(Size) -> Node`）。
///   [`ALL`] の要素や個別関数（例: [`search`]）をそのまま渡せる。`Node` ではなく関数を受けるのは、各グリフが
///   自身の `<svg>` に `fw-wire-size-<段階>` を持つため、`Node` と `size` の 2 か所指定だと黙って片方が効く誤用を
///   招くから（部品側が `glyph(size)` を 1 回だけ呼び、サイズ指定を 1 か所に固定する。同文書 §11.6）。
/// - `size`: [`Size`] 5 段。`glyph` へそのまま渡され、部品ルート class `fw-wire-size-<段階>` としても付与する。
///
/// §11.4 の `Option<Node>` スロット（`link`/`tag`/`alert` 等の任意の `Node`）とは別で、差し替え対象はグリフ（関数
/// ポインタ型）のため任意の `Node`（例: `crate::avatar` の画像枠）は渡せない。ルートは
/// `<span class="fw-wire-icon fw-wire-size-<段階>">` のみで、`role`/`aria-*`/`aria-label`（`label` 引数も持たない）/
/// `tabindex`/`style`/`data-*`（部品側）は付与しない（同文書 §1/§7）。ラベル付きが要る利用者には Themes の Icon 相当を
/// 案内する（`site/wireframes/icon.md` 参照）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::render;
/// use fandhe_frontend_wireframe_ui::{icon, Size};
///
/// let node = icon(icon::search, Size::Lg);
/// let html = render(&node);
/// assert!(html.contains(r#"class="fw-wire-icon fw-wire-size-lg""#));
/// assert!(html.contains(r#"data-icon="search""#));
/// assert!(!html.contains(" role=\""));
/// assert!(!html.contains("aria-label"));
/// assert!(!html.contains("<button"));
/// assert!(!html.contains("<a "));
/// ```
#[must_use]
pub fn icon(glyph: fn(Size) -> Node, size: Size) -> Node {
    let class = class_list("fw-wire-icon", &[Some(size.class())]);
    el_owned(
        "span",
        vec![("class".to_string(), class)],
        vec![glyph(size)],
    )
}
