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
            // 一括作成用の crate 内の口。値は `BoundValue` から記録した `RowPrev` だけで、文字列を受けない。
            "pub(crate) fn has_form(&self) -> bool {",
            "pub(crate) fn batch_plan(&self) -> Option<Vec<u32>> {",
            "pub(crate) fn proto(&self) -> &Element {",
            "pub(crate) fn batch_instances<'a>( &self, mut nodes: impl ExactSizeIterator<Item = Node>, recs: impl ExactSizeIterator<Item = RowPrev<'a>>, out: &mut Vec<TemplateInstance>, ) -> Result<(), JsValue> {",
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
            // `form` を含む雛形の判定（定数の読み取りのみ）。
            "let has_form = has_form_tag(template.html());",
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
            "pub struct RowRecord<'a>(&'a mut RunRec);",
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
            "pub(crate) struct Chunk {",
            "pub(crate) struct RunRec {",
            "impl Chunk {",
            // 記録した値を読むだけ。書く口（`put`）はこのモジュールの中だけで使う。
            "pub(crate) fn text(&self) -> &str {",
            "pub(crate) fn ends(&self) -> &[u32] {",
            "pub(crate) fn rows(&self) -> impl ExactSizeIterator<Item = RowPrev<'_>> {",
            "pub(crate) struct RowPrev<'a> {",
            "impl<'a> RowPrev<'a> {",
            "pub(crate) fn into_prev( self, ) -> Result<(String, impl ExactSizeIterator<Item = Option<Span>> + 'a), RecordError> {",
            "impl RunRec {",
            "pub(crate) fn new(bindings: &'static [Binding], rows: usize, limit: usize) -> Self {",
            "pub(crate) fn bindings(&self) -> &'static [Binding] {",
            "pub(crate) fn set_at( &mut self, index: usize, value: BoundValue<'_, '_>, ) -> Result<bool, RecordError> {",
            "pub(crate) fn clear(&mut self, binding: &Binding) -> Result<(), RecordError> {",
            "pub(crate) fn end_row(&mut self) -> Result<(), RecordError> {",
            "pub(crate) fn finish(mut self) -> Result<Vec<Chunk>, RecordError> {",
        ],
        "row record surface changed: values must come from BoundValue only"
    );
}

/// `name` の Rust の行から、`inline_js` の JS 本体を除いたもの（JS は `ROW_BATCH_JS` が全行で固定する）。
fn rust_without_js(name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_js = false;
    for l in prod(name) {
        if in_js {
            if l.starts_with("\"#)]") {
                in_js = false;
                out.push(l);
            }
            continue;
        }
        in_js = l.ends_with("inline_js = r#\"");
        out.push(l);
    }
    assert!(!in_js, "{name}: unterminated inline_js");
    out
}

/// 文字列リテラルの中身を落とす（呼び出しの検出に紛れ込ませない）。
fn strip_strings(line: &str) -> String {
    let mut out = String::new();
    let mut in_str = false;
    let mut escaped = false;
    for c in line.chars() {
        if in_str {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_str = false;
            }
        } else if c == '"' {
            in_str = true;
        } else {
            out.push(c);
        }
    }
    out
}

/// 呼ばれうる名前の集合: `.name`・`::name`、`name(`・`name!` の `name`。
/// 関数値として渡す形（`.map(Type::method)`）も `::method` として拾う。
fn callable_names(lines: &[String]) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    for l in lines {
        // `use` は `uses` のテストが全行で固定する。
        if l.starts_with("use ") {
            continue;
        }
        let l = strip_strings(l);
        let chars: Vec<char> = l.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if !(chars[i].is_alphabetic() || chars[i] == '_') {
                i += 1;
                continue;
            }
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let name: String = chars[start..i].iter().collect();
            let before: String = chars[..start].iter().collect();
            let after = chars.get(i).copied();
            let after2 = chars.get(i + 1).copied();
            let member =
                (before.ends_with('.') && !before.ends_with("..")) || before.ends_with("::");
            let called = after == Some('(') || (after == Some('!') && after2 != Some('='));
            if (member || called) && name != "pub" {
                out.insert(name);
            }
        }
    }
    out
}

