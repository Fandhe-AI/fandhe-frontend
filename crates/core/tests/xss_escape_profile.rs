//! `EscapeProfile`（Strict / Minimal）の XSS 回帰テスト。
//!
//! 両プロファイルで同じコーパスを SSR（`render_with` の戻り値）・SSG（ファイル書き出し→読み戻し）の
//! 経路に通す。Strict の出力が `render()` と一致すること、URL・srcset・`on*`・属性名の判定が
//! プロファイルに依存しないことも固定する。削除・弱体化・`#[ignore]` 化は禁止。

use fandhe_frontend_core::{el, raw_html, render, render_with, text, EscapeProfile, Node};

const PAYLOADS: &[&str] = &[
    "<script>alert('xss')</script><img src=x onerror=alert(1)>",
    "<svg onload=alert(1)>",
    "<iframe src=\"javascript:alert(1)\"></iframe>",
    "\"><script>alert(1)</script>",
    "' onmouseover='alert(1)",
    "&lt;script&gt;",
    "日本語<script>alert('侵入')</script>絵文字🎉",
    "<script>alert('xss')</script>",
    "<img src=x onerror=alert(1)>",
    "&amp;lt;",
    "</title><script>alert(1)</script>",
    "こんにちは<script>alert(1)</script>世界",
];

const PROFILES: [EscapeProfile; 2] = [EscapeProfile::Strict, EscapeProfile::Minimal];

fn decode(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&amp;", "&")
}

fn no_raw_tags(html: &str) -> bool {
    ["<script", "<img", "<svg", "<iframe"]
        .iter()
        .all(|t| !html.contains(t))
}

fn ssg_round_trip(html: &str, name: &str) -> String {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("fandhe-xss-profile-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("出力先の作成に失敗した");
    let file = dir.join("index.html");
    std::fs::write(&file, html).expect("書き出しに失敗した");
    let back = std::fs::read_to_string(&file).expect("読み戻しに失敗した");
    let _ = std::fs::remove_dir_all(&dir);
    back
}

fn text_ok(html: &str, payload: &str) -> bool {
    let Some(inner) = html
        .strip_prefix("<p>")
        .and_then(|h| h.strip_suffix("</p>"))
    else {
        return false;
    };
    !inner.contains('<') && no_raw_tags(html) && decode(inner) == payload
}

fn attr_ok(html: &str, payload: &str) -> bool {
    let Some(rest) = html.strip_prefix("<p data-x=\"") else {
        return false;
    };
    let Some(end) = rest.find('"') else {
        return false;
    };
    let (value, tail) = rest.split_at(end);
    tail == "\"></p>"
        && !value.contains('<')
        && !value.contains('"')
        && html.matches("=\"").count() == 1
        && no_raw_tags(html)
        && decode(value) == payload
}

#[test]
fn xss_corpus_text_context_is_neutralized_on_ssr_and_ssg_for_both_profiles() {
    for profile in PROFILES {
        for (i, p) in PAYLOADS.iter().enumerate() {
            let html = render_with(&el("p", vec![], vec![text(*p)]), profile);
            assert!(text_ok(&html, p), "{profile:?} SSR text: {p:?} -> {html}");
            let back = ssg_round_trip(&html, &format!("t{i}"));
            assert!(text_ok(&back, p), "{profile:?} SSG text: {p:?} -> {back}");
        }
    }
}

#[test]
fn xss_corpus_double_quoted_attr_context_is_neutralized_on_ssr_and_ssg_for_both_profiles() {
    for profile in PROFILES {
        for (i, p) in PAYLOADS.iter().enumerate() {
            let html = render_with(&el("p", vec![("data-x", *p)], vec![]), profile);
            assert!(attr_ok(&html, p), "{profile:?} SSR attr: {p:?} -> {html}");
            let back = ssg_round_trip(&html, &format!("a{i}"));
            assert!(attr_ok(&back, p), "{profile:?} SSG attr: {p:?} -> {back}");
        }
    }
}

#[test]
fn escape_minimal_representative_outputs_are_exact() {
    let t = el("p", vec![("title", "a\"b'c&d")], vec![text("<x>\"y'z&")]);
    assert_eq!(
        render_with(&t, EscapeProfile::Minimal),
        "<p title=\"a&quot;b'c&amp;d\">&lt;x&gt;\"y'z&amp;</p>"
    );
    assert_eq!(
        render_with(&t, EscapeProfile::Strict),
        "<p title=\"a&quot;b&#x27;c&amp;d\">&lt;x&gt;&quot;y&#x27;z&amp;</p>"
    );
}

#[test]
fn escape_minimal_script_and_style_text_cannot_close_the_element() {
    let t = el("script", vec![], vec![text("</script><b>")]);
    assert_eq!(
        render_with(&t, EscapeProfile::Minimal),
        "<script>&lt;/script&gt;&lt;b&gt;</script>"
    );
}

#[expect(
    clippy::disallowed_methods,
    reason = "ESCAPE-REVIEWED: raw_html が両プロファイルで素通しされることの固定。固定の無害な文字列のみを渡す"
)]
fn guarded_tree() -> Node {
    el(
        "div",
        vec![
            ("href", "javascript:alert(1)"),
            ("src", "JaVaScRiPt:alert(1)"),
            ("srcset", "ok.png 1x, javascript:alert(1) 2x"),
            ("onclick", "alert(1)"),
            ("bad name", "x"),
            ("a=b", "x"),
            ("data-ok", "v'v"),
        ],
        vec![
            el("a", vec![("href", "https://example.com/?a=1&b=2")], vec![]),
            el("br", vec![], vec![text("dropped")]),
            el("bad tag", vec![], vec![text("dropped")]),
            raw_html("<b>raw</b>"),
        ],
    )
}

