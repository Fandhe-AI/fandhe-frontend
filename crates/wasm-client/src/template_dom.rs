//! `<template>` からの実体化と、束縛点への直接書き込み（wasm32 配線層）。
//!
//! HTML のパース入口は [`ParsedTemplate::new`] の 1 か所で、入力は core の
//! [`Template`]（コンパイル時定数）だけ。動的な値は [`BoundValue`] を受ける
//! [`TemplateInstance::set`] からのみ、テキストは `nodeValue`、属性は `setAttribute` で書く。
//! DOM は読み戻さない（前回値は Rust 側が持つ）。判定は `template_slot` を使う。

use crate::template_slot::{find_slot, needs_write};
use fandhe_frontend_core::{BindKind, Binding, BoundValue, Template};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Document, Element, HtmlTemplateElement, Node, Text};

fn err(msg: &str) -> JsValue {
    JsValue::from_str(msg)
}

/// 1 回だけパースした雛形。`instantiate` で複製して使う。
pub struct ParsedTemplate {
    template: Template,
    root: Element,
}

impl ParsedTemplate {
    /// `template.html()` を `<template>` へ 1 回だけパースする。ルートが単一要素でなければ `Err`。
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

    /// 検証済みの値を束縛点へ書く。書いたら `true`、同値スキップなら `false`。
    ///
    /// 対応する束縛点が無ければ `Err` で DOM は変えない。URL 属性は同値でも毎回書く。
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
    pub fn clear(&mut self, binding: &Binding) -> Result<(), JsValue> {
        let idx = find_slot(self.template.bindings(), binding)
            .ok_or_else(|| err("template: unknown binding"))?;
        let slot = self
            .slots
            .get_mut(idx)
            .ok_or_else(|| err("template: unknown binding"))?;
        match (&slot.target, binding.kind()) {
            (SlotTarget::Text(t), BindKind::Text) => t.set_node_value(Some("")),
            (SlotTarget::Element(e), BindKind::Attr(name) | BindKind::UrlAttr(name)) => {
                e.remove_attribute(name)?
            }
            _ => return Err(err("template: binding kind mismatch")),
        }
        slot.prev = None;
        Ok(())
    }
}
