//! Speculation Rules 配信の実プロセス検証（イシュー #4210）。
//!
//! `FANDHE_FRONTEND_SPECULATION_RULES` の各値で、`Speculation-Rules` ヘッダとルール JSON の有無、
//! 不正値での fail-closed 起動失敗を実バイナリへの素の HTTP/1.1 で固定する。

mod support;

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;
use support::{
    response_body, send_http_request, spawn_with_bind_addr_and_env, status_code, wait_with_timeout,
};

const BIN: &str = env!("CARGO_BIN_EXE_dist-server");

fn header<'a>(response: &'a str, name: &str) -> Option<&'a str> {
    let head = response.split("\r\n\r\n").next()?;
    head.lines().skip(1).find_map(|line| {
        let (k, v) = line.split_once(':')?;
        k.trim().eq_ignore_ascii_case(name).then(|| v.trim())
    })
}

fn port_of(addr: &str) -> u16 {
    addr.rsplit(':')
        .next()
        .and_then(|p| p.parse().ok())
        .expect("port")
}

#[test]
fn prerender_mode_advertises_rules_via_header_and_serves_json() {
    let (_guard, addr) = spawn_with_bind_addr_and_env(
        Path::new(BIN),
        None,
        "127.0.0.1:0",
        &[("FANDHE_FRONTEND_SPECULATION_RULES", "prerender")],
    );
    let port = port_of(&addr);

    let head = send_http_request(port, "HEAD", "/");
    assert_eq!(status_code(&head), 200);
    assert_eq!(
        header(&head, "speculation-rules"),
        Some("\"/speculation-rules.json\"")
    );
    assert_ne!(header(&head, "cache-control"), Some("no-store"));

    let rules = send_http_request(port, "GET", "/speculation-rules.json");
    assert_eq!(status_code(&rules), 200);
    assert_eq!(
        header(&rules, "content-type"),
        Some("application/speculationrules+json")
    );
    assert!(response_body(&rules).starts_with("{\"prerender\":["));
    assert!(header(&rules, "speculation-rules").is_none());
}

#[test]
fn unset_mode_emits_no_header_and_no_rules_route() {
    let (_guard, addr) = spawn_with_bind_addr_and_env(Path::new(BIN), None, "127.0.0.1:0", &[]);
    let port = port_of(&addr);
    let head = send_http_request(port, "HEAD", "/");
    assert!(header(&head, "speculation-rules").is_none());
    let rules = send_http_request(port, "GET", "/speculation-rules.json");
    assert_eq!(status_code(&rules), 404);
}

#[test]
fn invalid_mode_fails_closed_without_echoing_the_value() {
    let mut child = Command::new(BIN)
        .env("FANDHE_FRONTEND_BIND_ADDR", "127.0.0.1:0")
        .env("FANDHE_FRONTEND_SPECULATION_RULES", "bogus-value-xyz")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    let status = wait_with_timeout(&mut child, Duration::from_secs(5));
    assert!(!status.success());
    let mut err = String::new();
    std::io::Read::read_to_string(&mut child.stderr.take().unwrap(), &mut err).unwrap();
    assert!(err.contains("FANDHE_FRONTEND_SPECULATION_RULES"));
    assert!(!err.contains("bogus-value-xyz"));
}
