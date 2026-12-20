//! 連続する新規行をまとめて作る経路の実ブラウザテスト（REQ-1）。
//!
//! 束縛がテキストだけの一覧へ 2 行以上のペイロードを流し、文字として入ることと、
//! 束縛点の型違いで一覧が空へ戻ることを確かめる。1 行ずつ作る経路との結果の一致も固定する。

#![cfg(target_arch = "wasm32")]

use fandhe_frontend_core::{template, Template};
use fandhe_frontend_interactive::Component;
use fandhe_frontend_wasm_full::owned_dom::{is_dangerous_attr, OwnedRuntime, OwnedView, Region};
use fandhe_frontend_wasm_full::DispatchOutcome;
use js_sys::Promise;
use std::borrow::Cow;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen_futures::JsFuture;
use wasm_bindgen_test::*;
use web_sys::{Document, Element};

wasm_bindgen_test_configure!(run_in_browser);

// `cloneNode` の差し替えは `watching` の `finally` と `arm`（各テストの冒頭）の両方で元へ戻す。
// `alert` はネイティブへ戻さない。遅れて走ったハンドラがダイアログを開いてページを止めないため。
// wasm の panic は巻き戻らず Rust の `Drop` が走らないので、戻す処理は JS 側に置く。
#[wasm_bindgen(inline_js = r#"
const real = { clone: Node.prototype.cloneNode };
let batched = 0;
let observer = null;
function restore() {
  Node.prototype.cloneNode = real.clone;
}
// スクリプト実行の検知を初期化する。`alert` と `window.__pwned`・`window.__x` への書き込みを実行の印とする。
export function arm() {
  restore();
  delete window.__pwned;
  delete window.__x;
  window.alert = function () { window.__pwned = 1; };
}
export function disarm() {
  restore();
  window.alert = function () { window.__late = 1; };
}
export function pwned() {
  return window.__pwned !== undefined || window.__x !== undefined;
}
// 画像の読み込み失敗（`onerror`）が 1 回処理されるまで待つ。`ok` は処理されたら true、時間切れなら false。
export function canary() {
  return new Promise(function (resolve) {
    const img = new Image();
    img.onerror = function () { resolve(true); };
    img.src = "data:,";
    setTimeout(function () { resolve(false); }, 5000);
  });
}
// 実行の印が立つまで `ms` ミリ秒を上限に待つ。
export function wait_pwned(ms) {
  return new Promise(function (resolve) {
    const t0 = Date.now();
    (function poll() {
      if (pwned()) return resolve(true);
      if (Date.now() - t0 > ms) return resolve(false);
      setTimeout(poll, 5);
    })();
  });
}
export function tick() {
  return new Promise(function (resolve) { setTimeout(resolve, 0); });
}
// `f` の実行中だけ、複製で作られた `li` のうち一括の経路の行数を数え、`broken` 番目はテキストをコメントへ替える。
// 行は `li` の複製か、`li` を並べた fragment の複製で作られる。
// `f` が失敗しても必ず元へ戻す。
export function watching(broken, f) {
  batched = 0;
  let n = 0;
  Node.prototype.cloneNode = function (deep) {
    const out = real.clone.call(this, deep);
    const made = out.nodeType === 11 ? [...out.childNodes] : [out];
    for (const row of made.filter(function (r) { return r.localName === "li"; })) {
      if (new Error().stack.includes("fw_build_rows")) batched += 1;
      if (n++ === broken) row.lastChild.firstChild.replaceWith(document.createComment("x"));
    }
    return out;
  };
  try {
    f();
  } finally {
    Node.prototype.cloneNode = real.clone;
  }
  return batched;
}
export function clone_is_native() {
  return Node.prototype.cloneNode === real.clone;
}
export function alert_is_stubbed() {
  return !String(window.alert).includes("[native code]");
}
// `watching` の中で失敗しても元へ戻ること。
export function watching_throws() {
  try {
    watching(-1, function () { throw new Error("x"); });
  } catch (e) {
    return clone_is_native();
  }
  return false;
}
// 検知器の陽性対照用。製品の経路ではなく、テストの中だけで HTML を入れる。
export function inject_html(host, html) {
  host.innerHTML = html;
}
export function inject_script(host, html) {
  host.appendChild(document.createRange().createContextualFragment(html));
}
export function observe(el) {
  observer = new MutationObserver(function () {});
  observer.observe(el, { subtree: true, childList: true, characterData: true, attributes: true });
}
export function take_summary() {
  const out = {};
  for (const r of observer.takeRecords()) out[r.type] = (out[r.type] ?? 0) + 1;
  observer.disconnect();
  return JSON.stringify(Object.keys(out).sort().map(function (k) { return [k, out[k]]; }));
}
"#)]
extern "C" {
    fn arm();
    fn disarm();
    fn pwned() -> bool;
    fn tick() -> Promise;
    fn canary() -> Promise;
    fn wait_pwned(ms: u32) -> Promise;
    fn watching(broken: i32, f: &mut dyn FnMut()) -> u32;
    fn clone_is_native() -> bool;
    fn alert_is_stubbed() -> bool;
    fn watching_throws() -> bool;
    fn inject_html(host: &Element, html: &str);
    fn inject_script(host: &Element, html: &str);
    fn observe(el: &Element);
    fn take_summary() -> String;
}

