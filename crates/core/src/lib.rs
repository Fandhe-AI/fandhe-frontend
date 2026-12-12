//! `fandhe-frontend-core`: 描画コア（外部依存ゼロ）。
//!
//! ノード木 API（`Node` / `el` / `text` / `raw_html`）と、HTML 文字列へ変換するモード非依存レンダラ `render`
//! を提供する。SSR/SSG・CSR の上位クレートが共通で呼ぶため、**出力が既定エスケープ済み**であることを各層が前提とする（REQ-1）。
//!
//! # 不変条件（REQ-1・REQ-2）
//!
//! 1. `Node::Text` の内容と属性値は `render()` / [`render_with`] で必ずエスケープを経由する（`render()` は
//!    [`escape_html`] / [`escape_html_into`] と同一の厳格な規則、[`render_with`] は [`EscapeProfile`] の規則）。
//! 2. エスケープを迂回できる経路は `Node::RawHtml`（[`raw_html`]）のみ。新たな迂回経路を作らない。
//!    既定は `EscapeProfile::Strict` で、`Minimal` は `render_with` への明示指定でのみ有効になる。
//! 3. HTML 文字列の直接組み立て（`format!("<div>{}</div>", user_input)` 等）を内部にも作らない。
//! 4. 属性名は出力前にホワイトリスト検証し、不正な名前（空白・`=`・`"` 等）は panic せず出力からスキップする。
//! 5. タグ名は `&'static str` に限定し、出力前に `is_valid_tag_name` でも検証する。不正なタグ名の要素は出力全体をスキップする。
//! 6. `#![forbid(unsafe_code)]` で `unsafe` を禁止する（`unsafe` は WASM バインディング層・FFI 境界に限る）。
//! 7. `[dependencies]` は常に空を維持する（`view!`/`html!` のような独自マクロも使わない。マクロ DSL は依存グラフを押し上げる: PoC-2）。
//! 8. [`URL_ATTRS`] の属性値は [`is_safe_url`]（`url` モジュール）を通過したものだけを出力し、不合格（`javascript:` 等）は
//!    属性ごとスキップする（fail-closed、`docs/policy/attribute-output-policy.md`。wasm-client の `binding_dom.rs` にも適用）。
//! 9. [`is_event_handler_attr`]（`on` で始まる属性）は値によらず出力しない。インタラクションは `data-bind-*` の束縛点方式。
//!
//! void 要素（HTML Standard 13.1.2 の 13 要素）は start tag のみ出力し、渡された children は出力しない
//! （`docs/design/void-element-serialization.md`）。タグ・束縛・keyed・JSON-LD・ハイドレーション支援の契約は各モジュールの doc を参照。

#![forbid(unsafe_code)]
#![warn(missing_docs)]
// panic 整形機構（`unwrap`/`expect` 由来の `Formatter::pad` 等）が wasm payload を押し上げるため、
// 製品コード（テストを除く）での使用を機械的に禁止する。`escape.rs`/`url.rs` の添字・スライスは
// 既定エスケープ経路（REQ-1）のため `indexing_slicing` は対象外とする（別途判断、イシュー #1388 §9）。
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

mod bind;
mod escape;
mod fx_hash;
mod json_ld;
pub mod keyed;
mod seo;
mod tags;
mod url;

pub use bind::*;
pub use escape::{escape_html, escape_html_into, EscapeProfile};
use escape::{push_dq_attr_value, push_text, EscapeCtx, MinimalCtx, StrictCtx};
pub use json_ld::json_ld;
pub use seo::{SeoError, SeoHead, TwitterCard};
pub use tags::*;
pub use url::{is_event_handler_attr, is_safe_srcset, is_safe_url, is_url_attr, URL_ATTRS};

/// HTML ノード木。マクロ DSL に依存しない素の Rust 値として組み立てる。
///
/// 各腕のレンダリング時の扱いはセキュリティ不変条件そのものであるため、
/// 腕を追加・変更する際は本モジュールの rustdoc（不変条件 1・2）を必ず更新する。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    /// 要素ノード。タグ名は `&'static str` に固定し、動的文字列によるタグ名
    /// 注入を型で防ぐ。属性値・子ノードは `render_into`（内部実装）で再帰的に処理する。
    Element {
        /// タグ名。`&'static str` に固定し動的文字列を受け付けない（不変条件 5）。
        /// 出力前にホワイトリスト検証（`is_valid_tag_name`、内部実装）も通す多層防御。
        tag: &'static str,
        /// `(属性名, 属性値)` のペア列。属性値は出力時に必ずエスケープされ、
        /// 属性名はホワイトリスト検証（`is_valid_attr_name`、内部実装）を通過したもの
        /// だけが書き出される（不変条件 4）。
        attrs: Vec<(String, String)>,
        /// 子ノード列。`render_into` が出現順に再帰的に処理する。
        children: Vec<Node>,
    },
    /// テキストノード。`render()` 時に必ず [`escape_html_into`] を経由する
    /// （既定安全 = REQ-1 の中核）。
    Text(String),
    /// 生 HTML ノード。`render()` 時にエスケープされない、唯一の明示的
    /// オプトイン経路（React の `dangerouslySetInnerHTML` 相当）。
    /// 信頼できない入力をそのまま渡してはならない。
    RawHtml(String),
}