fn names(list: &[&str]) -> std::collections::BTreeSet<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// 許可リスト: `row_batch.rs` の Rust が呼べる名前。DOM へ書く名前（`set_*`・`append_*`・`insert_*` など）は
/// ここに無く、書き込みは `fw_build_rows`（JS 本体は `ROW_BATCH_JS` で全行を固定）だけが行う。
const ROW_BATCH_CALLABLE: &[&str] = &[
    "FnMut",
    "Ok",
    "RowRecord",
    "batch_instances",
    "bindings",
    "build_run",
    "clear",
    "doc",
    "end_row",
    "ends",
    "err",
    "finish",
    "from_str",
    "fw_build_rows",
    "len",
    "length",
    "map",
    "map_err",
    "message",
    "new",
    "node",
    "proto",
    "record",
    "rows",
    "set_at",
    "template",
    "text",
    "wasm_bindgen",
    "with_capacity",
];

/// 許可リスト: `row_record.rs` の Rust が呼べる名前（DOM に触れない）。
const ROW_RECORD_CALLABLE: &[&str] = &[
    "Err",
    "KindMismatch",
    "MAX",
    "Mismatch",
    "Ok",
    "Some",
    "Text",
    "TooLarge",
    "UnknownBinding",
    "as_str",
    "base",
    "binding",
    "bindings",
    "byte_ends",
    "capacity",
    "cfg",
    "checked_add",
    "checked_sub",
    "chunks_exact",
    "clear",
    "clone",
    "copied",
    "count",
    "cur",
    "default",
    "derive",
    "done",
    "encode_utf16",
    "end_of",
    "end_row",
    "ends",
    "enumerate",
    "filter",
    "filter_map",
    "find",
    "find_slot",
    "find_slot_at",
    "finish",
    "get",
    "into_prev",
    "is_ascii",
    "is_char_boundary",
    "is_none",
    "iter",
    "iter_mut",
    "kind",
    "later",
    "len",
    "limit",
    "map",
    "max",
    "mem",
    "message",
    "min",
    "nb",
    "needs_clear",
    "needs_write",
    "new",
    "ok",
    "ok_or",
    "pair",
    "push",
    "push_str",
    "put",
    "range",
    "rebase",
    "replace",
    "replace_range",
    "resize",
    "rev",
    "rows",
    "saturating_add",
    "saturating_mul",
    "saturating_sub",
    "set_at",
    "shift",
    "skip",
    "split_off",
    "start",
    "text",
    "then",
    "try_from",
    "units",
    "units_of",
    "unwrap_or",
    "value",
    "with_capacity",
];

#[test]
fn row_batch_rust_calls_only_allowed_names() {
    assert_eq!(
        callable_names(&rust_without_js("row_batch.rs")),
        names(ROW_BATCH_CALLABLE),
        "row_batch.rs: a name outside the allow-list is called"
    );
    assert_eq!(
        callable_names(&prod("row_record.rs")),
        names(ROW_RECORD_CALLABLE),
        "row_record.rs: a name outside the allow-list is called"
    );
}

/// 許可リスト: 両ファイルの `use`。`row_record.rs` は DOM・wasm-bindgen の型を取り込まない。
#[test]
fn row_batch_and_record_imports_are_exactly_the_reviewed_set() {
    let uses =
        |name: &str| lines_where(name, |l| l.starts_with("use ") || l.starts_with("pub use "));
    assert_eq!(
        uses("row_batch.rs"),
        vec![
            "use crate::row_record::{RecordError, RunRec};",
            "use crate::template_dom::{ParsedTemplate, TemplateInstance};",
            "use fandhe_frontend_core::{Binding, BoundValue};",
            "use std::ops::Range;",
            "use wasm_bindgen::prelude::*;",
            "use web_sys::{DocumentFragment, Element, Node};",
        ]
    );
    assert_eq!(
        uses("row_record.rs"),
        vec![
            "use crate::template_slot::{find_slot, find_slot_at, needs_clear, needs_write, Span};",
            "use fandhe_frontend_core::{BindKind, Binding, BoundValue};",
        ]
    );
}

