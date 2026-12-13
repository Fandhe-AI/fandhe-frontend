//! 行雛形（コンパイル時定数）と、複製ごとの束縛点解決。
//!
//! `innerHTML` へ渡すのは `ROW_TEMPLATE` だけで、実行時の文字列連結で HTML を組み立てない。
//! 動的な値は束縛点の `nodeValue` と固定リテラルの属性値でのみ書く。

use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Document, Element, HtmlTemplateElement, Node};

/// 1 行の雛形。タグ間に空白を置かず、各 `td` に束縛先の空白テキストを 1 つ持つ。
pub const ROW_TEMPLATE: &str = "<tr><td> </td><td> </td></tr>";

/// ルート（`tr`）からの子インデックス列。空は `tr` 自身（class 属性の束縛点）。
pub const PATH_CLASS: &[usize] = &[];
/// 1 列目 `td` の id テキストノード。
pub const PATH_ID_TEXT: &[usize] = &[0, 0];
/// 2 列目 `td` の label テキストノード。
pub const PATH_LABEL_TEXT: &[usize] = &[1, 0];

/// 複製元。パースは `new` の 1 回だけ。
pub struct RowTemplate {
    root: Element,
}

/// 複製 1 件の束縛点。
pub struct Bindings {
    /// class 属性の束縛先（`tr`）。
    pub tr: Element,
    /// id 表示のテキストノード（`nodeValue` で書く）。
    pub id_text: Node,
    /// label 表示のテキストノード（`nodeValue` で書く）。
    pub label_text: Node,
}

fn err(msg: &str) -> JsValue {
    JsValue::from_str(msg)
}

fn resolve(root: &Node, path: &[usize]) -> Result<Node, JsValue> {
    let mut cur = root.clone();
    for &index in path {
        let mut child = cur
            .first_child()
            .ok_or_else(|| err("template: binding path is out of range"))?;
        for _ in 0..index {
            child = child
                .next_sibling()
                .ok_or_else(|| err("template: binding path is out of range"))?;
        }
        cur = child;
    }
    Ok(cur)
}

impl RowTemplate {
    /// `<template>` に `ROW_TEMPLATE` を 1 回だけパースして複製元を作る。
    pub fn new(document: &Document) -> Result<Self, JsValue> {
        let template = document
            .create_element("template")?
            .unchecked_into::<HtmlTemplateElement>();
        template.set_inner_html(ROW_TEMPLATE);
        let root = template
            .content()
            .first_element_child()
            .ok_or_else(|| err("template: row root is missing"))?;
        Ok(Self { root })
    }

    /// 雛形を複製し、束縛点を 1 回だけ解決する。
    pub fn instantiate(&self) -> Result<Bindings, JsValue> {
        let clone = self.root.clone_node_with_deep(true)?;
        Ok(Bindings {
            tr: resolve(&clone, PATH_CLASS)?.unchecked_into::<Element>(),
            id_text: resolve(&clone, PATH_ID_TEXT)?,
            label_text: resolve(&clone, PATH_LABEL_TEXT)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_template_is_a_constant_without_slots() {
        assert!(!ROW_TEMPLATE.contains('{') && !ROW_TEMPLATE.contains('&'));
        assert!(ROW_TEMPLATE.starts_with("<tr>") && ROW_TEMPLATE.ends_with("</tr>"));
        assert_eq!(ROW_TEMPLATE.matches("<td> </td>").count(), 2);
    }
}