/// 要素ノードを組み立てる素の Rust 関数（マクロではない）。
///
/// `attrs` は `(属性名, 属性値)` のペア列。属性値は `render_into`（内部実装）が
/// [`escape_html_into`] を経由して出力する。属性名は出力時にホワイトリスト検証を
/// 通過したものだけが書き出される（不変条件 4）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::{el, text, render};
///
/// let node = el("p", vec![("class", "greeting")], vec![text("hello")]);
/// assert_eq!(render(&node), r#"<p class="greeting">hello</p>"#);
/// ```
pub fn el(tag: &'static str, attrs: Vec<(&str, &str)>, children: Vec<Node>) -> Node {
    Node::Element {
        tag,
        attrs: attrs
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        children,
    }
}

/// [`el`] の所有属性値版（イシュー #1121）。
///
/// `el` の `attrs: Vec<(&str, &str)>` は呼び出し元のスタックフレームより
/// 長生きする借用元（`String` の一時変数等）を要求するため、`format!` した
/// 動的な属性値や、後述の [`attr_if`]/[`attr_if_value`] が返す
/// `Option<(String, String)>` の `flatten()` 合成と相性が悪い（呼び出し元が
/// 自前で `&str` の一時変数を束縛し続けなければならない）。本関数は同じ
/// `Node::Element` を組み立てるが、属性を `Vec<(String, String)>` として
/// 直接受け取ることでこの制約を外す。
///
/// エスケープ（`render()` 時）・属性名ホワイトリスト検証（不変条件 4）・
/// タグ名 `&'static str` 固定（不変条件 5）は [`el`] と完全に共有する
/// （`Node::Element` へ素通しするだけで新たな迂回経路を作らない）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::{el_owned, attr_if_value, text, render};
///
/// let count = 3;
/// let node = el_owned(
///     "span",
///     vec![("data-count".to_string(), count.to_string())]
///         .into_iter()
///         .chain(attr_if_value(count == 0, "hidden", ""))
///         .collect(),
///     vec![text("items")],
/// );
/// assert_eq!(render(&node), r#"<span data-count="3">items</span>"#);
/// ```
pub fn el_owned(tag: &'static str, attrs: Vec<(String, String)>, children: Vec<Node>) -> Node {
    Node::Element {
        tag,
        attrs,
        children,
    }
}

/// 条件付きのブール属性（値なし相当・空文字列値）を組み立てる（イシュー #1121）。
///
/// `cond` が `true` のときのみ `Some((name, String::new()))` を返す。`false`
/// のときは `None` を返すため、[`el_owned`] の `attrs` へ
/// `.into_iter().flatten().collect()` で合成すると、条件不成立時は属性
/// 自体が出力から欠落する（`hidden`/`disabled`/`checked` のような
/// 真偽属性は HTML の慣例上、存在自体が真を表し値は無視されるため、
/// 出力しない = 偽で足りる）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::{el_owned, attr_if, text, render};
///
/// let disabled = true;
/// let node = el_owned(
///     "button",
///     vec![attr_if(disabled, "disabled")].into_iter().flatten().collect(),
///     vec![text("送信")],
/// );
/// assert_eq!(render(&node), r#"<button disabled="">送信</button>"#);
/// ```
pub fn attr_if(cond: bool, name: &str) -> Option<(String, String)> {
    attr_if_value(cond, name, "")
}

/// 条件付き属性（任意の値）を組み立てる（イシュー #1121）。
///
/// `cond` が `true` のときのみ `Some((name, value))` を返す。[`attr_if`]
/// はブール属性向けの本関数のショートカット（`value` を空文字列に固定）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::{el_owned, attr_if_value, text, render};
///
/// let selected_id: Option<&str> = Some("3");
/// let node = el_owned(
///     "option",
///     vec![attr_if_value(selected_id == Some("3"), "selected", "selected")]
///         .into_iter()
///         .flatten()
///         .collect(),
///     vec![text("item 3")],
/// );
/// assert_eq!(render(&node), r#"<option selected="selected">item 3</option>"#);
/// ```
pub fn attr_if_value(cond: bool, name: &str, value: impl Into<String>) -> Option<(String, String)> {
    if cond {
        Some((name.to_string(), value.into()))
    } else {
        None
    }
}

/// テキストノードを組み立てる。レンダリング時に既定でエスケープされる
/// （REQ-1 が要求する「テキスト補間は既定エスケープ」の入口 API）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::{el, text, render};
///
/// let node = el("p", vec![], vec![text("<script>alert(1)</script>")]);
/// assert_eq!(render(&node), "<p>&lt;script&gt;alert(1)&lt;/script&gt;</p>");
/// ```
pub fn text(s: impl Into<String>) -> Node {
    Node::Text(s.into())
}

/// 生 HTML ノードを組み立てる。**唯一の明示的オプトイン API**であり、
/// ここに渡した文字列はエスケープされずにそのまま出力へ書き出される。
///
/// # Security
///
/// 信頼できない外部入力（ユーザー入力・外部 API のレスポンス等）を
/// このまま渡すと XSS を招く。信頼できる固定文字列・別途サニタイズ済みの
/// 文字列のみを渡すこと。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::{el, raw_html, render};
///
/// // 信頼できる固定文字列のみを渡す（ユーザー入力を直接渡さない）。
/// let node = el("div", vec![], vec![raw_html("<b>bold</b>")]);
/// assert_eq!(render(&node), "<div><b>bold</b></div>");
/// ```
pub fn raw_html(s: impl Into<String>) -> Node {
    Node::RawHtml(s.into())
}

