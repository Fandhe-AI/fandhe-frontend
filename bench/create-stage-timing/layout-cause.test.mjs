// layout-cause.mjs の判定の自己テスト（素の node 実行）。
import assert from "node:assert/strict";
import { invalidReason, judge, render } from "./layout-cause.mjs";

const win = (len, c = {}) => ({ len_us: len, style_us: 0, layout_us: 0, gc_us: 0, other_us: len, style_n: 1, layout_n: 1, elements: 10, dirty: 5, objects: 9, ...c });
/** 1 ラン分。lay は layout の窓の分類（µs）。 */
const trace = (lay, mem = 0) => ({ mode: "trace", mem: mem === null ? null : [mem], rows: [{ op: win(1000), lay: win(lay.len ?? 0, { style_us: lay.style, layout_us: lay.layout, gc_us: lay.gc, other_us: lay.other }), other_thread_gc_us: 0 }] });
const plain = (ms) => ({ ops: { create: { op_ms: [1], layout_ms: [ms] } } });
const rl = (first, re) => ({ rows: [{ layout_ms: first, relayout_ms: re }] });
const N = 10;
const rep = (f) => Array.from({ length: N }, (_, i) => f(i));
// 各分類の窓の差（fandhe − vanilla）を µs で指定して組み立てる。
const mkTrace = (d) => ({
  fb: rep(() => trace({ len: 1000 + d.style + d.layout + d.gc + d.other, style: 100 + d.style, layout: 400 + d.layout, gc: d.gc, other: 500 + d.other })),
  vb: rep(() => trace({ len: 1000, style: 100, layout: 400, gc: 0, other: 500 })),
  vs: rep(() => trace({ len: 1000, style: 100, layout: 400, gc: 0, other: 500 })),
  vc: rep(() => trace({ len: 1000, style: 100, layout: 400, gc: 0, other: 500 })),
});
// ばらつきを足して符号検定を有意にする（全対で同方向なら p=0.002）。
const mk = (d, plainGap = 0.2, relGap = [0.2, 0.2]) => ({
  plain: { fb: rep(() => plain(5 + plainGap)), vb: rep(() => plain(5)) },
  trace: mkTrace(d),
  relayout: { fb: rep(() => rl(5 + relGap[0], 3 + relGap[1])), vs: rep(() => rl(5, 3)), vc: rep(() => rl(5, 3)) },
});
const fix = (r) => { for (const k of ["fb", "vb", "vs", "vc"]) r.trace[k] = r.trace[k].map((x) => ({ ...x, rows: x.rows.map((y) => ({ ...y, lay: { ...y.lay, other_us: y.lay.len_us - y.lay.style_us - y.lay.layout_us - y.lay.gc_us } })) })); return r; };

