//! `form` の部品の `name`・`id` が自分のプロパティを隠しても、雛形の作成・一括作成の対象外の確認・
//! ハイドレーションでの採用・一覧の照合が、正しい node へ値を書く実ブラウザ回帰テスト。
//!
//! `HTMLFormElement` は、部品の名前と同じ名前のプロパティで部品を返す（`form.nextSibling` が組み込みの
//! 値でなく `<button name="nextSibling">` になる）。走査に使うプロパティ名のすべてを部品の名前にして確かめる。

#![cfg(target_arch = "wasm32")]

use fandhe_frontend_core::{render_template, template, BoundValue, Template};
use fandhe_frontend_wasm_client::{
    ParsedTemplate, TemplateInstance, TemplateList, TemplateListError,
};
use wasm_bindgen::JsValue;
use wasm_bindgen_test::*;
use web_sys::{Document, Element};

wasm_bindgen_test_configure!(run_in_browser);

/// 部品の名前にする、走査・照合・除去で読むプロパティ名とメソッド名。
const NAMES: [&str; 20] = [
    "firstChild",
    "nextSibling",
    "parentNode",
    "parentElement",
    "ownerDocument",
    "lastChild",
    "previousSibling",
    "childNodes",
    "children",
    "firstElementChild",
    "nextElementSibling",
    "nodeType",
    "nodeValue",
    "textContent",
    "tagName",
    "localName",
    "isConnected",
    "remove",
    "isSameNode",
    "isEqualNode",
];

/// 名前ごとの雛形 4 つ。部品の名前は `name` と `id` の両方で試す。
/// 根が `form`、`form` が根の兄弟の前、`form` の中に束縛点と部品が混ざる、`form` が入れ子の奥。
macro_rules! shapes {
    ($n:literal) => {
        [
            template!("form"[("i"[text]) ("button"("name" = $n)[]) ("b"[text])]),
            template!("div"[("form"[("button"("id" = $n)[])]) ("span"[text]) ("em"[text])]),
            template!("div"[("form"[("i"[text]) ("button"("name" = $n)[]) ("b"[text])]) ("span"[text])]),
            template!("div"[("section"[("form"[("button"("name" = $n)[])]) ("span"[text])]) ("em"[text])]),
        ]
    };
}

const SHAPES: [[Template; 4]; 20] = [
    shapes!("firstChild"),
    shapes!("nextSibling"),
    shapes!("parentNode"),
    shapes!("parentElement"),
    shapes!("ownerDocument"),
    shapes!("lastChild"),
    shapes!("previousSibling"),
    shapes!("childNodes"),
    shapes!("children"),
    shapes!("firstElementChild"),
    shapes!("nextElementSibling"),
    shapes!("nodeType"),
    shapes!("nodeValue"),
    shapes!("textContent"),
    shapes!("tagName"),
    shapes!("localName"),
    shapes!("isConnected"),
    shapes!("remove"),
    shapes!("isSameNode"),
    shapes!("isEqualNode"),
];

fn doc() -> Document {
    web_sys::window().unwrap().document().unwrap()
}

fn keys(prefix: &str, n: usize) -> Vec<String> {
    (0..n).map(|i| format!("{prefix}{i}")).collect()
}

/// 行 `key` の `b` 番目の束縛の値。
fn value(key: &str, b: usize, gen: usize) -> String {
    format!("{key}.{b}.{gen};")
}

/// 一覧の見た目の文字列（行ごとに、束縛の値を文書順に連結）。
fn expected(t: &Template, keys: &[String], gen: usize) -> String {
    keys.iter()
        .flat_map(|k| (0..t.bindings().len()).map(move |b| value(k, b, gen)))
        .collect()
}

fn fill<'a>(
    keys: &'a [String],
    gen: usize,
) -> impl FnMut(usize, &mut TemplateInstance) -> Result<(), JsValue> + 'a {
    move |i, row| {
        for (b, binding) in row.bindings().iter().enumerate() {
            row.set_at(b, binding.checked(&value(&keys[i], b, gen)).unwrap())?;
        }
        Ok(())
    }
}

