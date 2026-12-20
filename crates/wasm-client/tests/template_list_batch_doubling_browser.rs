//! 一括作成の行を fragment の複製で増やす経路（`fw_build_rows`）の実ブラウザ回帰テスト。
//!
//! - 行数ごとに、要求した数の行が要求した順で、少ない複製の回数で作られる
//! - 複製の結果の行数の過不足・型違い・例外でエラーになり、一覧が空へ戻って次の更新で復旧する
//! - `form` を含む雛形は、部品の名前が DOM のプロパティを隠しても 1 行ずつの経路で作れる
//! - 根より内側に `form` がある雛形は、部品の名前によらず一括の経路を使わない
//! - カスタム要素の反応と、行どうしが影響しあう要素の状態が、1 行ずつ作る経路と同じ

#![cfg(target_arch = "wasm32")]

use fandhe_frontend_core::{template, Template};
use fandhe_frontend_wasm_client::{ParsedTemplate, TemplateList, TemplateListError};
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web_sys::{Document, Element};

wasm_bindgen_test_configure!(run_in_browser);

const ROW: Template = template!("li"[("b"[text])("i"[text])]);
const CUSTOM: Template = template!("li"[("x-batch-log"("data-a" = "1")[("b"[text])])("i"[text])]);
const STATEFUL: Template = template!("li"[
    ("input"("type" = "radio", "name" = "batch-radio", "checked" = "")[])
    ("details"("name" = "batch-details", "open" = "")[("summary"["s"])])
    ("input"("type" = "checkbox", "checked" = "")[])
    ("b"[text])
]);

/// 根が `form` で、部品の `name`・`id` が `ownerDocument` を隠す雛形と、隠さない雛形。
const FORMS: [Template; 3] = [
    template!("form"[("i"[text]) ("input"("name" = "ownerDocument")[]) ("b"[text])]),
    template!("form"("class" = "c")[("i"[text]) ("input"("id" = "ownerDocument")[]) ("b"[text])]),
    template!("form"[("i"[text])("b"[text])]),
];
/// 根より内側（直下と、さらに内側）に `form` があり、部品の名前が走査のプロパティと同じ雛形。
macro_rules! inner_form {
    ($name:literal) => {
        [
            template!("li"[("form"[("button"("name" = $name)[])]) ("b"[text]) ("i"[text])]),
            template!("li"[("div"[("form"[("button"("id" = $name)[])])]) ("b"[text]) ("i"[text])]),
        ]
    };
}
/// 名前が `form` で始まるだけの要素は対象のまま。
const FORM_LIKE: Template = template!("form-row"("name" = "x")[("i"[text])("b"[text])]);

// 一括の経路の複製だけを対象に、`f` の間 `cloneNode` を差し替える。失敗しても必ず元へ戻す。
// `fault` は fragment の複製のうち `at` 番目（負なら最後から）の結果に加える。複製の回数を返す。
#[wasm_bindgen(inline_js = r#"
const real = Node.prototype.cloneNode;
const faults = {
  none(out) { return out; },
  drop_last(out) { out.lastChild.remove(); return out; },
  drop_all(out) { out.replaceChildren(); return out; },
  extra(out) { out.appendChild(real.call(out.lastChild, true)); return out; },
  extra_text(out) { out.append("x"); return out; },
  row_is_text(out) { out.lastChild.replaceWith("x"); return out; },
  row_is_comment(out) { out.firstChild.replaceWith(document.createComment("x")); return out; },
  row_is_fragment_text(out) { out.prepend(" "); return out; },
  throws() { throw new Error("injected"); },
};
export function with_clone(fault, at, f) {
  let n = 0;
  Node.prototype.cloneNode = function (deep) {
    const out = real.call(this, deep);
    if (!new Error().stack.includes("fw_build_rows")) return out;
    n += 1;
    return n === at ? faults[fault](out) : out;
  };
  try {
    f();
  } finally {
    Node.prototype.cloneNode = real;
  }
  return n;
}
const log = [];
export function define_log_element() {
  if (customElements.get("x-batch-log")) return;
  customElements.define("x-batch-log", class extends HTMLElement {
    static observedAttributes = ["data-a"];
    constructor() { super(); this.note("new"); }
    note(what) {
      log.push([what, this.isConnected, this.ownerDocument === document, this.textContent, this.closest("ul") !== null].join());
    }
    attributeChangedCallback() { this.note("attr"); }
    connectedCallback() { this.note("in"); }
    disconnectedCallback() { this.note("out"); }
    adoptedCallback() { this.note("adopted"); }
  });
}
export function take_log() { return log.splice(0).join("\n"); }
export function states(ul) {
  return [...ul.querySelectorAll("input, details")].map((e) => [e.checked, e.defaultChecked, e.open].join()).join("\n");
}
"#)]
extern "C" {
    fn with_clone(fault: &str, at: u32, f: &mut dyn FnMut()) -> u32;
    fn define_log_element();
    fn take_log() -> String;
    fn states(ul: &Element) -> String;
}