/// 許可リスト: 値を書く・連結する行。名前だけでなく、呼び出しの行そのものを全行で固定する。
#[test]
fn row_batch_value_writing_lines_are_exactly_the_reviewed_set() {
    let writes = |l: &str| {
        l.contains(".push_str(")
            || l.contains(".replace_range(")
            || l.contains("split_off(")
            || l.contains("append_prev(")
            || l.contains(".put(")
            || l.contains("set_at(")
            || l.contains(".clear(")
            || l.contains("fw_build_rows(")
    };
    assert_eq!(
        rust_without_js("row_batch.rs")
            .into_iter()
            .filter(|l| writes(l))
            .collect::<Vec<_>>(),
        [
            "fn fw_build_rows(",
            "pub fn set_at(&mut self, index: usize, value: BoundValue<'_, '_>) -> Result<bool, JsValue> {",
            "self.0.set_at(index, value).map_err(err)",
            "self.0.clear(binding).map_err(err)",
            "let nodes = fw_build_rows(template.proto(), plan, chunk.text(), chunk.ends(), fragment)?;",
        ]
    );
    assert_eq!(
        lines_where("row_record.rs", writes),
        [
            "self.text.push_str(next);",
            "self.text.replace_range(span, next);",
            // 記録した文字列から行の前回値を切り出す。
            "buf.push_str(text);",
            "pub(crate) fn set_at(",
            "self.cur.put(idx, value.as_str())?;",
            "self.cur.put(idx, \"\")?;",
            // 塊の分割。終端の列（数値）と、記録した文字列の後ろ半分を切り出すだけで、値は作らない。
            "let mut tail = list.split_off(first);",
            "text: cur.text.split_off(at),",
        ]
    );
}

#[test]
fn row_batch_ffi_declaration_is_exactly_the_reviewed_one() {
    let got = rust_without_js("row_batch.rs");
    let start = got
        .iter()
        .position(|l| l == "#[wasm_bindgen(inline_js = r#\"")
        .expect("inline_js attribute");
    let end = got[start..]
        .iter()
        .position(|l| l == "}")
        .map(|p| start + p)
        .expect("extern block end");
    assert_eq!(
        got[start..=end],
        [
            "#[wasm_bindgen(inline_js = r#\"",
            "\"#)]",
            "extern \"C\" {",
            "type RowNodes;",
            "#[wasm_bindgen(catch, method, getter)]",
            "fn length(this: &RowNodes) -> Result<u32, JsValue>;",
            "#[wasm_bindgen(method, indexing_getter)]",
            "fn node(this: &RowNodes, index: u32) -> Node;",
            "#[wasm_bindgen(catch)]",
            "fn fw_build_rows(",
            "proto: &Element,",
            "plan: &[u32],",
            "text: &str,",
            "ends: &[u32],",
            "fragment: &DocumentFragment,",
            ") -> Result<RowNodes, JsValue>;",
            "}",
        ]
    );
    // 属性・`extern` はこの 1 組だけで、呼び出しは 1 か所だけ。
    for (word, want) in [("#[wasm_bindgen", 4), ("extern", 1)] {
        let n = got.iter().filter(|l| l.contains(word)).count();
        assert_eq!(n, want, "{word}");
    }
    assert_eq!(
        got.iter()
            .filter(|l| l.contains(".node(") || l.contains(".length("))
            .collect::<Vec<_>>(),
        ["let nodes = (0..nodes.length()?).map(|i| nodes.node(i));"]
    );
    assert_eq!(
        got.iter()
            .filter(|l| l.contains("fw_build_rows("))
            .collect::<Vec<_>>(),
        [
            "fn fw_build_rows(",
            "let nodes = fw_build_rows(template.proto(), plan, chunk.text(), chunk.ends(), fragment)?;",
        ]
    );
}

