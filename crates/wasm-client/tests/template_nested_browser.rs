//! 子一覧（`rows` の置き場）の実体化・更新・採用の実ブラウザ受け入れテスト（イシュー #4434）。

#![cfg(target_arch = "wasm32")]

use fandhe_frontend_core::{template, BoundValue, HtmlWriter, Template};
use fandhe_frontend_wasm_client::{ParsedTemplate, TemplateInstance, TemplateList};
use wasm_bindgen_test::*;
use web_sys::{Document, Element};

wasm_bindgen_test_configure!(run_in_browser);

const GROUP: Template = template!("li"[text("ul"[rows])]);
const ITEM: Template = template!("li"[("a"("href" = bind)[text])]);

fn doc() -> Document {
    web_sys::window().unwrap().document().unwrap()
}

fn parsed(t: Template) -> ParsedTemplate {
    ParsedTemplate::new(&doc(), t).unwrap()
}

fn item_vals<'v>(href: &'v str, label: &'v str) -> Vec<Option<BoundValue<'static, 'v>>> {
    let b = ITEM.bindings();
    vec![b[0].checked(href), b[1].checked(label)]
}

fn fill_item(
    inst: &mut TemplateInstance,
    href: &str,
    label: &str,
) -> Result<(), wasm_bindgen::JsValue> {
    let b = ITEM.bindings();
    if let Some(v) = b[0].checked(href) {
        inst.set(v)?;
    } else {
        inst.clear(&b[0])?;
    }
    inst.set(b[1].checked(label).unwrap())?;
    Ok(())
}

fn slot_html(group: &TemplateInstance) -> String {
    group.root().first_element_child().unwrap().inner_html()
}

#[wasm_bindgen_test]
fn children_update_inside_slot_and_follow_parent_reorder() {
    let (pg, pi) = (parsed(GROUP), parsed(ITEM));
    let host = doc().create_element("ul").unwrap();
    let mut outer = TemplateList::new(host.clone(), pg.clone());
    let doc = doc();
    let data = [("g1", vec!["a", "b"]), ("g2", vec!["c"])];
    let render = |outer: &mut TemplateList, data: &[(&str, Vec<&str>)]| {
        let keys: Vec<&str> = data.iter().map(|d| d.0).collect();
        outer
            .update(&doc, &keys, |i, row| {
                row.set(GROUP.bindings()[0].checked(data[i].0).unwrap())?;
                let ck: Vec<&str> = data[i].1.clone();
                row.update_children(&doc, &pi, &ck, |j, c| {
                    fill_item(c, "/x", ck_label(&data[i].1, j))
                })
                .map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))
            })
            .unwrap();
    };
    fn ck_label<'a>(v: &[&'a str], j: usize) -> &'a str {
        v[j]
    }
    render(&mut outer, &data);
    assert_eq!(host.children().length(), 2);
    let first_child = outer.rows()[0].child_list().unwrap().rows()[0]
        .root()
        .clone();
    let first_row = outer.rows()[0].root().clone();
    // 親を並べ替え、子を足す。
    let data2 = [("g2", vec!["c"]), ("g1", vec!["a", "b", "d"])];
    render(&mut outer, &data2);
    assert!(host
        .children()
        .item(1)
        .unwrap()
        .is_same_node(Some(&first_row)));
    let g1 = &outer.rows()[1];
    assert_eq!(g1.child_list().unwrap().len(), 3);
    assert!(g1.child_list().unwrap().rows()[0]
        .root()
        .is_same_node(Some(&first_child)));
    assert_eq!(slot_html(g1).matches("<li>").count(), 3);
    assert_eq!(slot_html(&outer.rows()[0]).matches("<li>").count(), 1);
}

#[wasm_bindgen_test]
fn update_children_rejects_duplicate_keys_without_touching_dom() {
    let (pg, pi) = (parsed(GROUP), parsed(ITEM));
    let mut g = pg.instantiate().unwrap();
    g.update_children(&doc(), &pi, &["a"], |_, c| fill_item(c, "/x", "t"))
        .unwrap();
    let before = slot_html(&g);
    assert!(g
        .update_children(&doc(), &pi, &["a", "a"], |_, _| Ok(()))
        .is_err());
    assert_eq!(slot_html(&g), before);
    // 置き場の無い雛形・入れ子の不可は Err。
    let mut item = pi.instantiate().unwrap();
    assert!(item
        .update_children(&doc(), &pi, &["a"], |_, _| Ok(()))
        .is_err());
}

