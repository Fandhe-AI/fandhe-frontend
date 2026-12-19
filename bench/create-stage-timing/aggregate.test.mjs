// aggregate.mjs の純関数テスト（素の node 実行）。
import assert from "node:assert/strict";
import { SECTIONS, VANILLA_SECTIONS } from "./profile.mjs";
import { STAGE_MAP, BOUND_BINDINGS, amplified, boundaryShare, stageGap, layoutCause, sixStages, attribution, categoryTotals, gap, identityOk, opMean, pairDiffs, signTest } from "./aggregate.mjs";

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

// 6 段: rows_build 区間の分類別時間から Rust のみを引く。
const six = {
  reps: 2,
  categories: ["clone", "resolve", "write", "insert", "unclassified"],
  sections: ["rows_build", "insert"],
  ops: { create: { t: [[10, 1], [10, 1]], ct_sum: [2, 4, 6, 2, 0, 0, 0, 0, 2, 0], cn_sum: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0] } },
};
const s6 = sixStages(six);
assert.deepEqual([s6.clone, s6.resolve, s6.write, s6.append, s6.insert, s6.other_import, s6.rust_only], [1, 2, 3, 1, 1, 0, 3]);

// (L): 外枠 → ページ骨格 → 組み立て方 → 説明できない、の順。
const lay = (v) => Array.from({ length: 15 }, () => mk(SECTIONS, 1, {}, v));
assert.equal(layoutCause({ fb: lay(5.5), vb: lay(5.5) }).cause, "not-reproduced");
assert.equal(layoutCause({ fb: lay(5.5).slice(0, 5), vb: lay(5.3).slice(0, 5) }).cause, "undecided");
assert.equal(layoutCause({ fb: lay(5.5), vb: lay(5.3), vs: lay(5.5), vp: lay(5.5) }).cause, "table-frame");
assert.equal(layoutCause({ fb: lay(5.5), vb: lay(5.3), vs: lay(5.5) }).cause, "table-frame");
// 残りが負方向に有意なら「差なし」と扱わない。
assert.equal(layoutCause({ fb: lay(5.5), vb: lay(5.3), vs: lay(5.7) }).cause, "unexplained");
assert.equal(layoutCause({ fb: lay(5.5), vb: lay(5.3), vs: lay(5.3), vp: lay(5.5) }).cause, "page-skeleton");
assert.equal(layoutCause({ fb: lay(5.5), vb: lay(5.3), vs: lay(5.3), vp: lay(5.3), vc: lay(5.5) }).cause, "assembly");
assert.equal(layoutCause({ fb: lay(5.5), vb: lay(5.3), vs: lay(5.3), vp: lay(5.3), vc: lay(5.3) }).cause, "unexplained");
// (S): 段の差の判定は符号検定と 0.014 ms の両方を満たしたときだけ「差あり」。
assert.ok(stageGap(Array(12).fill(0.05)).differs);
assert.ok(!stageGap(Array(12).fill(0.005)).differs);
assert.ok(!stageGap([...Array(6).fill(0.05), ...Array(6).fill(-0.05)]).differs);

// (B): 境界の呼び出しの費用。x8 の傾き = 構成の op 平均差 / 7。
const fullRun = (nWrite) => ({ reps: 1, categories: ["clone", "resolve", "write", "insert"], sections: ["rows_build"], ops: { create: { ct_sum: [0, 0, 0, 0], cn_sum: [1000, 1000, nWrite, 2] } } });
const bnd = (n, { opF = 1.4, opV = 0.6, opC = 1.0, slope0 = 0.4, slopeS = 1.0 } = {}) => {
  // c0 = slope0 / 4000、cs = slopeS / 2000 − c0
  const fb = Array.from({ length: n }, () => f(opF));
  return {
    fb,
    vb: Array.from({ length: n }, () => v(opV)),
    vc: Array.from({ length: n }, () => v(opC)),
    callnoargx8: Array.from({ length: n }, () => f(opF + slope0 * 7)),
    callx8: Array.from({ length: n }, () => f(opF + slopeS * 7)),
    ff: Array.from({ length: n }, () => fullRun(2000)),
  };
};
// 傾き 0.4 ms（c0 = 1e-4）、文字列 1.0 ms（cs = 4e-4）。N0 = 2002、Ns = 2000。
const b1 = boundaryShare(bnd(15, { slope0: 0.4, slopeS: 1.0 }));
assert.ok(Math.abs(b1.c0.median - 0.4 / 4000) < 1e-12);
assert.ok(Math.abs(b1.cs.median - (1.0 / 2000 - 0.4 / 4000)) < 1e-12);
assert.ok(Math.abs(b1.lower.median - (2002 * (0.4 / 4000) + 2000 * (1.0 / 2000 - 0.4 / 4000)) / 0.8) < 1e-9);
assert.ok(Math.abs(b1.upper.median - 0.4 / 0.8) < 1e-9);
// 下限の下端 ≥ 50%: 傾きを大きくする。
assert.equal(boundaryShare(bnd(15, { opC: 1.0, slope0: 0.8, slopeS: 1.6 })).verdict, "majority");
// 上限の上端 < 50%: vanilla-clone が fandhe に近い。
assert.equal(boundaryShare(bnd(15, { opC: 1.3, slope0: 0.02, slopeS: 0.04 })).verdict, "minority");
// 下限は小さいが上限は大きい: 範囲だけ。
assert.equal(boundaryShare(bnd(15, { opC: 0.9, slope0: 0.05, slopeS: 0.1 })).verdict, "range");
// n < 10・cs ≤ 0・差が再現しない場合は未検証。
assert.equal(boundaryShare(bnd(5, { slope0: 0.8, slopeS: 1.6 })).verdict, "unverified");
assert.equal(boundaryShare(bnd(15, { slope0: 0.8, slopeS: 0.3 })).verdict, "unverified");
assert.equal(boundaryShare(bnd(15, { opF: 0.6, opV: 0.6, slope0: 0.8, slopeS: 1.6 })).verdict, "unverified");
console.log("aggregate.test ok");
