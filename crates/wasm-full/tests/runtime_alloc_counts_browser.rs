//! Runtime 経路（mount / update）の割り当て数を数える診断ブラウザテスト（イシュー #4257）。
//!
//! 結果は次の 1 行で `console.log` へ出す。しきい値は置かず、DOM 結果の自己検証のみ行う。
//!
//! ```text
//! runtime-allocs: op=<mount|update_partial|update_replace> allocs=<n> deallocs=<n> reallocs=<n> bytes=<n>
//! ```
//!
//! HTML 文字列は組み立てず、ノード木 API のみで view を作る。

#![cfg(target_arch = "wasm32")]

use fandhe_frontend_core::keyed::keyed_list;
use fandhe_frontend_core::{el, text, Node};
use fandhe_frontend_interactive::{Component, DirtyTracked};
use fandhe_frontend_wasm_client::{BindingSource, BoundValue};
use fandhe_frontend_wasm_full::Runtime;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use wasm_bindgen_test::*;
use web_sys::{Event, EventInit};

wasm_bindgen_test_configure!(run_in_browser);

const ROWS: usize = 1000;

static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static DEALLOCS: AtomicUsize = AtomicUsize::new(0);
static REALLOCS: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);

struct CountingAlloc;

// SAFETY: Layout 契約を変えず System へ委譲し、カウンタを加算するだけ。
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        // SAFETY: 契約は呼び出し側から引き継ぐ。
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        // SAFETY: 契約は呼び出し側から引き継ぐ。
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        DEALLOCS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: ptr と layout は alloc 系と同じ組で渡される。
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        REALLOCS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(new_size, Ordering::Relaxed);
        // SAFETY: 契約は呼び出し側から引き継ぐ。
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

fn reset() {
    for c in [&ALLOCS, &DEALLOCS, &REALLOCS, &BYTES] {
        c.store(0, Ordering::Relaxed);
    }
}

fn report(op: &str) -> usize {
    let allocs = ALLOCS.load(Ordering::Relaxed);
    web_sys::console::log_1(
        &format!(
            "runtime-allocs: op={op} allocs={allocs} deallocs={} reallocs={} bytes={}",
            DEALLOCS.load(Ordering::Relaxed),
            REALLOCS.load(Ordering::Relaxed),
            BYTES.load(Ordering::Relaxed),
        )
        .into(),
    );
    allocs
}

#[derive(Debug, Clone)]
struct Rows {
    labels: Vec<String>,
    dirty: Vec<&'static str>,
}

enum RowsAction {
    /// 10 行ごとにラベルを変える。
    Partial,
    /// 全行のラベルを変える。
    Replace,
}

impl Component for Rows {
    type Action = RowsAction;

    fn update(&mut self, action: Self::Action) {
        self.dirty.clear();
        match action {
            RowsAction::Partial => {
                for (i, l) in self.labels.iter_mut().enumerate().step_by(10) {
                    *l = format!("partial-{i}");
                }
            }
            RowsAction::Replace => {
                for (i, l) in self.labels.iter_mut().enumerate() {
                    *l = format!("replace-{i}");
                }
            }
        }
        self.dirty.push("items");
    }

    fn view(&self) -> Node {
        let items: Vec<(String, Node)> = self
            .labels
            .iter()
            .enumerate()
            .map(|(i, l)| {
                (
                    i.to_string(),
                    el("li", vec![("class", "row")], vec![text(l)]),
                )
            })
            .collect();
        let list = keyed_list("ul", vec![], "items", items).expect("valid keyed items");
        el("div", vec![], vec![list])
    }

    fn decode_action(name: &str, _payload: &str) -> Option<Self::Action> {
        match name {
            "partial" => Some(RowsAction::Partial),
            "replace" => Some(RowsAction::Replace),
            _ => None,
        }
    }
}

impl DirtyTracked for Rows {
    fn dirty_fields(&self) -> &[&'static str] {
        &self.dirty
    }
}

impl BindingSource for Rows {
    fn bound_value(&self, _field: &str) -> Option<BoundValue> {
        None
    }
}

fn click(root: &web_sys::Element, action: &str) {
    let doc = web_sys::window().unwrap().document().unwrap();
    let trigger = doc.create_element("button").unwrap();
    trigger.set_attribute("data-action", action).unwrap();
    root.append_child(&trigger).unwrap();
    let init = EventInit::new();
    init.set_bubbles(true);
    let ev = Event::new_with_event_init_dict("click", &init).unwrap();
    trigger.dispatch_event(&ev).unwrap();
    trigger.remove();
}

#[wasm_bindgen_test]
fn runtime_alloc_counts() {
    let doc = web_sys::window().unwrap().document().unwrap();
    let container = doc.create_element("div").unwrap();
    container.set_id("runtime-alloc-root");
    doc.body().unwrap().append_child(&container).unwrap();

    let state = Rows {
        labels: (0..ROWS).map(|i| format!("row-{i}")).collect(),
        dirty: Vec::new(),
    };

    reset();
    let runtime = Runtime::mount("runtime-alloc-root", state).expect("mount must succeed");
    assert!(report("mount") > 0);
    let root = runtime.root().clone();
    assert_eq!(
        root.query_selector_all("li.row").unwrap().length() as usize,
        ROWS
    );

    reset();
    click(&root, "partial");
    assert!(report("update_partial") > 0);
    let rows = root.query_selector_all("li.row").unwrap();
    assert_eq!(rows.length() as usize, ROWS);
    assert_eq!(
        rows.item(10).unwrap().text_content().as_deref(),
        Some("partial-10")
    );
    assert_eq!(
        rows.item(11).unwrap().text_content().as_deref(),
        Some("row-11")
    );

    reset();
    click(&root, "replace");
    assert!(report("update_replace") > 0);
    let rows = root.query_selector_all("li.row").unwrap();
    assert_eq!(
        rows.item(999).unwrap().text_content().as_deref(),
        Some("replace-999")
    );

    container.remove();
}