#[wasm_bindgen_test]
fn first_update_children_failure_keeps_slot_and_template_unset() {
    const OTHER: Template = template!("li"[text]);
    let (pg, pi) = (parsed(GROUP), parsed(ITEM));
    let mut g = pg.instantiate().unwrap();
    let slot = g.root().first_element_child().unwrap();
    slot.set_text_content(Some("ssr"));
    assert!(g
        .update_children(&doc(), &pi, &["a", "a"], |_, _| Ok(()))
        .is_err());
    // 置き場は空にされず、子一覧も作られない。
    assert_eq!(slot.text_content().as_deref(), Some("ssr"));
    assert!(g.child_list().is_none());
    // 雛形は固定されていないので、別の有効な雛形で作り直せる。
    let po = parsed(OTHER);
    g.update_children(&doc(), &po, &["a"], |_, c| {
        c.set(OTHER.bindings()[0].checked("t").unwrap()).map(|_| ())
    })
    .unwrap();
    assert_eq!(g.child_list().unwrap().len(), 1);
}

#[wasm_bindgen_test]
fn xss_child_text_is_never_parsed_as_markup() {
    let (pg, pi) = (parsed(GROUP), parsed(ITEM));
    let mut g = pg.instantiate().unwrap();
    g.update_children(&doc(), &pi, &["a"], |_, c| {
        fill_item(c, "/x", "<img src=x onerror=alert(1)>")
    })
    .unwrap();
    let slot = g.root().first_element_child().unwrap();
    assert!(slot.query_selector("img").unwrap().is_none());
    // 危険な URL は書かれず Err。
    let r = g.update_children(&doc(), &pi, &["a"], |_, c| {
        let b = ITEM.bindings();
        assert!(b[0].checked("javascript:alert(1)").is_none());
        c.clear(&b[0])
    });
    assert!(r.is_ok());
    assert!(slot.query_selector("a[href]").unwrap().is_none());
}

fn ssr(group: &str, rows: &[(&str, &str)]) -> String {
    let mut w = HtmlWriter::new();
    let parent = [GROUP.bindings()[0].checked(group)];
    let vals: Vec<_> = rows.iter().map(|(h, l)| item_vals(h, l)).collect();
    w.template_nested(&GROUP, &parent, &ITEM, &vals).unwrap();
    w.finish()
}

fn mount(html: &str) -> Element {
    let host = doc().create_element("ul").unwrap();
    host.set_inner_html(html);
    doc().body().unwrap().append_child(&host).unwrap();
    host.first_element_child().unwrap()
}

#[wasm_bindgen_test]
fn adopt_nested_keeps_nodes_and_rejects_tampering() {
    let (pg, pi) = (parsed(GROUP), parsed(ITEM));
    let rows = [("/a", "x"), ("/b", "")];
    let vals: Vec<_> = rows.iter().map(|(h, l)| item_vals(h, l)).collect();
    let parent = [GROUP.bindings()[0].checked("g")];
    let root = mount(&ssr("g", &rows));
    let slot_child = root
        .first_element_child()
        .unwrap()
        .first_element_child()
        .unwrap();
    let mut inst = pg
        .adopt_nested(&root, &parent, &pi, &["k1", "k2"], &vals)
        .unwrap()
        .expect("adopted");
    assert!(inst.root().is_same_node(Some(&root)));
    let list = inst.child_list().unwrap();
    assert_eq!(list.len(), 2);
    assert!(list.rows()[0].root().is_same_node(Some(&slot_child)));
    // 続く更新は差分だけで、既存の行ノードは残る。
    inst.update_children(&doc(), &pi, &["k1", "k2", "k3"], |j, c| {
        fill_item(c, "/z", ["x", "", "n"][j]).or(Ok(()))
    })
    .unwrap();
    assert!(inst.child_list().unwrap().rows()[0]
        .root()
        .is_same_node(Some(&slot_child)));
    assert_eq!(inst.child_list().unwrap().len(), 3);

    // 行数・内容・追加属性の改ざんは採用しない。
    let few = mount(&ssr("g", &rows[..1]));
    assert!(pg
        .adopt_nested(&few, &parent, &pi, &["k1", "k2"], &vals)
        .unwrap()
        .is_none());
    let tampered = mount(&ssr("g", &rows));
    tampered
        .first_element_child()
        .unwrap()
        .first_element_child()
        .unwrap()
        .set_attribute("data-x", "1")
        .unwrap();
    assert!(pg
        .adopt_nested(&tampered, &parent, &pi, &["k1", "k2"], &vals)
        .unwrap()
        .is_none());
    let changed = mount(&ssr("g", &[("/a", "CHANGED"), ("/b", "")]));
    assert!(pg
        .adopt_nested(&changed, &parent, &pi, &["k1", "k2"], &vals)
        .unwrap()
        .is_none());
    // キーの不正は Err。DOM が合わなくても `Ok(None)` より先に Err を返し、DOM に触れない。
    let ok = mount(&ssr("g", &rows));
    assert!(pg
        .adopt_nested(&ok, &parent, &pi, &["k", "k"], &vals)
        .is_err());
    let few = mount(&ssr("g", &rows[..1]));
    let before = few.outer_html();
    assert!(pg
        .adopt_nested(&few, &parent, &pi, &["k", "k"], &vals)
        .is_err());
    assert_eq!(few.outer_html(), before);
}