struct Host(Element);

impl Host {
    fn new() -> Self {
        let el = doc().create_element("div").unwrap();
        doc().body().unwrap().append_child(&el).unwrap();
        Self(el)
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.0.remove();
    }
}

fn each(mut f: impl FnMut(&str, usize, Template)) {
    for (name, shapes) in NAMES.iter().zip(SHAPES) {
        for (i, t) in shapes.into_iter().enumerate() {
            f(name, i, t);
        }
    }
}

#[wasm_bindgen_test]
fn one_by_one_creation_writes_to_the_right_nodes() {
    each(|name, i, t| {
        let host = Host::new();
        let mut list = TemplateList::new(host.0.clone(), ParsedTemplate::new(&doc(), t).unwrap());
        let ks = keys("a", 4);
        let label = format!("{name} {i}");
        list.update(&doc(), &ks, fill(&ks, 0))
            .unwrap_or_else(|e| panic!("{label}: {e:?}"));
        assert_eq!(
            host.0.text_content().unwrap(),
            expected(&t, &ks, 0),
            "{label}"
        );
        // 並べ替え・追加・値の更新でも、前回値に合った node へ書く。
        let ks = [&ks[2..], &ks[..1], &keys("n", 2)[..]].concat();
        list.update(&doc(), &ks, fill(&ks, 1))
            .unwrap_or_else(|e| panic!("{label}: {e:?}"));
        assert_eq!(
            host.0.text_content().unwrap(),
            expected(&t, &ks, 1),
            "{label}"
        );
    });
}

#[wasm_bindgen_test]
fn batch_entry_points_agree_for_form_templates() {
    each(|name, i, t| {
        let host = Host::new();
        let mut list = TemplateList::new(host.0.clone(), ParsedTemplate::new(&doc(), t).unwrap());
        let ks = keys("a", 5);
        let label = format!("{name} {i}");
        let rec = |ks: &[String]| {
            let ks = ks.to_vec();
            move |i: usize, rec: &mut fandhe_frontend_wasm_client::RowRecord<'_>| {
                for (b, binding) in rec.bindings().iter().enumerate() {
                    rec.set_at(b, binding.checked(&value(&ks[i], b, 0)).unwrap())?;
                }
                Ok(())
            }
        };
        list.update_batched(&doc(), &ks, fill(&ks, 0), rec(&ks))
            .unwrap_or_else(|e| panic!("{label}: {e:?}"));
        assert_eq!(
            host.0.text_content().unwrap(),
            expected(&t, &ks, 0),
            "{label}"
        );
    });
}

fn bound<'b>(t: &'b Template, key: &str, gen: usize) -> Vec<Option<BoundValue<'b, 'static>>> {
    // 値は `BoundValue` が借りるので、行の間だけ生きる文字列を漏らして `'static` にする（テストのみ）。
    t.bindings()
        .iter()
        .enumerate()
        .map(|(b, binding)| binding.checked(Box::leak(value(key, b, gen).into_boxed_str())))
        .collect()
}

