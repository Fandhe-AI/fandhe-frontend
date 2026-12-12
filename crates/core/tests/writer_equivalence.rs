//! writer 版の束縛点・keyed が Node 経路とバイト単位で一致し、失敗時に何も残さないことを固定する。

use fandhe_frontend_core::keyed::{keyed_list, write_keyed_list, KeyedItem, KeyedListError};
use fandhe_frontend_core::{bind_text, el, render, text, write_bind_text, HtmlWriter};

const PAYLOAD: &str = "<script>alert(1)</script>\"'&";

#[test]
fn bind_text_matches_node_output() {
    let attrs: &[(&'static str, &str)] = &[
        ("class", PAYLOAD),
        ("data-bind-text", "stale"),
        ("onclick", "x()"),
        ("href", "javascript:alert(1)"),
    ];
    for tag in ["span", "br", "a b"] {
        let node = bind_text(tag, attrs.to_vec(), "f", PAYLOAD);
        let mut w = HtmlWriter::new();
        write_bind_text(&mut w, tag, attrs, "f", PAYLOAD);
        assert_eq!(w.finish(), render(&node), "tag={tag}");
    }
}

type Row = (String, String);

fn rows() -> Vec<Row> {
    vec![
        ("a".into(), PAYLOAD.into()),
        (PAYLOAD.into(), "b".into()),
        ("c".into(), "c".into()),
    ]
}

#[test]
fn keyed_list_matches_node_output() {
    let rows = rows();
    for parent in ["ul", "br", "a b"] {
        let items = rows
            .iter()
            .map(|(k, v)| {
                (
                    k.clone(),
                    el(
                        "li",
                        vec![("class", v.as_str()), ("src", "javascript:1")],
                        vec![text(v.as_str()), el("br", vec![], vec![text("x")])],
                    ),
                )
            })
            .collect();
        let node = keyed_list(parent, vec![("id", PAYLOAD)], "rows", items).unwrap();
        let mut w = HtmlWriter::new();
        write_keyed_list(
            &mut w,
            parent,
            &[("id", PAYLOAD)],
            "rows",
            &rows,
            |r| &r.0,
            |it, r| {
                it.element("li", &[("class", &r.1), ("src", "javascript:1")], |w| {
                    w.text(&r.1);
                    w.element("br", &[], |w| w.text("x"));
                });
            },
        )
        .unwrap();
        assert_eq!(w.finish(), render(&node), "parent={parent}");
    }
}

fn node_err(rows: &[Row], parent: &[(&str, &str)]) -> KeyedListError {
    let items = rows
        .iter()
        .map(|(k, v)| (k.clone(), el("li", vec![], vec![text(v.as_str())])))
        .collect();
    keyed_list("ul", parent.to_vec(), "rows", items).unwrap_err()
}

fn writer_err(rows: &[Row], parent: &[(&'static str, &str)]) -> (KeyedListError, String) {
    let mut w = HtmlWriter::new();
    w.text("before");
    let e = write_keyed_list(
        &mut w,
        "ul",
        parent,
        "rows",
        rows,
        |r| &r.0,
        |it, r| {
            it.element("li", &[], |w| w.text(&r.1));
        },
    )
    .unwrap_err();
    (e, w.finish())
}

#[test]
fn errors_match_and_roll_back() {
    let dup = vec![("a".into(), "1".into()), ("a".into(), "2".into())];
    let empty = vec![("a".into(), "1".into()), (String::new(), "2".into())];
    for r in [dup, empty] {
        let (e, out) = writer_err(&r, &[]);
        assert_eq!(e, node_err(&r, &[]));
        assert_eq!(out, "before");
    }
    let ok = vec![("a".to_string(), "1".to_string())];
    let (e, out) = writer_err(&ok, &[("DATA-BIND-LIST", "x")]);
    assert_eq!(e, node_err(&ok, &[("DATA-BIND-LIST", "x")]));
    assert_eq!(out, "before");
}

#[test]
fn item_level_violations_roll_back() {
    let rows = rows();
    type Case = (&'static str, fn(&mut KeyedItem<'_>));
    let cases: [Case; 3] = [
        ("reserved", |it| {
            it.element("li", &[("DATA-KEY", "x")], |_| {})
        }),
        ("none", |_| {}),
        ("two", |it| {
            it.element("li", &[], |_| {});
            it.element("li", &[], |_| {});
        }),
    ];
    for (name, f) in cases {
        let mut w = HtmlWriter::new();
        w.text("before");
        let e = write_keyed_list(&mut w, "ul", &[], "rows", &rows, |r| &r.0, |it, _| f(it))
            .unwrap_err();
        match (name, e) {
            ("reserved", KeyedListError::ReservedAttr { attr: "data-key" }) => {}
            ("none" | "two", KeyedListError::NonElementItem { index: 0 }) => {}
            (n, e) => panic!("{n}: {e:?}"),
        }
        assert_eq!(w.finish(), "before", "{name}");
    }
}
