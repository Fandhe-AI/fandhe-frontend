//! 実プロセスの `Link` 応答ヘッダが先読みする URL（glue・snippet・wasm）がすべて 200 で返ることの検証（イシュー #4582）。
//!
//! 開発モード（debug）でも埋め込み配信でも通る。wasm を出荷しないビルドでは `Link` 自体が付かないことを確かめる。

mod support;

use support::{
    header_value_bytes, send_http_request_bytes, spawn_and_wait_for_port, status_code_bytes,
};

/// `Link` ヘッダ値から `<...>` の URL を出現順に取り出す。
fn link_urls(value: &str) -> Vec<&str> {
    value
        .split(", <")
        .map(|part| part.trim_start_matches('<'))
        .filter_map(|part| part.split_once('>').map(|(url, _)| url))
        .collect()
}

#[test]
fn preloaded_urls_in_the_link_header_are_served() {
    let (_guard, port) = spawn_and_wait_for_port(
        std::path::Path::new(env!("CARGO_BIN_EXE_dist-server")),
        None,
    );
    let page = send_http_request_bytes(port, "GET", "/items/1");
    assert_eq!(status_code_bytes(&page), 200);
    let link = header_value_bytes(&page, "link");

    if !cfg!(wasm_assets_embedded) {
        assert_eq!(link, None, "wasm を出荷しないビルドは先読みを出さない");
        return;
    }
    let link = link.expect("hydrate ページは Link ヘッダを持つ");
    let urls = link_urls(&link);
    assert!(
        urls.len() >= 3,
        "glue・snippet・wasm の 3 件以上を先読みする: {link}"
    );
    assert!(
        urls.iter().any(|u| u.starts_with("/static/wasm/snippets/")),
        "snippet を先読みする: {link}"
    );
    for url in urls {
        let response = send_http_request_bytes(port, "GET", url);
        assert_eq!(status_code_bytes(&response), 200, "{url}");
    }
}
