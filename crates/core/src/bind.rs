//! 束縛点マーキングの Node 木 API。
//!
//! `docs/design/dom-binding-update-design.md` 第 3.1 節が凍結する SSR 出力形式
//! （`data-bind-text="<field>"` / `data-bind-attr="<attr>:<field>"` /
//! `data-bind-class="<class>:<field>"`、複数束縛は空白区切りトークン）を生成する薄いヘルパー群。
//! `fandhe-frontend-wasm-client` は起動時にこれらの属性を 1 回だけ走査して
//! `field → DOM ノード` の対応表を構築するため、本モジュールの出力形式がその入力契約になる。
//!
//! # 既存防御への委譲
//!
//! [`crate::el`] / [`crate::Node`] への委譲と文字列トークン合成のみを行い、独自の出力経路・
//! エスケープ・検証を持たない。属性値・束縛テキスト値は `render()`（`lib.rs`）の
//! エスケープを経由する。フィールド名・属性名・class 名は `&'static str` に固定し、
//! 実行時の外部入力からの組み立てを型で遮断する。ランタイムの assert/panic は追加しない。
//!
//! # スコープ外
//!
//! `data-bind-list` / `data-key`（keyed list）、対応表の構築と DOM への適用、トークン中の
//! 属性名の実行時検証（`on*` 属性・URL スキーム等）は消費側の契約で、本モジュールは扱わない。

use crate::{el, text, HtmlWriter, Node};

/// テキスト束縛のマーカー属性名（SSR 出力に現れる契約値、設計書 §3.1 で凍結）。
pub const BIND_TEXT_ATTR: &str = "data-bind-text";
/// 属性束縛のマーカー属性名（同上）。
pub const BIND_ATTR_ATTR: &str = "data-bind-attr";
/// class 束縛のマーカー属性名（同上）。
pub const BIND_CLASS_ATTR: &str = "data-bind-class";

/// `"<attr>:<field>"` トークンを合成する（`data-bind-attr` 属性値用）。
///
/// 設計書 §3.1 が定める区切り文字 `:` を用いる。`attr`/`field` は
/// `&'static str` に固定されるため、実行時の外部入力から組み立てられることは
/// ない。トークンの出力時エスケープは呼び出し側が [`crate::el`] の属性値に
/// 渡した際に `render()`（`lib.rs`）が行う（本関数はエスケープ前の文字列
/// 合成のみを担う）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::bind_attr_token;
///
/// assert_eq!(bind_attr_token("aria-pressed", "liked"), "aria-pressed:liked");
/// ```
pub fn bind_attr_token(attr: &'static str, field: &'static str) -> String {
    format!("{attr}:{field}")
}

/// 複数の属性束縛を空白区切りで合成する（`data-bind-attr` 属性値用）。
///
/// 同一要素が複数属性を束縛する場合、[`bind_attr_token`] を個別に属性値へ
/// 割り当てると `data-bind-attr` 属性が要素内で重複し、ブラウザが先頭のみを
/// 採用して残りの束縛が黙って欠落する（設計書 §9 不変条件 6・fail-closed
/// 方針に反する）。本関数を使うことでマーカー属性の重複を構造的に防ぐ。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::bind_attr_tokens;
///
/// assert_eq!(
///     bind_attr_tokens(&[("aria-pressed", "liked"), ("disabled", "busy")]),
///     "aria-pressed:liked disabled:busy"
/// );
/// ```
pub fn bind_attr_tokens(bindings: &[(&'static str, &'static str)]) -> String {
    // 中間 `Vec<String>` + `join` を経由せず、容量見積もり付きの単一
    // `String` へ直接書き込む（束縛数 N に対する中間 String N 個 + Vec 1 個
    // のアロケーションを回避、イシュー #1326）。出力トークン形式・区切り
    // 文字（半角スペース）は不変。
    let mut out = String::with_capacity(estimated_tokens_len(bindings));
    push_tokens(&mut out, bindings, ':');
    out
}

