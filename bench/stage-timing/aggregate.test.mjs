// aggregate.mjs の純関数テスト（素の node 実行）。
import assert from "node:assert/strict";
import { buildRows, mean, median, p50, range, render } from "./aggregate.mjs";

assert.equal(median([3, 1, 2]), 2);
assert.equal(median([4, 1, 3, 2]), 2, "偶数個は下側");
assert.deepEqual(range([3, 1, 2]), [1, 3]);
assert.equal(p50([5, 1, 3]), 3);
assert.equal(mean([1, 2, 3]), 2);

// 14 区間 × 6 分類。ops 区間に dom_write 100 回・合計 0.5 ms、dom_read 10 回・合計 0.1 ms。
const sections = ["entry", "rows", "tree", "store_rows", "lookup", "prep_old", "prep_new", "ops", "parent_attrs", "cache", "old_drop", "compose", "commit", "exit"];
const categories = ["dom_write", "dom_read", "attr_enum", "boundary_internal", "observer", "unclassified"];
const t = sections.map(() => 0);
t[1] = 0.1; t[2] = 0.3; t[7] = 1.0; t[10] = 0.2; t[11] = 0.05; t[0] = 0.01;
const ct = new Array(14 * 6).fill(0);
const cn = new Array(14 * 6).fill(0);
ct[7 * 6 + 0] = 0.5; cn[7 * 6 + 0] = 100;
ct[7 * 6 + 1] = 0.1; cn[7 * 6 + 1] = 10;
const mk = (withCounts) => ({
  categories, sections, reps: 2,
  calibration: { wrapper: { inner_recorded_ns_per_call: 0 }, bias: { calls: 10, per_call_sum_ms_median: 1, bulk_ms_median: 1 } },
  ops: { create: { op_ms: [1.7, 1.7], layout_ms: [1, 1], t: [t, t], ct_sum: withCounts ? ct.map((x) => x * 2) : null, cn_sum: withCounts ? cn.map((x) => x * 2) : null } },
});
const r = buildRows(mk(false), mk(true), "create");
assert.ok(Math.abs(r.rows.dom_write - 0.5) < 1e-9);
assert.ok(Math.abs(r.rows.dom_read_incl_attr - 0.1) < 1e-9);
assert.ok(Math.abs(r.rows.reconcile - (1.0 + 0.05 - 0.6)) < 1e-9, "照合は DOM 分を引いた残り");
assert.ok(Math.abs(r.rows.old_drop - 0.2) < 1e-9);
assert.ok(Math.abs(r.total - t.reduce((a, b) => a + b, 0)) < 1e-9, "行の合計は区間の合計と一致する");
assert.equal(r.counts.dom_write, 100);

// ラッパー補正: 1 回 1000 ns を差し引くと 100 回で 0.1 ms 減る。
const f2 = mk(true);
f2.calibration.wrapper.inner_recorded_ns_per_call = 1000;
const r2 = buildRows(mk(false), f2, "create");
assert.ok(Math.abs(r2.rows.dom_write - 0.4) < 1e-9);
// marks か full が空なら、分かる文言で失敗する。
assert.throws(() => render({ plain: [], marks: [], full: [{ ...mk(true), mode: "full" }] }), /no rounds to aggregate/);
assert.throws(() => render({ plain: [], marks: [{ ...mk(false), mode: "marks" }], full: [] }), /no rounds to aggregate/);
// mode が指定と違う、または sections/categories が揃わないと分かる文言で失敗する。
const withMode = (run, mode) => ({ ...run, mode });
const m1 = withMode(mk(false), "marks");
const f1 = withMode(mk(true), "full");
assert.throws(() => render({ plain: [], marks: [f1], full: [f1] }), /marks run 1: mode is "full", expected "marks"/);
assert.throws(() => render({ plain: [m1], marks: [m1], full: [f1] }), /plain run 1: mode is "marks", expected "plain"/);
assert.throws(() => render({ plain: [], marks: [m1], full: [m1] }), /full run 1: mode is "marks", expected "full"/);
assert.throws(() => render({ plain: [], marks: [m1], full: [{ ...f1, sections: sections.slice(1) }] }), /full run 1: sections differ/);
assert.throws(() => render({ plain: [], marks: [{ ...m1, categories: [] }], full: [f1] }), /marks run 1: categories is missing or empty/);
// marks の 2 ラン目以降が 1 ラン目と揃わなければ失敗する。plain が空でも失敗する。
assert.throws(() => render({ plain: [m1], marks: [m1, { ...m1, sections: sections.slice(1) }], full: [f1, f1] }), /marks run 2: sections differ/);
assert.throws(() => render({ plain: [], marks: [m1], full: [f1] }), /plain has 0 lines/);
console.log("aggregate.test.mjs: ok");
