// aggregate.mjs の純関数テスト（素の node 実行）。
import assert from "node:assert/strict";
import { SECTIONS, VANILLA_SECTIONS } from "./profile.mjs";
import { STAGE_MAP, amplified, attribution, categoryTotals, gap, identityOk, opMean, pairDiffs, signTest } from "./aggregate.mjs";

const mk = (sections, opMs, set, layout = 5) => {
  const t = new Array(sections.length).fill(0);
  for (const [k, v] of Object.entries(set)) t[sections.indexOf(k)] = v;
  return { sections, ops: { create: { op_ms: [opMs, opMs], layout_ms: [layout, layout], t: [t, t] } } };
};
const f = (op) => mk(SECTIONS, op, { rows_build: op - 0.2, insert: 0.15, entry: 0.05 });
const v = (op) => mk(VANILLA_SECTIONS, op, { build: op - 0.1, append: 0.1 });

// 符号検定: n=15 は正 12 で有意、11 で有意でない。
const pos = (p, n) => [...Array(p).fill(1), ...Array(n - p).fill(-1)];
assert.ok(signTest(pos(12, 15)).p < 0.05);
assert.ok(signTest(pos(11, 15)).p >= 0.05);
assert.ok(signTest(pos(9, 10)).p < 0.05);
assert.ok(signTest(pos(8, 10)).p >= 0.05);

assert.ok(identityOk(f(1.4)));
const bad = f(1.4);
bad.ops.create.op_ms = [1.6, 1.6];
assert.ok(!identityOk(bad));

// 段の対応は全区間を 1 回ずつ使う。
assert.deepEqual(STAGE_MAP.flatMap((s) => s[1]).sort(), [...SECTIONS].sort());
assert.deepEqual(STAGE_MAP.flatMap((s) => s[2]).sort(), [...VANILLA_SECTIONS].sort());

// 帰属: 区間の合計 = op なら残差は 0。
const at = attribution([f(1.4)], [v(0.6)]);
assert.ok(Math.abs(at[0].resid) < 1e-9);

// 差の再現
const fb = Array.from({ length: 15 }, () => f(1.4));
const vb = Array.from({ length: 15 }, () => v(0.6));
assert.ok(gap(fb, vb, opMean, 0.1).reproduced);
assert.ok(!gap(fb, fb, opMean, 0.1).reproduced);

// 増幅: (x8 − base) / 7
const x8 = Array.from({ length: 15 }, () => f(1.4 + 0.7));
const a = amplified(x8, fb);
assert.ok(Math.abs(a.median - 0.1) < 1e-9 && a.promising);
assert.ok(!amplified(fb, fb).promising);
assert.equal(pairDiffs(fb, vb, opMean).length, 15);

// 分類別: 区間 × 分類の合計を reps で割る。
const full = { reps: 2, categories: ["a", "b"], sections: ["s0", "s1"], ops: { create: { ct_sum: [1, 2, 3, 4], cn_sum: [10, 20, 30, 40] } } };
assert.deepEqual(categoryTotals(full), [{ category: "a", ms: 2, calls: 20 }, { category: "b", ms: 3, calls: 30 }]);
console.log("aggregate.test ok");
