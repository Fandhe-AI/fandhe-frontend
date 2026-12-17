// aggregate.mjs の純関数テスト（素の node 実行）。
import assert from "node:assert/strict";
import { SECTIONS, VANILLA_SECTIONS } from "./profile.mjs";
import { attribution, candidate, gap, identityOk, opMean, pairDiffs, signTest } from "./aggregate.mjs";

const run = (sections, opMs, t) => ({ sections, ops: { clear: { op_ms: [opMs, opMs], t: [t, t] } } });
const fRun = (opMs, text) => {
  const t = new Array(SECTIONS.length).fill(0);
  t[SECTIONS.indexOf("text_content")] = text;
  t[SECTIONS.indexOf("row_drop")] = opMs - text;
  return run(SECTIONS, opMs, t);
};
const vRun = (opMs, text) => {
  const t = new Array(VANILLA_SECTIONS.length).fill(0);
  t[VANILLA_SECTIONS.indexOf("text_content")] = text;
  t[VANILLA_SECTIONS.indexOf("query")] = opMs - text;
  return run(VANILLA_SECTIONS, opMs, t);
};

// 符号検定: n=15 は正 12 で有意、11 で有意でない。n=10 は正 9 で有意、8 で有意でない。
const mk = (pos, neg) => [...Array(pos).fill(1), ...Array(neg).fill(-1)];
assert.ok(signTest(mk(12, 3)).p < 0.05);
assert.ok(signTest(mk(11, 4)).p >= 0.05);
assert.ok(signTest(mk(9, 1)).p < 0.05);
assert.ok(signTest(mk(8, 2)).p >= 0.05);
assert.equal(signTest([0, 0]).p, 1);
assert.equal(signTest(mk(15, 0)).p, 2 / 2 ** 15);

// 恒等式
assert.ok(identityOk(fRun(0.5, 0.4)));
const bad = fRun(0.5, 0.4);
bad.ops.clear.op_ms = [0.6, 0.6];
assert.ok(!identityOk(bad));

// 差の再現
const fb = Array.from({ length: 15 }, (_, k) => fRun(0.55 + k * 1e-4, 0.4));
const vb = Array.from({ length: 15 }, () => fRun(0.48, 0.4));
assert.equal(gap(fb, vb).reproduced, true);
assert.equal(gap(vb, vb).reproduced, false);
// 差が小さすぎる（0.02 ms）なら有意でも再現とみなさない。
const small = Array.from({ length: 15 }, () => fRun(0.5, 0.4));
assert.equal(gap(small, vb).reproduced, false);

// 帰属: text の差と、他の段の差
const at = attribution([fRun(0.55, 0.40)], [vRun(0.48, 0.38)]);
assert.ok(Math.abs(at[0].text - 0.02) < 1e-9);
assert.ok(Math.abs(at[0].other - 0.05) < 1e-9);

// 候補: 5 µs 未満の短縮は見込みなし
assert.equal(candidate(fb, fb.map((r) => fRun(opMean(r) - 0.06, 0.4))).promising, true);
assert.equal(candidate(fb, fb.map((r) => fRun(opMean(r) - 0.004, 0.4))).promising, false);
assert.deepEqual(pairDiffs([fRun(1, 0.5)], [fRun(0.4, 0.2)], opMean).map((x) => Math.round(x * 10)), [6]);
console.log("aggregate.test ok");
