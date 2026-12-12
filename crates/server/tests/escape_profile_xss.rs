//! `EscapeProfile` を選ぶ SSR・SSG 入口の XSS 回帰テスト（削除・弱体化禁止）。
use fandhe_frontend_app::{Item, Loader};
use fandhe_frontend_core::{el, text, EscapeProfile};
use fandhe_frontend_server::ssg::{generate_pages_with_profile, generate_with_profile};
use fandhe_frontend_server::ssr::{respond_with, respond_with_profile};
use std::convert::Infallible;
use std::fs;

include!("support/temp_dir.rs");

const PAYLOAD: &str = "<script>alert('x')</script>\"><img src=x onerror=alert(1)>";

struct EvilList;
impl Loader for EvilList {
    type Input = ();
    type Output = Vec<Item>;
    type Error = Infallible;
    fn load(&self, _: &()) -> Result<Vec<Item>, Infallible> {
        Ok(vec![Item {
            id: "a1".into(),
            title: PAYLOAD.into(),
            body: PAYLOAD.into(),
        }])
    }
}
struct EvilDetail;
impl Loader for EvilDetail {
    type Input = String;
    type Output = Option<Item>;
    type Error = Infallible;
    fn load(&self, id: &String) -> Result<Option<Item>, Infallible> {
        Ok((id == "a1").then(|| Item {
            id: "a1".into(),
            title: PAYLOAD.into(),
            body: PAYLOAD.into(),
        }))
    }
}

fn assert_safe(html: &str) {
    assert!(!html.contains("<script>alert"), "{html}");
    assert!(!html.contains("<img src=x"), "{html}");
    assert!(html.contains("&lt;script&gt;"), "{html}");
}

#[test]
fn xss_ssr_profiles_neutralize_payloads_and_strict_matches_default() {
    for path in ["/", "/items/a1"] {
        for profile in [EscapeProfile::Strict, EscapeProfile::Minimal] {
            let r = respond_with_profile(&EvilList, &EvilDetail, path, profile).unwrap();
            assert_eq!(r.status, 200);
            assert_safe(&r.body);
        }
        let d = respond_with(&EvilList, &EvilDetail, path).unwrap();
        let s = respond_with_profile(&EvilList, &EvilDetail, path, EscapeProfile::Strict).unwrap();
        assert_eq!(d.body, s.body);
    }
}

#[test]
fn xss_ssg_output_equals_ssr_body_for_both_profiles() {
    for (n, profile) in [EscapeProfile::Strict, EscapeProfile::Minimal]
        .into_iter()
        .enumerate()
    {
        let dir = TempDir::new(&format!("escape-profile-{n}"));
        generate_with_profile(&EvilList, &EvilDetail, &dir.0, profile).unwrap();
        for (path, file) in [("/", "index.html"), ("/items/a1", "items/a1/index.html")] {
            let written = fs::read_to_string(dir.0.join(file)).unwrap();
            let ssr = respond_with_profile(&EvilList, &EvilDetail, path, profile).unwrap();
            assert_eq!(written, ssr.body);
            assert_safe(&written);
        }
    }
}

#[test]
fn xss_generate_pages_with_profile_neutralizes_payloads() {
    for (n, profile) in [EscapeProfile::Strict, EscapeProfile::Minimal]
        .into_iter()
        .enumerate()
    {
        let dir = TempDir::new(&format!("escape-pages-{n}"));
        let pages = vec![(
            "/p".to_string(),
            el("p", vec![("title", PAYLOAD)], vec![text(PAYLOAD)]),
        )];
        generate_pages_with_profile(&pages, &dir.0, profile).unwrap();
        let html = fs::read_to_string(dir.0.join("p/index.html")).unwrap();
        assert_safe(&html);
        assert!(!html.contains("title=\"<"), "{html}");
        assert!(html.contains("title=\"&lt;script&gt;"), "{html}");
    }
}
