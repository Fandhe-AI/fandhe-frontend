// aggregate.mjs の純関数テスト（素の node 実行）。
import assert from "node:assert/strict";
import { SECTIONS, CATEGORIES } from "./profile.mjs";
import { buildStages, diffs, opMean, perCallNs, render, validateRuns } from "./aggregate.mjs";

const ns = SECTIONS.length;
const nc = CATEGORIES.length;
const si = (n) => SECTIONS.indexOf(n);
const ci = (n) => CATEGORIES.indexOf(n);

function run({ mode, ver, opMs, t, ct, cn, reps = 2 }) {
  const mk = (x) => (x ? [x, x] : null);
  const op = (ms) => ({ op_ms: [ms, ms], layout_ms: [0, 0], t: mk(t), ct_sum: ct && ct.map((v) => v * reps), cn_sum: cn && cn.map((v) => v * reps) });
  return {
    mode, version: `0.1.0+spike-${ver}`, reps, profile: "owned", sections: SECTIONS, categories: CATEGORIES,
    ops: { create: op(opMs), update: op(opMs), clear: op(opMs) },
    unclassified: {}, rows_ok: true, escape_ok: true,
    calibration: {
      resolution: { crossOriginIsolated: true, min_ms: 0.005 },
      wrapper: { raw_ns_per_call: 1, wrapped_ns_per_call: 2, inner_recorded_ns_per_call: 0 },
      bias: { calls: 10, bulk_ms_median: 1, per_call_sum_ms_median: 1, ratio_per_call_over_bulk: 1 },
    },
  };
}

// 区間時間の合計 = op 時間（構成上の恒等式）。rows_build に clone 100 回 0.2 ms・write 200 回 0.1 ms、assemble に write 300 回 0.15 ms。
const t = new Array(ns).fill(0);
t[si("action")] = 0.5; t[si("keys")] = 0.05; t[si("rows_build")] = 1.0; t[si("insert")] = 0.3; t[si("fresh_alloc")] = 0.03; t[si("assemble_prep")] = 0.04; t[si("assemble")] = 0.4; t[si("exit")] = 0.05;
const total = t.reduce((a, b) => a + b, 0);
const ct = new Array(ns * nc).fill(0);
const cn = new Array(ns * nc).fill(0);
ct[si("rows_build") * nc + ci("clone")] = 0.2; cn[si("rows_build") * nc + ci("clone")] = 100;
ct[si("rows_build") * nc + ci("write")] = 0.1; cn[si("rows_build") * nc + ci("write")] = 200;
ct[si("assemble") * nc + ci("write")] = 0.15; cn[si("assemble") * nc + ci("write")] = 300;
const marks = run({ mode: "marks", ver: "owned-timed", opMs: total, t });
const full = run({ mode: "full", ver: "owned-timed", opMs: total, t, ct, cn });

const st = buildStages(marks, full, "create");
assert.ok(Math.abs(st.total - total) < 1e-9, "工程別の合計は marks の op 平均に一致する");
const byKey = Object.fromEntries(st.rows.map((r) => [r.key, r]));
assert.equal(byKey.rb_clone.calls, 100);
assert.ok(Math.abs(byKey.rb_clone.ms - 0.2) < 1e-9);
assert.ok(Math.abs(byKey.rb_rust.ms - 0.7) < 1e-9, "Rust のみ = 区間 − DOM");
assert.ok(Math.abs(byKey.assemble_prep.ms - 0.04) < 1e-9);
assert.ok(Math.abs(byKey.fresh_alloc.ms - 0.03) < 1e-9);
assert.equal(byKey.asm_write.calls, 300);
assert.ok(Math.abs(byKey.asm_rust.ms - 0.25) < 1e-9, "assemble の Rust のみ = 区間 − DOM");

// 除去の差はラウンドごとの対。
const plain = [run({ mode: "plain", ver: "owned-base", opMs: 1.4 }), run({ mode: "plain", ver: "owned-base", opMs: 1.5 })];
const none = [run({ mode: "plain", ver: "owned-nochecked", opMs: 1.3 }), run({ mode: "plain", ver: "owned-nochecked", opMs: 1.45 })];
const d = diffs(plain, none, "create");
assert.ok(Math.abs(d.median - -0.1) < 1e-9);
assert.deepEqual(d.range.map((x) => Number(x.toFixed(6))), [-0.1, -0.05]);

// 傾き: x8 が 7 回ぶん多く 2000 回 → 0.014 ms 差なら 1 回 1 ns。回数 0 の op は null。
const x8 = [run({ mode: "plain", ver: "owned-checkedx8", opMs: 1.414 })];
assert.ok(Math.abs(perCallNs([plain[0]], x8, "create", 2000).median - 1) < 1e-6);
assert.ok(Math.abs(perCallNs([plain[0]], x8, "create", 1000).median - 2) < 1e-6);
assert.equal(perCallNs([plain[0]], x8, "update", 0), null);
assert.equal(opMean(plain[0], "create"), 1.4);

// 検証: mode・version の不一致で失敗する。
assert.throws(() => validateRuns(plain, "plain", { mode: "marks" }), /mode is plain/);
assert.throws(() => validateRuns(plain, "plain", { version: "+spike-owned-timed" }), /does not end with/);
// 別の増幅構成のデータを渡したら失敗する。
const fs8 = [run({ mode: "plain", ver: "owned-findslotx8", opMs: 1.2 })];
assert.throws(() => validateRuns(fs8, "checkedx8", { version: "+spike-owned-checkedx8" }), /does not end with/);
assert.throws(() => render({ plain, marks: [marks], full: [full], checkedx8: fs8 }), /does not end with/);
// marks・full は profile と区間表が owned のものでなければ失敗する。
assert.throws(() => render({ plain, marks: [{ ...marks, profile: "legacy" }], full: [full] }), /profile is legacy, expected owned/);
assert.throws(() => render({ plain, marks: [marks], full: [{ ...full, sections: ["entry"] }] }), /sections differ/);
assert.throws(() => render({ plain, marks: plain, full: [full] }), /mode is plain, expected marks/);

const fx = [run({ mode: "plain", ver: "owned-findslotx8", opMs: 1.414 })];
const ax = [run({ mode: "plain", ver: "owned-allocx8", opMs: 1.407 })];
const vx = [run({ mode: "plain", ver: "owned-vecx8", opMs: 1.428 })];
const text = render({ plain: [plain[0]], marks: [marks], full: [full], nochecked: none, checkedx8: x8, findslotx8: fx, allocx8: ax, vecx8: vx });
assert.match(text, /工程別/);
assert.match(text, /1 回あたりの費用/);
assert.match(text, /C2 find_slot/);
assert.match(text, /C4 apply の Vec 削減（判定値）\ \| create \| 0\.004 /);
assert.match(text, /C4 区間の直接計時（fresh_alloc \+ assemble_prep） \| create \| 0\.070 /);
assert.match(text, /apply の fresh の確保/);
console.log("aggregate.test ok");
