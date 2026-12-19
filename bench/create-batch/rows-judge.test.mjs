// rows-judge.mjs の採否の全分岐を合成データで確かめる（素の node 実行）。
import assert from "node:assert/strict";
import { CONFIGS, decide, render, sessionMedians, summarize } from "./rows-judge.mjs";

const N = 15;
const wob = (k) => ((k * 37) % 11) * 0.0004 - 0.002;
const mk = (op, layout) => ({ op_ms: [op], layout_ms: [layout] });
const run = (c, u, l) => ({ ops: { create: mk(...c), update: mk(...u), clear: mk(...l) } });
/** 構成ごとの加算（ms）。create = [op, layout]、update/clear = [op, layout]。正は遅くなる。 */
function make({ n = N, create = {}, update = {}, clear = {} } = {}) {
  const runs = {};
  for (const c of CONFIGS) {
    runs[c] = [];
    const add = (m) => m[c] ?? [0, 0];
    for (let k = 0; k < n; k += 1) {
      const w = wob(k);
      runs[c].push(run([1 + w + add(create)[0], 0.5 + add(create)[1]], [1 + add(update)[0], 0.5 + add(update)[1]], [1 + add(clear)[0], 0.5 + add(clear)[1]]));
    }
  }
  return runs;
}
const ok = { payload: { batch: 40000, leptos: 41572 }, safety: "ok" };
const both = (v) => ({ main: v, "main-aa": v }); // main-aa は main と同じ成果物
const faster = { create: both([0.2, 0.1]) }; // batch が op 0.2・layout 0.1 速い

assert.deepEqual(sessionMedians([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]), [3, 8]);
assert.equal(summarize([0.01, 0.01, 0.01, 0.01, 0.01, 0.01, 0.01]).sig, true);
assert.equal(decide(make({ n: 9, ...faster }), ok).decision, "undecided", "n 不足");
assert.equal(decide(make({ create: { main: [0.2, 0.1], "main-aa": [0.22, 0.1] } }), ok).decision, "undecided", "A/A（op）");
assert.equal(decide(make({ create: { main: [0.2, 0.1], "main-aa": [0.2, 0.17] } }), ok).decision, "undecided", "A/A（total）");
assert.equal(decide(make(faster)).decision, "undecided", "入力なし");
assert.equal(decide(make(faster), { payload: ok.payload }).decision, "undecided", "安全面なし");
assert.equal(decide(make(faster), ok).decision, "adopt");
// 規則 1: op が足りない（total だけ速い）
{
  const r = decide(make({ create: both([0.005, 0.2]) }), ok);
  assert.equal(r.decision, "reject");
  assert.ok(r.fails.some((f) => f.includes("規則 1")));
}
// 規則 2: op は速いが layout が遅くなり total が足りない
{
  const r = decide(make({ create: { batch: [0, 0.1], main: [0.12, 0], "main-aa": [0.12, 0] } }), ok);
  assert.equal(r.decision, "reject");
  assert.ok(r.fails.some((f) => f.includes("規則 2")));
}
// 規則 2: セッションの中央値に負がある（最初の 5 ラウンドだけ batch が遅い）
{
  const runs = make(faster);
  for (let k = 0; k < 5; k += 1) runs.batch[k] = run([1 + wob(k) + 0.5, 0.5], [1, 0.5], [1, 0.5]);
  const r = decide(runs, ok);
  assert.equal(r.decision, "reject");
}
// 規則 3: update / clear の悪化
assert.equal(decide(make({ ...faster, update: { batch: [0.01, 0] } }), ok).decision, "reject");
assert.equal(decide(make({ ...faster, clear: { batch: [0, 0.06] } }), ok).decision, "reject");
assert.equal(decide(make({ ...faster, update: { batch: [0.001, 0.01] } }), ok).decision, "adopt", "閾値未満の差は悪化としない");
// 規則 4・5
assert.equal(decide(make(faster), { ...ok, payload: { batch: 41572, leptos: 41572 } }).decision, "reject");
assert.equal(decide(make(faster), { ...ok, safety: "fail" }).decision, "reject");
assert.match(render(make(faster), ok), /判定: adopt/);
console.log("rows-judge.test: ok");
