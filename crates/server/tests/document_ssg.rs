//! `Document::to_node` を `generate_pages` へ渡した SSG 出力が `Document::render` と一致することの回帰試験。
//!
//! `fandhe-frontend-app` の `Document` は DOCTYPE なしの html 要素を `to_node` で返し、
//! `generate_pages` が DOCTYPE を前置する。両経路の本文が一致する限り、SSG でも
//! head_node・CSP・View Transitions の組み立てを SSR と共有できる。
//! 出力はいずれも core の既定エスケープ経由で、`raw_html` は使わない（REQ-1）。

use fandhe_frontend_app::{Document, ViewTransitions};
use fandhe_frontend_core::{el, text};
use fandhe_frontend_server::ssg::generate_pages;
use std::fs;

include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/support/temp_dir.rs"
));

/// `to_node` 経由の SSG 出力が `render()` と同一で、悪意ある入力がエスケープされること。
#[test]
fn generate_pages_with_to_node_matches_render() {
    let dir = TempDir::new("document-to-node");
    let doc = Document::new(
        "<script>alert(1)</script>",
        el("p", vec![], vec![text("<img src=x onerror=alert(1)>")]),
    )
    .content_security_policy("default-src 'self'")
    .view_transitions(ViewTransitions::InlineStyle)
    .head_node(el("meta", vec![("name", "x")], vec![]))
    .stylesheet("/a.css");

    let pages = vec![("/about/".to_string(), doc.to_node())];
    let written = generate_pages(&pages, &dir.0).expect("generate_pages");
    assert_eq!(written.len(), 1);

    let body = fs::read_to_string(&written[0]).expect("read");
    assert_eq!(body, doc.render());
    assert!(body.starts_with("<!DOCTYPE html>\n"));
    assert!(body.contains("&lt;script&gt;alert(1)"));
    assert!(!body.contains("<script>alert"));
    assert!(!body.contains("<img src=x"));
}
