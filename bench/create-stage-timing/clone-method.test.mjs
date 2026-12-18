// clone-method.mjs の判定の自己テスト（素の node 実行）。
import assert from "node:assert/strict";
import { decide, judgeOne as judgeShape, render } from "./clone-method.mjs";

// 以下の判定は dom-shape の同一を確認済みとして見る。
const judgeOne = (b, x) => judgeShape(b, x, true);

const mk = (op, layout = 5) => ({ ops: { create: { op_ms: [op, op], layout_ms: [layout, layout] } } });
const base = Array.from({ length: 10 }, () => mk(1.4));
const fast = Array.from({ length: 10 }, () => mk(1.3));
const slow = Array.from({ length: 10 }, () => mk(1.6));
const same = Array.from({ length: 10 }, () => mk(1.4));

assert.equal(judgeOne(base, fast).verdict, "faster");
assert.equal(judgeOne(base, slow).verdict, "no");
assert.equal(judgeOne(base, same).verdict, "no"); // 全て 0 差: 有意でない
assert.equal(judgeShape(base, fast, false).verdict, "excluded");
// shapeOk を渡さない（dom-shape 未確認）なら除外する（fail-closed）。
assert.equal(judgeShape(base, fast).verdict, "excluded");
assert.equal(judgeOne(base.slice(0, 9), fast.slice(0, 9)).verdict, "undecided");
// op は速いが layout が 0.05 ms 以上悪化するなら不採用。
const lay = Array.from({ length: 10 }, () => mk(1.3, 5.1));
assert.equal(judgeOne(base, lay).verdict, "no");
// 9 対 1 の符号は n=10 で有意（p=0.0215）、8 対 2 は有意でない。
const mix = (pos) => base.map((_, i) => mk(i < pos ? 1.3 : 1.5));
assert.equal(judgeOne(base, mix(9)).verdict, "faster");
assert.equal(judgeOne(base, mix(8)).verdict, "no");
assert.deepEqual(decide({ a: judgeOne(base, slow) }), { adopt: null, undecided: false });
assert.equal(decide({ a: judgeOne(base, fast), b: judgeOne(base, slow) }).adopt, "a");
// --shape-same 未指定なら速い構成も採らない。列挙に無い構成だけを除外する。
const runs = { base, createel: fast, direct: fast, importnode: fast };
for (const shape of [null, undefined, []]) {
  const out = render(runs, shape);
  assert.ok(!out.includes("候補:"), `shape=${JSON.stringify(shape)} で候補が出た`);
  assert.ok(out.includes("規則を満たす構成なし"));
}
assert.ok(render(runs).includes("規則を満たす構成なし"));
assert.ok(render(runs, ["importnode"]).includes("候補: importnode（規則を満たす順: importnode）"));
console.log("clone-method.test: ok");