/// 実行の有無を見る前の待ち。画像の `onerror` が実際に 1 回処理されるまで待ち（時間切れは失敗）、さらに 1 tick 待つ。
/// 固定の待ち時間だけでは、遅いときに「まだ実行されていない」だけで陰性が通ってしまう。
async fn settle() {
    let seen = JsFuture::from(canary()).await.unwrap();
    assert_eq!(seen.as_bool(), Some(true), "onerror was never processed");
    JsFuture::from(tick()).await.unwrap();
}

/// 実行の印が立つまで待つ（陽性対照用。時間切れなら `false`）。
async fn wait_for_pwned() -> bool {
    let seen = JsFuture::from(wait_pwned(5000)).await.unwrap();
    seen.as_bool() == Some(true)
}

/// 検知器を初期化し、書き込みの種類ごとの件数を返す。
fn observed(el: &Element, f: impl FnOnce()) -> String {
    observe(el);
    f();
    take_summary()
}

const ROW: Template = template!("li"[("b"[text])("i"[text])]);

const PAYLOADS: [&str; 8] = [
    "<script>window.__pwned=1</script>",
    "<img src=\"data:,\" onerror=\"window.__pwned=1\">",
    "\"><svg onload=\"window.__pwned=1\">",
    "</i></li></ul><script>window.__pwned=1</script>",
    "&lt;b&gt;&amp;",
    "日本語\u{1F600}\u{20BB7}",
    "",
    "\u{FEFF}\0\r\n",
];

/// `owned_dom_xss_browser.rs` の `PAYLOADS` と同じ並び（`owned_dom_row_batch_contract.rs` が一致を確かめる）。
const XSS_PAYLOADS: [&str; 6] = [
    "<script>window.__x=1</script>",
    "<img src=x onerror=alert(1)>",
    "\" onmouseover=\"alert(1)",
    "'><svg onload=alert(1)>",
    "</li><script>alert(1)</script>",
    "&lt;b&gt;",
];

/// `cell` の添字が `PAYLOADS.len()` のとき、値を渡さない（`row_value` が `None`）。
const HOLE: usize = PAYLOADS.len();

#[derive(Clone)]
struct App {
    rows: usize,
    shift: usize,
    /// 全セルを同じ値にする。
    fixed: Option<&'static str>,
}

impl App {
    fn new(rows: usize, shift: usize) -> Self {
        Self {
            rows,
            shift,
            fixed: None,
        }
    }

    fn cell(&self, row: usize, binding: usize) -> Option<&'static str> {
        if let Some(v) = self.fixed {
            return Some(v);
        }
        match (row + binding * 3 + self.shift) % (HOLE + 1) {
            HOLE => None,
            i => Some(PAYLOADS[i]),
        }
    }

    /// DOM に入るはずのテキスト。
    fn text(&self, row: usize, binding: usize) -> &'static str {
        self.cell(row, binding).unwrap_or("")
    }
}

enum Act {
    Add,
    AddOne,
    Shift,
}

impl Component for App {
    type Action = Act;

