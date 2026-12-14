//! `<template>` からの実体化と、束縛点への直接書き込み（wasm32 配線層）。
//!
//! HTML のパース入口は [`ParsedTemplate::new`] の 1 か所で、入力は core の
//! [`Template`]（コンパイル時定数）だけ。動的な値は [`BoundValue`] を受ける
//! [`TemplateInstance::set`] からのみ、テキストは `nodeValue`、属性は `setAttribute` で書く。
//! DOM は読み戻さない（前回値は Rust 側が持つ）。判定は `template_slot` を使う。
//! 実行時の文字列を HTML や静的部分として受ける経路は無い（根拠は crate doc「テンプレート経路の
//! 入力境界」の doctest と `tests/template_runtime_boundary.rs`）。

use crate::template_slot::{find_slot, is_rcdata_tag, needs_clear, needs_write};
use fandhe_frontend_core::{BindKind, Binding, BoundValue, Template};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Document, Element, HtmlTemplateElement, Node, Text};

fn err(msg: &str) -> JsValue {
    JsValue::from_str(msg)
}

/// 属性へ書けない値なら `true`（`on*`・危険な URL・不正な `srcset`）。
///
/// [`BoundValue`] の検証に加え、属性 sink の直前でも同じ判定を名前で行う二重の fail-closed。
/// 種別（`Attr`/`UrlAttr`）に依らず属性名で判定する。
fn is_attr_write_rejected(name: &str, value: &str) -> bool {
    fandhe_frontend_core::is_event_handler_attr(name)
        || (fandhe_frontend_core::is_url_attr(name) && !fandhe_frontend_core::is_safe_url(value))
        || (name.eq_ignore_ascii_case("srcset") && !fandhe_frontend_core::is_safe_srcset(value))
}

/// 1 回だけパースした雛形。`instantiate` で複製して使う。
pub struct ParsedTemplate {
    template: Template,
    root: Element,
}

impl ParsedTemplate {
    /// `template.html()` を `<template>` へ 1 回だけパースする。ルートが単一要素でなければ `Err`。
    ///
    /// 引数は `Template` だけで、実行時の `&str`/`String` を受ける経路は無い。
    pub fn new(document: &Document, template: Template) -> Result<Self, JsValue> {
        let el = document.create_element("template")?;
        let tpl: HtmlTemplateElement = el
            .dyn_into()
            .map_err(|_| err("template: not a template element"))?;
        tpl.set_inner_html(template.html());
        let content = tpl.content();
        let first = content
            .first_child()
            .ok_or_else(|| err("template: empty content"))?;
        if first.next_sibling().is_some() {
            return Err(err("template: multiple roots"));
        }
        let root = first
            .dyn_into::<Element>()
            .map_err(|_| err("template: root is not an element"))?;
        Ok(Self { template, root })
    }

    /// 元の雛形。
    pub fn template(&self) -> Template {
        self.template
    }

    /// 雛形を複製し、全束縛点を解決する。解決できなければ `Err`（fail-closed）。
    pub fn instantiate(&self) -> Result<TemplateInstance, JsValue> {
        let root = self
            .root
            .clone_node_with_deep(true)?
            .dyn_into::<Element>()
            .map_err(|_| err("template: clone is not an element"))?;
        let mut slots = Vec::with_capacity(self.template.bindings().len());
        for b in self.template.bindings() {
            slots.push(Slot {
                target: resolve(&root, b)?,
                prev: None,
            });
        }
        Ok(TemplateInstance {
            template: self.template,
            root,
            slots,
        })
    }

