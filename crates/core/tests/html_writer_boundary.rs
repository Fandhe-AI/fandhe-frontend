//! `HtmlWriter` の出力境界を行リストとの完全一致で固定する契約テスト（REQ-1）。
//!
//! 未エスケープの出力点を増やす変更は、このテストの期待リストを意識的に更新しない限り通らない。

use std::path::PathBuf;

fn read_src(name: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join(name);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// `#[cfg(test)]` 以降を除いた製品コード部分の行（trim 済み）。
fn prod_lines(src: &str) -> Vec<String> {
    src.lines()
        .take_while(|l| l.trim() != "#[cfg(test)]")
        .map(|l| l.trim().to_string())
        .filter(|l| !l.starts_with("//"))
        .collect()
}

fn matching(lines: &[String], pred: impl Fn(&str) -> bool) -> Vec<String> {
    lines.iter().filter(|l| pred(l)).cloned().collect()
}

#[test]
fn writer_public_methods_are_exactly_the_reviewed_set() {
    let lines = prod_lines(&read_src("writer.rs"));
    let got = matching(&lines, |l| l.starts_with("pub fn "));
    assert_eq!(
        got,
        vec![
            "pub fn new() -> Self {",
            "pub fn with_capacity(capacity: usize) -> Self {",
            "pub fn element(",
            "pub fn reserve(&mut self, additional: usize) {",
            "pub fn doctype(&mut self) {",
            "pub fn text_display<D: fmt::Display>(&mut self, value: D) {",
            "pub fn text_fmt(&mut self, args: fmt::Arguments<'_>) {",
            "pub fn text(&mut self, s: &str) {",
            "pub fn node(&mut self, node: &Node) {",
            "pub fn template(",
            "pub fn template_nested<'b, 'v, R: AsRef<[Option<BoundValue<'b, 'v>>]>>(",
            "pub fn finish(self) -> String {",
        ]
    );
    // element は引数が複数行にまたがるため開始行を別に確認する。
    assert_eq!(
        matching(&lines, |l| l == "pub fn element("),
        ["pub fn element("]
    );
}

#[test]
fn writer_raw_push_sites_are_exactly_the_reviewed_set() {
    let lines = prod_lines(&read_src("writer.rs"));
    let got = matching(&lines, |l| l.contains(".push_str(") || l.contains(".push("));
    assert_eq!(
        got,
        vec![
            "self.buf.push('>');",
            "self.buf.push_str(\"<!DOCTYPE html>\\n\");",
            "buf.push('<');",
            "buf.push_str(tag);",
            "buf.push_str(\"</\");",
            "buf.push_str(tag);",
            "buf.push('>');",
            "buf.push(' ');",
            "buf.push_str(k);",
            "Node::RawHtml(s) => buf.push_str(s),",
            "buf.push('>');",
            // テンプレート描画: 開始タグの閉じ・空テキスト束縛の位置保持コメント・先頭 LF 補正（固定リテラル）。
            "buf.push('>');",
            "buf.push_str(\"<!---->\");",
            "buf.push('\\n');",
        ]
    );
}

#[test]
fn writer_template_takes_bound_values_only() {
    let src = read_src("writer.rs");
    let i = src.find("pub fn template(").expect("template");
    let sig = &src[i..i + 200];
    assert!(
        sig.contains("values: &[Option<BoundValue<'_, '_>>]"),
        "{sig}"
    );
    assert!(!sig.contains("&str"), "{sig}");
}

#[test]
fn writer_escape_calls_are_confined_to_two_helpers() {
    let lines = prod_lines(&read_src("writer.rs"));
    let got = matching(&lines, |l| {
        l.contains("push_text::<") || l.contains("push_dq_attr_value::<")
    });
    assert_eq!(
        got,
        vec![
            "push_text::<P>(buf, s);",
            "push_dq_attr_value::<P>(buf, v);"
        ]
    );
}

#[test]
fn writer_has_no_fmt_write_impl() {
    let src = read_src("writer.rs");
    let impls = matching(&prod_lines(&src), |l| {
        l.starts_with("impl") && l.contains("Write for")
    });
    // 書式化の出力先は全断片をエスケープする私有アダプタだけ。`HtmlWriter` 自体には実装しない。
    assert_eq!(impls, ["impl fmt::Write for EscapingSink<'_> {"]);
}

#[test]
fn lib_has_no_output_push_sites() {
    let lines = prod_lines(&read_src("lib.rs"));
    let got = matching(&lines, |l| l.contains(".push_str("));
    assert!(got.is_empty(), "{got:?}");
}

#[test]
fn keyed_has_no_raw_string_push_sites() {
    let got = matching(&prod_lines(&read_src("keyed.rs")), |l| {
        l.contains(".push_str(")
    });
    assert!(got.is_empty(), "{got:?}");
}