    fn update(&mut self, action: Act) {
        match action {
            Act::Add => self.rows += 3,
            Act::AddOne => self.rows += 1,
            Act::Shift => self.shift += 1,
        }
    }

    fn view(&self) -> fandhe_frontend_core::Node {
        fandhe_frontend_core::text("")
    }

    fn decode_action(name: &str, _: &str) -> Option<Act> {
        match name {
            "add" => Some(Act::Add),
            "add_one" => Some(Act::AddOne),
            "shift" => Some(Act::Shift),
            _ => None,
        }
    }
}

impl OwnedView for App {
    const REGIONS: &'static [Region] = &[Region::List {
        container: "batch-list",
        row: ROW,
    }];

    fn value(&self, _: usize, _: usize) -> Option<Cow<'_, str>> {
        None
    }

    fn row_count(&self, _: usize) -> usize {
        self.rows
    }

    fn row_key(&self, _: usize, row: usize) -> Cow<'_, str> {
        Cow::Owned(row.to_string())
    }

    fn row_value(&self, _: usize, row: usize, binding: usize) -> Option<Cow<'_, str>> {
        self.cell(row, binding).map(Cow::Borrowed)
    }
}

/// 検知器を初期化し、空の一覧を持つページを作って、その一覧の要素を返す。
fn page() -> Element {
    arm();
    let doc: Document = web_sys::window().unwrap().document().unwrap();
    if let Some(old) = doc.get_element_by_id("batch-root") {
        old.remove();
    }
    let root = doc.create_element("div").unwrap();
    root.set_id("batch-root");
    let list = doc.create_element("ul").unwrap();
    list.set_id("batch-list");
    root.append_child(&list).unwrap();
    doc.body().unwrap().append_child(&root).unwrap();
    list
}

/// 各行が `li > b, i` だけで、値が文字として入っていることを確かめる。
fn assert_rows(list: &Element, app: &App) {
    assert_eq!(list.child_nodes().length() as usize, app.rows);
    assert_eq!(
        list.query_selector_all("*").unwrap().length() as usize,
        app.rows * 3
    );
    for r in 0..app.rows {
        let row = list.children().item(r as u32).unwrap();
        assert_eq!(row.attributes().length(), 0);
        for (b, tag) in ["B", "I"].iter().enumerate() {
            let cell = row.children().item(b as u32).unwrap();
            assert_eq!(cell.tag_name(), *tag);
            assert_eq!(cell.attributes().length(), 0);
            let want = app.text(r, b);
            assert_eq!(cell.child_nodes().length(), 1);
            assert_eq!(cell.text_content().unwrap(), want);
        }
    }
}

/// 危険な要素・属性が一覧の中に無いこと。
fn assert_inert(list: &Element) {
    assert!(list
        .query_selector("script, img, svg, iframe, object, embed")
        .unwrap()
        .is_none());
    let all = list.query_selector_all("*").unwrap();
    for i in 0..all.length() {
        let el: Element = wasm_bindgen::JsCast::dyn_into(all.item(i).unwrap()).unwrap();
        let attrs = el.attributes();
        for j in 0..attrs.length() {
            let a = attrs.item(j).unwrap();
            assert!(!is_dangerous_attr(&a.name(), &a.value()));
        }
    }
}

#[wasm_bindgen_test]
async fn payloads_stay_text_on_mount_append_and_update() {
    let list = page();
    let mut rt = None;
    let n = watching(-1, &mut || {
        rt = Some(OwnedRuntime::mount("batch-root", App::new(8, 0)).unwrap());
    });
    let rt = rt.unwrap();
    assert_eq!(n, 8);
    assert_rows(&list, &rt.component());

    let mut out = None;
    let n = watching(-1, &mut || out = Some(rt.dispatch_action("add", "")));
    assert_eq!(out, Some(Ok(DispatchOutcome::Dispatched)));
    assert_eq!(n, 3);
    assert_rows(&list, &rt.component());

    for _ in 0..=HOLE {
        rt.dispatch_action("shift", "").unwrap();
        assert_rows(&list, &rt.component());
    }
    settle().await;
    assert!(!pwned());
    disarm();
}

