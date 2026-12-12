//! 条件付き GET（`ETag` / `If-None-Match` → 304）の実プロセス検証（イシュー #4208）。
//!
//! 1 回目の 200 で得た ETag を送り返すと 304（本文なし）になり、不一致なら 200 と本文が返ることを、
//! 実バイナリへの素の HTTP/1.1 で固定する。

mod support;

use std::path::Path;
use support::{
    response_body, send_http_request, send_http_request_with_headers, spawn_and_wait_for_port,
    status_code,
};

fn header<'a>(response: &'a str, name: &str) -> Option<&'a str> {
    let head = response.split("\r\n\r\n").next()?;
    head.lines().skip(1).find_map(|line| {
        let (k, v) = line.split_once(':')?;
        k.trim().eq_ignore_ascii_case(name).then(|| v.trim())
    })
}

#[test]
fn second_request_with_etag_gets_304_and_mismatch_gets_200() {
    let (_guard, port) =
        spawn_and_wait_for_port(Path::new(env!("CARGO_BIN_EXE_dist-server")), None);

    for path in ["/", "/items/1", "/static/view-transitions.js"] {
        let first = send_http_request(port, "GET", path);
        assert_eq!(status_code(&first), 200, "{path}");
        let etag = header(&first, "etag").expect("200 carries ETag").to_owned();
        let cache_control = header(&first, "cache-control").map(str::to_owned);
        assert!(etag.starts_with('"') && etag.ends_with('"'), "{etag}");
        assert!(!response_body(&first).is_empty());

        let second = send_http_request_with_headers(port, "GET", path, &[("If-None-Match", &etag)]);
        assert_eq!(status_code(&second), 304, "{path}");
        assert!(response_body(&second).is_empty(), "{path}: 304 has no body");
        assert_eq!(header(&second, "etag"), Some(etag.as_str()));
        assert_eq!(
            header(&second, "cache-control").map(str::to_owned),
            cache_control
        );
        assert!(header(&second, "content-type").is_none());

        let head = send_http_request_with_headers(port, "HEAD", path, &[("If-None-Match", &etag)]);
        assert_eq!(status_code(&head), 304, "{path} HEAD");

        let mismatch = send_http_request_with_headers(
            port,
            "GET",
            path,
            &[("If-None-Match", "\"0000000000000000-0\"")],
        );
        assert_eq!(status_code(&mismatch), 200, "{path}");
        assert_eq!(response_body(&mismatch), response_body(&first), "{path}");
        assert_eq!(header(&mismatch, "etag"), Some(etag.as_str()));
    }
}

#[test]
fn not_found_has_no_etag_and_is_never_304() {
    let (_guard, port) =
        spawn_and_wait_for_port(Path::new(env!("CARGO_BIN_EXE_dist-server")), None);
    let r = send_http_request_with_headers(port, "GET", "/no-such-page", &[("If-None-Match", "*")]);
    assert_eq!(status_code(&r), 404);
    assert!(header(&r, "etag").is_none());
}
