//! フレームワークが配布物へ足す JS（`inline_js`・`module` の取り込み）が、
//! ADR-4（`docs/design/csr-row-batch.md`）で認めた 1 か所だけであることの契約テスト。
//!
//! 増やすときは ADR の改訂が先に要る。

use std::fs;
use std::path::{Path, PathBuf};

const ALLOWED: [&str; 1] = ["crates/wasm-client/src/row_batch.rs"];
const TOKENS: [&str; 4] = [
    "inline_js",
    "wasm_bindgen(module",
    "wasm_bindgen(raw_module",
    "link_to!",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|x| x == "rs") {
            out.push(path);
        }
    }
}

/// コメント以外で JS を取り込む行数。属性の中の空白の違いは無視する。
fn js_entries(source: &str) -> usize {
    source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .map(|l| l.split_whitespace().collect::<String>())
        .filter(|l| TOKENS.iter().any(|t| l.contains(t)))
        .count()
}

#[test]
fn framework_js_entry_is_only_the_reviewed_one() {
    let root = root();
    let mut files = Vec::new();
    for entry in fs::read_dir(root.join("crates")).unwrap() {
        let src = entry.unwrap().path().join("src");
        if src.is_dir() {
            rust_files(&src, &mut files);
        }
    }
    assert!(files.len() > 100, "走査の対象が少なすぎる: {}", files.len());

    let mut found: Vec<(String, usize)> = files
        .iter()
        .map(|f| {
            let rel = f
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            (rel, js_entries(&fs::read_to_string(f).unwrap()))
        })
        .filter(|(_, n)| *n > 0)
        .collect();
    found.sort();
    assert_eq!(found, ALLOWED.map(|f| (f.to_string(), 1)));
}

#[test]
fn detector_sees_attribute_variants_and_skips_comments() {
    for hit in [
        "#[wasm_bindgen(inline_js = \"x\")]",
        "#[wasm_bindgen( module = \"/a.js\")]",
        "#[wasm_bindgen(raw_module = \"./a.js\")]",
        "let u = wasm_bindgen::link_to!(module = \"/a.js\");",
    ] {
        assert_eq!(js_entries(hit), 1, "{hit}");
    }
    assert_eq!(
        js_entries("/// `#[wasm_bindgen(inline_js = ...)]` の説明"),
        0
    );
}