#[wasm_bindgen_test]
async fn existing_xss_payloads_stay_text_through_the_batch_path() {
    for p in XSS_PAYLOADS {
        let list = page();
        let app = App {
            fixed: Some(p),
            ..App::new(3, 0)
        };
        let mut rt = None;
        let n = watching(-1, &mut || {
            rt = Some(OwnedRuntime::mount("batch-root", app.clone()).unwrap());
        });
        let rt = rt.unwrap();
        assert_eq!(n, 3, "{p}");
        assert_rows(&list, &rt.component());
        assert_inert(&list);

        let n = watching(-1, &mut || {
            rt.dispatch_action("add", "").unwrap();
        });
        assert_eq!(n, 3, "{p}");
        rt.dispatch_action("shift", "").unwrap();
        assert_rows(&list, &rt.component());
        assert_inert(&list);
        assert_eq!(list.text_content().unwrap(), p.repeat(12), "{p}");

        settle().await;
        assert!(!pwned(), "{p}");
    }
    disarm();
}

/// 検知器が実行を見つけられること（上のテストが「何も起きなかった」だけで通らないための陽性対照）。
/// 製品の経路ではなく、テストの中だけで HTML を入れる。
#[wasm_bindgen_test]
async fn detector_sees_executed_payloads() {
    let host = page();
    assert!(!pwned());
    settle().await;
    assert!(!pwned());

    let cases: [(&str, bool); 5] = [
        ("<img src=\"data:,\" onerror=\"window.__pwned=1\">", false),
        ("<img src=\"data:,\" onerror=\"window.__x=1\">", false),
        ("<img src=\"data:,\" onerror=\"alert(1)\">", false),
        ("<img src=x onerror=alert(1)>", false),
        ("<script>window.__pwned=1</script>", true),
    ];
    for (html, script) in cases {
        arm();
        assert!(!pwned(), "{html}");
        if script {
            inject_script(&host, html);
        } else {
            inject_html(&host, html);
        }
        // ハンドラが走り終えるまで待つ。走り終えた後は、遅れて動くものが残らない。
        assert!(wait_for_pwned().await, "{html}");
        host.set_text_content(Some(""));
    }

    // 文字として入れた同じ文字列では検知しない。
    arm();
    host.set_text_content(Some(cases[0].0));
    settle().await;
    assert!(!pwned());
    disarm();
}

#[wasm_bindgen_test]
fn patched_prototypes_are_restored_even_when_the_callback_fails() {
    page();
    assert!(clone_is_native());
    assert!(watching_throws());
    // 戻し忘れがあっても、次のテストの冒頭（`page`）が戻す。
    watching(-1, &mut || ());
    assert!(clone_is_native());
    assert!(alert_is_stubbed());
    disarm();
    assert!(alert_is_stubbed());
}

#[wasm_bindgen_test]
fn chunk_starting_with_bom_keeps_it() {
    let list = page();
    // 先頭の行の先頭の値（`PAYLOADS[7]`）が U+FEFF で始まり、連結した文字列全体もそれで始まる。
    let app = App::new(4, 7);
    assert_eq!(app.text(0, 0).chars().next(), Some('\u{FEFF}'));
    let mut rt = None;
    let n = watching(-1, &mut || {
        rt = Some(OwnedRuntime::mount("batch-root", app.clone()).unwrap());
    });
    let rt = rt.unwrap();
    assert_eq!(n, 4);
    let first = list.first_element_child().unwrap().first_element_child();
    assert_eq!(
        first.unwrap().text_content().unwrap().chars().next(),
        Some('\u{FEFF}')
    );
    assert_rows(&list, &rt.component());
    disarm();
}

/// 同じ最終状態を、まとめて作る経路と 1 行ずつ作る経路で作り、結果を比べる。
struct Trace {
    html: String,
    steady: String,
    after_each_shift: Vec<(String, String)>,
}

