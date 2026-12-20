//! `TemplateList::update_batched`（連続する新規行の一括作成）の実ブラウザ回帰テスト（イシュー #4582）。
//!
//! 同じ入力列を `update`（1 行ずつ）と `update_batched` で動かし、DOM と前回値（同じ値の再反映で
//! 書き込み 0 件）が一致することを比べる。一括の経路を通った行数も step ごとに固定する。

#![cfg(target_arch = "wasm32")]

use fandhe_frontend_core::{template, Template};
use fandhe_frontend_wasm_client::{
    ParsedTemplate, RowRecord, TemplateInstance, TemplateList, TemplateListError,
};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;
use web_sys::{Document, Element, MutationObserver, MutationObserverInit};

wasm_bindgen_test_configure!(run_in_browser);

const ROW: Template = template!("li"[("b"[text])("i"[text])]);

// 一括の経路（`fw_build_rows` から呼ばれた複製）の行数だけを数える。行は `li` の複製か、`li` を並べた
// fragment の複製で作られる。失敗しても必ず元へ戻す。
#[wasm_bindgen(inline_js = r#"
const real = Node.prototype.cloneNode;
export function count_batched(f) {
  let n = 0;
  Node.prototype.cloneNode = function (deep) {
    const out = real.call(this, deep);
    const made = out.nodeType === 11 ? [...out.childNodes] : [out];
    if (new Error().stack.includes("fw_build_rows")) n += made.filter((r) => r.localName === "li").length;
    return out;
  };
  try {
    f();
  } finally {
    Node.prototype.cloneNode = real;
  }
  return n;
}
"#)]
extern "C" {
    fn count_batched(f: &mut dyn FnMut()) -> u32;
}

fn doc() -> Document {
    web_sys::window().unwrap().document().unwrap()
}

/// 世代 `gen` の値。`u` で始まる行の 2 つ目の束縛は世代 0 では値なし（記録も書き込みもしない）。
/// `big` の行は 1 つ目の束縛が 600,000 バイトで、3 行そろうと 1 回の呼び出しの上限を超える。
fn val(key: &str, binding: usize, gen: u32) -> Option<String> {
    if key.starts_with('u') && binding == 1 && gen == 0 {
        return None;
    }
    if key.starts_with("big") && binding == 0 {
        return Some(format!("{key}:{}", "日".repeat(200_000)));
    }
    Some(format!("{key}|{binding}|{gen}|\u{FEFF}<b>\u{1F600}"))
}

type Fill<'a> = Box<dyn FnMut(usize, &mut TemplateInstance) -> Result<(), JsValue> + 'a>;

