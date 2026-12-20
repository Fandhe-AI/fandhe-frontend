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

/// ページに `<form name="createTreeWalker">` があると、文書の `TreeWalker` を作れない。
/// `form` を含む雛形は、誤った node へ書かず `Err` で止まる。
fn hide_create_tree_walker() -> Host {
    let h = Host::new();
    h.0.set_inner_html(r#"<form name="createTreeWalker"></form>"#);
    h
}

#[wasm_bindgen_test]
fn form_template_writes_nothing_when_the_document_hides_create_tree_walker() {
    let t = SHAPES[0][2];
    let page = hide_create_tree_walker();
    // 前提: 実際に隠されている。
    assert!(doc().create_tree_walker(&doc()).is_err());
    let host = Host::new();
    let ks = keys("f", 3);
    // 雛形の作成は通ることがある（根が複数かの検査は走査しない）。行の作成は `Err` で、何も書かない。
    if let Ok(parsed) = ParsedTemplate::new(&doc(), t) {
        let mut list = TemplateList::new(host.0.clone(), parsed);
        assert!(list.update(&doc(), &ks, fill(&ks, 0)).is_err());
    }
    assert_eq!(host.0.text_content().unwrap(), "");
    // `form` を含まない雛形は `TreeWalker` を使わないので、影響を受けない。
    let plain = template!("div"[("span"[text])("em"[text])]);
    let mut list = TemplateList::new(host.0.clone(), ParsedTemplate::new(&doc(), plain).unwrap());
    list.update(&doc(), &ks, fill(&ks, 0)).unwrap();
    assert_eq!(host.0.text_content().unwrap(), expected(&plain, &ks, 0));
    drop(page);
}

#[wasm_bindgen_test]
fn adoption_of_form_rows_fails_when_the_document_hides_create_tree_walker() {
    let t = SHAPES[0][2];
    let host = Host::new();
    let ks = keys("a", 2);
    host.0.set_inner_html(
        &ks.iter()
            .map(|k| render_template(&t, &bound(&t, k, 0)).unwrap())
            .collect::<String>(),
    );
    // 雛形は `TreeWalker` が使える間に作る。その後でページが隠す。
    let parsed = ParsedTemplate::new(&doc(), t).unwrap();
    let _page = hide_create_tree_walker();
    let root = host.0.children().item(0).unwrap();
    assert!(parsed.adopt(&root, &bound(&t, &ks[0], 0)).is_err());
}
