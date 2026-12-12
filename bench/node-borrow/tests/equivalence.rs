//! 写し（所有版・借用版）の出力が core とバイト単位で一致することを固定する。
use bench_node_borrow::verify::{csr_ok, ssr_ok};
use bench_node_borrow::workload::*;
use bench_node_borrow::{render_g, GNode};
use fandhe_frontend_core::render;

#[test]
fn ssr_outputs_match_core_1k_and_10k() {
    assert!(ssr_ok(1000));
    assert!(ssr_ok(10_000));
}

#[test]
fn ssr_small_and_empty() {
    for n in [0, 1, 3] {
        assert_eq!(render_g(&page_proto(n)), render(&page_core(n)));
        assert_eq!(render_g(&page_owned(n)), render(&page_core(n)));
    }
}

#[test]
fn csr_outputs_match_core_create_and_update() {
    assert!(csr_ok(false));
    assert!(csr_ok(true));
}

#[test]
fn borrowed_data_actually_borrows() {
    let d = row_data(3);
    let tree = page_proto_data(&d);
    let GNode::Element { children, .. } = &tree else {
        panic!("not element")
    };
    assert_eq!(children.len(), 1);
    let rows = csr_rows(false);
    let t = csr_proto_borrowed(&rows).expect("keyed");
    let GNode::Element { attrs, .. } = &t else {
        panic!("not element")
    };
    assert!(attrs
        .iter()
        .all(|(k, v)| matches!(k, std::borrow::Cow::Borrowed(_))
            && matches!(v, std::borrow::Cow::Borrowed(_))));
}

#[test]
fn keyed_copy_rejects_like_core() {
    use bench_node_borrow::{el_owned, keyed_list_g, text_owned, KeyedErr};
    let item = || el_owned("li", vec![], vec![text_owned("x")]);
    let k = |s: &str| s.to_string();
    let attrs = || vec![(k("id"), k("a"))];
    assert_eq!(
        keyed_list_g("ul", attrs(), k("f"), vec![(k(""), item())]).unwrap_err(),
        KeyedErr::EmptyKey(0)
    );
    assert_eq!(
        keyed_list_g(
            "ul",
            attrs(),
            k("f"),
            vec![(k("a"), item()), (k("a"), item())]
        )
        .unwrap_err(),
        KeyedErr::DuplicateKey(1)
    );
    assert_eq!(
        keyed_list_g("ul", attrs(), k("f"), vec![(k("a"), text_owned("t"))]).unwrap_err(),
        KeyedErr::NonElementItem(0)
    );
    assert_eq!(
        keyed_list_g("ul", vec![(k("DATA-KEY"), k("v"))], k("f"), vec![]).unwrap_err(),
        KeyedErr::ReservedAttr
    );
    let many: Vec<_> = (0..4097).map(|i| (i.to_string(), item())).collect();
    assert_eq!(
        keyed_list_g("ul", attrs(), k("f"), many).unwrap_err(),
        KeyedErr::TooManyItems
    );
}