/// `prod` は最初の `#[cfg(test)] mod tests {` から後ろを読まない。テストモジュールの後ろに製品コードが
/// 置かれて検査をすり抜けないよう、末尾がテストモジュールの閉じ括弧で終わることを確かめる。
fn assert_test_module_is_last(name: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join(name);
    let src = std::fs::read_to_string(&path).unwrap();
    let lines: Vec<&str> = src.lines().collect();
    let Some(start) = lines
        .windows(2)
        .position(|w| w[0] == "#[cfg(test)]" && w[1] == "mod tests {")
    else {
        return;
    };
    let close = lines[start + 2..]
        .iter()
        .position(|l| *l == "}")
        .map(|p| start + 2 + p)
        .unwrap_or_else(|| panic!("{name}: test module is not closed at column 0"));
    assert!(
        lines[close + 1..].iter().all(|l| l.trim().is_empty()),
        "{name}: code after the test module is not scanned"
    );
    assert_eq!(
        lines.iter().filter(|l| **l == "#[cfg(test)]").count(),
        1,
        "{name}: another cfg(test) item"
    );
}

#[test]
fn scanned_files_have_nothing_after_the_test_module() {
    for name in ["row_batch.rs", "row_record.rs", "template_dom.rs"] {
        assert_test_module_is_last(name);
    }
    // `row_batch.rs` は wasm32 専用でテストモジュールを持たない。
    let src =
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/row_batch.rs"))
            .unwrap();
    assert!(!src.contains("cfg(test)"));
}

