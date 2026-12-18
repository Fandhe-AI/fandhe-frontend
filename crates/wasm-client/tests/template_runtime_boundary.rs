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

/// `f` に当たる行を、`{` か `;` で終わる行まで後続行と空白 1 つで結合して返す（複数行の宣言も署名全体を照合する）。
fn decls_where(name: &str, f: impl Fn(&str) -> bool) -> Vec<String> {
    let lines = prod(name);
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if f(&lines[i]) {
            let mut decl = lines[i].clone();
            while !(decl.ends_with('{') || decl.ends_with(';')) && i + 1 < lines.len() {
                i += 1;
                decl.push(' ');
                decl.push_str(&lines[i]);
            }
            out.push(decl);
        }
        i += 1;
    }
    out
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
fn public_surface_is_exactly_the_reviewed_set() {
    // `pub`（`pub async fn`・`pub unsafe fn`・`pub extern`・`pub(crate)` 等を含む）と
    // trait impl（`impl From<&str> for ..` 等）を含む全 `impl` 行を拾う。
    let got = decls_where("template_dom.rs", |l| {
        l.starts_with("pub ")
            || l.starts_with("pub(")
            || l.starts_with("impl ")
            || l.starts_with("impl<")
            || l.starts_with("unsafe impl")
    });
    assert_eq!(
        got,
        vec![
            "pub struct ParsedTemplate {",
            "impl ParsedTemplate {",
            "pub fn new(document: &Document, template: Template) -> Result<Self, JsValue> {",
            "pub fn template(&self) -> Template {",
            "pub fn instantiate(&self) -> Result<TemplateInstance, JsValue> {",
            "pub fn adopt( &self, root: &Element, values: &[Option<BoundValue<'_, '_>>], ) -> Result<Option<TemplateInstance>, JsValue> {",
            "pub fn adopt_nested<'b, 'v, K, R>( &self, root: &Element, values: &[Option<BoundValue<'_, '_>>], child: &ParsedTemplate, keys: &[K], rows: &[R], ) -> Result<Option<TemplateInstance>, JsValue> where K: AsRef<str>, R: AsRef<[Option<BoundValue<'b, 'v>>]>, {",
            "pub(crate) fn same_as(&self, other: &ParsedTemplate) -> bool {",
            // crate 内 trait の実装。前回値の範囲を返すだけで実行時の文字列を受けない。
            "impl SpanSlot for Slot {",
            "pub struct TemplateInstance {",
            "impl TemplateInstance {",
            "pub fn root(&self) -> &Element {",
            "pub fn rows_slot(&self) -> Option<&Element> {",
            "pub fn child_list(&self) -> Option<&TemplateList> {",
            "pub fn update_children<K, F>( &mut self, document: &Document, child: &ParsedTemplate, keys: &[K], fill: F, ) -> Result<(), TemplateListError> where K: AsRef<str>, F: FnMut(usize, &mut TemplateInstance) -> Result<(), JsValue>, {",
            "pub fn bindings(&self) -> &'static [Binding] {",
            "pub(crate) fn reserve_prev(&mut self, additional: usize) {",
            "pub(crate) fn prev_len(&self) -> usize {",
            "pub(crate) fn is_from(&self, parsed: &ParsedTemplate) -> bool {",
            "pub fn set(&mut self, value: BoundValue<'_, '_>) -> Result<bool, JsValue> {",
            "pub fn set_at(&mut self, index: usize, value: BoundValue<'_, '_>) -> Result<bool, JsValue> {",
            "pub fn clear(&mut self, binding: &Binding) -> Result<(), JsValue> {",
        ],
        "public surface changed: no public item or impl may accept a runtime string"
    );
}

#[test]
fn the_only_html_parse_entry_is_the_template_html_line() {
    // 名前に `html` を含まない HTML 解釈 sink（`Range::create_contextual_fragment`・
    // `Document::write*`/`writeln*`・`DomParser::parse_from_string`）も拾う。
    let got = lines_where("template_dom.rs", |l| {
        l.to_ascii_lowercase().contains("html")
            || l.contains("contextual_fragment")
            || l.contains(".write")
            || l.contains("writeln")
            || l.contains("parse_from_string")
    });
    assert_eq!(
        got,
        vec![
            // Text 型を使わなくなっただけで html sink の集合は不変。
            "use web_sys::{Document, Element, HtmlInputElement as InputField, HtmlTemplateElement, Node};",
            "let tpl: HtmlTemplateElement = el",
            "tpl.set_inner_html(template.html());",
            // 行のテンプレート一致の判定（読み取りの比較のみ）。
            "self.template.html() == other.template.html()",
            "self.template.html() == parsed.template.html()",
        ],
        "html sink set changed (set_outer_html / insert_adjacent_html / create_contextual_fragment / document.write / parse_from_string / raw_html must not appear)"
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
            "e.set_attribute(name, next)?;",
            "t.set_node_value(Some(\"\"));",
            // `input` の `value` 属性束縛だけ live value へ反映する（検証済みの値のみ）。
            "input.set_value(value.unwrap_or(\"\"));",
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
