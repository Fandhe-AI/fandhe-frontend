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
            "pub fn checked<'b, 'v>(&'b self, value: &'v str) -> Option<BoundValue<'b, 'v>> {",
            "pub const fn binding(&self) -> &'b Binding {",
            "pub const fn as_str(&self) -> &'v str {",
            "pub const fn html(&self) -> &'static str {",
            "pub const fn bindings(&self) -> &'static [Binding] {",
            "pub fn rows_path(&self) -> Option<&[u16]> {",
            "pub const fn has_rows(&self) -> bool {",
            "pub fn nest_check(&self, child: &Template) -> Result<(), TemplateNestError> {",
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
    // 検証済みの値型は唯一のフィールドも非公開（検証を経ずに作れない）。
    let bound: Vec<_> = lines
        .iter()
        .filter(|l| l.contains("pub struct BoundValue"))
        .collect();
    assert_eq!(bound.len(), 1);
    assert_eq!(bound[0].trim(), "pub struct BoundValue<'b, 'v> {");
    assert!(!lines
        .iter()
        .any(|l| l.trim().starts_with("pub binding") || l.trim().starts_with("pub value")));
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

#[test]
fn bound_value_is_only_constructed_inside_bound_module() {
    let lines = prod("template.rs");
    // 構築は専用モジュールの `check` の 1 件だけ（子モジュールからも作れないよう build.rs も走査する）。
    let ctor: Vec<_> = lines
        .iter()
        .filter(|l| l.contains("BoundValue {") && !l.contains("struct") && !l.contains("impl"))
        .collect();
    assert_eq!(ctor.len(), 1, "{ctor:?}");
    assert!(!prod("template/build.rs")
        .iter()
        .any(|l| l.contains("BoundValue")));
    assert!(!lines.iter().any(|l| l.contains("impl From<")));
    assert!(!lines.iter().any(|l| l.contains("Default")));
}

#[test]
fn bound_value_stays_tied_to_its_binding() {
    use fandhe_frontend_core::{template, BindKind};
    const T: fandhe_frontend_core::Template = template!("a"("href" = bind, "class" = bind)[text]);
    let (href, class, txt) = (&T.bindings()[0], &T.bindings()[1], &T.bindings()[2]);
    let v = txt.checked("javascript:x").unwrap();
    assert_eq!(v.binding().kind(), BindKind::Text);
    assert_ne!(v.binding().kind(), href.kind());
    assert!(std::ptr::eq(v.binding(), txt));
    assert_eq!(
        class.checked("javascript:x").unwrap().binding().kind(),
        BindKind::Attr("class")
    );
    assert!(href.checked("javascript:x").is_none());
    let ok = href.checked("/a").unwrap();
    assert_eq!(ok.binding().kind(), BindKind::UrlAttr("href"));
    assert_eq!(ok.as_str(), "/a");
}

#[test]
fn url_binding_rejects_dangerous_values() {
    use fandhe_frontend_core::template;
    const T: fandhe_frontend_core::Template =
        template!("a"("href" = bind, "srcset" = bind, "class" = bind)[text]);
    let href = &T.bindings()[0];
    let srcset = &T.bindings()[1];
    for bad in [
        "javascript:alert(1)",
        "JAVASCRIPT:alert(1)",
        "JaVaScRiPt:x",
        " javascript:x",
        "\tjavascript:x",
        "java\nscript:x",
        "java\tscript:x",
        "\u{1}javascript:x",
        "data:text/html,x",
        "DATA:text/html,x",
        "vbscript:x",
    ] {
        assert!(href.checked(bad).is_none(), "{bad:?}");
    }
    assert!(srcset.checked("/a 1x, javascript:x 2x").is_none());
    assert!(srcset.checked("data:x 1x").is_none());
    assert_eq!(href.checked("/ok").unwrap().as_str(), "/ok");
    assert_eq!(
        href.checked("HTTPS://e.com").unwrap().as_str(),
        "HTTPS://e.com"
    );
    assert!(T.bindings()[2].checked("javascript:x").is_some());
}