/// 属性名として安全に出力してよいかを判定する。
///
/// 属性名はフレームワーク利用者コードが動的に組み立てる可能性があり
/// （例: コンポーネントのプロパティ経由）、[`escape_html_into`] は属性値にしか
/// 適用されないため、属性名スロット経由の注入（`onerror=alert(1) x=` の
/// ような追加属性の割り込み）を別途遮断する必要がある。
///
/// 英数字・`-`・`_`・`:` のみを許可するホワイトリスト方式とし、空文字列は
/// 拒否する。判定に失敗した属性名は [`render_into`] が出力をスキップする
/// （panic させない。ライブラリコードでの panic 回避規約に従う防御的実装）。
fn is_valid_attr_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ':')
}

/// タグ名として安全に出力してよいかを判定する。
///
/// `tag` は `&'static str` に限定される（不変条件 5）が、`&'static str` は
/// 値の**有効期間**を保証するのみで文字内容までは保証しない。
/// `Box::leak` 等で動的に生成した文字列を `'static` に昇格させれば、
/// 空白・`=`・`<`・`>`・`/` のようなタグ名スロットからの breakout に使える
/// 文字を含む値が型検査をすり抜けて `render_into` に届き得る。属性名の
/// [`is_valid_attr_name`] と対になる防御として、タグ名にも出力前の
/// ホワイトリスト検証を課す（型レベルの制約への多層防御であり、通常の
/// リテラルタグ運用では常に true になる）。
///
/// 先頭 ASCII 英字 + 以降 ASCII 英数字・`-` のみを許可する
/// （標準 HTML タグ名・カスタム要素名の両方を満たす最小限の文字集合）。
fn is_valid_tag_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// 指定属性名を持つ子孫要素（自身を含む）の属性値を出現順に列挙する。
///
/// `fandhe-frontend-wasm-client`（TASK-6.2 系）が `hydrate()` 実行時にハイドレーション
/// 対象を特定するために呼ぶ契約の関数。本関数は `node` が表す木構造のみを
/// 辿る DOM 非依存の純粋関数であり、実 DOM（`web-sys::Node` 等）にはまだ
/// 反映されていない/対応しない値を返しうる。呼び出し側（`wasm-client`）は、
/// SSR/CSR いずれかで実際に描画した木と同値の [`Node`] に対して本関数を呼び、
/// 得られた属性値をキーに `web-sys` 経由で実 DOM 要素を検索してイベント
/// リスナーを後付けする（`docs/api/hydration-api.md` 第 3〜4 節・判断 3）。
///
/// `Node::Text` / `Node::RawHtml` は属性を持たないため無視する。同一要素に
/// 同名属性が重複して渡された場合（[`el`] の `attrs` は生成時に重複除去
/// しないため理論上あり得る）は、出現順にすべて列挙する（呼び出し側での
/// 重複判定・除去は本関数の責務外）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::{div, el, text, find_attr_values};
///
/// let tree = div(
///     vec![],
///     vec![el("button", vec![("data-hydrate", "like")], vec![text("いいね")])],
/// );
/// assert_eq!(find_attr_values(&tree, "data-hydrate"), vec!["like".to_string()]);
/// ```
pub fn find_attr_values(node: &Node, attr_name: &str) -> Vec<String> {
    let mut out = Vec::new();
    collect_attr_values(node, attr_name, &mut out);
    out
}

/// [`find_attr_values`] の内部再帰実装。
fn collect_attr_values(node: &Node, attr_name: &str, out: &mut Vec<String>) {
    if let Node::Element {
        attrs, children, ..
    } = node
    {
        for (k, v) in attrs {
            if k == attr_name {
                out.push(v.clone());
            }
        }
        for child in children {
            collect_attr_values(child, attr_name, out);
        }
    }
}

/// `data-nav` 属性値を列挙する [`find_attr_values`] のショートカット。
///
/// `fandhe_frontend_app::list_page` が各項目リンクへ付与する `data-nav` 属性
///（`docs/api/app-api.md` 第 3 節）をクライアント側ルーティング配線の対象として
/// 特定するために `wasm-client` が呼ぶ契約の関数（`docs/api/hydration-api.md`
/// 第 3 節・公開 API 凍結表）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::{a, text, find_nav_targets};
///
/// let tree = a(vec![("href", "/items/1"), ("data-nav", "/items/1")], vec![text("記事1")]);
/// assert_eq!(find_nav_targets(&tree), vec!["/items/1".to_string()]);
/// ```
pub fn find_nav_targets(node: &Node) -> Vec<String> {
    find_attr_values(node, "data-nav")
}

/// ノード木を HTML 文字列へレンダリングする。
///
/// SSR（サーバーからのレスポンス送出）・SSG（ファイル書き出し）・CSR
/// （ブラウザで `innerHTML` に設定）のいずれも**この関数を共通で使う**モード
/// 非依存レンダラ。出力は既定エスケープ済みであることを呼び出し側の各層が
/// 前提とする（クレート冒頭の契約を参照）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::{el, text, render, Node};
///
/// let tree = el("ul", vec![], vec![el("li", vec![], vec![text("item")])]);
/// assert_eq!(render(&tree), "<ul><li>item</li></ul>");
///
/// // Node::Text 単体を要素で包まず直接レンダリングすることもできる。
/// assert_eq!(render(&Node::Text("<b>".to_string())), "&lt;b&gt;");
/// ```
pub fn render(node: &Node) -> String {
    // 出力サイズの近似見積もりで初期容量を事前確保し、大きな木ほど顕著に
    // なる再確保 + memcpy の連鎖を避ける（イシュー #1326）。見積もりは
    // 実出力サイズと厳密には一致しない（`estimated_html_len` のヒント条件を
    // 参照）。見積もりが不足すれば `String` が通常どおり成長し、過大でも
    // `render()` の出力バイトは本変更の前後で不変（回帰テストで固定）。
    let mut out = String::with_capacity(estimated_html_len(node));
    render_into::<StrictCtx>(node, &mut out);
    out
}