/// 一括作成の JS の全行（前後の空白と空行を除く）。変えるときは、複製・走査・`nodeValue` への
/// 書き込み以外をしないことを確かめてから更新する。
const ROW_BATCH_JS: &str = r#"export function fw_build_rows(proto, plan, text, ends, fragment) {
const steps = { __proto__: null };
for (let i = 0; i < plan.length; i++) steps[i] = plan[i];
const nb = steps[0];
if (!(nb > 0) || ends.length % nb !== 0 || !(proto instanceof Element)) throw new Error("rows: bad input");
const rows = ends.length / nb;
// prototype がないので、代入は必ず自分自身の値になり、Rust からの読み出しは例外にも割り込みにもならない。
const out = { __proto__: null, length: 0 };
const stack = { __proto__: null };
// 行は雛形と同じ文書（カスタム要素も画像の読み込みも動かない）で増やし、値を書いてから最後に移す。
const box = proto.ownerDocument.createDocumentFragment();
if (rows > 0) box.appendChild(proto.cloneNode(true));
for (let bit = 30 - Math.clz32(rows); bit >= 0; bit--) {
box.appendChild(box.cloneNode(true));
if ((rows >>> bit) & 1) box.appendChild(proto.cloneNode(true));
}
let root = box.firstChild;
let o = 0;
let s = 0;
for (let r = 0; r < rows; r++) {
if (!(root instanceof Element)) throw new Error("rows: bad clone");
out[o++] = root;
stack[0] = root;
let top = 0;
let p = 1;
for (let b = 0; b < nb; b++) {
const keep = steps[p++];
const adv = steps[p++];
const nd = steps[p++];
if (top >= keep) top = keep - 1;
if (adv > 0) {
if (top < 1) throw new Error("rows: path out of range");
let n = stack[top];
for (let i = 0; i < adv; i++) {
if (!n) throw new Error("rows: path out of range");
n = n.nextSibling;
}
if (!n) throw new Error("rows: path out of range");
stack[top] = n;
}
for (let d = 0; d < nd; d++) {
const idx = steps[p++];
let n = stack[top];
if (!n) throw new Error("rows: path out of range");
n = n.firstChild;
for (let i = 0; i < idx; i++) {
if (!n) throw new Error("rows: path out of range");
n = n.nextSibling;
}
if (!n) throw new Error("rows: path out of range");
stack[++top] = n;
}
const t = stack[top];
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
root = root.nextSibling;
}
if (root !== null) throw new Error("rows: bad count");
if (s !== text.length) throw new Error("rows: bad length");
fragment.appendChild(box);
out.length = o;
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

/// `dir` 配下（下位ディレクトリを含む）の `.rs` から、JS を呼ぶ入口になりうる行を
/// `(src からの相対パス, 行)` で集める。コメント行は除く。
fn js_entry_lines(dir: &std::path::Path) -> Vec<(String, String)> {
    // `inline_js`・外部モジュール・`extern`（ABI を問わない）・属性つきの `wasm_bindgen`・
    // ファイルの取り込みは、どれも JS や別ファイルを呼ぶ入口になる。
    const WORDS: [&str; 14] = [
        "wasm_bindgen(",
        "#[wasm_bindgen]",
        "extern",
        "inline_js",
        "module =",
        "raw_module",
        "js_namespace",
        "js_sys",
        "link_to!",
        "#[link",
        "#[path",
        "include!",
        "include_str!",
        "include_bytes!",
    ];
    fn walk(root: &std::path::Path, dir: &std::path::Path, out: &mut Vec<(String, String)>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        entries.sort();
        for p in entries {
            if p.is_dir() {
                walk(root, &p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                let rel = p
                    .strip_prefix(root)
                    .unwrap()
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/");
                for l in std::fs::read_to_string(&p).unwrap().lines() {
                    let l = l.trim();
                    if !l.starts_with("//") && WORDS.iter().any(|w| l.contains(w)) {
                        out.push((rel.clone(), l.to_string()));
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out
}

#[test]
fn row_batch_is_the_only_js_entry_of_the_crate() {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let hits: Vec<(&str, &str)> = vec![
        // `wasm-bindgen-exports` の公開関数（JS からの呼び出し口で、JS を呼ばない）。
        ("lib.rs", "#[wasm_bindgen]"),
        ("lib.rs", "#[wasm_bindgen]"),
        ("row_batch.rs", "#[wasm_bindgen(inline_js = r#\""),
        ("row_batch.rs", "extern \"C\" {"),
        ("row_batch.rs", "#[wasm_bindgen(catch, method, getter)]"),
        ("row_batch.rs", "#[wasm_bindgen(method, indexing_getter)]"),
        ("row_batch.rs", "#[wasm_bindgen(catch)]"),
        // `form` の部品の名前に隠されない `prototype` の getter・メソッドの束縛（JS ソースは持たない）。
        ("form_safe.rs", "#[wasm_bindgen]"),
        ("form_safe.rs", "extern \"C\" {"),
        (
            "form_safe.rs",
            "#[wasm_bindgen(method, getter, final, js_name = firstChild)]",
        ),
        (
            "form_safe.rs",
            "#[wasm_bindgen(method, getter, final, js_name = nextSibling)]",
        ),
        (
            "form_safe.rs",
            "#[wasm_bindgen(method, final, js_name = isSameNode)]",
        ),
        (
            "form_safe.rs",
            "#[wasm_bindgen(method, final, js_name = isEqualNode)]",
        ),
        (
            "form_safe.rs",
            "#[wasm_bindgen(method, getter, final, js_name = tagName)]",
        ),
        ("form_safe.rs", "#[wasm_bindgen(method, final)]"),
        // 置き場が `form` のときの `insertBefore`・`appendChild`・`replaceChild`。
        (
            "form_safe.rs",
            "#[wasm_bindgen(method, catch, final, js_name = insertBefore)]",
        ),
        (
            "form_safe.rs",
            "#[wasm_bindgen(method, catch, final, js_name = appendChild)]",
        ),
        (
            "form_safe.rs",
            "#[wasm_bindgen(method, catch, final, js_name = replaceChild)]",
        ),
    ];
    let mut got = js_entry_lines(&src);
    got.sort();
    let mut want: Vec<(String, String)> = hits
        .into_iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    want.sort();
    assert_eq!(got, want);
    // ビルドスクリプトからの取り込みも無い。
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    assert!(!root.join("build.rs").exists());
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    assert!(!manifest
        .lines()
        .any(|l| l.trim_start().starts_with("build")));
}

#[test]
fn js_entry_scan_reaches_nested_directories() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("js_entry_scan");
    let nested = root.join("a").join("b");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(
        nested.join("c.rs"),
        "// extern \"C\" {\nextern \"system\" {\n}\n#[wasm_bindgen(module = \"/x.js\")]\n",
    )
    .unwrap();
    let got = js_entry_lines(&root);
    assert_eq!(
        got,
        [
            ("a/b/c.rs".to_string(), "extern \"system\" {".to_string()),
            (
                "a/b/c.rs".to_string(),
                "#[wasm_bindgen(module = \"/x.js\")]".to_string()
            ),
        ]
    );
    std::fs::remove_dir_all(&root).unwrap();
}
