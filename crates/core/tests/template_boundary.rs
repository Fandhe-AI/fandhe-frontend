//! `template` モジュールの公開面と出力境界を固定する契約テスト（REQ-1）。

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
    // テストモジュール（`#[cfg(test)]` の直後が `mod tests {`）の手前までを読む。
    // 単独の `#[cfg(test)]` 付き関数では打ち切らない。
    let end = lines
        .windows(2)
        .position(|w| w[0] == "#[cfg(test)]" && w[1] == "mod tests {")
        .unwrap_or(lines.len());
    lines[..end].to_vec()
}

#[test]
fn prod_scans_up_to_the_last_production_item() {
    let build = prod("template/build.rs");
    assert!(build
        .iter()
        .any(|l| l.starts_with("pub const fn collect_array<")));
    let tpl = prod("template.rs");
    assert!(!tpl.iter().any(|l| l == "mod tests {"));
}

#[test]
fn template_rs_public_fns_are_exactly_the_reviewed_set() {
    let got: Vec<_> = prod("template.rs")
        .into_iter()
        .filter(|l| l.starts_with("pub fn ") || l.starts_with("pub const fn "))
        .collect();
    assert_eq!(
        got,
        vec![
            "pub const fn kind(&self) -> BindKind {",
            "pub fn path(&self) -> &[u16] {",
            "pub fn accepts(&self, value: &str) -> bool {",
            "pub const fn html(&self) -> &'static str {",
            "pub const fn bindings(&self) -> &'static [Binding] {",
            "pub const fn build(root: &'static TNode) -> Self {",
            "pub const fn html_len(root: &TNode) -> usize {",
            "pub const fn binding_count(root: &TNode) -> usize {",
            "pub const fn seal<const N: usize, const M: usize>(c: &'static Compiled<N, M>) -> Template {",
        ]
    );
}

#[test]
fn sealed_types_have_no_public_fields() {
    let lines = prod("template.rs");
    let mut in_sealed = false;
    for l in &lines {
        if l.starts_with("pub struct Template") || l.starts_with("pub struct Binding ") {
            in_sealed = true;
        } else if l == "}" {
            in_sealed = false;
        } else if in_sealed {
            assert!(!l.starts_with("pub "), "pub field: {l}");
        }
    }
    let compiled: Vec<_> = lines
        .iter()
        .filter(|l| l.starts_with("pub struct Compiled"))
        .collect();
    assert_eq!(compiled.len(), 1);
    for l in compiled {
        assert!(
            l.contains(">(&'static TNode, ["),
            "tuple fields must be private: {l}"
        );
        assert!(!l.contains("pub &") && !l.contains(", pub "), "{l}");
    }
}

#[test]
fn no_string_assembly_in_template_sources() {
    for f in ["template.rs", "template/build.rs"] {
        for l in prod(f) {
            assert!(
                !l.contains(".push_str(") && !l.contains("format!(") && !l.contains("String"),
                "{f}: {l}"
            );
        }
    }
}