/// [`EscapeProfile`] を指定してノード木を HTML 文字列へレンダリングする。
///
/// `EscapeProfile::Strict` は [`render`] とバイト単位で同一。`Minimal` は本文 `& < >`、二重引用符
/// 属性値 `& " < >` のみを置換する（前提と適用できない文脈は [`EscapeProfile`] を参照）。
/// URL・srcset・`on*`・属性名・タグ名の検証と `raw_html` の扱いは両プロファイルで同じ。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::{el, text, render, render_with, EscapeProfile};
///
/// let tree = el("p", vec![("title", "a\"b'c")], vec![text("<i>'q'</i>")]);
/// assert_eq!(render_with(&tree, EscapeProfile::Strict), render(&tree));
/// assert_eq!(
///     render_with(&tree, EscapeProfile::Minimal),
///     "<p title=\"a&quot;b'c\">&lt;i&gt;'q'&lt;/i&gt;</p>"
/// );
/// ```
pub fn render_with(node: &Node, profile: EscapeProfile) -> String {
    match profile {
        EscapeProfile::Strict => render(node),
        EscapeProfile::Minimal => {
            let mut out = String::with_capacity(estimated_html_len(node));
            render_into::<MinimalCtx>(node, &mut out);
            out
        }
    }
}

/// [`render`] が使う出力サイズの近似見積もり（容量事前確保のヒント）。
///
/// タグ名を開始・終了タグ分の 2 回、山括弧・スラッシュに 5 文字
/// （`<`/`>`/`</`/`>`相当）、属性ごとに `名前+値+区切り文字 4 個
/// （半角スペース・`=`・`"` 2 個）分を加算する。テキスト系ノードは
/// 素の文字列長をそのまま加算する。
///
/// **厳密な下限ではない**: テキストのエスケープ膨張分（`<`/`&`等）は
/// 下回る一方、void 要素（`render_into` が children を出力しない、
/// イシュー #1139）・出力からスキップされる不正属性/危険 URL 属性
/// （不変条件 4・8）・不正タグ名の要素（要素全体が出力から脱落）では
/// 実出力サイズを上回ることがある。いずれの方向へ外れても
/// `String::with_capacity` は単なる初期容量のヒントであり、不足時は
/// 通常どおり成長し、過大でも `render()` の出力バイトには一切影響しない
/// （回帰テストで固定）。整数オーバーフローは `saturating_add` で防御し、
/// 巨大な木でも panic しない（OWASP A04 DoS 対策の一環）。
fn estimated_html_len(node: &Node) -> usize {
    match node {
        Node::Text(s) | Node::RawHtml(s) => s.len(),
        Node::Element {
            tag,
            attrs,
            children,
        } => {
            let mut len = tag.len().saturating_mul(2).saturating_add(5);
            for (k, v) in attrs {
                len = len
                    .saturating_add(k.len())
                    .saturating_add(v.len())
                    .saturating_add(4);
            }
            for child in children {
                len = len.saturating_add(estimated_html_len(child));
            }
            len
        }
    }
}

