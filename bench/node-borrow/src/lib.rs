//! Node の属性・テキストを借用化した場合の木構築時間・割り当て数を測るプロトタイプ（イシュー #4235）。
//!
//! 製品の既定エスケープ（REQ-1）と `fandhe-frontend-core` は変えない。本 crate は
//! `publish = false` の計測専用で、製品コードから到達できない。
//!
//! [`GNode`] は core の `Node` と同じ形で、文字列型だけを `S` に抜いたもの。
//! `String` を持つ版（[`OwnedNode`]、忠実性の対照）と `Cow` を持つ版
//! （[`ProtoNode`]、属性名・値・テキストを借用できる）を同じ描画・構築コードで測る。
//! 描画は core の非公開 `render_into` を origin/main ecff7be5 時点で写したもの。
//! エスケープ・URL 検証は core の公開関数をそのまま呼び、独自経路を作らない。
//! 非エスケープの出力点は `RawHtml` の腕だけである。
#![forbid(unsafe_code)]

pub mod verify;
pub mod workload;

use fandhe_frontend_core::keyed::{MAX_KEYED_LIST_ITEMS, MAX_KEYED_LIST_KEY_BYTES};
use fandhe_frontend_core::{
    escape_html_into, is_event_handler_attr, is_safe_srcset, is_safe_url, is_url_attr,
};
use std::borrow::Cow;
use std::collections::HashSet;

/// core の `Node` と同形。文字列の持ち方だけが `S` で変わる。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GNode<S> {
    Element {
        tag: &'static str,
        attrs: Vec<(S, S)>,
        children: Vec<GNode<S>>,
    },
    Text(S),
    RawHtml(S),
}

/// 所有版（core と同じ持ち方の写し）。
pub type OwnedNode = GNode<String>;
/// 借用版（`'a` は呼び出し側データの寿命。`'static` なら静的リテラルだけ借用する）。
pub type ProtoNode<'a> = GNode<Cow<'a, str>>;

/// 静的リテラルから文字列型を作る。`String` は複製、`Cow` は借用になる。
pub trait FromStatic {
    fn from_static(s: &'static str) -> Self;
}
impl FromStatic for String {
    fn from_static(s: &'static str) -> Self {
        s.to_string()
    }
}
impl FromStatic for Cow<'_, str> {
    fn from_static(s: &'static str) -> Self {
        Cow::Borrowed(s)
    }
}

/// 所有版の要素。core の `el` と同じく `&str` を複製する。
pub fn el_owned(
    tag: &'static str,
    attrs: Vec<(&str, &str)>,
    children: Vec<OwnedNode>,
) -> OwnedNode {
    GNode::Element {
        tag,
        attrs: attrs
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        children,
    }
}

/// 借用版の要素。属性は呼び出し側が `Cow` で渡す（静的リテラルは `Borrowed`）。
pub fn el_cow<'a>(
    tag: &'static str,
    attrs: Vec<(Cow<'a, str>, Cow<'a, str>)>,
    children: Vec<ProtoNode<'a>>,
) -> ProtoNode<'a> {
    GNode::Element {
        tag,
        attrs,
        children,
    }
}

/// 所有版のテキスト。
pub fn text_owned(s: impl Into<String>) -> OwnedNode {
    GNode::Text(s.into())
}

/// 借用版のテキスト。`&str` は借用、`String` は所有のまま受ける。
pub fn text_cow<'a>(s: impl Into<Cow<'a, str>>) -> ProtoNode<'a> {
    GNode::Text(s.into())
}

fn is_valid_attr_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ':')
}

fn is_valid_tag_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '-')
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TagClass {
    Invalid,
    Void,
    Normal,
}

fn classify_tag(tag: &str) -> TagClass {
    match tag {
        "area" | "base" | "br" | "col" | "embed" | "hr" | "img" | "input" | "link" | "meta"
        | "source" | "track" | "wbr" => TagClass::Void,
        _ if is_valid_tag_name(tag) => TagClass::Normal,
        _ => TagClass::Invalid,
    }
}

fn estimated_html_len<S: AsRef<str>>(node: &GNode<S>) -> usize {
    match node {
        GNode::Text(s) | GNode::RawHtml(s) => s.as_ref().len(),
        GNode::Element {
            tag,
            attrs,
            children,
        } => {
            let mut len = tag.len().saturating_mul(2).saturating_add(5);
            for (k, v) in attrs {
                len = len
                    .saturating_add(k.as_ref().len())
                    .saturating_add(v.as_ref().len())
                    .saturating_add(4);
            }
            for child in children {
                len = len.saturating_add(estimated_html_len(child));
            }
            len
        }
    }
}