    /// 描画済みの SSR の `root` を部分木全体の等価（`isEqualNode`）で検証して採用する。
    /// - 前提: `values[i]` は `bindings()[i]` の値（`None` は属性なし・テキスト空）
    /// - 戻り値: 完全一致なら前回値を `values` で初期化した `Ok(Some)`、不一致は `Ok(None)`（呼び出し側が作り直す）
    /// - エラー: 個数の不一致・別の束縛の値
    /// - 副作用: `root` へは core のハイドレーション契約の 2 種の補正（空コメント→空 Text、
    ///   `textarea`/`title` への空 Text 追加）だけを行い、表示は変わらない
    pub fn adopt(
        &self,
        root: &Element,
        values: &[Option<BoundValue<'_, '_>>],
    ) -> Result<Option<TemplateInstance>, JsValue> {
        let bindings = self.template.bindings();
        if values.len() != bindings.len() {
            return Err(err("template: value count mismatch"));
        }
        let mut expected = self.instantiate()?;
        for (b, v) in bindings.iter().zip(values) {
            match v {
                Some(v) if v.binding() == b => {
                    expected.set(*v)?;
                }
                Some(_) => return Err(err("template: value does not belong to its binding")),
                None => match b.kind() {
                    BindKind::Text => {
                        if let Some(empty) = b.checked("") {
                            expected.set(empty)?;
                        }
                    }
                    _ => expected.clear(b)?,
                },
            }
        }
        let document = root
            .owner_document()
            .ok_or_else(|| err("template: no owner document"))?;
        for b in bindings {
            if b.kind() == BindKind::Text && !normalize_empty_text(&document, root, b)? {
                return Ok(None);
            }
        }
        if !root.is_equal_node(Some(expected.root())) {
            return Ok(None);
        }
        let mut slots = Vec::with_capacity(bindings.len());
        for (b, v) in bindings.iter().zip(values) {
            let prev = match (v, b.kind()) {
                (Some(v), _) => Some(v.as_str().to_owned()),
                (None, BindKind::Text) => Some(String::new()),
                (None, _) => None,
            };
            slots.push(Slot {
                target: resolve(root, b)?,
                prev,
            });
        }
        Ok(Some(TemplateInstance {
            template: self.template,
            root: root.clone(),
            slots,
        }))
    }
}

/// テキスト束縛の位置にある空コメントを空の Text へ置き換える（`textarea`/`title` では Text が
/// 無ければ足す）。位置まで辿れなければ `false`（採用できない）。
fn normalize_empty_text(
    document: &Document,
    root: &Element,
    binding: &Binding,
) -> Result<bool, JsValue> {
    let path = binding.path();
    let Some((&last, parents)) = path.split_last() else {
        return Ok(false);
    };
    let mut parent: Node = root.clone().into();
    for &idx in parents {
        let mut child = parent.first_child();
        for _ in 0..idx {
            child = child.and_then(|c| c.next_sibling());
        }
        match child {
            Some(c) => parent = c,
            None => return Ok(false),
        }
    }
    let mut child = parent.first_child();
    for _ in 0..last {
        child = child.and_then(|c| c.next_sibling());
    }
    match child {
        Some(c) => {
            if c.node_type() == Node::COMMENT_NODE && c.node_value().as_deref() == Some("") {
                parent.replace_child(&document.create_text_node(""), &c)?;
            }
        }
        None => {
            let rcdata = parent
                .dyn_ref::<Element>()
                .is_some_and(|e| is_rcdata_tag(&e.tag_name()));
            if rcdata && last == 0 {
                parent.append_child(&document.create_text_node(""))?;
            }
        }
    }
    Ok(true)
}

enum SlotTarget {
    Text(Text),
    Element(Element),
}

struct Slot {
    target: SlotTarget,
    prev: Option<String>,
}

fn resolve(root: &Element, binding: &Binding) -> Result<SlotTarget, JsValue> {
    let mut node: Node = root.clone().into();
    for &idx in binding.path() {
        let mut child = node.first_child();
        for _ in 0..idx {
            child = child.and_then(|c| c.next_sibling());
        }
        node = child.ok_or_else(|| err("template: binding path out of range"))?;
    }
    match binding.kind() {
        BindKind::Text => {
            if node.node_type() != Node::TEXT_NODE {
                return Err(err("template: binding is not a text node"));
            }
            node.dyn_into::<Text>()
                .map(SlotTarget::Text)
                .map_err(|_| err("template: binding is not a text node"))
        }
        BindKind::Attr(_) | BindKind::UrlAttr(_) => node
            .dyn_into::<Element>()
            .map(SlotTarget::Element)
            .map_err(|_| err("template: binding is not an element")),
    }
}

/// 複製済みの 1 件。挿入・移動は呼び出し側が行う。
pub struct TemplateInstance {
    template: Template,
    root: Element,
    slots: Vec<Slot>,
}

impl TemplateInstance {
    /// 複製したルート要素。
    pub fn root(&self) -> &Element {
        &self.root
    }

