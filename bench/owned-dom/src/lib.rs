//! DOM 所有権モデルの手書きスパイク（bench/owned-dom/README.md、#4367）。
//!
//! Node 木は作らない。wasm 側が持つのはキー・DOM ハンドル・前回書いた値の表だけで、
//! DOM を読み戻さず、束縛点ごとに前回値と比べて変わった所だけを書く。
//! 行の作成はコンパイル時定数の `<template>` の複製、並び替えは前回キー列だけの差分で行う。

#![deny(unsafe_code)]

pub mod diff;
pub mod label;
pub mod template;

use std::cell::RefCell;

use diff::{reconcile, Host, Ref};
use label::{build_label, id_string};
use template::RowTemplate;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsValue;
use web_sys::{Document, Element, Node};

const TBODY_ID: &str = "bench-body";
const ROW_COUNT: u32 = 1000;
/// swap / remove / select の対象位置（JFB の swapRows と同じ）。
const SWAP_A: usize = 1;
const SWAP_B: usize = 998;

/// 描画したい状態。
struct Row {
    id: u32,
    label: String,
    selected: bool,
}

/// DOM 側の所有物。`shown_*` は最後に DOM へ書いた値。
struct Slot {
    key: u32,
    tr: Element,
    label_text: Node,
    shown_label: String,
    shown_selected: bool,
}

#[derive(Default)]
struct State {
    rows: Vec<Row>,
    slots: Vec<Slot>,
    mount: Option<(Element, RowTemplate)>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(thread_local_v2, js_name = document)]
    static DOCUMENT: Option<Document>;
}

fn err(msg: &str) -> JsValue {
    JsValue::from_str(msg)
}

fn document() -> Result<Document, JsValue> {
    DOCUMENT
        .with(Clone::clone)
        .ok_or_else(|| err("document is unavailable"))
}

fn make_slot(template: &RowTemplate, row: &Row) -> Result<Slot, JsValue> {
    let bindings = template.instantiate()?;
    bindings.id_text.set_node_value(Some(&id_string(row.id)));
    bindings.label_text.set_node_value(Some(&row.label));
    if row.selected {
        bindings.tr.set_attribute("class", "danger")?;
    }
    Ok(Slot {
        key: row.id,
        tr: bindings.tr,
        label_text: bindings.label_text,
        shown_label: row.label.clone(),
        shown_selected: row.selected,
    })
}

struct WebHost<'a> {
    document: &'a Document,
    tbody: &'a Element,
    template: &'a RowTemplate,
    rows: &'a [Row],
    old: Vec<Option<Slot>>,
    created: Vec<Option<Slot>>,
}

impl WebHost<'_> {
    fn element(&self, node: Ref) -> Result<&Element, JsValue> {
        let slot = match node {
            Ref::Old(j) => self.old.get(j),
            Ref::New(i) => self.created.get(i),
        };
        slot.and_then(Option::as_ref)
            .map(|s| &s.tr)
            .ok_or_else(|| err("diff: row handle is missing"))
    }

    fn make(&mut self, new: usize) -> Result<Element, JsValue> {
        let row = self
            .rows
            .get(new)
            .ok_or_else(|| err("diff: row index is out of range"))?;
        let slot = make_slot(self.template, row)?;
        let tr = slot.tr.clone();
        *self
            .created
            .get_mut(new)
            .ok_or_else(|| err("diff: row index is out of range"))? = Some(slot);
        Ok(tr)
    }
}

impl Host for WebHost<'_> {
    type Error = JsValue;

    fn remove_all(&mut self) -> Result<(), JsValue> {
        self.tbody.set_text_content(Some(""));
        Ok(())
    }

    fn remove(&mut self, old: usize) -> Result<(), JsValue> {
        let slot = self
            .old
            .get_mut(old)
            .and_then(Option::take)
            .ok_or_else(|| err("diff: row handle is missing"))?;
        self.tbody.remove_child(&slot.tr)?;
        Ok(())
    }

    fn create(&mut self, new: usize) -> Result<(), JsValue> {
        self.make(new).map(|_| ())
    }

    fn create_all(&mut self, count: usize) -> Result<(), JsValue> {
        let fragment = self.document.create_document_fragment();
        for i in 0..count {
            let tr = self.make(i)?;
            fragment.append_child(&tr)?;
        }
        self.tbody.append_child(&fragment)?;
        Ok(())
    }

    fn insert_before(&mut self, node: Ref, anchor: Option<Ref>) -> Result<(), JsValue> {
        let anchor: Option<&Node> = match anchor {
            Some(a) => Some(self.element(a)?),
            None => None,
        };
        self.tbody.insert_before(self.element(node)?, anchor)?;
        Ok(())
    }
}