struct Page {
    doc: Document,
    ul: Element,
    list: TemplateList,
}

impl Drop for Page {
    fn drop(&mut self) {
        self.ul.remove();
    }
}

impl Page {
    /// 文書につないだ空の一覧。
    fn new(row: Template) -> Self {
        let doc = web_sys::window().unwrap().document().unwrap();
        let ul = doc.create_element("ul").unwrap();
        doc.body().unwrap().append_child(&ul).unwrap();
        let list = TemplateList::new(ul.clone(), ParsedTemplate::new(&doc, row).unwrap());
        Self { doc, ul, list }
    }

    fn update(&mut self, batched: bool, keys: &[String]) -> Result<(), TemplateListError> {
        let fill = |i: usize, row: &mut fandhe_frontend_wasm_client::TemplateInstance| {
            for (b, binding) in row.bindings().iter().enumerate() {
                row.set_at(b, binding.checked(&format!("{}.{b};", keys[i])).unwrap())?;
            }
            Ok(())
        };
        if !batched {
            return self.list.update(&self.doc, keys, fill);
        }
        self.list.update_batched(&self.doc, keys, fill, |i, rec| {
            for (b, binding) in rec.bindings().iter().enumerate() {
                rec.set_at(b, binding.checked(&format!("{}.{b};", keys[i])).unwrap())?;
            }
            Ok(())
        })
    }
}

fn keys(prefix: &str, n: usize) -> Vec<String> {
    (0..n).map(|i| format!("{prefix}{i}")).collect()
}

fn text(keys: &[String]) -> String {
    keys.iter().map(|k| format!("{k}.0;{k}.1;")).collect()
}

#[wasm_bindgen_test]
fn every_row_count_is_built_in_order_with_few_clones() {
    for n in (2..=34).chain([63, 64, 65, 127, 1000]) {
        let mut page = Page::new(ROW);
        let k = keys("r", n);
        let calls = with_clone("none", 0, &mut || page.update(true, &k).unwrap());
        // 1 行目 + 倍にする回数 + 端数の行数。
        assert_eq!(calls, n.ilog2() + n.count_ones(), "{n}");
        assert_eq!(page.ul.child_nodes().length() as usize, n);
        assert_eq!(page.ul.child_element_count() as usize, n);
        assert_eq!(page.ul.text_content().unwrap(), text(&k), "{n}");
    }
}