    /// 束縛点（文書順）。
    pub fn bindings(&self) -> &'static [Binding] {
        self.template.bindings()
    }

    /// `parsed` と同じテンプレート（静的 HTML と束縛点が一致）から作った行なら `true`。
    pub(crate) fn is_from(&self, parsed: &ParsedTemplate) -> bool {
        self.template.html() == parsed.template.html()
            && self.template.bindings() == parsed.template.bindings()
    }

    /// 検証済みの値を束縛点へ書く。書いたら `true`、同値スキップなら `false`。
    ///
    /// 対応する束縛点が無ければ `Err` で DOM は変えない。URL 属性は同値でも毎回書く。
    /// 属性 sink の直前の再検証に落ちた値は書かず、その属性を外して `Err` を返す。
    ///
    /// 引数は検証済みの `BoundValue` だけで、未検証の `&str` を書く経路は無い。
    pub fn set(&mut self, value: BoundValue<'_, '_>) -> Result<bool, JsValue> {
        let binding = value.binding();
        let idx = find_slot(self.template.bindings(), binding)
            .ok_or_else(|| err("template: unknown binding"))?;
        let slot = self
            .slots
            .get_mut(idx)
            .ok_or_else(|| err("template: unknown binding"))?;
        let next = value.as_str();
        if !needs_write(binding.kind(), slot.prev.as_deref(), next) {
            return Ok(false);
        }
        match (&slot.target, binding.kind()) {
            (SlotTarget::Text(t), BindKind::Text) => t.set_node_value(Some(next)),
            (SlotTarget::Element(e), BindKind::Attr(name) | BindKind::UrlAttr(name)) => {
                if is_attr_write_rejected(name, next) {
                    e.remove_attribute(name)?;
                    slot.prev = None;
                    return Err(err("template: attribute value rejected"));
                }
                e.set_attribute(name, next)?
            }
            _ => return Err(err("template: binding kind mismatch")),
        }
        let prev = slot.prev.get_or_insert_with(String::new);
        prev.clear();
        prev.push_str(next);
        Ok(true)
    }

    /// 束縛点の値を取り除く（属性は外し、テキストは空にする）。検証不合格の URL を残さないために使う。
    ///
    /// 既に取り除いた状態なら DOM を呼ばない。URL 属性は外部の書き換えを正すため毎回外す。
    pub fn clear(&mut self, binding: &Binding) -> Result<(), JsValue> {
        let idx = find_slot(self.template.bindings(), binding)
            .ok_or_else(|| err("template: unknown binding"))?;
        let slot = self
            .slots
            .get_mut(idx)
            .ok_or_else(|| err("template: unknown binding"))?;
        if !needs_clear(binding.kind(), slot.prev.as_deref()) {
            return Ok(());
        }
        match (&slot.target, binding.kind()) {
            (SlotTarget::Text(t), BindKind::Text) => {
                t.set_node_value(Some(""));
                slot.prev = Some(String::new());
            }
            (SlotTarget::Element(e), BindKind::Attr(name) | BindKind::UrlAttr(name)) => {
                e.remove_attribute(name)?;
                slot.prev = None;
            }
            _ => return Err(err("template: binding kind mismatch")),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::is_attr_write_rejected;
    use wasm_bindgen_test::*;

    #[wasm_bindgen_test]
    fn attr_guard_rejects_event_handler_attrs() {
        for name in ["onclick", "ONERROR", "onLoad"] {
            assert!(is_attr_write_rejected(name, "alert(1)"), "{name}");
            assert!(is_attr_write_rejected(name, ""), "{name}");
        }
    }

    #[wasm_bindgen_test]
    fn attr_guard_rejects_unsafe_url_attrs() {
        for (name, v) in [
            ("href", "javascript:alert(1)"),
            ("HREF", " JavaScript:alert(1)"),
            ("src", "data:text/html,<script>alert(1)</script>"),
            ("action", "vbscript:msgbox(1)"),
            ("srcset", "/a.png 1x, javascript:alert(1) 2x"),
        ] {
            assert!(is_attr_write_rejected(name, v), "{name}={v}");
        }
    }

    #[wasm_bindgen_test]
    fn attr_guard_allows_safe_values() {
        for (name, v) in [
            ("href", "/ok"),
            ("href", "https://example.com/"),
            ("srcset", "/a.png 1x, /b.png 2x"),
            ("class", "javascript:alert(1)"),
            ("title", "<script>"),
        ] {
            assert!(!is_attr_write_rejected(name, v), "{name}={v}");
        }
    }
}