/// `"<class>:<field>"` トークンを合成する（`data-bind-class` 属性値用）。
///
/// [`bind_attr_token`] と同じ区切り文字規約に従う。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::bind_class_token;
///
/// assert_eq!(bind_class_token("liked", "liked"), "liked:liked");
/// ```
pub fn bind_class_token(class: &'static str, field: &'static str) -> String {
    format!("{class}:{field}")
}

/// 複数の class 束縛を空白区切りで合成する（`data-bind-class` 属性値用）。
///
/// [`bind_attr_tokens`] と同じくマーカー属性重複を構造的に防ぐ。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::bind_class_tokens;
///
/// assert_eq!(
///     bind_class_tokens(&[("liked", "liked"), ("busy", "loading")]),
///     "liked:liked busy:loading"
/// );
/// ```
pub fn bind_class_tokens(bindings: &[(&'static str, &'static str)]) -> String {
    // bind_attr_tokens と同じ容量見積もり付き直接書き込みで中間アロケー
    // ションを避ける（イシュー #1326）。
    let mut out = String::with_capacity(estimated_tokens_len(bindings));
    push_tokens(&mut out, bindings, ':');
    out
}

/// `"<左辺><sep><右辺>"` トークンを空白区切りで `out` へ直接書き込む
/// ([`bind_attr_tokens`]/[`bind_class_tokens`] の共通実装)。
///
/// [`bind_attr_token`]/[`bind_class_token`] が使う `format!` と同じ
/// `"{left}{sep}{right}"` 形式・空白区切りを維持し、出力トークン列は
/// これらの単体呼び出しを `join(" ")` した場合と完全に同一になる。
fn push_tokens(out: &mut String, bindings: &[(&'static str, &'static str)], sep: char) {
    for (index, (left, right)) in bindings.iter().enumerate() {
        if index > 0 {
            out.push(' ');
        }
        out.push_str(left);
        out.push(sep);
        out.push_str(right);
    }
}

/// [`bind_attr_tokens`]/[`bind_class_tokens`] の出力サイズ見積もり
/// （容量事前確保用）。各トークンは `左辺 + 1（区切り文字）+ 右辺`、
/// トークン間は半角スペース 1 個。
fn estimated_tokens_len(bindings: &[(&'static str, &'static str)]) -> usize {
    let token_len: usize = bindings
        .iter()
        .map(|(left, right)| left.len().saturating_add(1).saturating_add(right.len()))
        .sum();
    let separators = bindings.len().saturating_sub(1);
    token_len.saturating_add(separators)
}

/// テキスト束縛付き要素を構築する。
///
/// `attrs` の末尾へ `data-bind-text="<field>"` を決定的な順序（呼び出し側
/// 属性の後）で付加し、子は `Node::Text(value)` の 1 つのみとする
/// （設計書 §3.1「要素の唯一のテキスト子ノード」という不変条件を、構築の
/// 時点で構造的に保証する）。属性値・テキスト値のエスケープは既存の
/// `render()`（`lib.rs`）へ全面委譲し、新しいエスケープ処理を持たない。
///
/// `field` は `&'static str` に固定する（設計書 §3.3 の設計原理）。
///
/// 未使用時（本関数を呼ばない既存の `el`/`div`/`text` 等によるノード構築）の
/// `render()` 出力には一切影響しない（設計書 §3.3 の凍結条件）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::{bind_text, render};
///
/// let node = bind_text("span", vec![("class", "count")], "counter", "0");
/// assert_eq!(
///     render(&node),
///     r#"<span class="count" data-bind-text="counter">0</span>"#
/// );
/// ```
pub fn bind_text(
    tag: &'static str,
    attrs: Vec<(&str, &str)>,
    field: &'static str,
    value: impl Into<String>,
) -> Node {
    // 呼び出し元 `attrs` に既存の `data-bind-text` マーカーが含まれる場合、
    // 除去せず末尾に追加すると `render()` が 2 つのマーカーを出力してしまい、
    // HTML パース時は先頭のマーカーのみが有効になって `field` が黙って
    // 無視される不整合が生じる。
    // 一意性を保証するため、まず既存エントリを除去してから新しい値を追加する。
    let mut attrs = attrs;
    attrs.retain(|(name, _)| *name != BIND_TEXT_ATTR);
    attrs.push((BIND_TEXT_ATTR, field));
    el(tag, attrs, vec![text(value)])
}

