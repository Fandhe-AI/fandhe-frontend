//! 事前圧縮アセットの実プロセス検証（イシュー #4209）。
//!
//! 本番モード（release / `force-embed`）の実バイナリへ素の HTTP/1.1 で `Accept-Encoding` を送り、
//! `Content-Encoding` / `Vary` / 表現ごとの ETag と条件付き GET を固定する。展開は build.rs の往復検証が担う。
#![cfg(any(not(debug_assertions), feature = "force-embed"))]

mod support;

use std::path::Path;
use support::{
    header_value_bytes, response_body_bytes, send_http_request,
    send_http_request_bytes_with_headers, spawn_and_wait_for_port, status_code_bytes,
};

const ASSET: &str = "/static/view-transitions.js";

fn get(port: u16, path: &str, extra: &[(&str, &str)]) -> Vec<u8> {
    send_http_request_bytes_with_headers(port, "GET", path, extra)
}

#[test]
fn accept_encoding_selects_precompressed_representation() {
    let (_guard, port) =
        spawn_and_wait_for_port(Path::new(env!("CARGO_BIN_EXE_dist-server")), None);

    let plain = get(port, ASSET, &[]);
    assert_eq!(status_code_bytes(&plain), 200);
    assert_eq!(header_value_bytes(&plain, "content-encoding"), None);
    assert_eq!(
        header_value_bytes(&plain, "vary").as_deref(),
        Some("Accept-Encoding")
    );
    let plain_etag = header_value_bytes(&plain, "etag").expect("etag");

    let br = get(port, ASSET, &[("Accept-Encoding", "br")]);
    assert_eq!(status_code_bytes(&br), 200);
    assert_eq!(
        header_value_bytes(&br, "content-encoding").as_deref(),
        Some("br")
    );
    assert_eq!(
        header_value_bytes(&br, "vary").as_deref(),
        Some("Accept-Encoding")
    );
    assert_ne!(header_value_bytes(&br, "etag"), Some(plain_etag.clone()));
    assert!(response_body_bytes(&br).len() < response_body_bytes(&plain).len());
    assert_eq!(
        header_value_bytes(&br, "content-length").and_then(|v| v.parse::<usize>().ok()),
        Some(response_body_bytes(&br).len())
    );

    let gz = get(port, ASSET, &[("Accept-Encoding", "gzip, deflate")]);
    assert_eq!(
        header_value_bytes(&gz, "content-encoding").as_deref(),
        Some("gzip")
    );
    assert_eq!(&response_body_bytes(&gz)[..3], &[0x1f, 0x8b, 0x08]);

    let both = get(port, ASSET, &[("Accept-Encoding", "gzip, br")]);
    assert_eq!(
        header_value_bytes(&both, "content-encoding").as_deref(),
        Some("br")
    );

    let refused = get(port, ASSET, &[("Accept-Encoding", "br;q=0, gzip;q=0")]);
    assert_eq!(response_body_bytes(&refused), response_body_bytes(&plain));

    let head =
        send_http_request_bytes_with_headers(port, "HEAD", ASSET, &[("Accept-Encoding", "br")]);
    assert_eq!(
        header_value_bytes(&head, "content-encoding").as_deref(),
        Some("br")
    );
    assert_eq!(
        header_value_bytes(&head, "vary").as_deref(),
        Some("Accept-Encoding")
    );
}

#[test]
fn conditional_get_is_per_representation() {
    let (_guard, port) =
        spawn_and_wait_for_port(Path::new(env!("CARGO_BIN_EXE_dist-server")), None);
    let br = get(port, ASSET, &[("Accept-Encoding", "br")]);
    let br_etag = header_value_bytes(&br, "etag").expect("etag");
    let plain_etag = header_value_bytes(&get(port, ASSET, &[]), "etag").expect("etag");

    let not_modified = get(
        port,
        ASSET,
        &[("Accept-Encoding", "br"), ("If-None-Match", &br_etag)],
    );
    assert_eq!(status_code_bytes(&not_modified), 304);
    assert!(response_body_bytes(&not_modified).is_empty());
    assert_eq!(
        header_value_bytes(&not_modified, "vary").as_deref(),
        Some("Accept-Encoding")
    );
    assert_eq!(header_value_bytes(&not_modified, "content-encoding"), None);

    let other = get(
        port,
        ASSET,
        &[("Accept-Encoding", "br"), ("If-None-Match", &plain_etag)],
    );
    assert_eq!(status_code_bytes(&other), 200);
    assert_eq!(
        header_value_bytes(&other, "content-encoding").as_deref(),
        Some("br")
    );
}

#[test]
fn pages_are_never_compressed() {
    let (_guard, port) =
        spawn_and_wait_for_port(Path::new(env!("CARGO_BIN_EXE_dist-server")), None);
    let page = get(port, "/", &[("Accept-Encoding", "br, gzip")]);
    assert_eq!(status_code_bytes(&page), 200);
    assert_eq!(header_value_bytes(&page, "content-encoding"), None);
    assert_eq!(header_value_bytes(&page, "vary"), None);
    let plain = send_http_request(port, "GET", "/");
    assert_eq!(
        response_body_bytes(&page),
        plain.split("\r\n\r\n").nth(1).unwrap().as_bytes()
    );
}
