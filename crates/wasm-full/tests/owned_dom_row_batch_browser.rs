//! 連続する新規行をまとめて作る経路の実ブラウザテスト（REQ-1）。
//!
//! 束縛がテキストだけの一覧へ 2 行以上のペイロードを流し、文字として入ることと、
//! 束縛点の型違いで一覧が空へ戻ることを確かめる。

#![cfg(target_arch = "wasm32")]

use fandhe_frontend_core::{template, Template};
use fandhe_frontend_interactive::Component;
use fandhe_frontend_wasm_full::owned_dom::{OwnedRuntime, OwnedView, Region};
use fandhe_frontend_wasm_full::DispatchOutcome;
use std::borrow::Cow;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen_test::*;
use web_sys::{Document, Element};

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen(inline_js = r#"
const original = Node.prototype.cloneNode;
let batched = 0;
// `li` の複製のうち一括の経路から呼ばれた回数を数え、`broken` 番目はテキストをコメントへ替える。
export function watch_clones(broken) {
  batched = 0;
  let n = 0;
  Node.prototype.cloneNode = function (deep) {
    const row = original.call(this, deep);
    if (this.localName !== "li") return row;
    if (new Error().stack.includes("fw_build_rows")) batched += 1;
    if (n++ === broken) row.lastChild.firstChild.replaceWith(document.createComment("x"));
    return row;
  };
}
export function stop_watching() {
  Node.prototype.cloneNode = original;
  return batched;
}
export function pwned() {
  return window.__pwned !== undefined;
}
"#)]
extern "C" {
    fn watch_clones(broken: i32);
    fn stop_watching() -> u32;
    fn pwned() -> bool;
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

struct App {
    rows: usize,
    shift: usize,
}

impl App {
    fn cell(&self, row: usize, binding: usize) -> &'static str {
        PAYLOADS[(row + binding * 3 + self.shift) % PAYLOADS.len()]
    }
}

enum Act {
    Add,
    Shift,
}

impl Component for App {
    type Action = Act;

    fn update(&mut self, action: Act) {
        match action {
            Act::Add => self.rows += 3,
            Act::Shift => self.shift += 1,
        }
    }

    fn view(&self) -> fandhe_frontend_core::Node {
        fandhe_frontend_core::text("")
    }

    fn decode_action(name: &str, _: &str) -> Option<Act> {
        match name {
            "add" => Some(Act::Add),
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
        Some(Cow::Borrowed(self.cell(row, binding)))
    }
}

/// 空の一覧を持つページを作り、その一覧の要素を返す。
fn page() -> Element {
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
        for (b, tag) in ["B", "I"].iter().enumerate() {
            let cell = row.children().item(b as u32).unwrap();
            assert_eq!(cell.tag_name(), *tag);
            assert_eq!(cell.attributes().length(), 0);
            assert_eq!(cell.child_nodes().length(), 1);
            assert_eq!(cell.text_content().unwrap(), app.cell(r, b));
        }
    }
    assert!(!pwned());
}

#[wasm_bindgen_test]
fn payloads_stay_text_on_mount_append_and_update() {
    let list = page();
    watch_clones(-1);
    let rt = OwnedRuntime::mount("batch-root", App { rows: 8, shift: 0 }).unwrap();
    assert_eq!(stop_watching(), 8);
    assert_rows(&list, &rt.component());

    watch_clones(-1);
    assert_eq!(
        rt.dispatch_action("add", ""),
        Ok(DispatchOutcome::Dispatched)
    );
    assert_eq!(stop_watching(), 3);
    assert_rows(&list, &rt.component());

    rt.dispatch_action("shift", "").unwrap();
    assert_rows(&list, &rt.component());
}

#[wasm_bindgen_test]
fn wrong_node_type_empties_the_list_and_recovers() {
    let list = page();
    let rt = OwnedRuntime::mount("batch-root", App { rows: 2, shift: 0 }).unwrap();
    assert_rows(&list, &rt.component());

    watch_clones(1);
    let failed = rt.dispatch_action("add", "");
    assert_eq!(stop_watching(), 2);
    assert!(failed.is_err());
    assert_eq!(list.child_nodes().length(), 0);

    assert_eq!(rt.refresher().refresh(), Ok(true));
    assert_eq!(rt.component().rows, 5);
    assert_rows(&list, &rt.component());
}
