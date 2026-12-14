//! `ParsedTemplate::adopt` と `TemplateList::from_adopted`（イシュー #4377）の実ブラウザ受け入れテスト。
//!
//! SSR の出力は core の `render_template` の実出力を使い、DOM への投入はテストコードだけが行う。

#![cfg(target_arch = "wasm32")]

use fandhe_frontend_core::{render_template, template, BoundValue, Template};
use fandhe_frontend_wasm_client::{ParsedTemplate, TemplateList, TemplateListError};
use wasm_bindgen_test::*;
use web_sys::{Document, Element};

wasm_bindgen_test_configure!(run_in_browser);

const ROW: Template =
    template!("tr"("class" = bind)[("td"[text])("td"[("a"("href" = bind)[text])])]);
const AREA: Template = template!("div"[("textarea"[text])("p"[text])]);

fn doc() -> Document {
    web_sys::window().unwrap().document().unwrap()
}

fn bound<'b, 'v>(t: &'b Template, vals: &[Option<&'v str>]) -> Vec<Option<BoundValue<'b, 'v>>> {
    t.bindings()
        .iter()
        .zip(vals)
        .map(|(b, v)| v.and_then(|s| b.checked(s)))
        .collect()
}

/// `render_template` の出力を `table > tbody` 経由で投入し、ルート要素を返す。
fn mount_html(html: &str, tag: &str) -> Element {
    let host = doc().create_element("div").unwrap();
    host.set_inner_html(&if tag == "tr" {
        format!("<table><tbody>{html}</tbody></table>")
    } else {
        html.to_owned()
    });
    let found = host.query_selector(tag).unwrap().unwrap();
    doc().body().unwrap().append_child(&host).unwrap();
    found
}

fn ssr(t: &Template, vals: &[Option<&str>]) -> String {
    render_template(t, &bound(t, vals)).unwrap()
}

fn parsed(t: Template) -> ParsedTemplate {
    ParsedTemplate::new(&doc(), t).unwrap()
}

#[wasm_bindgen_test]
fn adopts_matching_ssr_in_place_and_keeps_prev() {
    let vals = [Some("c1"), Some("a<b>"), Some("/x?a=1&b=2"), Some("t\"&")];
    let root = mount_html(&ssr(&ROW, &vals), "tr");
    let p = parsed(ROW);
    let mut inst = p.adopt(&root, &bound(&ROW, &vals)).unwrap().unwrap();
    assert!(root.is_same_node(Some(inst.root())));
    let b = ROW.bindings();
    assert!(!inst.set(b[0].checked("c1").unwrap()).unwrap());
    assert!(!inst.set(b[1].checked("a<b>").unwrap()).unwrap());
    assert!(inst.set(b[1].checked("z").unwrap()).unwrap());
    assert_eq!(
        root.query_selector("td")
            .unwrap()
            .unwrap()
            .text_content()
            .unwrap(),
        "z"
    );
}

#[wasm_bindgen_test]
fn adopts_empty_text_and_missing_attr() {
    let vals = [None, Some(""), Some("/ok"), None];
    let root = mount_html(&ssr(&ROW, &vals), "tr");
    assert!(!root.has_attribute("class"));
    let mut inst = parsed(ROW)
        .adopt(&root, &bound(&ROW, &vals))
        .unwrap()
        .unwrap();
    let b = ROW.bindings();
    // 空の Text として採用され、同値は書かない。属性なしの前回値も保たれる。
    assert!(!inst.set(b[1].checked("").unwrap()).unwrap());
    inst.clear(&b[0]).unwrap();
    assert!(inst.set(b[1].checked("x").unwrap()).unwrap());
    assert_eq!(
        root.query_selector("td")
            .unwrap()
            .unwrap()
            .text_content()
            .unwrap(),
        "x"
    );
}

