//! 一括作成の JS が返した並びを Rust が 1 個ずつ読む境界の実ブラウザテスト。
//!
//! 読み出しの例外は Rust の後始末を素通りするので、ページが `window.Array` や `Array.prototype` の添字を
//! 書き換えていても例外が起きず、DOM と一覧が食い違わないことを確かめる。

#![cfg(target_arch = "wasm32")]

use fandhe_frontend_core::{template, Template};
use fandhe_frontend_wasm_client::{ParsedTemplate, TemplateList, TemplateListError};
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen_test::*;
use web_sys::Element;

wasm_bindgen_test_configure!(run_in_browser);

const ROW: Template = template!("li"[("b"[text])("i"[text])]);

// `f` の間だけ、`Array.prototype` の添字 `from` 以上（または `window.Array`）を `mode` に従って書き換える。
// `f` が失敗しても必ず元へ戻す。
#[wasm_bindgen(inline_js = r#"
const RealArray = window.Array;
const trap = { configurable: true, get() { throw new Error("trapped read"); } };
const descriptors = {
  setter_and_throwing_getter: { ...trap, set() {} },
  setter_only: { configurable: true, set() {} },
  // 代入された配列自身へ、例外を投げる getter を付ける。
  setter_defining_own_getter(i) {
    return { ...trap, set() { Object.defineProperty(this, i, { ...trap, enumerable: true }); } };
  },
  readonly: { configurable: true, writable: false, value: "polluted" },
};
export function with_pollution(mode, from, f) {
  const polluted = [];
  if (mode === "array_constructor") {
    window.Array = function (n) {
      return new Proxy(new RealArray(n), { get(t, k) { if (k === "length") return t[k]; throw new Error("trapped read"); } });
    };
  } else if (mode !== "none") {
    for (let i = from; i < 64; i++) {
      const d = descriptors[mode];
      Object.defineProperty(RealArray.prototype, i, typeof d === "function" ? d(i) : d);
    }
  }
  try {
    f();
  } finally {
    window.Array = RealArray;
    for (let i = 0; i < 64; i++) delete RealArray.prototype[i];
  }
}
export function is_clean() {
  return window.Array === RealArray && !Object.getOwnPropertyNames(RealArray.prototype).includes("3");
}
"#)]
extern "C" {
    fn with_pollution(mode: &str, from: u32, f: &mut dyn FnMut());
    fn is_clean() -> bool;
}

fn update(list: &mut TemplateList, keys: &[&str]) -> Result<(), TemplateListError> {
    let doc = web_sys::window().unwrap().document().unwrap();
    list.update_batched(
        &doc,
        keys,
        |i, row| {
            let v = row.bindings()[0].checked(keys[i]).unwrap();
            row.set_at(0, v).map(|_| ())
        },
        |i, rec| {
            let v = rec.bindings()[0].checked(keys[i]).unwrap();
            rec.set_at(0, v).map(|_| ())
        },
    )
}

/// 一覧とコンテナが同じ行を同じ順で持つこと。
fn assert_in_step(ul: &Element, list: &TemplateList, keys: &[&str], label: &str) {
    let want: String = keys.iter().map(|k| format!("{k} ")).collect();
    assert_eq!(ul.child_nodes().length() as usize, keys.len(), "{label}");
    assert_eq!(ul.text_content().unwrap(), want, "{label}");
    assert_eq!(list.len(), keys.len(), "{label}");
}

#[wasm_bindgen_test]
fn polluted_arrays_never_leave_the_list_and_the_dom_out_of_step() {
    let doc = web_sys::window().unwrap().document().unwrap();
    for mode in [
        "none",
        "array_constructor",
        "setter_and_throwing_getter",
        "setter_only",
        "setter_defining_own_getter",
        "readonly",
    ] {
        // 走査の表は 1 行につき添字 0〜2 だけを使い、Rust へ返す並びはそれより先も使う。
        for from in [3, 0] {
            for (before, after) in [
                (&[][..], &["n1", "n2", "n3"][..]),
                (&["a", "b"][..], &["a", "n1", "n2", "n3", "b"][..]),
            ] {
                let label = format!("{mode} {from} {}", before.len());
                let ul = doc.create_element("ul").unwrap();
                let mut list =
                    TemplateList::new(ul.clone(), ParsedTemplate::new(&doc, ROW).unwrap());
                update(&mut list, before).unwrap();
                let mut got = None;
                with_pollution(mode, from, &mut || got = Some(update(&mut list, after)));
                assert!(is_clean(), "{label}");
                got.expect(&label).expect(&label);
                assert_in_step(&ul, &list, after, &label);
                update(&mut list, after).unwrap();
                assert_in_step(&ul, &list, after, &label);
                // 返された並びのノードが正しい行を指していること（既存の行の並べ替えと削除）。
                let next: Vec<&str> = after.iter().rev().skip(1).copied().collect();
                update(&mut list, &next).unwrap();
                assert_in_step(&ul, &list, &next, &label);
            }
        }
    }
}
