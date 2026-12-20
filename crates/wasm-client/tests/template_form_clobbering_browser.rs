//! `form` の部品の `name`・`id` が自分のプロパティを隠しても、雛形の作成・一括作成の対象外の確認・
//! ハイドレーションでの採用・一覧の照合が、正しい node へ値を書く実ブラウザ回帰テスト。
//!
//! `HTMLFormElement` は、部品の名前と同じ名前のプロパティで部品を返す（`form.nextSibling` が組み込みの
//! 値でなく `<button name="nextSibling">` になる）。走査に使うプロパティ名のすべてを部品の名前にして確かめる。

#![cfg(target_arch = "wasm32")]

use fandhe_frontend_core::{render_template, template, BoundValue, Template};
use fandhe_frontend_wasm_client::{ParsedTemplate, TemplateInstance, TemplateList};
use wasm_bindgen::JsValue;
use wasm_bindgen_test::*;
use web_sys::{Document, Element};

wasm_bindgen_test_configure!(run_in_browser);

/// 部品の名前にする、走査・照合で読むプロパティ名。
const NAMES: [&str; 17] = [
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

const SHAPES: [[Template; 4]; 17] = [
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

/// `form` の親要素を部品が隠す 4 つのやり方。返る親は、どれも `#p`。
fn form_parent_cases() -> [(&'static str, String); 4] {
    let make = |body: &str| {
        format!(r#"<div id="host"><div id="p"><form id="f">{body}</form></div></div>"#)
    };
    [
        // 1 つの部品が `parentElement` を隠す。
        ("hidden", make(r#"<input name="parentElement">"#)),
        // 部品が 2 つで、`parentElement` が `RadioNodeList` を返す。
        (
            "radio-node-list",
            make(r#"<input name="parentElement"><input name="parentElement">"#),
        ),
        // 部品が `contains` も隠す（親が `form` を含むかを `contains` で確かめる実装を壊す）。
        (
            "contains",
            make(r#"<input name="parentElement"><input name="contains">"#),
        ),
        // `form=` 属性つきの `fieldset` が `form` の部品になり、`form` を含まない別の要素を返す。
        (
            "fieldset",
            r#"<div id="host"><fieldset id="fs" name="parentElement" form="f"></fieldset><div id="p"><form id="f"></form></div></div>"#
                .to_string(),
        ),
    ]
}

#[wasm_bindgen_test]
fn parent_element_returns_the_built_in_parent_of_a_form() {
    use fandhe_frontend_wasm_client::form_safe;
    let mut failed = Vec::new();
    for (case, markup) in form_parent_cases() {
        let host = Host::new();
        host.0.set_inner_html(&markup);
        let form = doc().get_element_by_id("f").unwrap();
        let p = doc().get_element_by_id("p").unwrap();
        // 前提: 通常の `parentElement` は部品に隠され、`#p` ではない（隠されないなら試験にならない）。
        // 戻り値は `RadioNodeList` かもしれないので、メソッドを呼ばずに同一性だけを比べる。
        let raw = js_sys::Reflect::get(&form, &"parentElement".into()).unwrap();
        assert!(
            raw != wasm_bindgen::JsValue::from(p.clone()),
            "{case}: not clobbered"
        );
        match form_safe::parent_element(&form) {
            Some(got) if got.is_same_node(Some(&p)) => {}
            _ => failed.push(case),
        }
    }
    assert!(failed.is_empty(), "wrong parent: {failed:?}");
}

#[wasm_bindgen_test]
fn parent_element_matches_the_getter_for_detached_and_shadow_nodes() {
    use fandhe_frontend_wasm_client::form_safe;
    // 切り離された `form` と、その中の `form`。
    let detached = doc().create_element("form").unwrap();
    let input = doc().create_element("input").unwrap();
    input.set_attribute("name", "parentElement").unwrap();
    detached.append_child(&input).unwrap();
    assert!(form_safe::parent_element(&detached).is_none());
    // `shadow root` の直下の `form` は、`parentElement` と同じく `None`。
    let host = doc().create_element("div").unwrap();
    let shadow = host
        .attach_shadow(&web_sys::ShadowRootInit::new(web_sys::ShadowRootMode::Open))
        .unwrap();
    let form = doc().create_element("form").unwrap();
    shadow.append_child(&form).unwrap();
    assert!(form_safe::parent_element(&form).is_none());
    // `html` の親は文書で、要素ではないので `None`。
    assert!(form_safe::parent_element(&doc().document_element().unwrap()).is_none());
    // `form` でない要素は、通常の親。
    let after = doc().create_element("u").unwrap();
    let wrap = doc().create_element("div").unwrap();
    wrap.append_child(&after).unwrap();
    assert!(form_safe::parent_element(&after)
        .unwrap()
        .is_same_node(Some(&wrap)));
}

/// 文書に `<form name="createTreeWalker">` があっても、`form` の親を辿れる。
#[wasm_bindgen_test]
fn parent_element_works_when_the_document_methods_are_hidden() {
    use fandhe_frontend_wasm_client::form_safe;
    let host = Host::new();
    host.0.set_inner_html(
        r#"<form name="createTreeWalker"></form>
           <div id="p"><form id="f"><input name="parentElement"></form></div>"#,
    );
    let form = doc().get_element_by_id("f").unwrap();
    let p = doc().get_element_by_id("p").unwrap();
    assert!(form_safe::parent_element(&form)
        .unwrap()
        .is_same_node(Some(&p)));
}