#[wasm_bindgen_test]
fn adopts_empty_rcdata_text() {
    let vals = [None, Some("p")];
    let root = mount_html(&ssr(&AREA, &vals), "div");
    let mut inst = parsed(AREA)
        .adopt(&root, &bound(&AREA, &vals))
        .unwrap()
        .unwrap();
    let b = AREA.bindings();
    assert!(!inst.set(b[0].checked("").unwrap()).unwrap());
    assert!(inst.set(b[0].checked("hi").unwrap()).unwrap());
    let ta = root.query_selector("textarea").unwrap().unwrap();
    assert_eq!(ta.text_content().unwrap(), "hi");
}

fn assert_mismatch(mutate: impl FnOnce(&Element)) {
    let vals = [Some("c1"), Some("a"), Some("/x"), Some("t")];
    let root = mount_html(&ssr(&ROW, &vals), "tr");
    mutate(&root);
    assert!(parsed(ROW)
        .adopt(&root, &bound(&ROW, &vals))
        .unwrap()
        .is_none());
}

#[wasm_bindgen_test]
fn rejects_injected_attrs() {
    assert_mismatch(|r| r.set_attribute("onclick", "alert(1)").unwrap());
    assert_mismatch(|r| r.set_attribute("data-x", "1").unwrap());
    assert_mismatch(|r| {
        r.query_selector("a")
            .unwrap()
            .unwrap()
            .set_attribute("onmouseover", "x()")
            .unwrap()
    });
}

#[wasm_bindgen_test]
fn rejects_changed_values_children_and_tags() {
    assert_mismatch(|r| r.set_attribute("class", "other").unwrap());
    assert_mismatch(|r| {
        r.query_selector("td")
            .unwrap()
            .unwrap()
            .set_text_content(Some("changed"))
    });
    assert_mismatch(|r| {
        let img = doc().create_element("img").unwrap();
        r.query_selector("a")
            .unwrap()
            .unwrap()
            .append_child(&img)
            .unwrap();
    });
    assert_mismatch(|r| {
        r.query_selector("td").unwrap().unwrap().remove();
    });
    let vals = [Some("c1"), Some("a"), Some("/x"), Some("t")];
    let root = mount_html(&ssr(&ROW, &vals), "tr");
    let other = doc().create_element("section").unwrap();
    assert!(parsed(ROW)
        .adopt(&other, &bound(&ROW, &vals))
        .unwrap()
        .is_none());
    drop(root);
}

#[wasm_bindgen_test]
fn rejects_cr_in_values_as_known_limit() {
    let vals = [Some("c1"), Some("a\r\nb"), Some("/x"), Some("t")];
    let root = mount_html(&ssr(&ROW, &vals), "tr");
    assert!(parsed(ROW)
        .adopt(&root, &bound(&ROW, &vals))
        .unwrap()
        .is_none());
}

#[wasm_bindgen_test]
fn errs_on_count_or_foreign_binding() {
    let vals = [Some("c1"), Some("a"), Some("/x"), Some("t")];
    let root = mount_html(&ssr(&ROW, &vals), "tr");
    let p = parsed(ROW);
    let mut short = bound(&ROW, &vals);
    short.pop();
    assert!(p.adopt(&root, &short).is_err());
    let mut swapped = bound(&ROW, &vals);
    swapped.swap(0, 1);
    assert!(p.adopt(&root, &swapped).is_err());
}

fn rows_html(keys: &[&str]) -> String {
    keys.iter()
        .map(|k| ssr(&ROW, &[Some(k), Some(k), Some("/x"), Some(k)]))
        .collect()
}

fn list_host(keys: &[&str]) -> (Element, Vec<Element>) {
    let tbody = mount_html(&rows_html(keys), "tr").parent_element().unwrap();
    let rows = (0..tbody.children().length())
        .map(|i| tbody.children().item(i).unwrap())
        .collect();
    (tbody, rows)
}

