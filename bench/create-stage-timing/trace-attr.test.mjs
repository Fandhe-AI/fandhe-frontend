// trace-attr.mjs の自己テスト（素の node 実行）。
import assert from "node:assert/strict";
import { attribute, eventNames, reduceTrace, subtract, union } from "./trace-attr.mjs";

const X = (name, ts, dur, extra = {}) => ({ ph: "X", name, ts, dur, pid: 1, tid: 1, ...extra });
const mk = (n, ts, pid = 1, tid = 1) => ({ ph: "R", name: n, ts, pid, tid });

assert.deepEqual(union([[0, 5], [3, 8], [10, 12]]), [[0, 8], [10, 12]]);
assert.deepEqual(subtract([[0, 10]], [[2, 4], [6, 12]]), [[0, 2], [4, 6]]);

// Layout の中の GC は GC だけに数える。入れ子の GC は二重に数えない。
const a1 = attribute([X("Layout", 100, 100, { args: { beginData: { dirtyObjects: 5, totalObjects: 9 } } }), X("V8.GCScavenger", 120, 30), X("V8.GC_SCAVENGER_BACKGROUND", 130, 10), X("UpdateLayoutTree", 100, 20, { args: { elementCount: 7 } })], 100, 200);
assert.equal(a1.gc_us, 30);
assert.equal(a1.gc_n, 1);
assert.equal(a1.style_us, 20);
assert.equal(a1.layout_us, 100 - 30 - 20);
assert.equal(a1.other_us, 0);
assert.equal(a1.elements, 7);
assert.equal(a1.dirty, 5);
assert.equal(a1.objects, 9);
// 窓をまたぐイベントは窓で切り取る。
const a2 = attribute([X("Layout", 90, 30)], 100, 200);
assert.equal(a2.layout_us, 20);
assert.equal(a2.other_us, 80);
assert.equal(a2.layout_n, 0); // 開始が窓の外なので回数には数えない

const reps = 2;
const base = [];
const lay = (t) => [X("UpdateLayoutTree", t, 10, { args: { elementCount: 3 } }), X("Layout", t + 10, 20, { args: { beginData: { dirtyObjects: 1, totalObjects: 2 } } })];
for (let i = 0; i < reps; i += 1) {
  const t = i * 1000;
  base.push(mk(`lc:a:${i}`, t), mk(`lc:b:${i}`, t + 400), mk(`lc:c:${i}`, t + 500), ...lay(t + 410));
}
const ok = reduceTrace([...base, X("Layout", 5, 5, { tid: 2 }), { ph: "B", name: "Layout", ts: 1, pid: 1, tid: 1 }], reps);
assert.deepEqual(ok.problems, []);
assert.equal(ok.rows.length, 2);
assert.equal(ok.rows[0].lay.style_us, 10);
assert.equal(ok.rows[0].lay.layout_us, 20);
assert.equal(ok.rows[0].lay.other_us, 70);
assert.equal(ok.rows[0].op.len_us, 400);
// 別スレッドの GC は参考値にだけ入る。
const g = reduceTrace([...base, X("V8.GCScavenger", 420, 40, { tid: 2 })], reps);
assert.equal(g.rows[0].other_thread_gc_us, 40);
assert.equal(g.rows[0].lay.gc_us, 0);
// 同じスレッドの入れ子は 1 回だけ、別のスレッドどうしは足す。
const nest = [X("V8.GC_BACKGROUND", 430, 40, { tid: 2 }), X("V8.GC_SCAVENGER_BACKGROUND", 435, 30, { tid: 2 })];
assert.equal(reduceTrace([...base, ...nest], reps).rows[0].other_thread_gc_us, 40);
assert.equal(reduceTrace([...base, ...nest, X("V8.GC_BACKGROUND", 440, 10, { tid: 3 })], reps).rows[0].other_thread_gc_us, 50);
// GC の種別は排他的に数える。
const kinds = (name) => { const a = attribute([X(name, 110, 5)], 100, 200); return [a.gc_sweep, a.gc_major, a.gc_minor, a.gc_inc]; };
assert.deepEqual(kinds("CppGC.IncrementalSweep"), [1, 0, 0, 0]);
assert.deepEqual(kinds("MajorGC"), [0, 1, 0, 0]);
assert.deepEqual(kinds("V8.GCScavenger"), [0, 0, 1, 0]);
assert.deepEqual(kinds("V8.GCIncrementalMarking"), [0, 0, 0, 1]);
// 量の引数の欠落は、layout の窓なら問題にし、op の窓なら問題にしない。
for (const [name, args, q] of [["UpdateLayoutTree", {}, "elementCount"], ["Layout", { beginData: { totalObjects: 2 } }, "dirtyObjects"], ["Layout", { beginData: { dirtyObjects: 1 } }, "totalObjects"]]) {
  assert.ok(reduceTrace([...base, X(name, 450, 1, { args })], reps).problems.some((p) => p.includes("quantity args missing") && p.includes(q)), q);
  assert.deepEqual(reduceTrace([...base, X(name, 100, 1, { args })], reps).problems, []);
}
// mark の欠落・窓内の Layout 欠落・スレッド違いは問題にする。
assert.ok(reduceTrace(base.filter((e) => e.name !== "lc:c:1"), reps).problems.length > 0);
assert.ok(reduceTrace(base.filter((e) => e.name !== "Layout"), reps).problems.some((p) => p.includes("no UpdateLayoutTree/Layout")));
assert.ok(reduceTrace([...base.slice(1), mk("lc:a:0", 0, 1, 9)], reps).problems.some((p) => p.includes("span threads")));
assert.ok(reduceTrace([...base, mk("lc:a:0", 1)], reps).problems.some((p) => p.includes("duplicate")));
// --names は時間を含まない。
assert.ok(eventNames([X("Layout", 1, 999)]).every((l) => !l.includes("999")));
console.log("trace-attr.test: ok");