#[wasm_bindgen_test]
fn hydration_adopts_form_rows_and_keeps_writing_to_the_right_nodes() {
    each(|name, i, t| {
        let host = Host::new();
        let ks = keys("h", 3);
        let label = format!("{name} {i}");
        host.0.set_inner_html(
            &ks.iter()
                .map(|k| render_template(&t, &bound(&t, k, 0)).unwrap())
                .collect::<String>(),
        );
        let parsed = ParsedTemplate::new(&doc(), t).unwrap();
        let roots: Vec<Element> = (0..host.0.children().length())
            .map(|j| host.0.children().item(j).unwrap())
            .collect();
        assert_eq!(roots.len(), ks.len(), "{label}");
        let rows: Vec<TemplateInstance> = roots
            .iter()
            .zip(&ks)
            .map(|(r, k)| {
                parsed
                    .adopt(r, &bound(&t, k, 0))
                    .unwrap_or_else(|e| panic!("{label}: {e:?}"))
                    .unwrap_or_else(|| panic!("{label}: not adopted"))
            })
            .collect();
        let mut list = TemplateList::from_adopted(host.0.clone(), parsed, &ks, rows)
            .unwrap_or_else(|e| panic!("{label}: {e:?}"));
        assert_eq!(
            host.0.text_content().unwrap(),
            expected(&t, &ks, 0),
            "{label}"
        );
        let ks2 = [&ks[1..], &keys("n", 1)[..]].concat();
        list.update(&doc(), &ks2, |i, row| {
            for (b, binding) in row.bindings().iter().enumerate() {
                row.set_at(b, binding.checked(&value(&ks2[i], b, 1)).unwrap())?;
            }
            Ok(())
        })
        .unwrap_or_else(|e| panic!("{label}: {e:?}"));
        assert_eq!(
            host.0.text_content().unwrap(),
            expected(&t, &ks2, 1),
            "{label}"
        );
    });
}

