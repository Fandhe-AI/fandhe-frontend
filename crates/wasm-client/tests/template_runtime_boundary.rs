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
            // 一括作成用の crate 内の口。値は `BoundValue` から記録した `RowRec` だけで、文字列を受けない。
            "pub(crate) fn batch_plan(&self) -> Option<Vec<u32>> {",
            "pub(crate) fn proto(&self) -> &Element {",
            "pub(crate) fn batch_instances( &self, nodes: Vec<Node>, recs: impl ExactSizeIterator<Item = RowRec>, out: &mut Vec<TemplateInstance>, ) -> Result<(), JsValue> {",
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
fn crate_reexports_are_exactly_the_reviewed_set() {
    assert_eq!(
        decls_where("lib.rs", |l| l.starts_with("pub use")
            || l.starts_with("pub mod")
            || l.starts_with("pub extern")),
        vec![
            "pub use bound_value::BoundValue;",
            "pub use key_list::{Iter as KeyListIter, KeyList};",
            // `wasm-full` だけが使う。値は `BoundValue` でしか渡せない。
            "pub use row_batch::RowRecord;",
            "pub use template_dom::{ParsedTemplate, TemplateInstance};",
            "pub use template_list::{TemplateList, TemplateListError};",
            "pub use dom_build::build_dom_node;",
            "pub use subtree::replace_subtree;",
            "pub use timer::{clear_timeout_once, set_timeout_once};",
            "pub use hydrate_dom::wire_hydrate_targets;",
            "pub use wiring::{hydrate, mount_csr};",
        ]
    );
}

/// `l` が公開面（`pub`・`pub(..)`・`impl`）の行なら `true`。
fn is_surface(l: &str) -> bool {
    l.starts_with("pub ")
        || l.starts_with("pub(")
        || l.starts_with("impl ")
        || l.starts_with("impl<")
        || l.starts_with("unsafe impl")
}

#[test]
fn row_batch_surface_is_exactly_the_reviewed_set() {
    assert_eq!(
        decls_where("row_batch.rs", is_surface),
        vec![
            "pub struct RowRecord<'a>(&'a mut RowRec);",
            "impl RowRecord<'_> {",
            "pub fn bindings(&self) -> &'static [Binding] {",
            "pub fn set_at(&mut self, index: usize, value: BoundValue<'_, '_>) -> Result<bool, JsValue> {",
            "pub fn clear(&mut self, binding: &Binding) -> Result<(), JsValue> {",
            "pub(crate) fn build_run( template: &ParsedTemplate, plan: &[u32], run: Range<usize>, fragment: &DocumentFragment, record: &mut dyn FnMut(usize, &mut RowRecord<'_>) -> Result<(), JsValue>, ) -> Result<Vec<TemplateInstance>, JsValue> {",
        ],
        "row batch surface changed: no item may accept a runtime string"
    );
    assert_eq!(
        decls_where("row_record.rs", is_surface),
        vec![
            "pub(crate) const UNSET: u32 = u32::MAX;",
            "pub(crate) enum RecordError {",
            "impl RecordError {",
            "pub(crate) fn message(&self) -> &'static str {",
            "pub(crate) struct RowRec {",
            "impl RowRec {",
            "pub(crate) fn new(bindings: &'static [Binding]) -> Self {",
            "pub(crate) fn bindings(&self) -> &'static [Binding] {",
            "pub(crate) fn into_prev(self) -> (String, Vec<Option<Span>>) {",
            "pub(crate) fn set_at( &mut self, index: usize, value: BoundValue<'_, '_>, ) -> Result<bool, RecordError> {",
            "pub(crate) fn clear(&mut self, binding: &Binding) -> Result<(), RecordError> {",
            "pub(crate) fn chunk_len(recs: &[RowRec], limit: usize) -> usize {",
            "pub(crate) fn encode(recs: &[RowRec]) -> Result<(String, Vec<u32>), RecordError> {",
        ],
        "row record surface changed: values must come from BoundValue only"
    );
}

