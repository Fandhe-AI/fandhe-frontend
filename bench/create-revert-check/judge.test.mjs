// judge.mjs の採否の全分岐を合成データで確かめる（素の node 実行）。
import assert from "node:assert/strict";
import { CONFIGS, decide, improved, material, render, summarize, worse } from "./judge.mjs";

const N = 15;
// ラン = 3 つの op の op_ms 平均が base + 効果 になる合成データ。ノイズは小さい決定的な揺れ。
const wob = (k) => ((k * 37) % 11) * 0.0004 - 0.002;
const run = (create, update, clear) => ({ ops: { create: { op_ms: [create] }, update: { op_ms: [update] }, clear: { op_ms: [clear] } } });
/** eff: 構成ごとの create への加算（ms）。upd/clr: 構成ごとの update/clear への加算。 */
function make({ n = N, eff = {}, upd = {}, clr = {} } = {}) {
  const runs = {};
  for (const c of CONFIGS) {
    runs[c] = [];
    for (let k = 0; k < n; k += 1) runs[c].push(run(1 + wob(k) + (eff[c] ?? 0), 1 + (upd[c] ?? 0), 1 + (clr[c] ?? 0)));
  }
  return runs;
}
// 変更の効果: 戻すと遅くなる。4564 = +e1、4565 = +e2。none = e1 + e2、no4564 = e1、no4565 = e2。
const fx = (e1, e2) => ({ main: 0, "main-aa": 0, no4564: e1, no4565: e2, none: e1 + e2 });

assert.equal(summarize([0.01, 0.01, 0.01, 0.01, 0.01, 0.01, 0.01]).sig, true);
assert.equal(improved(summarize([0.001, 0.001, 0.001, 0.001, 0.001, 0.001, 0.001])), false, "中央値が小さい");
assert.equal(worse(summarize([-0.01, -0.01, -0.01, -0.01, -0.01, -0.01, -0.01])), false);
assert.equal(material(summarize([-0.01, -0.01, -0.01, -0.01, -0.01, -0.01, -0.01])), true);

// 1. n 不足
assert.equal(decide(make({ n: 9, eff: fx(0.05, 0.05) })).decision, "undecided");
// 1. A/A が有意
assert.equal(decide(make({ eff: { ...fx(0.05, 0.05), "main-aa": 0.01 } })).decision, "undecided");
// 3. 両方に改善
assert.equal(decide(make({ eff: fx(0.05, 0.05) })).decision, "keep-both");
// 4. #4564 だけ改善（単独でも確認）
assert.equal(decide(make({ eff: fx(0.05, 0) })).decision, "revert-4565");
// 4. #4565 だけ改善
assert.equal(decide(make({ eff: fx(0, 0.05) })).decision, "revert-4564");
// 4. 個別には改善があるが単独では確認できない（none が no4565 と同じ）
{
  const eff = { main: 0, "main-aa": 0, no4564: 0.05, no4565: 0, none: 0 };
  assert.equal(decide(make({ eff })).decision, "revert-both");
}
// 5. どちらにも個別の改善なし、単独に改善あり（none − no4565 だけ大きい）
{
  const eff = { main: 0, "main-aa": 0, no4564: 0, no4565: 0, none: 0.05 };
  // 単独は両方改善、both も改善。中央値が等しいので #4564 を優先して残す。
  assert.equal(decide(make({ eff })).decision, "revert-4565");
}
// 5. 合わせた効果で分けられない
{
  const eff = { main: 0, "main-aa": 0, no4564: 0, no4565: 0, none: 0.05 };
  const r = decide(make({ eff: { ...eff, none: 0.004 } }));
  assert.equal(r.decision, "revert-both", "合わせでも閾値未満なら両方戻す");
}
// 5. 個別も単独も閾値未満だが合わせると届く: 分けられない
{
  const r = decide(make({ eff: { main: 0, "main-aa": 0, no4564: 0.003, no4565: 0.003, none: 0.006 } }));
  assert.equal(r.decision, "keep-both");
  assert.match(r.reason, /分けられない/);
}
// 5. 単独の比較で #4565 のほうが大きい
assert.equal(decide(make({ eff: { main: 0, "main-aa": 0, no4564: 0.002, no4565: 0.003, none: 0.0125 } })).decision, "revert-4564");
// 5. どこにも無い
assert.equal(decide(make({ eff: fx(0, 0) })).decision, "revert-both");
// 6. 非退行: 戻した構成が update で遅い
assert.equal(decide(make({ eff: fx(0, 0), upd: { none: 0.02 } })).decision, "keep-both");
assert.equal(decide(make({ eff: fx(0, 0), clr: { none: 0.02 } })).regressions.length, 1);
assert.equal(decide(make({ eff: fx(0, 0), clr: { none: 0.02 } })).decision, "keep-both");
// 6. 悪化が小さければ戻す
assert.equal(decide(make({ eff: fx(0, 0), upd: { none: 0.003 } })).decision, "revert-both");
// 6. 片方だけ戻す場合は該当の構成を見る（no4564 が悪化）
assert.equal(decide(make({ eff: fx(0, 0.05), upd: { no4564: 0.02 } })).decision, "keep-both");

assert.match(render(make({ eff: fx(0.05, 0.05) })), /判定: keep-both/);
console.log("judge.test: ok");