fn adopt_rows(
    p: &ParsedTemplate,
    rows: &[Element],
    keys: &[&str],
) -> Vec<fandhe_frontend_wasm_client::TemplateInstance> {
    rows.iter()
        .zip(keys)
        .map(|(r, k)| {
            p.adopt(r, &bound(&ROW, &[Some(k), Some(k), Some("/x"), Some(k)]))
                .unwrap()
                .unwrap()
        })
        .collect()
}

#[wasm_bindgen_test]
fn from_adopted_takes_over_and_updates() {
    let keys = ["a", "b", "c"];
    let (tbody, rows) = list_host(&keys);
    let p = parsed(ROW);
    let insts = adopt_rows(&p, &rows, &keys);
    let mut list = TemplateList::from_adopted(tbody.clone(), p, &keys, insts).unwrap();
    assert_eq!(list.len(), 3);
    let first = tbody.first_child().unwrap();
    list.update(&doc(), &["c", "a"], |_, _| Ok(())).unwrap();
    assert_eq!(tbody.children().length(), 2);
    assert!(tbody.last_child().unwrap().is_same_node(Some(&first)));
}

#[wasm_bindgen_test]
fn from_adopted_errs_without_touching_dom() {
    let keys = ["a", "b"];
    let (tbody, rows) = list_host(&keys);
    let before = tbody.inner_html();
    // 並びが違う
    let p = parsed(ROW);
    let mut insts = adopt_rows(&p, &rows, &keys);
    insts.reverse();
    assert!(matches!(
        TemplateList::from_adopted(tbody.clone(), p, &keys, insts),
        Err(TemplateListError::Dom(_))
    ));
    // 件数が違う
    let p = parsed(ROW);
    let mut insts = adopt_rows(&p, &rows, &keys);
    insts.pop();
    assert!(TemplateList::from_adopted(tbody.clone(), p, &keys, insts).is_err());
    // キー重複
    let p = parsed(ROW);
    let insts = adopt_rows(&p, &rows, &keys);
    assert!(matches!(
        TemplateList::from_adopted(tbody.clone(), p, &["a", "a"], insts),
        Err(TemplateListError::Key(_))
    ));
    // 行が別のテンプレートから作られている（根の並びは一致する）
    const OTHER: Template = template!("tr"("class" = bind)[("td"[text])]);
    let insts = adopt_rows(&parsed(ROW), &rows, &keys);
    assert!(matches!(
        TemplateList::from_adopted(tbody.clone(), parsed(OTHER), &keys, insts),
        Err(TemplateListError::Dom(_))
    ));
    assert_eq!(tbody.inner_html(), before);
    // 余分な子
    let extra = doc().create_element("tr").unwrap();
    tbody.append_child(&extra).unwrap();
    let before_extra = tbody.inner_html();
    let p = parsed(ROW);
    let insts = adopt_rows(&p, &rows, &keys);
    assert!(TemplateList::from_adopted(tbody.clone(), p, &keys, insts).is_err());
    assert_eq!(tbody.inner_html(), before_extra);
    assert_ne!(before, before_extra);
}

#[wasm_bindgen_test]
fn clear_is_idempotent_for_attr_and_text_but_not_url() {
    let p = parsed(ROW);
    let mut inst = p.instantiate().unwrap();
    let b = ROW.bindings();
    inst.set(b[0].checked("x").unwrap()).unwrap();
    inst.clear(&b[0]).unwrap();
    let root = inst.root().clone();
    // 2 回目の clear は DOM を呼ばない: 外から付けた属性が残る。
    root.set_attribute("class", "external").unwrap();
    inst.clear(&b[0]).unwrap();
    assert_eq!(root.get_attribute("class").unwrap(), "external");
    // URL 属性は毎回外す。
    let a = root.query_selector("a").unwrap().unwrap();
    inst.set(b[2].checked("/ok").unwrap()).unwrap();
    inst.clear(&b[2]).unwrap();
    a.set_attribute("href", "javascript:alert(1)").unwrap();
    inst.clear(&b[2]).unwrap();
    assert!(!a.has_attribute("href"));
}
