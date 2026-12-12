//! `static/hydrate.js`（`page_shell` が参照する起動グルー、イシュー #4260）のソーステキスト契約。
//!
//! JS は実行せず、import 元・呼び出し API・セキュリティ不変条件だけを固定する。
//! 実効 LOC は `check_loc.rs` が担う。

use std::path::PathBuf;

fn read_source() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("crates/xtask/ から 2 段上でワークスペースルートに到達する")
        .join("static")
        .join("hydrate.js");
    std::fs::read_to_string(&path).expect("static/hydrate.js の読み取りに失敗した")
}

/// `/* */` と `//` のコメントをすべて除いた実コード（位置によらず禁止語検査を迂回させない）。
/// 文字列リテラル（`"` `'` `` ` ``）の内側は `//` もコメントとみなさず、そのまま残す。
fn code_only(source: &str) -> String {
    let mut out = String::new();
    let mut rest = source;
    while !rest.is_empty() {
        let first = rest.chars().next().unwrap_or_default();
        if matches!(first, '"' | '\'' | '`') {
            let mut end = first.len_utf8();
            let mut escaped = false;
            for (i, c) in rest.char_indices().skip(1) {
                end = i + c.len_utf8();
                if escaped {
                    escaped = false;
                } else if c == '\\' {
                    escaped = true;
                } else if c == first {
                    break;
                }
            }
            out.push_str(&rest[..end]);
            rest = &rest[end..];
        } else if let Some(r) = rest.strip_prefix("/*") {
            rest = r.split_once("*/").map_or("", |(_, after)| after);
        } else if let Some(r) = rest.strip_prefix("//") {
            rest = r.split_once('\n').map_or("", |(_, after)| after);
        } else {
            let ch = rest.chars().next().unwrap_or_default();
            out.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    out
}

#[test]
fn imports_from_same_origin_only() {
    let source = read_source();
    assert!(source.contains("from \"/static/wasm/fandhe_frontend_wasm_full.js\""));
    let code = code_only(&source);
    assert!(!code.contains("http://") && !code.contains("https://"));
}

#[test]
fn starts_router_on_app_root_only_when_present() {
    let code = code_only(&read_source());
    assert!(code.contains("{ wire_hydrate }"));
    assert!(code.contains("await init()"));
    assert!(code.contains("getElementById(\"app-root\")"));
    assert!(code.contains("wire_hydrate(\"app-root\")"));
    assert!(
        !code.contains("start_router("),
        "ルーターは既定で起動しない"
    );
}

#[test]
fn does_not_build_html_or_eval() {
    let code = code_only(&read_source());
    for banned in [
        "innerHTML",
        "outerHTML",
        "insertAdjacentHTML",
        "document.write",
        "eval(",
        "new Function",
    ] {
        assert!(!code.contains(banned), "{banned} は禁止");
    }
}

#[test]
fn code_only_strips_trailing_block_comments_and_line_comments() {
    assert_eq!(code_only("a /* x */ b // y\nc"), "a  b c");
    // 禁止語は実コードに残るのでコメント除去後も検出できる。
    assert!(code_only("eval(1); /* tail */").contains("eval("));
    // 文字列内の `//`（URL）はコメントではなく、外部 import の検出を迂回させない。
    let code = code_only("import \"https://example.com/m.js\";\nx");
    assert!(code.contains("https://"));
}
