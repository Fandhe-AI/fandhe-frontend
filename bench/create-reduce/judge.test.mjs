// judge.mjs の自己テスト（素の node 実行）。作ったデータで、合格・不合格・未確定・A/A の無効のそれぞれを確かめる。
import assert from "node:assert/strict";
import { ADOPT, CANDIDATES, SCREEN } from "./config.mjs";
import { adopt, gcReference, holm, nextStep, parse, renderAdopt, renderScreen, screen, upperBound } from "./judge.mjs";

const N = 15;
const mk = (op, layout) => ({ op_ms: [op], layout_ms: [layout] });
/** 正の個数が pos の差の列（大きさ d、残りは −small）。 */
const signs = (pos, d, small = 0.001, n = N) => Array.from({ length: n }, (_, k) => (k < pos ? d : -small));

// ---- 統計 ----
assert.deepEqual(holm([0.01, 0.04, 0.03]).map((p) => +p.toFixed(4)), [0.03, 0.06, 0.06]);
assert.deepEqual(holm([0.9, 0.8]), [1, 1]);
const seq = Array.from({ length: 15 }, (_, i) => i + 1);
assert.equal(upperBound(seq), 12, "n=15 は大きい方から 4 番目");
assert.equal(upperBound(seq.slice(0, 10)), 9, "n=10 は大きい方から 2 番目");
assert.equal(upperBound([1, 2, 3, 4, 5]), Infinity, "n が足りない");

// ---- 段階 1 ----
/** gain[c] = ラウンドごとの短縮（op）、lay[c] = 同（layout）。 */
function screenRuns({ gain = {}, lay = {}, n = N } = {}) {
  const runs = {};
  for (const c of SCREEN) runs[c] = Array.from({ length: n }, (_, k) => ({ ops: { create: mk(1 + 0.01 * (k % 3) - (gain[c]?.[k] ?? 0), 0.5 - (lay[c]?.[k] ?? 0)) } }));
  return runs;
}
const all = (v) => Array(N).fill(v);

let s = screen(screenRuns({ gain: { "B-handles": all(0.04), "F-keys": all(0.012), "E-walk": all(0.009), "A-doubling": all(-0.05) } }));
assert.equal(s.status, "selected");
assert.deepEqual(s.kept, ["B-handles", "F-keys"], "閾値未満（0.009）と遅い案は残さない");
assert.equal(screen(screenRuns()).status, "none");
// Holm の境界: 案が 7 つなら、最も小さい p は 14/15 が要り、13/15（p=0.0074）では足りない。
assert.deepEqual(screen(screenRuns({ gain: { "C-record": signs(14, 0.03) } })).kept, ["C-record"]);
assert.deepEqual(screen(screenRuns({ gain: { "C-record": signs(13, 0.03) } })).kept, []);
// 他の案が先に通れば、残りの補正は軽くなる（7 案のうち 6 案が 15/15 なら、13/15 も通る）。
const six = Object.fromEntries(CANDIDATES.slice(1).map((c) => [c, all(0.03)]));
assert.equal(screen(screenRuns({ gain: { ...six, "A-doubling": signs(13, 0.03) } })).kept.length, 7);
// create の合計が 0.05 ms 以上悪化した案は、op が速くても残さない。0.05 未満なら残す。
s = screen(screenRuns({ gain: { "B-handles": all(0.04), "F-keys": all(0.04) }, lay: { "B-handles": all(-0.1), "F-keys": all(-0.08) } }));
assert.deepEqual(s.kept, ["F-keys"]);
assert.equal(s.rows.find((r) => r.name === "B-handles").worse, true);
// A/A の無効。どちらの向きでも、op だけでも合計だけでも無効にし、残す案を出さない。
for (const aa of [{ gain: { "base-aa": all(0.011) } }, { gain: { "base-aa": all(-0.011) } }, { lay: { "base-aa": all(0.06) } }, { gain: { "base-aa": signs(12, 0.011) } }]) {
  const r = screen(screenRuns({ ...aa, gain: { "B-handles": all(0.04), ...aa.gain } }));
  assert.equal(r.status, "invalid");
  assert.deepEqual(r.kept, []);
}
assert.equal(screen(screenRuns({ gain: { "base-aa": all(0.009), "B-handles": all(0.04) } })).status, "selected", "A/A が閾値未満なら有効");
assert.equal(screen(screenRuns({ n: 10, gain: { "B-handles": all(0.04) } })).status, "undecided");

// ---- 段階 2 ----
const HY = ["h-base", "h-base-aa", "h-all"];
/** add[構成][操作] = [op の加算, layout の加算]（正は遅い。関数ならラウンドごと）。 */
function adoptRuns(add = {}, n = N) {
  const runs = {};
  const at = (c, o, k) => {
    const v = add[c]?.[o] ?? [0, 0];
    return typeof v === "function" ? v(k) : v;
  };
  for (const c of [...ADOPT, ...HY]) {
    const ops = c.startsWith("h-") ? ["update"] : ["create", "update", "clear"];
    runs[c] = Array.from({ length: n }, (_, k) => ({ ops: Object.fromEntries(ops.map((o) => [o, mk(1 + 0.001 * (k % 4) + at(c, o, k)[0], 0.5 + at(c, o, k)[1])])) }));
  }
  return runs;
}
const sizes = (gzip, brotli = 34000) => ({ base: { gzip: 39500, brotli: 33700 }, all: { gzip, brotli } });
const ok = { sizes: sizes(40000), safety: "ok" };
const good = { all: { create: [-0.1, 0] }, "vanilla-base": { create: [-0.3, -0.1] } };
const check = (add, ext, decision, kinds = []) => {
  const r = adopt(adoptRuns({ ...good, ...add }), { ...ok, ...ext });
  assert.equal(r.decision, decision, r.reason);
  assert.deepEqual(r.fails.map((f) => f.kind), kinds);
  return r;
};