fn filler<'a>(keys: &'a [&'a str], gen: u32) -> Fill<'a> {
    Box::new(move |i, row| {
        for (b, binding) in row.bindings().iter().enumerate() {
            if let Some(v) = val(keys[i], b, gen) {
                row.set_at(b, binding.checked(&v).unwrap())?;
            }
        }
        Ok(())
    })
}

fn recorder<'a>(
    keys: &'a [&'a str],
    gen: u32,
) -> impl FnMut(usize, &mut RowRecord<'_>) -> Result<(), JsValue> + 'a {
    move |i, rec| {
        for (b, binding) in rec.bindings().iter().enumerate() {
            if let Some(v) = val(keys[i], b, gen) {
                rec.set_at(b, binding.checked(&v).unwrap())?;
            }
        }
        Ok(())
    }
}

fn writes(el: &Element, f: impl FnOnce()) -> u32 {
    let cb = Closure::<dyn FnMut(JsValue, JsValue)>::new(|_, _| {});
    let obs = MutationObserver::new(cb.as_ref().unchecked_ref()).unwrap();
    let init = MutationObserverInit::new();
    init.set_child_list(true);
    init.set_attributes(true);
    init.set_character_data(true);
    init.set_subtree(true);
    obs.observe_with_options(el, &init).unwrap();
    f();
    let n = obs.take_records().length();
    obs.disconnect();
    n
}

/// 各行の `b`・`i` のテキスト。
fn dom(el: &Element) -> Vec<(String, String)> {
    let rows = el.children();
    (0..rows.length())
        .map(|i| {
            let cells = rows.item(i).unwrap().children();
            assert_eq!(cells.length(), 2);
            let text = |n| cells.item(n).unwrap().text_content().unwrap();
            (text(0), text(1))
        })
        .collect()
}

struct Snap {
    dom: Vec<(String, String)>,
    /// この更新が DOM へ行った書き込みの件数。
    writes: u32,
    /// 同じ入力をもう一度反映したときの書き込みの件数（前回値が DOM と一致していれば 0）。
    steady: u32,
}

/// 入力列（キー列と世代）。`.2` は一括の経路で作る行数の期待値。
const STEPS: &[(&[&str], u32, u32)] = &[
    (&["a", "b", "c"], 0, 3),
    // 途中への挿入
    (&["a", "n1", "n2", "b", "c"], 0, 2),
    // 同じキー列で値が変わる
    (&["a", "n1", "n2", "b", "c"], 1, 0),
    // 新規の連続が複数（1 件・2 件・3 件）と並べ替え・削除
    (&["x1", "a", "y1", "y2", "n2", "z1", "z2", "z3", "c"], 1, 5),
    // 並べ替えと新規の混在
    (&["c", "z3", "q1", "a", "q2", "q3", "n2"], 1, 2),
    // 全置換
    (&["m1", "m2", "m3"], 1, 3),
    // 1 件だけの新規
    (&["m1", "m2", "m3", "one"], 1, 0),
    // 空へ、そして再作成
    (&[], 1, 0),
    (&["r1", "r2", "r3"], 1, 3),
    // 値なしの束縛と、合計が上限を超える複数 chunk
    (&["big1", "big2", "big3", "u1", "u2"], 0, 5),
    // 値なしだった束縛に値が入る
    (&["big1", "big2", "big3", "u1", "u2"], 1, 0),
    // 残る行の間に、値なしの束縛を持つ新規の連続
    (&["big1", "u3", "u4", "big2"], 0, 2),
];

fn run(batched: bool) -> (Vec<Snap>, Vec<u32>) {
    let document = doc();
    let container = document.create_element("ul").unwrap();
    document.body().unwrap().append_child(&container).unwrap();
    let mut list = TemplateList::new(
        container.clone(),
        ParsedTemplate::new(&document, ROW).unwrap(),
    );
    let apply = |list: &mut TemplateList, keys: &[&str], gen: u32| {
        if batched {
            list.update_batched(&document, keys, filler(keys, gen), recorder(keys, gen))
                .unwrap();
        } else {
            list.update(&document, keys, filler(keys, gen)).unwrap();
        }
    };
    let mut snaps = Vec::new();
    let mut counts = Vec::new();
    for (keys, gen, _) in STEPS {
        let mut w = 0;
        counts.push(count_batched(&mut || {
            w = writes(&container, || apply(&mut list, keys, *gen));
        }));
        let after = dom(&container);
        let steady = writes(&container, || apply(&mut list, keys, *gen));
        assert_eq!(list.len(), keys.len());
        snaps.push(Snap {
            dom: after,
            writes: w,
            steady,
        });
    }
    container.remove();
    (snaps, counts)
}

#[wasm_bindgen_test]
fn batched_and_one_by_one_updates_agree_on_dom_and_prev_values() {
    let (single, single_counts) = run(false);
    let (batched, batched_counts) = run(true);
    assert!(single_counts.iter().all(|n| *n == 0));
    let want: Vec<u32> = STEPS.iter().map(|s| s.2).collect();
    assert_eq!(batched_counts, want);
    for (i, ((keys, gen, _), (a, b))) in STEPS.iter().zip(single.iter().zip(&batched)).enumerate() {
        assert_eq!(a.dom.len(), keys.len(), "step {i}");
        for (r, key) in keys.iter().enumerate() {
            // 値を書かなかった束縛は、雛形の Text（空白 1 文字）のまま。
            let expect = |binding| val(key, binding, *gen).unwrap_or_else(|| " ".to_string());
            assert_eq!(b.dom[r], (expect(0), expect(1)), "step {i} row {key}");
        }
        assert_eq!(a.dom, b.dom, "step {i}");
        assert_eq!(a.writes, b.writes, "step {i}");
        assert_eq!((a.steady, b.steady), (0, 0), "step {i}");
    }
}

/// 空からの作成の途中で値の書き込みが失敗したら、一覧もコンテナも空のままで、次の更新で作り直せる。
#[wasm_bindgen_test]
fn failure_while_creating_from_empty_leaves_nothing_and_recovers() {
    let document = doc();
    // 1 行だけ（直接挿入）と 3 行（fragment・一括）。失敗は最後の行で起こす。
    for keys in [&["a"][..], &["a", "b", "c"]] {
        for batched in [false, true] {
            let container = document.create_element("ul").unwrap();
            let parsed = ParsedTemplate::new(&document, ROW).unwrap();
            let mut list = TemplateList::new(container.clone(), parsed);
            let last = keys.len() - 1;
            let boom = || Err(JsValue::from_str("boom"));
            let (mut fill, mut rec) = (filler(keys, 0), recorder(keys, 0));
            let fail_fill = |i: usize, row: &mut TemplateInstance| {
                fill(i, row)?;
                if i == last {
                    boom()
                } else {
                    Ok(())
                }
            };
            let result = if batched {
                list.update_batched(&document, keys, fail_fill, |i, row| {
                    rec(i, row)?;
                    if i == last {
                        boom()
                    } else {
                        Ok(())
                    }
                })
            } else {
                list.update(&document, keys, fail_fill)
            };
            assert!(matches!(result, Err(TemplateListError::Dom(_))));
            assert_eq!((list.len(), list.keys().len()), (0, 0));
            assert_eq!(container.child_nodes().length(), 0);

            list.update_batched(&document, keys, filler(keys, 0), recorder(keys, 0))
                .unwrap();
            let want: Vec<(String, String)> = keys
                .iter()
                .map(|k| (val(k, 0, 0).unwrap(), val(k, 1, 0).unwrap()))
                .collect();
            assert_eq!(dom(&container), want);
            assert!(list.rows().iter().zip(keys).enumerate().all(|(i, (r, k))| {
                list.keys().get(i) == Some(*k)
                    && container.children().item(i as u32).as_ref() == Some(r.root())
            }));
        }
    }
}