/// core の `render` と同じ骨格の描画。
pub fn render_g<S: AsRef<str>>(node: &GNode<S>) -> String {
    let mut out = String::with_capacity(estimated_html_len(node));
    render_into(node, &mut out);
    out
}

fn render_into<S: AsRef<str>>(node: &GNode<S>, out: &mut String) {
    match node {
        GNode::Text(s) => escape_html_into(s.as_ref(), out),
        // 唯一の非エスケープ出力点（core と同じオプトイン境界）。
        GNode::RawHtml(s) => out.push_str(s.as_ref()),
        GNode::Element {
            tag,
            attrs,
            children,
        } => {
            let class = classify_tag(tag);
            if class == TagClass::Invalid {
                return;
            }
            out.push('<');
            out.push_str(tag);
            for (k, v) in attrs {
                let (k, v) = (k.as_ref(), v.as_ref());
                if !is_valid_attr_name(k) || is_event_handler_attr(k) {
                    continue;
                }
                if is_url_attr(k) {
                    if !is_safe_url(v) {
                        continue;
                    }
                } else if k.eq_ignore_ascii_case("srcset") && !is_safe_srcset(v) {
                    continue;
                }
                out.push(' ');
                out.push_str(k);
                out.push_str("=\"");
                escape_html_into(v, out);
                out.push('"');
            }
            out.push('>');
            if class == TagClass::Void {
                return;
            }
            for child in children {
                render_into(child, out);
            }
            out.push_str("</");
            out.push_str(tag);
            out.push('>');
        }
    }
}

/// 計測時点の core の一覧マーカー（core からは #4517 で削除。計測の再現のために値を写して持つ）。
pub const BIND_LIST_ATTR: &str = "data-bind-list";
/// 計測時点の core の行キー属性（同上）。
pub const KEY_ATTR: &str = "data-key";

/// keyed_list の写しの失敗種別（検証の意味は core の `KeyedListError` に対応）。
#[derive(Debug, PartialEq, Eq)]
pub enum KeyedErr {
    TooManyItems,
    KeyBytesExceeded,
    ReservedAttr,
    EmptyKey(usize),
    DuplicateKey(usize),
    NonElementItem(usize),
}

fn reserved<S: AsRef<str>>(attrs: &[(S, S)]) -> bool {
    attrs.iter().any(|(k, _)| {
        k.as_ref().eq_ignore_ascii_case(BIND_LIST_ATTR) || k.as_ref().eq_ignore_ascii_case(KEY_ATTR)
    })
}

/// core の `keyed::keyed_list` の写し。検証順序・上限・出力は同じで、
/// 重複検出だけ core 非公開の `FxStrMap` の代わりに std の `HashSet` を使う。
/// `FromStatic` が `String` では複製、`Cow` では借用になる点だけが差になる。
pub fn keyed_list_g<S: AsRef<str> + FromStatic>(
    tag: &'static str,
    attrs: Vec<(S, S)>,
    field: S,
    items: Vec<(S, GNode<S>)>,
) -> Result<GNode<S>, KeyedErr> {
    if reserved(&attrs) {
        return Err(KeyedErr::ReservedAttr);
    }
    let total: usize = items.iter().map(|(k, _)| k.as_ref().len()).sum();
    if items.len() > MAX_KEYED_LIST_ITEMS {
        return Err(KeyedErr::TooManyItems);
    }
    if total > MAX_KEYED_LIST_KEY_BYTES {
        return Err(KeyedErr::KeyBytesExceeded);
    }
    let mut seen: HashSet<&str> = HashSet::with_capacity(items.len());
    for (index, (key, item)) in items.iter().enumerate() {
        if key.as_ref().is_empty() {
            return Err(KeyedErr::EmptyKey(index));
        }
        if !seen.insert(key.as_ref()) {
            return Err(KeyedErr::DuplicateKey(index));
        }
        let GNode::Element {
            attrs: item_attrs, ..
        } = item
        else {
            return Err(KeyedErr::NonElementItem(index));
        };
        if reserved(item_attrs) {
            return Err(KeyedErr::ReservedAttr);
        }
    }
    drop(seen);
    let mut children = Vec::with_capacity(items.len());
    for (index, (key, item)) in items.into_iter().enumerate() {
        let GNode::Element {
            tag: item_tag,
            attrs: mut item_attrs,
            children: item_children,
        } = item
        else {
            return Err(KeyedErr::NonElementItem(index));
        };
        item_attrs.push((S::from_static(KEY_ATTR), key));
        children.push(GNode::Element {
            tag: item_tag,
            attrs: item_attrs,
            children: item_children,
        });
    }
    let mut parent_attrs = attrs;
    parent_attrs.push((S::from_static(BIND_LIST_ATTR), field));
    Ok(GNode::Element {
        tag,
        attrs: parent_attrs,
        children,
    })
}
