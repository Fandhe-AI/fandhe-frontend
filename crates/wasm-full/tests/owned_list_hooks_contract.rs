//! `OwnedRuntime` の一覧フックを囲む cfg が、宣言と差し替えのすべてで同一の式であることの契約。
//! feature が無いとき、モジュールは入らず、`owned_dom` は中身の無いスタブ（`no_hooks`）を使う。
//!
//! 走査ではなく、期待する行（アンカー）ごとに直前の属性を完全一致で比べる。
//! 属性は rustfmt の折り返しに依存しないよう空白を除いて比較する。

use std::fs;
use std::path::PathBuf;

const HOOKS_CFG: &str = r#"#[cfg(all(feature="owned-dom",any(feature="layout-animation",feature="presence",feature="stagger",feature="drag-gesture")))]"#;
const NO_HOOKS_CFG: &str = r#"#[cfg(not(all(feature="owned-dom",any(feature="layout-animation",feature="presence",feature="stagger",feature="drag-gesture"))))]"#;

fn read(rel: &str) -> Vec<String> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel);
    fs::read_to_string(p)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// `anchor` の行（trim 後に完全一致）ごとに、直前の `#[cfg(` から始まる属性が `cfg` と一致する。
/// 一致する行の数が `expected_count` であることも確かめる。
fn assert_gated(lines: &[String], anchor: &str, expected_count: usize, cfg: &str) {
    let idx: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.trim() == anchor)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(idx.len(), expected_count, "anchor count: {anchor}");
    for i in idx {
        let start = (0..i)
            .rev()
            .find(|&j| lines[j].trim_start().starts_with("#[cfg("))
            .unwrap_or_else(|| panic!("no cfg before: {anchor}"));
        let attr: String = lines[start..i]
            .iter()
            .flat_map(|l| l.chars())
            .filter(|c| !c.is_whitespace())
            .collect();
        assert_eq!(attr, cfg, "cfg before: {anchor}");
    }
}

#[test]
fn lib_declares_the_hooks_module_under_the_hooks_cfg() {
    let lines = read("src/lib.rs");
    assert_gated(&lines, "pub(crate) mod owned_list_hooks;", 1, HOOKS_CFG);
}

#[test]
fn owned_dom_switches_between_the_hooks_and_the_stub_by_the_hooks_cfg() {
    let lines = read("src/owned_dom.rs");
    assert_gated(
        &lines,
        "use crate::owned_list_hooks::MotionPlan;",
        1,
        HOOKS_CFG,
    );
    assert_gated(&lines, "use no_hooks::MotionPlan;", 1, NO_HOOKS_CFG);
    assert_gated(&lines, "mod no_hooks {", 1, NO_HOOKS_CFG);
}

const DRAG_CFG: &str = r#"#[cfg(feature="drag-gesture")]"#;

#[test]
fn drag_gesture_wiring_is_gated_by_the_drag_gesture_feature() {
    assert_gated(
        &read("src/owned_dom.rs"),
        "crate::drag_gesture::wire_drag_gesture(self.inner.root.clone())?;",
        1,
        DRAG_CFG,
    );
    let hooks = read("src/owned_list_hooks.rs");
    assert_gated(
        &hooks,
        "drag_after(view, region, initial, &change);",
        1,
        DRAG_CFG,
    );
    assert_gated(
        &hooks,
        "fn drag_after(view: &ListView<'_>, region: &RegionPlan, initial: bool, change: &ListChange) {",
        1,
        DRAG_CFG,
    );
}
