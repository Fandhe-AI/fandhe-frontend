//! `page_shell` が参照する module script が dist-server から 200 で配信されることの回帰試験（イシュー #4260）。
//!
//! 参照 URL は HTML から抜き出す（Embedded モードではハッシュ付き URL へ書き換わるため固定しない）。

use fandhe_frontend_app::{demo_items, HYDRATE_JS, HYDRATE_JS_PATH};
use fandhe_frontend_dist_server::encoding::AcceptEncoding;
use fandhe_frontend_dist_server::routes;
use fandhe_frontend_dist_server::speculation::SpeculationMode;

fn get(path: &str) -> routes::RouteResponse {
    routes::route_request(path, AcceptEncoding::IDENTITY, SpeculationMode::Off)
}

fn script_srcs(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(i) = rest.find("<script") {
        rest = &rest[i + "<script".len()..];
        let tag = &rest[..rest.find('>').expect("script タグが閉じること")];
        if let Some(j) = tag.find("src=\"") {
            let v = &tag[j + 5..];
            out.push(v[..v.find('"').expect("src が閉じること")].to_string());
        }
    }
    out
}

fn html_of(path: &str) -> String {
    let r = get(path);
    String::from_utf8(r.body).expect("HTML は UTF-8")
}

#[test]
fn referenced_scripts_are_served_with_hydrate_body() {
    let mut paths = vec!["/".to_string()];
    paths.extend(demo_items().iter().map(|i| format!("/items/{}", i.id)));
    let mut seen = 0;
    for page in &paths {
        for src in script_srcs(&html_of(page)) {
            let r = get(&src);
            assert_eq!(r.status, 200, "{page} が参照する {src} が 200 でない");
            assert_eq!(r.content_type, "text/javascript; charset=utf-8");
            assert_eq!(r.body, HYDRATE_JS.as_bytes());
            seen += 1;
        }
    }
    assert!(seen > 0, "script を持つページが 1 件以上あること");
}

#[test]
fn logical_hydrate_path_is_served() {
    let r = get(HYDRATE_JS_PATH);
    assert_eq!(r.status, 200);
    assert_eq!(r.content_type, "text/javascript; charset=utf-8");
    assert_eq!(r.body, HYDRATE_JS.as_bytes());
}

#[test]
fn pages_without_hydration_targets_emit_no_script() {
    for page in ["/items/__no_such_id__", "/__no_such_route__"] {
        let html = html_of(page);
        assert!(!html.contains("<script"), "{page} に script が出ている");
    }
}

#[test]
fn link_header_is_set_only_for_hydrating_pages_when_wasm_is_embedded() {
    use fandhe_frontend_dist_server::preload::LINK_HEADER_VALUE;
    let wasm_embedded = cfg!(wasm_assets_embedded);
    let hydrating = get("/items/1");
    let expected = wasm_embedded.then_some(LINK_HEADER_VALUE);
    assert_eq!(hydrating.link, expected);
    // 本文の script 参照は preload の有無に関わらず従来どおり。
    assert!(html_of("/items/1").contains("<script"));
    for page in [
        "/items/__no_such_id__",
        "/__no_such_route__",
        HYDRATE_JS_PATH,
    ] {
        assert_eq!(get(page).link, None, "{page}");
    }
}