// (A) 1 分類だけ
let j = judge(fix(mk({ style: 0, layout: 200, gc: 0, other: 0 })));
assert.equal(j.status, "single");
assert.deepEqual(j.pos, ["layout"]);
assert.ok(render(j).includes("帰属: layout"));
// 2 分類以上
j = judge(fix(mk({ style: 100, layout: 100, gc: 0, other: 0 })));
assert.equal(j.status, "multi");
assert.ok(render(j).includes("主因は 1 つに決めない"));
// どれも 0.050 ms に届かない（0.04 ずつ）: 分散
j = judge(fix(mk({ style: 40, layout: 40, gc: 40, other: 40 }, 0.2)));
assert.equal(j.status, "diffuse");
assert.ok(render(j).includes("分散"));
// (G1) 不成立
j = judge(fix(mk({ style: 0, layout: 200, gc: 0, other: 0 }, 0)));
assert.equal(j.status, "no-gap");
assert.ok(!render(j).includes("帰属:"));
// (G2) 不成立（plain は差あり、trace の窓は差なし）
j = judge(fix(mk({ style: 0, layout: 0, gc: 0, other: 0 })));
assert.equal(j.status, "unverified");
// 倍率が 0.5〜2 を外れたら割合は未検証
j = judge(fix(mk({ style: 0, layout: 200, gc: 0, other: 0 }, 0.6)));
assert.equal(j.ratioOk, false);
assert.ok(render(j).includes("割合は未検証"));
// 対で割れる: vanilla-shape だけ差が無い分類は未検証
const sp = mk({ style: 0, layout: 200, gc: 0, other: 0 });
sp.trace.vs = sp.trace.vs.map((x) => ({ ...x, rows: x.rows.map((y) => ({ ...y, lay: { ...y.lay, layout_us: 600, other_us: y.lay.other_us - 200 } })) }));
j = judge(fix(sp));
assert.equal(j.cats.layout.verdict, "split");
assert.notEqual(j.status, "single");
// 負の差あり（fandhe が速い）も書く
const ng = mk({ style: 0, layout: 0, gc: -100, other: 0 });
j = judge(fix(ng));
assert.equal(j.cats.gc.verdict, "neg");
assert.ok(render(j).includes("fandhe が速い"));
// n < 10
const few = mk({ style: 0, layout: 200, gc: 0, other: 0 });
few.plain.fb = few.plain.fb.slice(0, 9);
assert.equal(judge(fix(few)).status, "undecided");
// (M)
assert.equal(judge(fix(mk({ style: 0, layout: 200, gc: 0, other: 0 }))).mem.total, 0);
assert.ok(render(judge(fix(mk({ style: 0, layout: 200, gc: 0, other: 0 })))).includes("原因から外す"));
const grown = fix(mk({ style: 0, layout: 200, gc: 0, other: 0 }));
grown.trace.fb = grown.trace.fb.map((x) => ({ ...x, mem: [3] }));
assert.ok(render(judge(grown)).includes("間接の影響は未検証"));
// (R)
assert.equal(judge(fix(mk({ style: 0, layout: 200, gc: 0, other: 0 }, 0.2, [0.2, 0.2]))).rState, "persistent");
assert.equal(judge(fix(mk({ style: 0, layout: 200, gc: 0, other: 0 }, 0.2, [0.2, 0]))).rState, "transient");
assert.equal(judge(fix(mk({ style: 0, layout: 200, gc: 0, other: 0 }, 0.2, [0, 0.2]))).rState, "unverified");
assert.equal(judge(fix(mk({ style: 0, layout: 200, gc: 0, other: 0 }, 0.2, [0.2, 0.06]))).rState, "persistent"); // 両方 0.05 以上
// (N) 同じ回数
assert.ok(render(judge(fix(mk({ style: 0, layout: 200, gc: 0, other: 0 })))).includes("1 回の時間が違う"));

// 無効ラン
const reps100 = (f) => Array.from({ length: 100 }, f);
const good = { version: "x+spike-fandhe-base", mode: "trace", reps: 100, rows_ok: true, escape_ok: true, problems: [], mem: reps100(() => 0), rows: reps100(() => ({})) };
assert.equal(invalidReason([good], "fandhe-base", "trace"), null);
assert.ok(invalidReason([{ ...good, mem: null }], "fandhe-base", "trace"));
assert.ok(invalidReason([{ ...good, problems: ["marks 5 != 300"] }], "fandhe-base", "trace"));
assert.ok(invalidReason([{ ...good, rows: [] }], "fandhe-base", "trace"));
assert.ok(invalidReason([{ ...good, escape_ok: false }], "fandhe-base", "trace"));
assert.ok(invalidReason([{ ...good, version: "x+spike-vanilla-base" }], "fandhe-base", "trace"));
assert.equal(invalidReason([{ ...good, version: "x+spike-vanilla-base", mem: null }], "vanilla-base", "trace"), null);
assert.ok(invalidReason([{ ...good, version: "x+spike-vanilla-base" }], "vanilla-base", "trace")); // vanilla にメモリ列
console.log("layout-cause.test: ok");