#[test]
fn row_batch_write_sinks_are_exactly_the_reviewed_set() {
    let sink = |l: &str| {
        let lower = l.to_ascii_lowercase();
        l.contains(".set_")
            || l.contains("Reflect::")
            || l.contains("_ns(")
            || l.contains("js_sys")
            || lower.contains("html")
            || lower.contains("attribute")
            || lower.contains("contextual_fragment")
            || l.contains("fw_build_rows(")
            || l.contains(".push_str(")
            || l.contains("append_prev(")
    };
    assert_eq!(
        lines_where("row_batch.rs", sink),
        vec![
            "export function fw_build_rows(proto, plan, text, ends, fragment) {",
            "fn fw_build_rows(",
            "self.0.set_at(index, value).map_err(err)",
            "let nodes = fw_build_rows(template.proto(), plan, &text, &ends, fragment)?;",
        ],
        "row batch write sink set changed"
    );
    assert_eq!(
        lines_where("row_record.rs", sink),
        vec![
            "*slot = Some(append_prev(&mut self.buf, next).map_err(|_| RecordError::TooLarge)?);",
            "text.push_str(v);",
        ],
        "row record write sink set changed"
    );
}

/// 一括作成の JS の全行（前後の空白と空行を除く）。変えるときは、複製・走査・`nodeValue` への
/// 書き込み以外をしないことを確かめてから更新する。
const ROW_BATCH_JS: &str = r#"export function fw_build_rows(proto, plan, text, ends, fragment) {
const nb = plan[0];
if (!(nb > 0) || ends.length % nb !== 0 || !(proto instanceof Element)) throw new Error("rows: bad input");
const rows = ends.length / nb;
const out = new Array(rows * (nb + 1));
const stack = [];
let o = 0;
let s = 0;
for (let r = 0; r < rows; r++) {
const root = proto.cloneNode(true);
if (!(root instanceof Element)) throw new Error("rows: bad clone");
out[o++] = root;
stack.length = 0;
stack.push(root);
let p = 1;
for (let b = 0; b < nb; b++) {
const keep = plan[p++];
const adv = plan[p++];
const nd = plan[p++];
if (stack.length > keep) stack.length = keep;
if (adv > 0) {
let n = stack.pop();
for (let i = 0; i < adv; i++) {
if (!n) throw new Error("rows: path out of range");
n = n.nextSibling;
}
if (!n) throw new Error("rows: path out of range");
stack.push(n);
}
for (let d = 0; d < nd; d++) {
const idx = plan[p++];
let n = stack[stack.length - 1];
if (!n) throw new Error("rows: path out of range");
n = n.firstChild;
for (let i = 0; i < idx; i++) {
if (!n) throw new Error("rows: path out of range");
n = n.nextSibling;
}
if (!n) throw new Error("rows: path out of range");
stack.push(n);
}
const t = stack[stack.length - 1];
if (!t || t.nodeType !== 3) throw new Error("rows: not a text node");
const e = ends[r * nb + b];
if (e !== 4294967295) {
if (e < s || e > text.length) throw new Error("rows: bad length");
t.nodeValue = text.substring(s, e);
s = e;
}
out[o++] = t;
}
if (p !== plan.length) throw new Error("rows: bad plan");
fragment.appendChild(root);
}
if (s !== text.length) throw new Error("rows: bad length");
return out;
}"#;

#[test]
fn row_batch_js_is_exactly_the_reviewed_body() {
    let src =
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/row_batch.rs"))
            .unwrap();
    let body = src
        .split_once("inline_js = r#\"")
        .and_then(|(_, rest)| rest.split_once("\"#)]"))
        .map(|(body, _)| body)
        .unwrap();
    let got: Vec<&str> = body
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    assert_eq!(got, ROW_BATCH_JS.lines().collect::<Vec<_>>());
}

#[test]
fn row_batch_is_the_only_js_entry_of_the_crate() {
    fn walk(dir: &std::path::Path, out: &mut Vec<(String, String)>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                let name = p.file_name().unwrap().to_string_lossy().into_owned();
                out.push((name, std::fs::read_to_string(&p).unwrap()));
            }
        }
    }
    let mut files = Vec::new();
    walk(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    // `inline_js`・外部モジュールの取り込み・JS 関数の宣言は、どれも JS を呼ぶ入口になる。
    for word in ["inline_js", "extern \"C\""] {
        let hits: Vec<&str> = files
            .iter()
            .flat_map(|(name, src)| src.matches(word).map(move |_| name.as_str()))
            .collect();
        assert_eq!(hits, ["row_batch.rs"], "{word}");
    }
    for word in ["module = ", "raw_module", "js_namespace", "js_sys"] {
        assert!(!files.iter().any(|(_, src)| src.contains(word)), "{word}");
    }
}