/// [`render`] の内部実装。エスケープを経由しない `push_str` は
/// `Node::RawHtml` の腕（唯一の非エスケープ出力点）と、フレームワーク制御下
/// のタグ名・山括弧・属性名（ホワイトリスト検証済み）に限定する。
/// `format!` によるトップレベル HTML 文字列組み立ては行わない
/// （不変条件 3）。タグ・属性名の書き出しは `write!`（`fmt` 機構）ではなく
/// `push_str`/`push` の直接呼び出しで行う（イシュー #1326、fmt 機構の
/// オーバーヘッド回避）。エスケープ経由の出力（`escape_html_into`）・
/// 検証順序・適用対象はこの置換の前後で一切変えない。
fn render_into<P: EscapeCtx>(node: &Node, out: &mut String) {
    match node {
        Node::Text(s) => push_text::<P>(out, s),
        // ここが唯一の非エスケープ出力点（raw_html オプトイン境界）。
        Node::RawHtml(s) => out.push_str(s),
        Node::Element {
            tag,
            attrs,
            children,
        } => {
            let class = classify_tag(tag);
            if class == TagClass::Invalid {
                // 不正なタグ名は panic させず要素全体の出力をスキップする
                // （タグ名スロット経由の breakout を防ぐ多層防御。ライブラリ
                // コードでの panic 回避規約に従い、属性名検証と同様に
                // 「不正なら出力しない」で安全側に倒す）。
                return;
            }
            out.push('<');
            out.push_str(tag);
            for (k, v) in attrs {
                if !is_valid_attr_name(k) {
                    // 不正な属性名は panic させず出力からスキップする（不変条件 4）。
                    continue;
                }
                if is_event_handler_attr(k) {
                    // イベントハンドラ属性は値によらず出力しない（不変条件 9）。
                    continue;
                }
                if is_url_attr(k) {
                    // URL 属性は許可スキーム検証を通過した値のみ出力する
                    // （不変条件 8）。検証は raw な属性値に対して行う
                    // （エスケープ後の文字列は判定対象にしない。エスケープは
                    // 別コンテキスト向けの変換であり、スキーム判定を歪める）。
                    if !is_safe_url(v) {
                        continue;
                    }
                } else if k.eq_ignore_ascii_case("srcset") {
                    // srcset はカンマ区切りの URL 候補を持つ特殊構文。
                    // is_safe_srcset（url.rs）が候補分割と検証を行う。
                    // wasm-client の binding_dom.rs / keyed_dom.rs も同一
                    // 関数を参照し、3 経路で判定ロジックを重複させない。
                    if !is_safe_srcset(v) {
                        continue;
                    }
                }
                out.push(' ');
                out.push_str(k);
                push_dq_attr_value::<P>(out, v);
            }
            out.push('>');
            if class == TagClass::Void {
                // void 要素（HTML Standard 13.1.2 の 13 要素）は終了タグを
                // 持たない。start tag のみで自己終端させ、children は出力しない
                // （イシュー #1139）。`<br />` のような trailing slash は
                // HTML パーサーが無視するノイズであり付与しない
                // （`docs/design/void-element-serialization.md` 判断 1）。
                // children を渡す呼び出しは不正な用法だが panic させず
                // 「出力しない」で安全側に倒す（不正タグ名・不正属性名と
                // 同型の fail-closed 方針、`docs/design/void-element-serialization.md`
                // 判断 3。`Node::RawHtml` の child であっても同様にドロップし、
                // 既定エスケープ迂回経路を新設しない）。
                return;
            }
            for child in children {
                render_into::<P>(child, out);
            }
            out.push_str("</");
            out.push_str(tag);
            out.push('>');
        }
    }
}

/// タグ名の分類結果。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum TagClass {
    /// 検証に失敗した名前（要素ごと出力しない）。
    Invalid,
    /// void 要素（終了タグ・children を出さない）。
    Void,
    /// 有効な非 void 要素。
    Normal,
}