#[wasm_bindgen_test]
fn wrong_clones_empty_the_list_and_recover() {
    let clone = "rows: bad clone";
    let count = "rows: bad count";
    // 新規 5 行: 1（li）→ 2（fragment）→ 4（fragment）→ 5（li）。壊すのは fragment を作る 2・3 回目。
    let new = 5;
    for (fault, want) in [
        ("none", None),
        ("drop_last", Some(clone)),
        ("drop_all", Some(clone)),
        ("extra", Some(count)),
        ("extra_text", Some(clone)),
        ("row_is_text", Some(clone)),
        ("row_is_comment", Some(clone)),
        ("row_is_fragment_text", Some(clone)),
        ("throws", Some("injected")),
    ] {
        for at in [2, 3] {
            let mut page = Page::new(ROW);
            let before = keys("old", 2);
            let after = [&before[..1], &keys("new", new)[..], &before[1..]].concat();
            page.update(true, &before).unwrap();
            let mut got = None;
            let calls = with_clone(fault, at, &mut || got = Some(page.update(true, &after)));
            assert!(calls >= at, "{fault} {at}");
            match (got.unwrap(), want) {
                (Ok(()), None) => {}
                (Err(TemplateListError::Dom(e)), Some(want)) => {
                    let e: js_sys::Error = e.dyn_into().unwrap();
                    assert_eq!(String::from(e.message()), want, "{fault} {at}");
                    assert_eq!(page.ul.child_nodes().length(), 0, "{fault} {at}");
                }
                (got, _) => panic!("{fault} {at}: {got:?}"),
            }
            page.update(true, &after).unwrap();
            assert_eq!(page.ul.text_content().unwrap(), text(&after), "{fault}");
            assert_eq!(page.ul.child_nodes().length() as usize, after.len());
        }
    }
}

#[wasm_bindgen_test]
fn custom_element_reactions_match_the_one_by_one_path() {
    define_log_element();
    let run = |batched: bool| {
        take_log();
        let mut page = Page::new(CUSTOM);
        for k in [keys("a", 5), keys("b", 3), vec![]] {
            page.update(batched, &k).unwrap();
        }
        (take_log(), page.ul.inner_html())
    };
    let (one, many) = (run(false), run(true));
    assert!(one.0.contains("new,true,true,a0.0;,true"), "{}", one.0);
    assert_eq!(many, one);
}

#[wasm_bindgen_test]
fn grouped_element_states_match_the_one_by_one_path() {
    for n in [2, 3, 7, 12] {
        let (mut one, mut many) = (Page::new(STATEFUL), Page::new(STATEFUL));
        // 同じ名前の部品が互いに影響しないよう、比べる前に片方ずつ作って外す。
        one.update(false, &keys("k", n)).unwrap();
        let want = (states(&one.ul), one.ul.inner_html());
        drop(one);
        many.update(true, &keys("k", n)).unwrap();
        assert_eq!((states(&many.ul), many.ul.inner_html()), want, "{n}");
    }
}

#[wasm_bindgen_test]
fn form_rows_are_built_one_by_one_whatever_their_controls_are_named() {
    for (i, row) in FORMS.into_iter().enumerate() {
        let (mut one, mut many) = (Page::new(row), Page::new(row));
        for k in [keys("a", 5), [&keys("a", 2)[..], &keys("b", 3)].concat()] {
            one.update(false, &k).unwrap();
            let calls = with_clone("none", 0, &mut || many.update(true, &k).unwrap());
            assert_eq!(calls, 0, "{i}");
            assert_eq!(many.ul.inner_html(), one.ul.inner_html(), "{i}");
            assert_eq!(many.ul.child_element_count() as usize, k.len(), "{i}");
        }
    }
    let mut page = Page::new(FORM_LIKE);
    let k = keys("a", 4);
    let calls = with_clone("none", 0, &mut || page.update(true, &k).unwrap());
    assert_eq!(calls, 3);
    assert_eq!(page.ul.text_content().unwrap(), text(&k));
}

#[wasm_bindgen_test]
fn inner_form_rows_never_use_the_batch_path() {
    let named = [
        inner_form!("firstChild"),
        inner_form!("nextSibling"),
        inner_form!("parentNode"),
        inner_form!("ownerDocument"),
        inner_form!("cloneNode"),
    ];
    for (i, row) in named.into_iter().flatten().enumerate() {
        let mut page = Page::new(row);
        let k = keys("a", 5);
        let calls = with_clone("none", 0, &mut || {
            let _ = page.update(true, &k);
        });
        assert_eq!(calls, 0, "{i}");
    }
}