let r = check({}, {}, "adopt");
assert.ok(Math.abs(r.vanilla[0].all.op.median - 0.2) < 1e-9, "vanilla との残りの差");
// 不合格
check({ all: { create: [-0.013, -0.1] } }, {}, "reject", ["effect"]);
check({ all: { create: [-0.1, 0.06] } }, {}, "reject", ["effect"]);
// 合計はセッションの中央値がすべて正であること（3 つ目のセッションだけ 3 回悪い）。
check({ all: { create: (k) => (k >= 12 ? [-0.1, 0.2] : [-0.1, 0]) } }, {}, "reject", ["effect"]);
check({ all: { ...good.all, update: [0.006, 0] } }, {}, "reject", ["regression"]);
check({ all: { ...good.all, clear: [0, 0.06] } }, {}, "reject", ["regression"]);
check({ "h-all": { update: [0.006, 0] } }, {}, "reject", ["regression"]);
check({}, { sizes: sizes(41572) }, "reject", ["payload"]);
check({}, { sizes: sizes(41571) }, "adopt");
check({}, { safety: "fail" }, "reject", ["safety"]);
// 有意でも閾値未満の悪化は合格（§69.4 と同じ）。
check({ all: { ...good.all, update: [0.004, 0] } }, {}, "adopt");
// 有意差は無いが悪化を否定できない（15 対中 5 対が +0.02）ときは、§69.4 と同じく合格にし、注記だけを残す。
r = check({ all: { ...good.all, clear: (k) => [k % 3 === 0 ? 0.02 : 0, 0] } }, {}, "adopt");
assert.match(r.nonregs[1].why, /否定はできない/);
// 未確定: 操作ごとの A/A、create の A/A、入力不足、対の数の不足。
check({ "base-aa": { update: [-0.006, 0] } }, {}, "undecided");
check({ "h-base-aa": { update: [0.006, 0] } }, {}, "undecided");
check({ "base-aa": { create: [0.015, 0] } }, {}, "undecided");
check({ "base-aa": { create: [0, -0.06] } }, {}, "undecided");
check({}, { sizes: null }, "undecided");
check({}, { safety: null }, "undecided");
assert.equal(adopt(adoptRuns(good, 9), ok).decision, "undecided");
assert.equal(adopt(adoptRuns(good, 10), ok).decision, "adopt");

// ---- 不合格の後の手順 ----
const stage1 = { kept: ["B-handles", "D2-shrink", "F-keys"], opGain: { "B-handles": 0.04, "D2-shrink": 0.02, "F-keys": 0.03 }, gzipDelta: { "B-handles": 10, "D2-shrink": 300, "F-keys": 900 } };
const used = { used: stage1.kept, dropped: [] };
assert.deepEqual([nextStep(stage1, "reject", ["regression"], used).name, nextStep(stage1, "reject", ["regression", "payload"], used).name], ["D2-shrink", "D2-shrink"]);
assert.equal(nextStep(stage1, "reject", ["payload"], used).name, "F-keys", "30,000 B/ms が最大");
assert.equal(nextStep(stage1, "reject", ["regression", "effect"], used).action, "stop");
assert.equal(nextStep(stage1, "reject", ["safety"], used).action, "stop");
assert.equal(nextStep(stage1, "undecided", [], used).action, "remeasure");
assert.equal(nextStep(stage1, "adopt", [], used).action, "stop");
assert.equal(nextStep(stage1, "reject", ["regression"], { used: ["F-keys"], dropped: ["D2-shrink"] }).action, "stop", "最後の 1 案は外さない");
assert.equal(nextStep(stage1, "reject", ["regression"], { used: ["F-keys", "B-handles"], dropped: ["D2-shrink", "E-walk"] }).action, "stop", "上限");
assert.throws(() => nextStep({ opGain: {} }, "reject", ["payload"], used), /sizes are missing/);

// ---- 表示と引数 ----
const w = (a, b) => ({ op: { gc_n: a }, lay: { gc_n: b } });
const traces = { base: [{ rows: [w(1, 0), w(3, 2)] }] };
assert.deepEqual(gcReference(traces)[0].lay, { count: 1, rate: 0.5 });
const sr = screen(screenRuns({ gain: { "B-handles": all(0.04) } }));
assert.match(renderScreen(sr, { traces }), /判定: selected（残す: B-handles）/);
assert.match(renderScreen(sr, { traces }), /GC の回数/);
assert.doesNotMatch(renderScreen(sr, { relaxed: true }), /selected|条件を満たす/, "試走では判定を出さない");
const ar = adopt(adoptRuns(good), ok);
assert.match(renderAdopt(ar), /判定: adopt/);
assert.doesNotMatch(renderAdopt(ar, { relaxed: true }), /adopt|悪化なし/);
assert.equal(parse(["screen", "--dir", "x", "--relaxed"]).relaxed, true);
assert.throws(() => parse(["adopt", "--dir", "x"]), /--safety is required/);
assert.throws(() => parse(["adopt", "--dir", "x", "--safety", "maybe"]), /ok\|fail/);
assert.throws(() => parse(["screen", "--unknown", "x"]), /unknown/);
console.log("ok: judge");