/// 束縛点ごとに前回値と比べ、変わった所だけを書く。
fn sync(rows: &[Row], slots: &mut [Slot]) -> Result<(), JsValue> {
    for (row, slot) in rows.iter().zip(slots.iter_mut()) {
        if slot.shown_label != row.label {
            slot.label_text.set_node_value(Some(&row.label));
            slot.shown_label.clone_from(&row.label);
        }
        if slot.shown_selected != row.selected {
            slot.tr
                .set_attribute("class", if row.selected { "danger" } else { "" })?;
            slot.shown_selected = row.selected;
        }
    }
    Ok(())
}

fn render_inner(state: &mut State) -> Result<(), JsValue> {
    if state.mount.is_none() {
        let document = document()?;
        let tbody = document
            .get_element_by_id(TBODY_ID)
            .ok_or_else(|| err("#bench-body element not found"))?;
        state.mount = Some((tbody, RowTemplate::new(&document)?));
    }
    let State { rows, slots, mount } = state;
    let (tbody, template) = mount.as_ref().ok_or_else(|| err("mount is missing"))?;
    let old_keys: Vec<u32> = slots.iter().map(|s| s.key).collect();
    let new_keys: Vec<u32> = rows.iter().map(|r| r.id).collect();

    let mut host = WebHost {
        document: &document()?,
        tbody,
        template,
        rows,
        old: std::mem::take(slots).into_iter().map(Some).collect(),
        created: (0..rows.len()).map(|_| None).collect(),
    };
    let mapping = reconcile(&mut host, &old_keys, &new_keys)?;
    let WebHost {
        mut old,
        mut created,
        ..
    } = host;
    let mut next: Vec<Slot> = Vec::with_capacity(mapping.len());
    for (i, source) in mapping.iter().enumerate() {
        let taken = match source {
            Some(j) => old.get_mut(*j).and_then(Option::take),
            None => created.get_mut(i).and_then(Option::take),
        };
        next.push(taken.ok_or_else(|| err("diff: row handle is missing"))?);
    }
    sync(rows, &mut next)?;
    *slots = next;
    Ok(())
}

/// 失敗時は表を空へ戻し、次の描画が空の状態から再構築できるようにする。
fn render(state: &mut State) -> Result<(), JsValue> {
    let result = render_inner(state);
    if result.is_err() {
        state.slots.clear();
        if let Some((tbody, _)) = &state.mount {
            tbody.set_text_content(Some(""));
        }
    }
    result
}

fn with_state(f: impl FnOnce(&mut State) -> Result<(), JsValue>) -> Result<(), JsValue> {
    STATE.with(|cell| {
        let mut state = cell
            .try_borrow_mut()
            .map_err(|_| err("bench state is already borrowed"))?;
        f(&mut state)
    })
}

#[wasm_bindgen]
pub fn bench_create() -> Result<(), JsValue> {
    with_state(|state| {
        state.rows = (0..ROW_COUNT)
            .map(|id| Row {
                id,
                label: build_label(id),
                selected: false,
            })
            .collect();
        render(state)
    })
}

#[wasm_bindgen]
pub fn bench_update() -> Result<(), JsValue> {
    with_state(|state| {
        for row in state.rows.iter_mut().filter(|r| r.id % 10 == 0) {
            row.label.push_str(" !!!");
        }
        render(state)
    })
}

#[wasm_bindgen]
pub fn bench_clear() -> Result<(), JsValue> {
    with_state(|state| {
        state.rows.clear();
        render(state)
    })
}

/// index 1 と index 998 の行を入れ替える。行数が足りなければ何もしない。
#[wasm_bindgen]
pub fn bench_swap() -> Result<(), JsValue> {
    with_state(|state| {
        if state.rows.len() > SWAP_B {
            state.rows.swap(SWAP_A, SWAP_B);
            render(state)?;
        }
        Ok(())
    })
}

/// index 1 の行を消す。行が 2 行未満なら何もしない。
#[wasm_bindgen]
pub fn bench_remove() -> Result<(), JsValue> {
    with_state(|state| {
        if state.rows.len() > SWAP_A {
            state.rows.remove(SWAP_A);
            render(state)?;
        }
        Ok(())
    })
}

/// index 1 の行だけを選択状態（`class="danger"`）にする。行が 2 行未満なら何もしない。
#[wasm_bindgen]
pub fn bench_select() -> Result<(), JsValue> {
    with_state(|state| {
        let Some(target) = state.rows.get(SWAP_A).map(|r| r.id) else {
            return Ok(());
        };
        for row in &mut state.rows {
            row.selected = row.id == target;
        }
        render(state)
    })
}
