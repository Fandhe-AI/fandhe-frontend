// aggregate.mjs の純関数テスト（素の node 実行）。
import assert from "node:assert/strict";
import { SECTIONS, VANILLA_SECTIONS } from "./profile.mjs";
import { attribution, conclusionText, gap, identityOk, opMean, pairDiffs, signTest, staircase, summarize } from "./aggregate.mjs";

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

assert.deepEqual(pairDiffs([fRun(1, 0.5)], [fRun(0.4, 0.2)], opMean).map((x) => Math.round(x * 10)), [6]);

// 対が MIN_N 未満なら有意でも判定しない（undecided）。
assert.equal(summarize(mk(9, 0)).sig, false);
assert.equal(summarize(mk(9, 0)).decided, false);
assert.equal(summarize(mk(10, 0)).sig, true);
// 0 の対は n に数えない（10 対のうち 1 対が 0 なら n = 9 で undecided）。
assert.equal(summarize([...mk(9, 0), 0]).decided, false);

// (T) の階段: text_content の差が 0.005 ms 以上で有意な最初の段が結論。
const vt = (n, text) => Array.from({ length: n }, () => vRun(0.48, text));
const base = { vm: vt(10, 0.38), vs: vt(10, 0.38), vc: vt(10, 0.38), vl: vt(10, 0.38), fm: Array.from({ length: 10 }, () => fRun(0.55, 0.38)) };
assert.equal(staircase(base).conclusion, null);
assert.equal(staircase({ ...base, vc: vt(10, 0.39), vl: vt(10, 0.39), fm: Array.from({ length: 10 }, () => fRun(0.55, 0.39)) }).conclusion, "clone");
// 差が 0.005 ms 未満なら有意でも差なし。
assert.equal(staircase({ ...base, vs: vt(10, 0.383) }).conclusion, null);
// 対が 9 では undecided なので結論を出さない。
assert.equal(staircase({ ...base, vs: vt(10, 0.39), vm: vt(9, 0.38) }).conclusion, null);
// 構成が足りない段は未実施（結論は出さない）。
const part = staircase({ vm: base.vm, vs: base.vs, fm: base.fm });
assert.deepEqual(part.steps.map((s) => Boolean(s.skipped)), [false, true, true, true]);
assert.equal(part.conclusion, null);
// G が再現しなければ (T) の段に差があっても帰属の結論は書かない。
const hitSt = staircase({ ...base, vc: vt(10, 0.39), vl: vt(10, 0.39), fm: Array.from({ length: 10 }, () => fRun(0.55, 0.39)) });
assert.equal(conclusionText(gap(fb, vb), hitSt), "clone");
assert.match(conclusionText(gap(vb, vb), hitSt), /^原因未検証/);
assert.match(conclusionText(gap(fb.slice(0, 9), vb.slice(0, 9)), hitSt), /^原因未検証/);
console.log("aggregate.test ok");