/// [`bind_text`] の writer 版。木を作らず `w` へ直接書く。出力は `render(&bind_text(..))` と
/// バイト単位で一致する（呼び出し側 `attrs` の `data-bind-text` は除かれ、末尾に 1 つだけ付く）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::{write_bind_text, HtmlWriter};
///
/// let mut w = HtmlWriter::new();
/// write_bind_text(&mut w, "span", &[("class", "count")], "counter", "0");
/// assert_eq!(
///     w.finish(),
///     r#"<span class="count" data-bind-text="counter">0</span>"#
/// );
/// ```
pub fn write_bind_text(
    w: &mut HtmlWriter,
    tag: &'static str,
    attrs: &[(&'static str, &str)],
    field: &'static str,
    value: &str,
) {
    w.element_ext(
        tag,
        attrs,
        Some(BIND_TEXT_ATTR),
        Some((BIND_TEXT_ATTR, field)),
        |w| w.text(value),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render;

    #[test]
    fn bind_attr_token_formats_single_binding() {
        assert_eq!(
            bind_attr_token("aria-pressed", "liked"),
            "aria-pressed:liked"
        );
    }

    #[test]
    fn bind_attr_tokens_joins_multiple_bindings_with_space() {
        assert_eq!(
            bind_attr_tokens(&[("aria-pressed", "liked"), ("disabled", "busy")]),
            "aria-pressed:liked disabled:busy"
        );
    }

    #[test]
    fn bind_class_token_formats_single_binding() {
        assert_eq!(bind_class_token("liked", "liked"), "liked:liked");
    }

    #[test]
    fn bind_class_tokens_joins_multiple_bindings_with_space() {
        assert_eq!(
            bind_class_tokens(&[("liked", "liked"), ("busy", "loading")]),
            "liked:liked busy:loading"
        );
    }

    #[test]
    fn bind_text_ssr_output_is_byte_exact() {
        let node = bind_text("span", vec![("class", "count")], "counter", "0");
        assert_eq!(
            render(&node),
            r#"<span class="count" data-bind-text="counter">0</span>"#
        );
    }

    #[test]
    fn bind_text_marker_attr_is_appended_after_caller_attrs() {
        // マーカー属性の出力位置（呼び出し側 attrs の後）を固定する回帰テスト。
        let node = bind_text("div", vec![("id", "x"), ("class", "y")], "field", "value");
        assert_eq!(
            render(&node),
            r#"<div id="x" class="y" data-bind-text="field">value</div>"#
        );
    }

    #[test]
    fn bind_text_render_is_deterministic() {
        let node = bind_text("span", vec![], "counter", "0");
        assert_eq!(render(&node), render(&node));
    }

    #[test]
    fn bind_text_marker_attr_passes_attr_name_whitelist() {
        // data-bind-text は既存 is_valid_attr_name（英数字・`-`・`_`・`:`）を
        // 素通しで通過する形式であることを固定する（設計書 §3.1）。
        let node = bind_text("span", vec![], "counter", "0");
        let html = render(&node);
        assert!(
            html.contains("data-bind-text=\"counter\""),
            "マーカー属性がホワイトリスト検証でスキップされた: {html}"
        );
    }

    #[test]
    fn bind_text_without_attrs_renders_marker_only() {
        let node = bind_text("span", vec![], "counter", "0");
        assert_eq!(render(&node), r#"<span data-bind-text="counter">0</span>"#);
    }

    #[test]
    fn bind_text_replaces_existing_bind_text_marker_in_attrs() {
        // `attrs` に既存の `data-bind-text` が含まれていても、`render()` が
        // 2 つのマーカーを出力して先頭のみ有効になる不整合を防ぐため、
        // 新しい `field` の値で一意に上書きされることを検証する。
        let node = bind_text(
            "span",
            vec![("data-bind-text", "old-field")],
            "new-field",
            "0",
        );
        assert_eq!(
            render(&node),
            r#"<span data-bind-text="new-field">0</span>"#
        );
    }
}
