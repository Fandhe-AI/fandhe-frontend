// marking-starts.mjs の自己テスト（素の node 実行）。
import assert from "node:assert/strict";
import { CPPGC_START_EVENT, markingStarts, START_EVENT } from "./marking-starts.mjs";

const mk = (name, ts) => ({ name, ts, ph: "I" });
const marks = (reps) => Array.from({ length: reps }, (_, i) => [mk(`lc:a:${i}`, i * 100), mk(`lc:b:${i}`, i * 100 + 40), mk(`lc:c:${i}`, i * 100 + 60)]).flat();
const ev = (ts, name = START_EVENT) => mk(name, ts);

// 3 反復: op は [0,40)・[100,140)・[200,240)、layout は [40,60)・...、その他は [60,100)・[160,200)
let r = markingStarts([...marks(3), ev(10), ev(45), ev(70), ev(110), ev(190), ev(250), ev(250, CPPGC_START_EVENT)], 3);
assert.deepEqual(r, { n_total: 6, n_op: 2, n_lay: 2, n_other: 2, n_cppgc: 1, outside: 0, range_us: 260 });
// 範囲の前後（warmup・後始末）は数えない。最後の c（260）は範囲の外
r = markingStarts([...marks(3), ev(-5), ev(10), ev(260), ev(500)], 3);
assert.equal(r.n_total, 1);
assert.equal(r.outside, 3);
// 開始イベントが無いラン
r = markingStarts(marks(3), 3);
assert.equal(r.n_total, 0);
// 別名のイベント（途中経過など）は数えない
assert.equal(markingStarts([...marks(3), ev(10, "V8.GCIncrementalMarking")], 3).n_total, 0);
// mark の欠落は null
assert.equal(markingStarts([...marks(3)].filter((e) => e.name !== "lc:b:1"), 3), null);
assert.equal(markingStarts([], 3), null);
console.log("marking-starts: ok");
