//! XSS ペイロードを本文と二重引用符属性値に入れ、写しの描画が core と完全一致することを確認する。
//! エスケープ関数は core のものを呼ぶため、骨格の写し間違いを検出する回帰テストになる。
use bench_node_borrow::{el_cow, el_owned, render_g, text_cow, text_owned, GNode};
use fandhe_frontend_core::{el, render, text};
use std::borrow::Cow;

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

#[test]
fn copies_match_core_for_text_and_attr_contexts() {
    for p in PAYLOADS {
        let core_t = render(&el("p", vec![], vec![text(*p)]));
        let core_a = render(&el("p", vec![("data-x", p)], vec![]));
        assert_eq!(
            render_g(&el_owned("p", vec![], vec![text_owned(*p)])),
            core_t
        );
        assert_eq!(
            render_g(&el_owned("p", vec![("data-x", p)], vec![])),
            core_a
        );
        assert_eq!(render_g(&el_cow("p", vec![], vec![text_cow(*p)])), core_t);
        assert_eq!(
            render_g(&el_cow(
                "p",
                vec![(Cow::Borrowed("data-x"), Cow::Borrowed(*p))],
                vec![]
            )),
            core_a
        );
        assert!(
            !core_t.contains("<script>") && !core_t.contains("<svg"),
            "{core_t}"
        );
        assert_eq!(core_a.matches('"').count(), 2, "{core_a}");
    }
}

#[test]
fn copies_keep_attribute_and_tag_guards() {
    let core = render(&el(
        "div",
        vec![
            ("class", "a\"b'c&d"),
            ("href", "javascript:alert(1)"),
            ("onclick", "x()"),
            ("bad name", "v"),
            ("srcset", "javascript:x 1x"),
            ("src", "/ok.png"),
        ],
        vec![
            el("br", vec![], vec![text("dropped")]),
            el("bad tag", vec![], vec![]),
        ],
    ));
    let proto = render_g(&GNode::Element {
        tag: "div",
        attrs: vec![
            ("class", "a\"b'c&d"),
            ("href", "javascript:alert(1)"),
            ("onclick", "x()"),
            ("bad name", "v"),
            ("srcset", "javascript:x 1x"),
            ("src", "/ok.png"),
        ]
        .into_iter()
        .map(|(k, v)| (Cow::Borrowed(k), Cow::Borrowed(v)))
        .collect(),
        children: vec![
            el_cow("br", vec![], vec![text_cow("dropped")]),
            el_cow("bad tag", vec![], vec![]),
        ],
    });
    assert_eq!(proto, core);
    assert!(!proto.contains("javascript:") && !proto.contains("onclick"));
}
