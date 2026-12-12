//! 工程別カウンタ用の入口（feature `alloc-counter` 限定の診断用、`bench/PROTOCOL.md` §10.6）。
//!
//! `bench_create` / `bench_update` / `bench_clear` と同じ操作を同じ順序で 1 工程ずつ実行する。
//! 中間状態は `thread_local` の `Option` に保持する（保持自体は割り当てを伴わない）。
//! 引数は割り当てを起こさない整数で渡し、工程名は [`bench_stage_name`] が計測窓の外で返す。
//! 全工程の合計が一括入口の計測値と一致することはランナーが検証する。

use super::{build_label, build_tbody_node, tbody_element, STATE};
use fandhe_frontend_core::Node;
use fandhe_frontend_wasm_client::{
    apply_keyed_list, apply_keyed_list_with_previous, KeyedDomState, KeyedListApplyResult,
};
use std::cell::RefCell;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsValue;

const CREATE: &[&str] = &[
    "rows",
    "tree",
    "store_rows",
    "lookup",
    "prev_take",
    "apply",
    "commit",
    "drop_temps",
];
const UPDATE: &[&str] = &[
    "rows",
    "tree",
    "lookup",
    "prev_take",
    "apply",
    "commit",
    "drop_temps",
];
const CLEAR: &[&str] = UPDATE;

fn stages_of(op: u32) -> Option<&'static [&'static str]> {
    match op {
        0 => Some(CREATE),
        1 => Some(UPDATE),
        2 => Some(CLEAR),
        _ => None,
    }
}

#[derive(Default)]
struct Pending {
    rows: Option<Vec<(u32, String)>>,
    node: Option<Node>,
    target: Option<(web_sys::Document, web_sys::Element)>,
    prev_copy: Option<Option<Node>>,
    dom_state: KeyedDomState,
    result: Option<KeyedListApplyResult>,
}

thread_local! {
    static PENDING: RefCell<Pending> = RefCell::new(Pending::default());
}

fn out_of_order() -> JsValue {
    JsValue::from_str("bench: stage executed out of order")
}

/// `op`（0: create / 1: update / 2: clear）の `idx` 番目の工程名。範囲外は空文字列。
#[wasm_bindgen]
pub fn bench_stage_name(op: u32, idx: u32) -> String {
    stages_of(op)
        .and_then(|s| s.get(idx as usize))
        .map_or_else(String::new, |name| (*name).to_string())
}

/// `op` の `idx` 番目の工程を 1 つ実行する。
///
/// # Errors
///
/// `op` / `idx` が範囲外、工程の実行順が不正、または DOM 解決・keyed list 不変条件違反のとき `Err`。
#[wasm_bindgen]
pub fn bench_stage_run(op: u32, idx: u32) -> Result<(), JsValue> {
    let name = stages_of(op)
        .and_then(|s| s.get(idx as usize))
        .ok_or_else(|| JsValue::from_str("bench: unknown stage"))?;
    PENDING.with(|cell| {
        let mut p = cell.borrow_mut();
        match *name {
            "rows" => {
                // update は一括入口と同じく STATE.rows をその場で更新し、clear は旧行を捨てる。
                // tree 工程は STATE.rows を借用する（行データを複製しない）。
                match op {
                    0 => p.rows = Some((0..1000u32).map(|id| (id, build_label(id))).collect()),
                    1 => STATE.with(|s| {
                        for (id, label) in s.borrow_mut().rows.iter_mut() {
                            if *id % 10 == 0 {
                                label.push_str(" !!!");
                            }
                        }
                    }),
                    _ => STATE.with(|s| s.borrow_mut().rows = Vec::new()),
                }
            }
            "tree" => {
                let node = match op {
                    0 => build_tbody_node(p.rows.as_ref().ok_or_else(out_of_order)?)?,
                    _ => STATE.with(|s| build_tbody_node(&s.borrow().rows))?,
                };
                p.node = Some(node);
            }
            "store_rows" => {
                let rows = p.rows.take().ok_or_else(out_of_order)?;
                STATE.with(|s| s.borrow_mut().rows = rows);
            }
            "lookup" => {
                let element = tbody_element()?;
                let window =
                    web_sys::window().ok_or_else(|| JsValue::from_str("window is unavailable"))?;
                let document = window
                    .document()
                    .ok_or_else(|| JsValue::from_str("document is unavailable"))?;
                p.target = Some((document, element));
            }
            "prev_take" => {
                // 一括入口と同じく前回木は複製せず取り出す（Achieved のときだけ commit で戻す）。
                p.prev_copy = Some(STATE.with(|s| s.borrow_mut().previous.take()));
                p.dom_state = STATE.with(|s| std::mem::take(&mut s.borrow_mut().dom_state));
            }
            "apply" => {
                let prev = p.prev_copy.take().ok_or_else(out_of_order)?;
                let (document, element) = p.target.clone().ok_or_else(out_of_order)?;
                let new_node = p.node.take().ok_or_else(out_of_order)?;
                let mut dom_state = std::mem::take(&mut p.dom_state);
                let result = match prev {
                    Some(previous_node) => apply_keyed_list_with_previous(
                        &document,
                        &element,
                        previous_node,
                        new_node,
                        &mut dom_state,
                    ),
                    None => apply_keyed_list(&document, &element, new_node, &mut dom_state),
                };
                p.dom_state = dom_state;
                p.result = Some(result);
            }
            "commit" => {
                let result = p.result.take().ok_or_else(out_of_order)?;
                let dom_state = std::mem::take(&mut p.dom_state);
                STATE.with(|s| s.borrow_mut().dom_state = dom_state);
                STATE.with(|s| match result {
                    KeyedListApplyResult::Achieved { node, .. } => {
                        s.borrow_mut().previous = Some(node);
                    }
                    KeyedListApplyResult::ResyncRequired { .. } => {
                        s.borrow_mut().previous = None;
                    }
                });
            }
            _ => {
                *p = Pending::default();
            }
        }
        Ok(())
    })
}
