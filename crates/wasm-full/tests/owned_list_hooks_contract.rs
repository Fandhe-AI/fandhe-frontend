//! `OwnedRuntime` の一覧フックを囲む cfg が、宣言と呼び出しのすべてで同一の式であることの契約。
//!
//! 走査ではなく、期待する行（アンカー）ごとに直前の属性を完全一致で比べる。
//! 属性は rustfmt の折り返しに依存しないよう空白を除いて比較する。

use std::fs;
use std::path::PathBuf;

const HOOKS_CFG: &str = r#"#[cfg(all(feature="owned-dom",any(feature="layout-animation",feature="presence",feature="stagger",feature="drag-gesture")))]"#;

fn read(rel: &str) -> Vec<String> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel);
    fs::read_to_string(p)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// `anchor` の行（trim 後に前方一致）ごとに、直前の `#[cfg(` から始まる属性が `HOOKS_CFG` と一致する。
/// 一致する行の数が `expected_count` であることも確かめる。
fn assert_gated(lines: &[String], anchor: &str, expected_count: usize) {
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
        assert_eq!(attr, HOOKS_CFG, "cfg before: {anchor}");
    }
}

#[test]
fn lib_declares_the_hooks_module_under_the_hooks_cfg() {
    let lines = read("src/lib.rs");
    assert_gated(&lines, "pub(crate) mod owned_list_hooks;", 1);
}

#[test]
fn owned_dom_gates_every_hook_site_with_the_hooks_cfg() {
    let lines = read("src/owned_dom.rs");
    for (anchor, n) in [
        ("motion: crate::owned_list_hooks::MotionPlan,", 1),
        ("let track = !self.motion.is_empty();", 1),
        (
            "let mut snapshots: Vec<Option<crate::owned_list_hooks::ListSnapshot>> = Vec::new();",
            1,
        ),
        (
            "let mut outcomes: Vec<crate::owned_list_hooks::RegionOutcome> = Vec::new();",
            1,
        ),
        ("if track && !initial {", 1),
        ("if track {", 3),
        ("fn after_hooks(", 1),
        (
            "let motion = crate::owned_list_hooks::MotionPlan::build(C::REGIONS, &containers);",
            1,
        ),
        ("motion,", 1),
    ] {
        assert_gated(&lines, anchor, n);
    }
}