#[test]
fn escape_url_srcset_event_attr_name_and_tag_guards_are_profile_independent() {
    let strict = render_with(&guarded_tree(), EscapeProfile::Strict);
    let minimal = render_with(&guarded_tree(), EscapeProfile::Minimal);
    for html in [&strict, &minimal] {
        assert!(!html.contains("javascript"), "{html}");
        assert!(!html.contains("onclick"), "{html}");
        assert!(!html.contains("bad name"), "{html}");
        assert!(!html.contains("dropped"), "{html}");
        assert!(html.contains("<b>raw</b>"), "{html}");
        assert!(
            html.contains("href=\"https://example.com/?a=1&amp;b=2\""),
            "{html}"
        );
    }
    assert!(strict.contains("data-ok=\"v&#x27;v\""));
    assert!(minimal.contains("data-ok=\"v'v\""));
}

#[test]
fn escape_strict_profile_is_byte_identical_to_render() {
    let trees = [
        guarded_tree(),
        el("p", vec![], vec![text("<&>\"'日本語🎉")]),
        Node::Text("<b>".to_string()),
        el(
            "ul",
            vec![],
            (0..50)
                .map(|i| {
                    el(
                        "li",
                        vec![("data-i", "a\"b")],
                        vec![text(format!("row <{i}> & 'q'"))],
                    )
                })
                .collect(),
        ),
    ];
    for t in &trees {
        assert_eq!(render(t), render_with(t, EscapeProfile::Strict));
    }
    assert_eq!(EscapeProfile::default(), EscapeProfile::Strict);
}

#[test]
fn escape_strict_render_output_matches_golden_literal() {
    let t = el(
        "p",
        vec![("title", "a\"b'c<>&")],
        vec![text("x<y>&\"'"), el("br", vec![], vec![])],
    );
    assert_eq!(
        render(&t),
        "<p title=\"a&quot;b&#x27;c&lt;&gt;&amp;\">x&lt;y&gt;&amp;&quot;&#x27;<br></p>"
    );
}
