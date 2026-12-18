// clone-method.mjs の判定の自己テスト（素の node 実行）。
import assert from "node:assert/strict";
import { decide, judgeOne } from "./clone-method.mjs";

const mk = (op, layout = 5) => ({ ops: { create: { op_ms: [op, op], layout_ms: [layout, layout] } } });
const base = Array.from({ length: 10 }, () => mk(1.4));
const fast = Array.from({ length: 10 }, () => mk(1.3));
const slow = Array.from({ length: 10 }, () => mk(1.6));
const same = Array.from({ length: 10 }, () => mk(1.4));

assert.equal(judgeOne(base, fast).verdict, "faster");
assert.equal(judgeOne(base, slow).verdict, "no");
assert.equal(judgeOne(base, same).verdict, "no"); // 全て 0 差: 有意でない
assert.equal(judgeOne(base, fast, false).verdict, "excluded");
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
console.log("clone-method.test: ok");
