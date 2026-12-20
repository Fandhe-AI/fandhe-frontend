//! SSG 出力が、HTML の参照する module script をファイルとして含むことの回帰試験（イシュー #4260）。
//! 静的ホスティングではファイルがあれば 200 で返る。

use fandhe_frontend_app::HYDRATE_JS;
use fandhe_frontend_server::ssg::{generate, missing_hydrate_dependencies};
use std::fs;
use std::path::{Path, PathBuf};

include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/support/temp_dir.rs"
));

fn script_srcs(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(i) = rest.find("<script") {
        rest = &rest[i + "<script".len()..];
        let tag_end = rest.find('>').expect("script タグが閉じること");
        let tag = &rest[..tag_end];
        if let Some(j) = tag.find("src=\"") {
            let v = &tag[j + 5..];
            out.push(v[..v.find('"').expect("src が閉じること")].to_string());
        }
    }
    out
}

fn html_files(written: &[PathBuf]) -> Vec<&Path> {
    written
        .iter()
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("html"))
        .map(PathBuf::as_path)
        .collect()
}

#[test]
fn every_referenced_script_exists_in_output() {
    let dir = TempDir::new("ssg-hydrate-asset");
    let written = generate(&dir.0).expect("generate");
    let mut seen = 0;
    for page in html_files(&written) {
        let html = fs::read_to_string(page).expect("read");
        for src in script_srcs(&html) {
            let rel = src.strip_prefix('/').expect("同一オリジンの絶対パス");
            let body = fs::read_to_string(dir.0.join(rel))
                .unwrap_or_else(|_| panic!("{src} が出力に無い"));
            assert_eq!(body, HYDRATE_JS);
            seen += 1;
        }
    }
    assert!(seen > 0, "script を持つページが 1 件以上あること");
}

#[test]
fn missing_hydrate_dependencies_reports_unplaced_wasm_assets() {
    let dir = TempDir::new("ssg-hydrate-deps");
    generate(&dir.0).expect("generate");
    assert_eq!(missing_hydrate_dependencies(&dir.0).len(), 2);

    for rel in fandhe_frontend_app::HYDRATE_DEPENDENCY_PATHS {
        let path = dir.0.join(rel.trim_start_matches('/'));
        fs::create_dir_all(path.parent().expect("親あり")).expect("mkdir");
        fs::write(path, b"x").expect("write");
    }
    assert!(missing_hydrate_dependencies(&dir.0).is_empty());
}

const GLUE_REL: &str = "static/wasm/fandhe_frontend_wasm_full.js";
const WASM_REL: &str = "static/wasm/fandhe_frontend_wasm_full_bg.wasm";
const SNIPPET_REL: &str = "static/wasm/snippets/c-0123456789abcdef/inline0.js";

fn place(dir: &Path, rel: &str, body: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().expect("親あり")).expect("mkdir");
    fs::write(path, body).expect("write");
}

fn place_glue(dir: &Path, glue: &str) {
    place(dir, GLUE_REL, glue);
    place(dir, WASM_REL, "x");
}

#[test]
fn missing_hydrate_dependencies_includes_snippets_imported_by_glue() {
    let dir = TempDir::new("ssg-hydrate-snippets");
    place_glue(
        &dir.0,
        "import * as i0 from \"./snippets/c-0123456789abcdef/inline0.js\";\nexport {};\n",
    );
    assert_eq!(
        missing_hydrate_dependencies(&dir.0),
        [dir.0.join(SNIPPET_REL)]
    );

    place(&dir.0, SNIPPET_REL, "export {};");
    assert!(missing_hydrate_dependencies(&dir.0).is_empty());
}

#[test]
fn missing_hydrate_dependencies_ignores_unsafe_snippet_imports() {
    let dir = TempDir::new("ssg-hydrate-snippets-unsafe");
    // 親ディレクトリへ抜ける import は読みに行かず、不足にも数えない。
    place(&dir.0, "secret.js", "x");
    place_glue(
        &dir.0,
        "import \"./snippets/../../../secret.js\";\nimport './snippets//x.js';\n\
         import \"./snippets/a\\\\b/x.js\";\n// ./snippets/not-an-import.js\n",
    );
    assert!(missing_hydrate_dependencies(&dir.0).is_empty());
}

#[test]
fn missing_hydrate_dependencies_without_glue_reports_only_the_fixed_two() {
    let dir = TempDir::new("ssg-hydrate-no-glue");
    place(&dir.0, WASM_REL, "x");
    assert_eq!(missing_hydrate_dependencies(&dir.0), [dir.0.join(GLUE_REL)]);
}