fn trace(one_by_one: bool, rows: usize, shift: usize) -> (Trace, u32) {
    let list = page();
    let mut rt = None;
    let n = watching(-1, &mut || {
        rt = Some(if one_by_one {
            let rt = OwnedRuntime::mount("batch-root", App::new(1, shift)).unwrap();
            for _ in 1..rows {
                rt.dispatch_action("add_one", "").unwrap();
            }
            rt
        } else {
            OwnedRuntime::mount("batch-root", App::new(rows, shift)).unwrap()
        });
    });
    let rt = rt.unwrap();
    assert_rows(&list, &rt.component());
    let html = list.inner_html();
    // 同じ値の再反映は何も書かない（前回値が DOM と一致している）。
    let steady = observed(&list, || {
        rt.refresher().refresh().unwrap();
    });
    // 全セルの値が変わり、値なしとの行き来も含む。書き込みの種類・件数と DOM が一致する。
    let after_each_shift = (0..=HOLE)
        .map(|_| {
            let writes = observed(&list, || {
                rt.dispatch_action("shift", "").unwrap();
            });
            assert_rows(&list, &rt.component());
            (writes, list.inner_html())
        })
        .collect();
    disarm();
    (
        Trace {
            html,
            steady,
            after_each_shift,
        },
        n,
    )
}

#[wasm_bindgen_test]
fn batch_and_one_by_one_paths_agree_on_dom_and_prev_values() {
    for (rows, shift) in [(2, 0), (5, 3), (6, 7), (9, 1)] {
        let (batched, n_batched) = trace(false, rows, shift);
        let (single, n_single) = trace(true, rows, shift);
        // 片方だけが一括の経路を通っている。
        assert_eq!((n_batched as usize, n_single), (rows, 0), "{rows} {shift}");
        assert_eq!(batched.html, single.html, "{rows} {shift}");
        assert_eq!(batched.steady, single.steady, "{rows} {shift}");
        assert_eq!(batched.steady, "[]");
        assert_eq!(batched.after_each_shift, single.after_each_shift);
    }
}

/// 複製が壊れたときの結果（エラー・空になった一覧・復旧後の DOM）。
fn failure_outcome(
    batch: bool,
    shift: usize,
) -> (
    Result<DispatchOutcome, wasm_bindgen::JsValue>,
    u32,
    String,
    String,
) {
    let list = page();
    // 一括: 2 行から 3 行を足して 5 行（足す 3 行が一括）。1 行ずつ: 4 行へ 1 行を足して 5 行。
    let rt = OwnedRuntime::mount("batch-root", App::new(if batch { 2 } else { 4 }, shift)).unwrap();
    let mut failed = None;
    let n = watching(if batch { 1 } else { 0 }, &mut || {
        failed = Some(rt.dispatch_action(if batch { "add" } else { "add_one" }, ""));
    });
    let failed = failed.unwrap();
    assert_eq!(rt.component().rows, 5);
    let emptied = list.child_nodes().length();
    assert_eq!(rt.refresher().refresh(), Ok(true));
    assert_rows(&list, &rt.component());
    let recovered = list.inner_html();
    let steady = observed(&list, || {
        rt.refresher().refresh().unwrap();
    });
    disarm();
    (failed, emptied, recovered, format!("{n}{steady}"))
}

#[wasm_bindgen_test]
fn batch_and_one_by_one_paths_agree_on_failure() {
    for shift in [0, 4, 7] {
        let (e1, empty1, html1, tail1) = failure_outcome(true, shift);
        let (e2, empty2, html2, tail2) = failure_outcome(false, shift);
        assert!(e1.is_err());
        assert_eq!(e1, e2);
        assert_eq!((empty1, empty2), (0, 0));
        assert_eq!(html1, html2);
        // 一括は 3 行を複製してから壊れた 2 行目で止まり、1 行ずつは 1 行目で止まる。復旧後は書き込みが無い。
        assert_eq!((tail1.as_str(), tail2.as_str()), ("3[]", "0[]"));
    }
}

#[wasm_bindgen_test]
fn wrong_node_type_empties_the_list_and_recovers() {
    let list = page();
    let rt = OwnedRuntime::mount("batch-root", App::new(2, 0)).unwrap();
    assert_rows(&list, &rt.component());

    let mut failed = None;
    let n = watching(1, &mut || failed = Some(rt.dispatch_action("add", "")));
    assert_eq!(n, 3);
    assert!(failed.unwrap().is_err());
    assert_eq!(list.child_nodes().length(), 0);

    assert_eq!(rt.refresher().refresh(), Ok(true));
    assert_eq!(rt.component().rows, 5);
    assert_rows(&list, &rt.component());
    disarm();
}