/// タグ名の検証と void 判定を 1 回で行う。
///
/// void は HTML Standard 13.1.2 の 13 要素への小文字完全一致のみ（大文字
/// 混在の `BR` 等は有効な非 void。SVG/MathML との誤判定を避けヒューリス
/// ティックは持たない）。13 リテラルはいずれも [`is_valid_tag_name`] を
/// 満たす。それ以外は [`is_valid_tag_name`] で検証する。
fn classify_tag(tag: &str) -> TagClass {
    match tag {
        "area" | "base" | "br" | "col" | "embed" | "hr" | "img" | "input" | "link" | "meta"
        | "source" | "track" | "wbr" => TagClass::Void,
        _ if is_valid_tag_name(tag) => TagClass::Normal,
        _ => TagClass::Invalid,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_node_is_escaped_by_default() {
        let payload = "<script>alert('xss')</script><img src=x onerror=alert(1)>";
        let node = el("p", vec![], vec![text(payload)]);
        let html = render(&node);
        assert!(
            !html.contains("<script>"),
            "生スクリプトタグがエスケープされずに出力された: {html}"
        );
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains("&#x27;"));
    }

    #[test]
    fn raw_html_node_is_not_escaped_when_opted_in() {
        let payload = "<b>bold</b>";
        #[expect(
            clippy::disallowed_methods,
            reason = "ESCAPE-REVIEWED: raw_html オプトイン時の非エスケープ透過を検証するユニットテスト。固定の信頼済み文字列のみ"
        )]
        let node = el("p", vec![], vec![raw_html(payload)]);
        let html = render(&node);
        assert!(html.contains("<b>bold</b>"));
    }

    #[test]
    fn attribute_values_are_escaped() {
        let node = el(
            "div",
            vec![("title", "\"><script>alert(1)</script>")],
            vec![],
        );
        let html = render(&node);
        assert!(!html.contains("<script>"));
        assert!(html.contains("&quot;&gt;&lt;script&gt;"));
    }

    #[test]
    fn invalid_attribute_name_is_skipped_without_panic() {
        // 属性名スロット経由でのイベントハンドラ注入（追加属性の割り込み）を模した入力。
        let node = el(
            "div",
            vec![("onmouseover=alert(1) x", "y"), ("class", "safe")],
            vec![],
        );
        let html = render(&node);
        assert!(!html.contains("onmouseover"));
        assert!(html.contains("class=\"safe\""));
    }

    #[test]
    fn invalid_tag_name_is_skipped_without_panic() {
        // 型（&'static str）は文字内容までは保証しないため、
        // Box::leak で `'static` に昇格させたタグ名注入を模した入力を使う。
        let malicious_tag: &'static str =
            Box::leak(String::from("div><script>alert(1)</script").into_boxed_str());
        let node = el(malicious_tag, vec![], vec![text("safe")]);
        let html = render(&node);
        assert!(
            !html.contains("<script>"),
            "不正なタグ名経由で breakout が発生した: {html}"
        );
        assert!(
            html.is_empty(),
            "不正なタグ名の要素は出力全体をスキップするべき: {html}"
        );
    }

    #[test]
    fn valid_custom_element_tag_name_renders_normally() {
        let node = el("my-widget", vec![], vec![text("ok")]);
        let html = render(&node);
        assert_eq!(html, "<my-widget>ok</my-widget>");
    }

    #[test]
    fn nested_element_tree_renders_expected_structure() {
        let tree = el(
            "ul",
            vec![],
            vec![
                el("li", vec![], vec![text("item1")]),
                el("li", vec![], vec![text("item2")]),
            ],
        );
        let html = render(&tree);
        assert_eq!(html, "<ul><li>item1</li><li>item2</li></ul>");
    }

    /// 属性値コンテキストで 5 文字すべてがエスケープされることを一括で固定する
    /// （テキストコンテキストと同一規則を適用する不変条件 1 の属性側網羅）。
    #[test]
    fn attribute_value_escapes_all_five_target_characters() {
        let node = el("div", vec![("data-payload", "\"'<>&")], vec![]);
        let html = render(&node);
        assert_eq!(
            html,
            "<div data-payload=\"&quot;&#x27;&lt;&gt;&amp;\"></div>"
        );
    }

    /// 属性名ホワイトリストの許可側境界: 英数字に加えて `-` `_` `:` を含む
    /// 実運用上の代表的な属性名（`data-*`・スネークケース・名前空間付き）が
    /// スキップされず出力されることを確認する。
    #[test]
    fn valid_attr_names_with_hyphen_underscore_colon_are_rendered() {
        let node = el(
            "input",
            vec![("data-id", "1"), ("foo_bar", "2"), ("xml:lang", "ja")],
            vec![],
        );
        let html = render(&node);
        assert!(html.contains("data-id=\"1\""));
        assert!(html.contains("foo_bar=\"2\""));
        assert!(html.contains("xml:lang=\"ja\""));
    }

    /// 属性名ホワイトリストの拒否側境界: 空文字列の属性名は
    /// `is_valid_attr_name` が `!name.is_empty()` で拒否し、panic せず
    /// 出力からスキップされることを確認する。
    #[test]
    fn empty_attr_name_is_skipped_without_panic() {
        let node = el("div", vec![("", "value"), ("class", "safe")], vec![]);
        let html = render(&node);
        assert_eq!(html, "<div class=\"safe\"></div>");
    }

    /// タグ名検証の境界: 先頭が ASCII 英字以外（数字・`-`）のタグ名は
    /// `is_valid_tag_name` の `chars.next()` 判定で拒否され、要素全体が
    /// 出力からスキップされることを確認する。空文字列タグ名も同様に拒否する。
    #[test]
    fn tag_name_validation_boundaries() {
        assert_eq!(render(&el("1tag", vec![], vec![text("x")])), "");
        assert_eq!(render(&el("-tag", vec![], vec![text("x")])), "");
        assert_eq!(render(&el("", vec![], vec![text("x")])), "");
    }

    /// 大文字を含むタグ名は `is_valid_tag_name` が `is_ascii_alphabetic` /
    /// `is_ascii_alphanumeric` で判定するため許可される（HTML の小文字化は
    /// 本クレートの責務外であることを現状の実装どおり固定する）。
    #[test]
    fn uppercase_tag_name_is_rendered_as_is() {
        let node = el("DIV", vec![], vec![text("x")]);
        assert_eq!(render(&node), "<DIV>x</DIV>");
    }

    /// `raw_html` の非エスケープが兄弟の `text` ノードへ波及しないことを
    /// 確認する（`raw_html` は唯一の非エスケープ出力点だが、その効果は
    /// 当該ノードに閉じており、木全体を非エスケープ化しない）。
    #[test]
    fn text_and_raw_html_siblings_render_independently() {
        #[expect(
            clippy::disallowed_methods,
            reason = "ESCAPE-REVIEWED: raw_html の非エスケープが兄弟 text ノードへ波及しないことの検証。固定の信頼済み文字列のみ"
        )]
        let node = el(
            "div",
            vec![],
            vec![text("<script>"), raw_html("<b>ok</b>"), text("<script>")],
        );
        let html = render(&node);
        assert_eq!(html, "<div>&lt;script&gt;<b>ok</b>&lt;script&gt;</div>");
    }

    /// 要素で包まない `Node::Text` 単体を直接 `render` に渡すケース。
    /// `render`/`render_into` が `Node::Element` を経由しなくても
    /// エスケープ経路を通ることを確認する。
    #[test]
    fn render_text_node_directly() {
        assert_eq!(render(&Node::Text("<b>".to_string())), "&lt;b&gt;");
    }

    /// 空 children の要素は開始・終了タグのみをレンダリングすることを確認する。
    #[test]
    fn empty_element_renders_open_and_close_tags() {
        let node = el("div", vec![], vec![]);
        assert_eq!(render(&node), "<div></div>");
    }

    /// 深いネスト（10 段）でもスタックオーバーフローや panic なく再帰的に
    /// レンダリングできることを確認する（`render_into` の再帰呼び出しの
    /// 健全性を回帰的に担保する）。
    #[test]
    fn deeply_nested_tree_renders_without_panic() {
        let mut node = text("leaf");
        for _ in 0..10 {
            node = el("div", vec![], vec![node]);
        }
        let html = render(&node);
        assert_eq!(html.matches("<div>").count(), 10);
        assert_eq!(html.matches("</div>").count(), 10);
        assert!(html.contains("leaf"));
    }

    // タグショートカット群の出力固定・`el()` 一致・XSS 回帰テストは
    // `core/src/tags.rs`（Issue #164 で新設した `tags` モジュール）に
    // 移設した。本モジュールでは `Node`/`el`/`text`/`raw_html`/`render` と
    // ホワイトリスト検証（`is_valid_attr_name`/`is_valid_tag_name`）のみを
    // 対象とする。

    // --- イシュー #1121: el_owned / attr_if / attr_if_value ---

    /// `el_owned` の出力が同内容を渡した `el` と完全一致することを固定する
    /// （所有版が既存の借用版と同じ `Node::Element` を組み立てるだけの
    /// 薄いコンストラクタであるという契約の回帰テスト）。
    #[test]
    fn el_owned_output_matches_el_with_same_content() {
        let borrowed = el(
            "div",
            vec![("class", "card"), ("data-id", "42")],
            vec![text("hello")],
        );
        let owned = el_owned(
            "div",
            vec![
                ("class".to_string(), "card".to_string()),
                ("data-id".to_string(), "42".to_string()),
            ],
            vec![text("hello")],
        );
        assert_eq!(render(&borrowed), render(&owned));
    }

    /// `el_owned` に渡した属性値も `render()` 時に既定エスケープされる
    /// （不変条件 1 が `el`/`el_owned` のどちらの経路でも成立することの
    /// XSS 回帰テスト）。
    #[test]
    fn el_owned_attribute_values_are_escaped() {
        let node = el_owned(
            "div",
            vec![(
                "title".to_string(),
                "\"><script>alert(1)</script>".to_string(),
            )],
            vec![],
        );
        let html = render(&node);
        assert!(!html.contains("<script>"));
        assert!(html.contains("&quot;&gt;&lt;script&gt;"));
    }

    /// `el_owned` へ渡した不正な属性名も `el` と同じホワイトリスト検証を
    /// 経由し、panic せず出力からスキップされることを確認する
    /// （`is_valid_attr_name` は `Node::Element` 共通のため `render_into` 側で
    /// 経路を問わず適用される契約の回帰）。
    #[test]
    fn el_owned_invalid_attribute_name_is_skipped_without_panic() {
        let node = el_owned(
            "div",
            vec![
                ("onmouseover=alert(1) x".to_string(), "y".to_string()),
                ("class".to_string(), "safe".to_string()),
            ],
            vec![],
        );
        let html = render(&node);
        assert!(!html.contains("onmouseover"));
        assert!(html.contains("class=\"safe\""));
    }

    #[test]
    fn attr_if_true_branch_yields_bool_attribute() {
        assert_eq!(
            attr_if(true, "disabled"),
            Some(("disabled".to_string(), String::new()))
        );
    }

    #[test]
    fn attr_if_false_branch_yields_none() {
        assert_eq!(attr_if(false, "disabled"), None);
    }

    #[test]
    fn attr_if_value_true_branch_yields_given_value() {
        assert_eq!(
            attr_if_value(true, "aria-selected", "true"),
            Some(("aria-selected".to_string(), "true".to_string()))
        );
    }

    #[test]
    fn attr_if_value_false_branch_yields_none() {
        assert_eq!(attr_if_value(false, "aria-selected", "true"), None);
    }

    /// `attr_if`/`attr_if_value` を `el_owned` の `attrs` へ
    /// `.into_iter().flatten().collect()` で合成する実用パターンを固定する
    /// （condition が false の属性は出力へ一切現れないことを確認）。
    #[test]
    fn attr_if_composes_into_el_owned_attrs_via_flatten() {
        let hidden = false;
        let node = el_owned(
            "div",
            vec![("class".to_string(), "card".to_string())]
                .into_iter()
                .chain(attr_if(hidden, "hidden"))
                .chain(attr_if_value(true, "data-count", "3"))
                .collect(),
            vec![],
        );
        let html = render(&node);
        assert!(!html.contains("hidden"));
        assert!(html.contains("class=\"card\""));
        assert!(html.contains("data-count=\"3\""));
    }

    /// void 要素（HTML Standard 13.1.2 の 13 要素）が start tag のみで
    /// 自己終端し、終了タグを一切出力しないことを固定する（イシュー #1139）。
    #[test]
    fn all_void_elements_self_terminate_without_closing_tag() {
        for tag in [
            "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source",
            "track", "wbr",
        ] {
            let html = render(&el(tag, vec![("id", "x")], vec![]));
            assert_eq!(
                html,
                format!("<{tag} id=\"x\">"),
                "void 要素 {tag} は終了タグなしで自己終端するべき"
            );
            assert!(
                !html.contains(&format!("</{tag}>")),
                "void 要素 {tag} の出力に終了タグが混入した: {html}"
            );
        }
    }

    /// void 要素へ渡した children（`Text`/`RawHtml` を含む）は一切出力
    /// されない（不正な用法だが panic させず「出力しない」で安全側に倒す
    /// fail-closed 方針。イシュー #1139）。XSS ペイロードを child に与えても
    /// 一切出力されないことを併せて固定する。
    #[test]
    fn void_element_children_including_raw_html_are_dropped() {
        #[expect(
            clippy::disallowed_methods,
            reason = "ESCAPE-REVIEWED: void 要素の children ドロップを検証するテスト固定文字列。外部入力を含まない"
        )]
        let node = el(
            "br",
            vec![],
            vec![
                text("<script>alert(1)</script>"),
                raw_html("<script>alert(2)</script>"),
            ],
        );
        let html = render(&node);
        assert_eq!(html, "<br>");
        assert!(!html.contains("script"));
    }

    /// 非 void 要素は従来どおり終了タグを出力する回帰確認（void 判定が
    /// 誤って非 void 要素へ波及していないことを固定する）。
    #[test]
    fn non_void_elements_still_render_closing_tag() {
        assert_eq!(render(&el("div", vec![], vec![])), "<div></div>");
        assert_eq!(
            render(&el("span", vec![], vec![text("x")])),
            "<span>x</span>"
        );
    }

    /// `render()` の容量事前確保（`estimated_html_len`）はエスケープ膨張分
    /// を含まない**下限**見積もりに過ぎない。`<`/`&` を大量に含むテキスト
    /// は見積もりを実出力サイズが上回るため、`String` の通常の成長経路
    /// （再確保）を経由することになる。この経路でも出力バイトが従来と
    /// 一致することを固定する（イシュー #1326、容量事前確保導入の回帰
    /// テスト）。
    #[test]
    fn render_output_is_correct_even_when_escaping_exceeds_capacity_estimate() {
        let payload = "<&>".repeat(500);
        let node = el("p", vec![], vec![text(payload.clone())]);
        let html = render(&node);

        let mut expected = String::from("<p>");
        for _ in 0..500 {
            expected.push_str("&lt;&amp;&gt;");
        }
        expected.push_str("</p>");
        assert_eq!(html, expected);
    }

    /// 大きめの `keyed_list`（1000 項目）+ `render()` が決定的な出力を
    /// 返すスモークテスト。パス分離（検証 → ムーブ構築、イシュー #1326）
    /// を経ても、同一入力から同一出力（バイト一致）が得られることを
    /// 固定する。
    #[test]
    fn large_keyed_list_render_is_deterministic() {
        let build_items = || -> Vec<(String, Node)> {
            (0..1000)
                .map(|i| {
                    let key = i.to_string();
                    (
                        key.clone(),
                        el(
                            "li",
                            vec![("data-idx", &key)],
                            vec![text(format!("item-{i}"))],
                        ),
                    )
                })
                .collect()
        };

        let list_a = crate::keyed::keyed_list("ul", vec![], "items", build_items())
            .expect("valid keyed list");
        let list_b = crate::keyed::keyed_list("ul", vec![], "items", build_items())
            .expect("valid keyed list");

        let html_a = render(&list_a);
        let html_b = render(&list_b);
        assert_eq!(html_a, html_b);
        assert!(html_a.starts_with(r#"<ul data-bind-list="items">"#));
        assert!(html_a.contains(r#"<li data-idx="0" data-key="0">item-0</li>"#));
        assert!(html_a.contains(r#"<li data-idx="999" data-key="999">item-999</li>"#));
        assert!(html_a.ends_with("</ul>"));
    }

    /// HTML Standard 13.1.2 の void 要素 13 件（`classify_tag` の照合用）。
    const VOID_LIST: [&str; 13] = [
        "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source",
        "track", "wbr",
    ];

    #[test]
    fn classify_tag_void_set_is_exact_and_valid() {
        for t in VOID_LIST {
            assert!(is_valid_tag_name(t), "{t}");
            assert_eq!(classify_tag(t), TagClass::Void, "{t}");
        }
    }

    #[test]
    fn classify_tag_is_case_sensitive_and_rejects_invalid() {
        for t in ["BR", "Img", "INPUT", "div", "my-el", "td"] {
            assert_eq!(classify_tag(t), TagClass::Normal, "{t}");
        }
        for t in ["", "1a", "a b", "a>", "a/b", "-a", "a=b", "brx "] {
            assert_eq!(classify_tag(t), TagClass::Invalid, "{t:?}");
        }
    }

    #[test]
    fn classify_tag_matches_validity_for_all_short_ascii() {
        // 旧実装（is_valid_tag_name → 13 件の線形探索）との同値性を総当たりで固定する。
        let chars = ['a', 'b', 'r', 'Z', '0', '-', ' ', '>', '/'];
        let mut cases = vec![String::new()];
        for _ in 0..3 {
            let prev = cases.clone();
            for c in &prev {
                for ch in chars {
                    cases.push(format!("{c}{ch}"));
                }
            }
        }
        for t in cases.iter().map(String::as_str).chain(VOID_LIST) {
            let old = if !is_valid_tag_name(t) {
                TagClass::Invalid
            } else if VOID_LIST.contains(&t) {
                TagClass::Void
            } else {
                TagClass::Normal
            };
            assert_eq!(classify_tag(t), old, "{t:?}");
        }
    }

    #[test]
    fn invalid_leaked_tag_is_dropped_every_time() {
        let bad: &'static str = Box::leak("a b".to_string().into_boxed_str());
        let node = el(
            "div",
            vec![],
            vec![
                Node::Element {
                    tag: bad,
                    attrs: vec![],
                    children: vec![text("x")],
                },
                Node::Element {
                    tag: bad,
                    attrs: vec![],
                    children: vec![text("y")],
                },
                el("br", vec![], vec![text("z")]),
                el("BR", vec![], vec![text("w")]),
            ],
        );
        assert_eq!(render(&node), "<div><br><BR>w</BR></div>");
    }
}
