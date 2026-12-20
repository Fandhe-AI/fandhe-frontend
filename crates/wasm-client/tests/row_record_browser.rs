//! 新規行の値を 1 本の文字列へ直接記録する経路（`RowRecord`）の実ブラウザ回帰テスト（イシュー #4594）。
//!
//! 順不同・書き直し・値なし・非 ASCII の行が 1 行ずつ作る経路と同じ DOM と前回値になること、
//! 記録の途中の失敗が一覧を壊さないこと、XSS のペイロードが文字のまま入ることを確かめる。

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

const ROW: Template = template!("li"[("b"[text])("i"[text])("u"[text])]);
/// `ROW` の行に属さない束縛（位置が違う Text）。
const OTHER: Template = template!("p"[("b"[("i"[text])])]);

// `f` の間に一括の経路が複製した行数。行は `li` の複製か、`li` を並べた fragment の複製で作られる。
// 失敗しても必ず元へ戻す。
#[wasm_bindgen(inline_js = r#"
const real = Node.prototype.cloneNode;
export function count_batch_clones(f) {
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
    fn count_batch_clones(f: &mut dyn FnMut()) -> u32;
}

/// 1 行への書き込みの列。`None` は値を空にする。
type Ops = Vec<(usize, Option<String>)>;

fn doc() -> Document {
    web_sys::window().unwrap().document().unwrap()
}

fn new_list() -> (Element, TemplateList) {
    let container = doc().create_element("ul").unwrap();
    doc().body().unwrap().append_child(&container).unwrap();
    let parsed = ParsedTemplate::new(&doc(), ROW).unwrap();
    (container.clone(), TemplateList::new(container, parsed))
}

fn fill(row: &mut TemplateInstance, ops: &Ops) -> Result<(), JsValue> {
    for (i, v) in ops {
        let b = &row.bindings()[*i];
        match v {
            Some(v) => drop(row.set_at(*i, b.checked(v).unwrap())?),
            None => row.clear(b)?,
        }
    }
    Ok(())
}

fn record(rec: &mut RowRecord<'_>, ops: &Ops) -> Result<(), JsValue> {
    for (i, v) in ops {
        let b = &rec.bindings()[*i];
        match v {
            Some(v) => drop(rec.set_at(*i, b.checked(v).unwrap())?),
            None => rec.clear(b)?,
        }
    }
    Ok(())
}

