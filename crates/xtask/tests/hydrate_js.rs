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

/// 冒頭の説明コメント（最後の `*/`）より後の実コード。
fn code_only(source: &str) -> &str {
    source.rsplit_once("*/").map(|(_, c)| c).unwrap_or(source)
}

#[test]
fn imports_from_same_origin_only() {
    let source = read_source();
    assert!(source.contains("from \"/static/wasm/fandhe_frontend_wasm_full.js\""));
    assert!(!code_only(&source).contains("http://") && !code_only(&source).contains("https://"));
}

#[test]
fn starts_router_on_app_root_only_when_present() {
    let code = read_source();
    let code = code_only(&code);
    assert!(code.contains("{ start_router }"));
    assert!(code.contains("await init()"));
    assert!(code.contains("getElementById(\"app-root\")"));
    assert!(code.contains("start_router(\"app-root\")"));
}

#[test]
fn does_not_build_html_or_eval() {
    let source = read_source();
    let code = code_only(&source);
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
