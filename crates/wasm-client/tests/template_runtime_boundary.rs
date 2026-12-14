//! テンプレート経路の公開面と sink を固定する契約テスト（REQ-1、イシュー #4376）。
//!
//! 走査による推定ではなく、レビュー済みの行リストとの完全一致で固定する。
//! 差分が出たら、入力境界（実行時の文字列を受けないこと）を再確認してから期待値を更新する。

use std::path::PathBuf;

fn prod(name: &str) -> Vec<String> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join(name);
    let src = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    let lines: Vec<String> = src
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty() && !l.starts_with("//"))
        .collect();
    let end = lines
        .windows(2)
        .position(|w| w[0] == "#[cfg(test)]" && w[1] == "mod tests {")
        .unwrap_or(lines.len());
    lines[..end].to_vec()
}

fn lines_where(name: &str, f: impl Fn(&str) -> bool) -> Vec<String> {
    prod(name).into_iter().filter(|l| f(l)).collect()
}

#[test]
fn prod_scans_up_to_the_last_production_item() {
    let got = prod("template_dom.rs");
    assert!(got
        .iter()
        .any(|l| l == "pub fn clear(&mut self, binding: &Binding) -> Result<(), JsValue> {"));
    assert!(!got.iter().any(|l| l == "mod tests {"));
}

#[test]
fn public_fns_are_exactly_the_reviewed_set() {
    let got = lines_where("template_dom.rs", |l| {
        l.starts_with("pub fn ") || l.starts_with("pub const fn ")
    });
    assert_eq!(
        got,
        vec![
            "pub fn new(document: &Document, template: Template) -> Result<Self, JsValue> {",
            "pub fn template(&self) -> Template {",
            "pub fn instantiate(&self) -> Result<TemplateInstance, JsValue> {",
            "pub fn root(&self) -> &Element {",
            "pub fn bindings(&self) -> &'static [Binding] {",
            "pub fn set(&mut self, value: BoundValue<'_, '_>) -> Result<bool, JsValue> {",
            "pub fn clear(&mut self, binding: &Binding) -> Result<(), JsValue> {",
        ],
        "public surface changed: no public fn may accept a runtime string"
    );
}

#[test]
fn the_only_html_parse_entry_is_the_template_html_line() {
    let got = lines_where("template_dom.rs", |l| {
        l.to_ascii_lowercase().contains("html")
    });
    assert_eq!(
        got,
        vec![
            "use web_sys::{Document, Element, HtmlTemplateElement, Node, Text};",
            "let tpl: HtmlTemplateElement = el",
            "tpl.set_inner_html(template.html());",
        ],
        "html sink set changed (set_outer_html / insert_adjacent_html / raw_html must not appear)"
    );
}

#[test]
fn write_sinks_are_exactly_the_reviewed_set() {
    // web-sys の setter 全般（`.set_`）・`Reflect::set` 等・名前空間つき属性（`_ns(`）を拾う。
    let got = lines_where("template_dom.rs", |l| {
        l.contains(".set_") || l.contains("Reflect::") || l.contains("_ns(")
    });
    assert_eq!(
        got,
        vec![
            "tpl.set_inner_html(template.html());",
            "(SlotTarget::Text(t), BindKind::Text) => t.set_node_value(Some(next)),",
            "e.set_attribute(name, next)?",
            "(SlotTarget::Text(t), BindKind::Text) => t.set_node_value(Some(\"\")),",
        ],
        "write sink set changed"
    );
}

#[test]
fn crate_reexports_only_the_two_template_types() {
    let got = lines_where("lib.rs", |l| l.starts_with("pub use template_dom::"));
    assert_eq!(
        got,
        vec!["pub use template_dom::{ParsedTemplate, TemplateInstance};"]
    );
}