fn update(list: &mut TemplateList, batched: bool, rows: &[(&str, Ops)]) {
    let keys: Vec<&str> = rows.iter().map(|r| r.0).collect();
    let one = |i: usize, row: &mut TemplateInstance| fill(row, &rows[i].1);
    if batched {
        list.update_batched(&doc(), &keys, one, |i, rec| record(rec, &rows[i].1))
            .unwrap();
    } else {
        list.update(&doc(), &keys, one).unwrap();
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

/// 各行の 3 つのセルのテキスト。行の中に雛形以外の要素が無いことも確かめる。
fn cells(el: &Element) -> Vec<[String; 3]> {
    let rows = el.children();
    (0..rows.length())
        .map(|r| {
            let row = rows.item(r).unwrap();
            assert_eq!(row.query_selector_all("*").unwrap().length(), 3);
            [0, 1, 2].map(|c| row.children().item(c).unwrap().text_content().unwrap())
        })
        .collect()
}

fn s(v: &str) -> Option<String> {
    Some(v.to_string())
}

/// 文書順の値だけの行。
fn plain(v: [&str; 3]) -> Ops {
    v.iter().enumerate().map(|(i, v)| (i, s(v))).collect()
}

#[wasm_bindgen_test]
fn any_write_order_agrees_with_the_one_by_one_path() {
    let rows: Vec<(&str, Ops)> = vec![
        ("ordered", plain(["1", "日本語", "x"])),
        ("reversed", vec![(2, s("c")), (1, s("𠮷")), (0, s("あ"))]),
        (
            "rewritten",
            vec![
                (0, s("old")),
                (1, s("😀")),
                (0, s("👨‍👩‍👧 longer")),
                (2, s("z")),
                (1, s("")),
            ],
        ),
        ("cleared", vec![(1, s("x")), (1, None), (2, None)]),
        ("untouched", vec![]),
        (
            "bom",
            vec![(1, s("\u{feff}é")), (0, s("\u{feff}")), (2, s(""))],
        ),
        ("last", plain(["", "", "末尾"])),
    ];
    // 2 回目は同じ行の値を伸ばす・縮める・空にする。前回値の範囲がずれていれば DOM が食い違う。
    let next: Vec<(&str, Ops)> = rows
        .iter()
        .enumerate()
        .map(|(i, (k, _))| {
            let long = "長い値😀".repeat(i + 1);
            (*k, vec![(1, s(&long)), (0, s("")), (2, s(k))])
        })
        .collect();
    let run = |batched: bool| {
        let (el, mut list) = new_list();
        let n = count_batch_clones(&mut || update(&mut list, batched, &rows));
        assert_eq!(n, if batched { rows.len() as u32 } else { 0 });
        let created = cells(&el);
        update(&mut list, batched, &next);
        let updated = cells(&el);
        // 前回値が DOM と同じなら、同じ値の再反映は何も書かない（`next` は書き直しを含まない）。
        assert_eq!(writes(&el, || update(&mut list, batched, &next)), 0);
        el.remove();
        (created, updated)
    };
    let (created, updated) = run(true);
    assert_eq!((created.clone(), updated), run(false));
    let own = |v: [&str; 3]| v.map(String::from);
    assert_eq!(
        created,
        [
            own(["1", "日本語", "x"]),
            own(["あ", "𠮷", "c"]),
            own(["👨‍👩‍👧 longer", "", "z"]),
            // 値を書かなかった束縛は、雛形の Text（空白 1 文字）のまま。
            own([" ", "", ""]),
            own([" ", " ", " "]),
            own(["\u{feff}", "\u{feff}é", ""]),
            own(["", "", "末尾"]),
        ]
    );
}

#[wasm_bindgen_test]
fn failure_while_recording_empties_the_list_and_recovers() {
    let foreign = &OTHER.bindings()[0];
    // 前からある行の数、値の大きさ（大きい方は記録が複数の塊に分かれる）、失敗する行、失敗の種類。
    for kept in [0, 2] {
        for size in [1, 200_000] {
            for at in [0, 1, 3] {
                for rejected in [false, true] {
                    let (el, mut list) = new_list();
                    let label = format!("kept={kept} size={size} at={at} rejected={rejected}");
                    let keys: Vec<String> = (0..kept + 4).map(|i| format!("k{i}")).collect();
                    let big = "日".repeat(size);
                    let rows: Vec<(&str, Ops)> = keys
                        .iter()
                        .map(|k| (k.as_str(), plain([k, &big, "z"])))
                        .collect();
                    update(&mut list, true, &rows[..kept]);

                    let mut result = None;
                    let clones = count_batch_clones(&mut || {
                        result = Some(list.update_batched(
                            &doc(),
                            &keys,
                            |i, row| fill(row, &rows[i].1),
                            |i, rec| {
                                if i != kept + at {
                                    return record(rec, &rows[i].1);
                                }
                                // 行の途中まで書いてから失敗する。
                                record(rec, &vec![(1, s("partial"))])?;
                                if rejected {
                                    rec.set_at(0, foreign.checked("x").unwrap()).map(|_| ())
                                } else {
                                    Err(JsValue::from_str("boom"))
                                }
                            },
                        ));
                    });
                    assert!(
                        matches!(result, Some(Err(TemplateListError::Dom(_)))),
                        "{label}"
                    );
                    assert_eq!(clones, 0, "{label}");
                    assert_eq!((list.len(), list.keys().len()), (0, 0), "{label}");
                    assert_eq!(el.child_nodes().length(), 0, "{label}");

                    let n = count_batch_clones(&mut || update(&mut list, true, &rows));
                    assert_eq!(n as usize, rows.len(), "{label}");
                    let want: Vec<[String; 3]> = keys
                        .iter()
                        .map(|k| [k.clone(), big.clone(), "z".to_string()])
                        .collect();
                    assert!(cells(&el) == want, "{label}");
                    assert_eq!(writes(&el, || update(&mut list, true, &rows)), 0, "{label}");
                    el.remove();
                }
            }
        }
    }
}

/// 拒否された書き込みを呼び出し側が無視しても、ほかの値は正しい位置に入る。
#[wasm_bindgen_test]
fn rejected_write_does_not_shift_the_other_values() {
    let foreign = &OTHER.bindings()[0];
    let (el, mut list) = new_list();
    list.update_batched(
        &doc(),
        &["a", "b"],
        |_, _| Ok(()),
        |i, rec| {
            let b = rec.bindings();
            rec.set_at(0, b[0].checked(["日", "本"][i]).unwrap())?;
            assert!(rec.set_at(1, foreign.checked("rejected").unwrap()).is_err());
            assert!(rec.clear(foreign).is_err());
            rec.set_at(2, b[2].checked("z").unwrap()).map(|_| ())
        },
    )
    .unwrap();
    assert_eq!(cells(&el), [["日", " ", "z"], ["本", " ", "z"]]);
    el.remove();
}

#[wasm_bindgen_test]
fn xss_payloads_stay_text_in_any_write_order() {
    let payloads = [
        "<script>alert(1)</script>",
        "<img src=x onerror=\"alert(1)\">",
        "\"><svg onload=alert(1)>",
        "</b></li><li onclick=\"alert(1)\">",
        "javascript:alert(1)",
        "&lt;b&gt;\0\u{feff}😀",
    ];
    for p in payloads {
        let (el, mut list) = new_list();
        let rows: Vec<(&str, Ops)> = vec![
            ("ordered", plain([p, p, p])),
            ("reversed", vec![(2, s(p)), (1, s(p)), (0, s(p))]),
            (
                "rewritten",
                vec![(0, s("x")), (2, s(p)), (0, s(p)), (1, s(p))],
            ),
        ];
        let n = count_batch_clones(&mut || update(&mut list, true, &rows));
        assert_eq!(n, 3, "{p}");
        // `cells` は雛形の 3 要素のほかに要素が無いことも確かめる。
        assert_eq!(cells(&el), vec![[p; 3]; 3], "{p}");
        assert_eq!(el.child_nodes().length(), 3, "{p}");
        el.remove();
    }
}