/// ページに `<form name="createTreeWalker">` があっても、走査は `prototype` の getter なので失敗しない。
fn hide_create_tree_walker() -> Host {
    let h = Host::new();
    h.0.set_inner_html(r#"<form name="createTreeWalker"></form>"#);
    h
}

#[wasm_bindgen_test]
fn form_templates_work_when_the_document_hides_create_tree_walker() {
    let t = SHAPES[0][2];
    let _page = hide_create_tree_walker();
    // 前提: 文書のメソッドが実際に隠されている。
    let method = js_sys::Reflect::get(&doc(), &"createTreeWalker".into()).unwrap();
    assert!(!method.is_function());
    // 行の作成。
    let host = Host::new();
    let ks = keys("f", 3);
    let mut list = TemplateList::new(host.0.clone(), ParsedTemplate::new(&doc(), t).unwrap());
    list.update(&doc(), &ks, fill(&ks, 0)).unwrap();
    assert_eq!(host.0.text_content().unwrap(), expected(&t, &ks, 0));
    // 採用。
    let host2 = Host::new();
    host2.0.set_inner_html(
        &ks.iter()
            .map(|k| render_template(&t, &bound(&t, k, 0)).unwrap())
            .collect::<String>(),
    );
    let parsed = ParsedTemplate::new(&doc(), t).unwrap();
    let rows: Vec<TemplateInstance> = (0..host2.0.children().length())
        .map(|j| {
            let r = host2.0.children().item(j).unwrap();
            parsed
                .adopt(&r, &bound(&t, &ks[j as usize], 0))
                .unwrap()
                .unwrap()
        })
        .collect();
    // 行 0 件の照合は、子が残るコンテナでは `Err`。
    let empty = TemplateList::from_adopted(
        host2.0.clone(),
        ParsedTemplate::new(&doc(), t).unwrap(),
        &[] as &[String],
        Vec::new(),
    );
    assert!(
        empty.is_err(),
        "empty adoption of a non-empty container must fail"
    );
    assert!(TemplateList::from_adopted(host2.0.clone(), parsed, &ks, rows).is_ok());
}

/// 部品の名前が `tagName` などを隠す `form` の中の、空の `textarea`・`title` が、作り直しなしで採用される。
#[wasm_bindgen_test]
fn empty_rcdata_inside_a_form_is_adopted_without_rebuilding() {
    for name in ["tagName", "nodeName", "localName", "other"] {
        let ta = template!("div"[("form"[("button"("name" = "tagName")[]) ("textarea"[text])]) ("p"[text])]);
        let ti = template!("div"[("form"[("button"("name" = "nodeName")[]) ("title"[text])]) ("p"[text])]);
        let lo = template!("div"[("form"[("button"("name" = "localName")[]) ("textarea"[text])]) ("p"[text])]);
        let ot = template!("div"[("form"[("button"("name" = "other")[]) ("textarea"[text])]) ("p"[text])]);
        let t = match name {
            "tagName" => ta,
            "nodeName" => ti,
            "localName" => lo,
            _ => ot,
        };
        let host = Host::new();
        let vals: Vec<Option<BoundValue<'_, '_>>> = t
            .bindings()
            .iter()
            .enumerate()
            .map(|(i, b)| if i == 0 { None } else { b.checked("p") })
            .collect();
        host.0.set_inner_html(&render_template(&t, &vals).unwrap());
        let root = host.0.first_element_child().unwrap();
        let parsed = ParsedTemplate::new(&doc(), t).unwrap();
        let mut inst = parsed
            .adopt(&root, &vals)
            .unwrap()
            .unwrap_or_else(|| panic!("{name}: rebuilt instead of adopted"));
        // 採用後の書き込みは、補った空の Text へ届く。
        assert!(inst.set(t.bindings()[0].checked("hi").unwrap()).unwrap());
        let area = root.query_selector("textarea, title").unwrap().unwrap();
        assert_eq!(area.text_content().unwrap(), "hi", "{name}");
    }
}

// ---- 置き場（container）が `form` の場合 ----
//
// 一覧の置き場が `form`（利用者が渡す要素、または雛形の `rows` の置き場）のとき、行の中の部品の名前が
// 置き場の `insertBefore`・`appendChild`・`replaceChild`・`textContent` などを隠す。置き場へ呼ぶ DOM 操作は
// `prototype` 経由なので、更新・全消去・ハイドレーションが成功し、DOM が正しい。

/// 置き場の操作に使うプロパティ名とメソッド名。部品の名前にする。
const CONTAINER_NAMES: [&str; 7] = [
    "insertBefore",
    "appendChild",
    "replaceChild",
    "removeChild",
    "textContent",
    "firstChild",
    "nextSibling",
];

/// 名前ごとの行の雛形（`form` を含まない。行の中に、置き場の操作を隠す部品を持つ）。
macro_rules! container_rows {
    ($($n:literal),*) => {
        [$(template!("div"[("button"("name" = $n)[]) ("b"[text])])),*]
    };
}

const ROWS: [Template; 7] = container_rows!(
    "insertBefore",
    "appendChild",
    "replaceChild",
    "removeChild",
    "textContent",
    "firstChild",
    "nextSibling"
);

/// 名前ごとの親の雛形。`rows` の置き場が `form` で、根が置き場の場合と、入れ子の奥の場合。
const FORM_SLOTS: [Template; 2] = [
    template!("form"[rows]),
    template!("div"[("section"[("form"[rows])])]),
];

impl Host {
    fn form() -> Self {
        let el = doc().create_element("form").unwrap();
        doc().body().unwrap().append_child(&el).unwrap();
        Self(el)
    }
}

/// 行の `b` 要素の文字列を連結した、一覧の見た目。
fn text_of(container: &Element, ks: &[String], gen: usize) -> String {
    let _ = (ks, gen);
    // 部品の `textContent` に左右されないよう、prototype の getter ではなく子の `b` から読む。
    let bs = container.query_selector_all("b").unwrap();
    (0..bs.length())
        .map(|i| bs.item(i).unwrap().text_content().unwrap())
        .collect()
}

fn want(ks: &[String], gen: usize) -> String {
    ks.iter().map(|k| value(k, 0, gen)).collect()
}

fn button_names(container: &Element) -> Vec<String> {
    let bs = container.query_selector_all("button").unwrap();
    (0..bs.length())
        .map(|i| {
            bs.item(i)
                .unwrap()
                .dyn_into::<Element>()
                .unwrap()
                .get_attribute("name")
                .unwrap()
        })
        .collect()
}

use wasm_bindgen::JsCast;

/// 追加・入れ替え・削除・全置換・全消去を順に行い、毎回 DOM が正しいことを確かめる。
fn exercise(list: &mut TemplateList, container: &Element, label: &str, batched: bool) {
    let steps: [Vec<String>; 6] = [
        keys("a", 3),
        [keys("a", 3), keys("n", 3)].concat(),
        {
            let mut v = [keys("a", 3), keys("n", 3)].concat();
            v.reverse();
            v
        },
        keys("n", 2),
        keys("z", 4),
        Vec::new(),
    ];
    for (gen, ks) in steps.iter().enumerate() {
        let result = if batched {
            let ks2 = ks.clone();
            list.update_batched(&doc(), ks, fill(ks, gen), move |i, rec| {
                for (b, binding) in rec.bindings().iter().enumerate() {
                    rec.set_at(b, binding.checked(&value(&ks2[i], b, gen)).unwrap())?;
                }
                Ok(())
            })
        } else {
            list.update(&doc(), ks, fill(ks, gen))
        };
        result.unwrap_or_else(|e| panic!("{label} step {gen}: {e:?}"));
        assert_eq!(
            text_of(container, ks, gen),
            want(ks, gen),
            "{label} step {gen}"
        );
        assert_eq!(
            button_names(container).len(),
            ks.len(),
            "{label} step {gen}"
        );
        assert_eq!(list.len(), ks.len(), "{label} step {gen}");
    }
    // 全消去。
    let ks = keys("c", 3);
    list.update(&doc(), &ks, fill(&ks, 9))
        .unwrap_or_else(|e| panic!("{label} refill: {e:?}"));
    list.clear();
    assert_eq!(container.child_element_count(), 0, "{label} clear");
    assert!(list.is_empty(), "{label} clear");
    // 全消去の後も更新できる。
    list.update(&doc(), &ks, fill(&ks, 10))
        .unwrap_or_else(|e| panic!("{label} after clear: {e:?}"));
    assert_eq!(
        text_of(container, &ks, 10),
        want(&ks, 10),
        "{label} after clear"
    );
}

#[wasm_bindgen_test]
fn user_supplied_form_container_updates_when_parts_hide_container_methods() {
    for (name, row) in CONTAINER_NAMES.iter().zip(ROWS) {
        for batched in [false, true] {
            let host = Host::form();
            let mut list =
                TemplateList::new(host.0.clone(), ParsedTemplate::new(&doc(), row).unwrap());
            exercise(
                &mut list,
                &host.0,
                &format!("{name} batched={batched}"),
                batched,
            );
        }
    }
}

/// 利用者のページが一覧の作成後に置き場へ足した部品（一覧の外の子）が名前を隠していても、
/// 1 行だけの挿入（空からの 1 行・既存の行への 1 行の追加）と移動が成功する。
#[wasm_bindgen_test]
fn form_container_with_page_owned_parts_accepts_single_row_inserts_and_moves() {
    for (name, row) in CONTAINER_NAMES.iter().zip(ROWS) {
        let host = Host::form();
        let mut list = TemplateList::new(host.0.clone(), ParsedTemplate::new(&doc(), row).unwrap());
        let part = doc().create_element("button").unwrap();
        part.set_attribute("name", name).unwrap();
        host.0.append_child(&part).unwrap();
        let steps: [Vec<String>; 4] = [
            keys("a", 1),
            [keys("a", 1), keys("b", 1)].concat(),
            [keys("c", 1), keys("a", 1), keys("b", 1)].concat(),
            [keys("b", 1), keys("c", 1), keys("a", 1)].concat(),
        ];
        for (gen, ks) in steps.iter().enumerate() {
            list.update(&doc(), ks, fill(ks, gen))
                .unwrap_or_else(|e| panic!("{name} step {gen}: {e:?}"));
            assert_eq!(
                text_of(&host.0, ks, gen),
                want(ks, gen),
                "{name} step {gen}"
            );
        }
    }
}

/// 置き場に残った子（部品を含む）の消去も、`textContent` を隠す `form` で成功する。
/// `textContent` の設定は WebIDL の `[[Set]]` が名前付きプロパティを無視するので、`prototype` 経由にしなくても届く（回帰の固定）。
#[wasm_bindgen_test]
fn form_container_prefilled_with_hiding_parts_is_cleared_on_new() {
    for (name, row) in CONTAINER_NAMES.iter().zip(ROWS) {
        let host = Host::form();
        host.0.set_inner_html(&format!(
            r#"<button name="{name}"></button><button name="textContent"></button>"#
        ));
        let mut list = TemplateList::new(host.0.clone(), ParsedTemplate::new(&doc(), row).unwrap());
        assert_eq!(host.0.child_element_count(), 0, "{name}");
        let ks = keys("p", 2);
        list.update(&doc(), &ks, fill(&ks, 0))
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(text_of(&host.0, &ks, 0), want(&ks, 0), "{name}");
    }
}

/// 検証後の失敗でも、`form` の置き場は空になり、次の更新で作り直せる（fail-closed）。
#[wasm_bindgen_test]
fn form_container_fails_closed_and_recovers_when_a_part_hides_text_content() {
    let host = Host::form();
    let row = ROWS[4];
    let mut list = TemplateList::new(host.0.clone(), ParsedTemplate::new(&doc(), row).unwrap());
    let ks = keys("a", 3);
    list.update(&doc(), &ks, fill(&ks, 0)).unwrap();
    let boom = list.update(&doc(), &keys("b", 3), |_, _| Err(JsValue::from_str("boom")));
    assert!(matches!(boom, Err(TemplateListError::Dom(_))));
    assert_eq!(host.0.child_element_count(), 0);
    assert!(list.is_empty());
    list.update(&doc(), &ks, fill(&ks, 1)).unwrap();
    assert_eq!(text_of(&host.0, &ks, 1), want(&ks, 1));
}

/// 利用者が渡す `form` の置き場へ、SSR の行をハイドレーションで採用できる。
#[wasm_bindgen_test]
fn user_supplied_form_container_hydrates_when_parts_hide_container_methods() {
    for (name, t) in CONTAINER_NAMES.iter().zip(ROWS) {
        let host = Host::form();
        let ks = keys("h", 3);
        let html: String = ks
            .iter()
            .map(|k| {
                format!(
                    r#"<div><button name="{name}"></button><b>{}</b></div>"#,
                    value(k, 0, 0)
                )
            })
            .collect();
        host.0.set_inner_html(&html);
        let parsed = ParsedTemplate::new(&doc(), t).unwrap();
        let rows: Vec<TemplateInstance> = (0..host.0.children().length())
            .map(|j| {
                let r = host.0.children().item(j).unwrap();
                parsed
                    .adopt(&r, &bound(&t, &ks[j as usize], 0)[..])
                    .unwrap_or_else(|e| panic!("{name}: {e:?}"))
                    .unwrap_or_else(|| panic!("{name}: not adopted"))
            })
            .collect();
        let mut list = TemplateList::from_adopted(host.0.clone(), parsed, &ks, rows)
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        // 続く更新（追加・入れ替え・削除）も成功する。
        let ks2 = [&ks[1..], &keys("n", 2)[..]].concat();
        list.update(&doc(), &ks2, fill(&ks2, 1))
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(text_of(&host.0, &ks2, 1), want(&ks2, 1), "{name}");
    }
}

/// 雛形の `rows` の置き場が `form` のとき、子一覧の更新・全消去が成功する。
#[wasm_bindgen_test]
fn form_rows_slot_updates_when_parts_hide_container_methods() {
    for (p, parent) in FORM_SLOTS.iter().enumerate() {
        for (name, row) in CONTAINER_NAMES.iter().zip(ROWS) {
            let label = format!("{name} parent {p}");
            let pp = ParsedTemplate::new(&doc(), *parent).unwrap();
            let pc = ParsedTemplate::new(&doc(), row).unwrap();
            let mut inst = pp.instantiate().unwrap();
            let host = Host::new();
            host.0.append_child(inst.root()).unwrap();
            let steps = [
                keys("a", 3),
                [keys("a", 3), keys("n", 2)].concat(),
                keys("n", 2),
                keys("z", 4),
                Vec::new(),
                keys("y", 2),
            ];
            for (gen, ks) in steps.iter().enumerate() {
                inst.update_children(&doc(), &pc, ks, fill(ks, gen))
                    .unwrap_or_else(|e| panic!("{label} step {gen}: {e:?}"));
                assert_eq!(
                    text_of(&host.0, ks, gen),
                    want(ks, gen),
                    "{label} step {gen}"
                );
            }
        }
    }
}

/// 雛形の `rows` の置き場が `form` の SSR を、子の行ごと採用できる（期待木への追加も `prototype` 経由）。
#[wasm_bindgen_test]
fn form_rows_slot_hydrates_when_parts_hide_container_methods() {
    for (name, row) in CONTAINER_NAMES.iter().zip(ROWS) {
        let parent = FORM_SLOTS[0];
        let ks = keys("h", 3);
        let host = Host::new();
        let rows_html: String = ks
            .iter()
            .map(|k| {
                format!(
                    r#"<div><button name="{name}"></button><b>{}</b></div>"#,
                    value(k, 0, 0)
                )
            })
            .collect();
        host.0.set_inner_html(&format!("<form>{rows_html}</form>"));
        let root = host.0.first_element_child().unwrap();
        let pp = ParsedTemplate::new(&doc(), parent).unwrap();
        let pc = ParsedTemplate::new(&doc(), row).unwrap();
        let vals: Vec<Vec<Option<BoundValue<'_, '_>>>> =
            ks.iter().map(|k| bound(&row, k, 0)).collect();
        let mut inst = pp
            .adopt_nested(&root, &[], &pc, &ks, &vals)
            .unwrap_or_else(|e| panic!("{name}: {e:?}"))
            .unwrap_or_else(|| panic!("{name}: not adopted"));
        assert_eq!(inst.child_list().unwrap().len(), 3, "{name}");
        let ks2 = [&ks[1..], &keys("n", 2)[..]].concat();
        inst.update_children(&doc(), &pc, &ks2, fill(&ks2, 1))
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(text_of(&host.0, &ks2, 1), want(&ks2, 1), "{name}");
    }
}

/// 雛形の根の直下の Text 束縛（SSR の空コメント）を採用するときの `replaceChild` が、`form` の部品に隠されない。
#[wasm_bindgen_test]
fn empty_text_directly_inside_a_form_is_adopted_when_a_part_hides_replace_child() {
    for name in ["replaceChild", "appendChild", "other"] {
        let t = match name {
            "replaceChild" => template!("form"[("button"("name" = "replaceChild")[]) text]),
            "appendChild" => template!("form"[("button"("name" = "appendChild")[]) text]),
            _ => template!("form"[("button"("name" = "other")[]) text]),
        };
        let host = Host::new();
        let vals: Vec<Option<BoundValue<'_, '_>>> = vec![None];
        host.0.set_inner_html(&render_template(&t, &vals).unwrap());
        let root = host.0.first_element_child().unwrap();
        let parsed = ParsedTemplate::new(&doc(), t).unwrap();
        let mut inst = parsed
            .adopt(&root, &vals)
            .unwrap_or_else(|e| panic!("{name}: {e:?}"))
            .unwrap_or_else(|| panic!("{name}: rebuilt instead of adopted"));
        assert!(inst.set(t.bindings()[0].checked("hi").unwrap()).unwrap());
        assert!(root.inner_html().ends_with("hi"), "{name}");
    }
}
