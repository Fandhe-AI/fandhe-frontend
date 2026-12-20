//! 一括作成の JS の走査（`fw_build_rows`）の実ブラウザ回帰テスト。
//!
//! - 深さの違う束縛（段を戻る・右の兄弟へ進む・複数段降りる）で、1 行ずつ作る経路と同じ DOM になる
//! - 複製した行の形が雛形と違えば、範囲外・型違いとしてエラーになり、一覧が空へ戻って次の更新で復旧する

#![cfg(target_arch = "wasm32")]

use fandhe_frontend_core::{template, Template};
use fandhe_frontend_wasm_client::{ParsedTemplate, TemplateList, TemplateListError};
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web_sys::{Document, Element};

wasm_bindgen_test_configure!(run_in_browser);

const ROW: Template = template!("li"[
    ("div"[
        ("b"[("i"[text])])
        ("p"["static"])
        ("u"[("i"["s"]) ("i"[text])])
    ])
    ("p"["skip"])
    ("span"[text ("s"[("em"[text])])])
    text
]);
const BINDINGS: usize = 5;

// `f` の間だけ `cloneNode` を差し替え、一括の経路で作られる行のうち `broken` 番目（0 始まり）を `fault` に従って壊す。
// 行は `li` の複製と、`li` を子に持つ fragment の複製のどちらで作られても数える。失敗しても必ず元へ戻す。
#[wasm_bindgen(inline_js = r#"
const real = Node.prototype.cloneNode;
const faults = {
  none() {},
  empty_root(row) { row.textContent = ""; },
  no_next_sibling(row) { while (row.childNodes.length > 2) row.lastChild.remove(); },
  no_inner_sibling(row) { row.querySelector("u").lastChild.remove(); },
  no_descendant(row) { row.querySelector("em").remove(); },
  empty_text(row) { row.querySelector("em").textContent = ""; },
  comment(row) { row.querySelector("em").firstChild.replaceWith(document.createComment("x")); },
  element(row) { row.lastChild.replaceWith(document.createElement("q")); },
};
export function with_fault(fault, broken, f) {
  let n = 0;
  Node.prototype.cloneNode = function (deep) {
    const out = real.call(this, deep);
    if (!new Error().stack.includes("fw_build_rows")) return out;
    for (const row of out.nodeType === 11 ? [...out.children] : [out]) {
      if (n++ === broken) faults[fault](row);
    }
    return out;
  };
  try {
    f();
  } finally {
    Node.prototype.cloneNode = real;
  }
  return n > broken;
}
"#)]
extern "C" {
    fn with_fault(fault: &str, broken: u32, f: &mut dyn FnMut()) -> bool;
}

fn doc() -> Document {
    web_sys::window().unwrap().document().unwrap()
}

/// `(キー, 束縛, 世代)` の値。世代 0 では 3 つに 1 つを値なし（雛形の文字のまま）にする。
fn val(key: &str, b: usize, gen: u32) -> Option<String> {
    (gen > 0 || !(key.len() + b).is_multiple_of(3)).then(|| format!("<{key}:{b}:{gen}>&\u{20BB7}"))
}

struct Page {
    doc: Document,
    ul: Element,
    list: TemplateList,
}

impl Page {
    fn new() -> Self {
        let doc = doc();
        let ul = doc.create_element("ul").unwrap();
        let list = TemplateList::new(ul.clone(), ParsedTemplate::new(&doc, ROW).unwrap());
        Self { doc, ul, list }
    }

    fn update(&mut self, batched: bool, keys: &[&str], gen: u32) -> Result<(), TemplateListError> {
        let fill = |i: usize, row: &mut fandhe_frontend_wasm_client::TemplateInstance| {
            assert_eq!(row.bindings().len(), BINDINGS);
            for (b, binding) in row.bindings().iter().enumerate() {
                if let Some(v) = val(keys[i], b, gen) {
                    row.set_at(b, binding.checked(&v).unwrap())?;
                }
            }
            Ok(())
        };
        if !batched {
            return self.list.update(&self.doc, keys, fill);
        }
        self.list.update_batched(&self.doc, keys, fill, |i, rec| {
            for (b, binding) in rec.bindings().iter().enumerate() {
                if let Some(v) = val(keys[i], b, gen) {
                    rec.set_at(b, binding.checked(&v).unwrap())?;
                }
            }
            Ok(())
        })
    }
}

const BEFORE: &[&str] = &["a", "bb"];
const AFTER: &[&str] = &["a", "n", "nn", "nnn", "nnnn", "bb"];

#[wasm_bindgen_test]
fn deep_rows_match_the_one_by_one_path() {
    let (mut one, mut many) = (Page::new(), Page::new());
    // 世代 1 は既存の行への書き込みなので、一括で作った行が持つ束縛点のノードの位置も確かめる。
    for keys in [BEFORE, AFTER, &["z", "zz", "zzz"][..]] {
        for gen in [0, 1] {
            one.update(false, keys, gen).unwrap();
            many.update(true, keys, gen).unwrap();
            assert_eq!(many.ul.inner_html(), one.ul.inner_html(), "{keys:?} {gen}");
            assert_eq!(many.ul.child_element_count() as usize, keys.len());
        }
    }
}

#[wasm_bindgen_test]
fn misshapen_rows_empty_the_list_and_recover() {
    let mut want = Page::new();
    want.update(false, AFTER, 0).unwrap();
    let range = "rows: path out of range";
    let kind = "rows: not a text node";
    for (fault, message) in [
        ("none", None),
        ("empty_root", Some(range)),
        ("no_next_sibling", Some(range)),
        ("no_inner_sibling", Some(range)),
        ("no_descendant", Some(range)),
        ("empty_text", Some(range)),
        ("comment", Some(kind)),
        ("element", Some(kind)),
    ] {
        // 新規の 4 行の、最初・途中・最後。
        for broken in 0..4 {
            let mut page = Page::new();
            page.update(true, BEFORE, 0).unwrap();
            let mut got = None;
            let hit = with_fault(fault, broken, &mut || {
                got = Some(page.update(true, AFTER, 0))
            });
            assert!(hit, "{fault} {broken}");
            match (got.unwrap(), message) {
                (Ok(()), None) => {}
                (Err(TemplateListError::Dom(e)), Some(message)) => {
                    let e: js_sys::Error = e.dyn_into().unwrap();
                    assert_eq!(String::from(e.message()), message, "{fault} {broken}");
                    assert_eq!(page.ul.child_nodes().length(), 0, "{fault} {broken}");
                }
                (got, _) => panic!("{fault} {broken}: {got:?}"),
            }
            page.update(true, AFTER, 0).unwrap();
            assert_eq!(page.ul.inner_html(), want.ul.inner_html(), "{fault}");
        }
    }
}
