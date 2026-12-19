// layout-cause.mjs の判定の自己テスト（素の node 実行）。
import assert from "node:assert/strict";
import { invalidReason, judge, render } from "./layout-cause.mjs";

const win = (len, c = {}) => ({ len_us: len, style_us: 0, layout_us: 0, gc_us: 0, other_us: len, style_n: 1, layout_n: 1, elements: 10, dirty: 5, objects: 9, gc_n: 0, gc_major: 0, gc_minor: 0, gc_inc: 0, gc_sweep: 0, ...c });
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
  vp: rep(() => trace({ len: 1000, style: 100, layout: 400, gc: 0, other: 500 })),
});
// ばらつきを足して符号検定を有意にする（全対で同方向なら p=0.002）。
const mk = (d, plainGap = 0.2, relGap = [0.2, 0.2]) => ({
  plain: { fb: rep(() => plain(5 + plainGap)), vb: rep(() => plain(5)) },
  trace: mkTrace(d),
  relayout: { fb: rep(() => rl(5 + relGap[0], 3 + relGap[1])), vp: rep(() => rl(5, 3)), vc: rep(() => rl(5, 3)) },
});
const fix = (r) => { for (const k of ["fb", "vb", "vp"]) r.trace[k] = r.trace[k].map((x) => ({ ...x, rows: x.rows.map((y) => ({ ...y, lay: { ...y.lay, other_us: y.lay.len_us - y.lay.style_us - y.lay.layout_us - y.lay.gc_us } })) })); return r; };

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
// 分類の時間に差があっても、表と帰属を出さず回数だけを出す
j = judge(fix(mk({ style: 100, layout: 0, gc: -100, other: 0 })));
assert.equal(j.status, "unverified");
assert.equal(j.cats.style.verdict, "pos");
let md = render(j);
assert.ok(md.includes("(G2) 不成立"));
assert.ok(md.includes("| Layout 回数 |"));
for (const s of ["| 分類 |", "| GC |", "帰属候補", "帰属:", "対で割れ"]) assert.ok(!md.includes(s), s);
// 倍率が 0.5〜2 を外れたら割合は未検証
j = judge(fix(mk({ style: 0, layout: 200, gc: 0, other: 0 }, 0.6)));
assert.equal(j.ratioOk, false);
assert.ok(render(j).includes("割合は未検証"));
// 対で割れる: vanilla-page だけ差が無い分類は未検証
const splitLayout = (d) => {
  const r = mk(d);
  r.trace.vp = r.trace.vp.map((x) => ({ ...x, rows: x.rows.map((y) => ({ ...y, lay: { ...y.lay, len_us: 1200, layout_us: 600 } })) }));
  return judge(fix(r));
};
j = splitLayout({ style: 0, layout: 200, gc: 0, other: 0 });
assert.equal(j.cats.layout.verdict, "split");
assert.equal(j.status, "split");
md = render(j);
assert.ok(md.includes("- 帰属: 未検証"));
assert.ok(md.includes("- 対で割れた分類（未検証）: layout。"));
assert.ok(!md.includes("分散"));
// 帰属できる分類があっても、割れた分類を添える
j = splitLayout({ style: 100, layout: 200, gc: 0, other: 0 });
assert.equal(j.status, "single");
assert.deepEqual(j.pos, ["style"]);
assert.ok(render(j).includes("- 対で割れた分類（未検証）: layout。"));
j = splitLayout({ style: 100, layout: 200, gc: 100, other: 0 });
assert.equal(j.status, "multi");
assert.ok(render(j).includes("- 対で割れた分類（未検証）: layout。"));
// 負の差あり（fandhe が速い）も書く
const ng = mk({ style: 0, layout: 200, gc: -100, other: 0 });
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
// 全反復が伸びたら、伸びなかった反復は「該当なし」
assert.equal(judge(grown).mem.layRest, null);
assert.ok(render(judge(grown)).includes("伸びなかった反復 該当なし"));
grown.trace.fb[0].mem = [0];
assert.ok(render(judge(grown)).includes("伸びなかった反復 1.200 ms"));
// (R)
assert.equal(judge(fix(mk({ style: 0, layout: 200, gc: 0, other: 0 }, 0.2, [0.2, 0.2]))).rState, "persistent");
assert.equal(judge(fix(mk({ style: 0, layout: 200, gc: 0, other: 0 }, 0.2, [0.2, 0]))).rState, "transient");
assert.equal(judge(fix(mk({ style: 0, layout: 200, gc: 0, other: 0 }, 0.2, [0, 0.2]))).rState, "unverified");
assert.equal(judge(fix(mk({ style: 0, layout: 200, gc: 0, other: 0 }, 0.2, [0.2, 0.06]))).rState, "persistent"); // 両方 0.05 以上
// (N) 同じ回数
assert.ok(render(judge(fix(mk({ style: 0, layout: 200, gc: 0, other: 0 })))).includes("1 回の時間が違う"));
// GC の回数と op の窓の GC を窓を取り違えずに出し、帰属は変えない。layout の窓の GC の区間の数の差は (N) の結論に入る
const gcRun = () => {
  const r = fix(mk({ style: 0, layout: 200, gc: 0, other: 0 }));
  r.trace.fb = r.trace.fb.map((x) => ({ ...x, rows: x.rows.map((y) => ({ op: { ...y.op, gc_n: 3, gc_minor: 2, gc_us: 700 }, lay: { ...y.lay, gc_n: 1, gc_major: 4 }, other_thread_gc_us: 250 })) }));
  return r;
};
j = judge(gcRun());
assert.equal(j.status, "single");
for (const i of [0, 1]) {
  assert.equal(j.gcCounts.lay.gc_n[i].median, 1);
  assert.equal(j.gcCounts.lay.gc_major[i].median, 4);
  assert.equal(j.gcCounts.lay.gc_minor[i].median, 0);
  assert.equal(j.gcCounts.op.gc_n[i].median, 3);
  assert.equal(j.gcCounts.op.gc_minor[i].median, 2);
  assert.equal(j.gcTimes.op[i].median, 0.7);
  assert.equal(j.gcTimes.otherThread[i].median, 0.25);
}
md = render(j);
for (const s of ["| layout の窓: GC の区間の数（最も外側。sweep の断片も 1 つ） | 1.000", "| op の窓: GC の区間の数（最も外側。sweep の断片も 1 つ） | 3.000", "| op の窓: GC 時間 ms | 0.700", "| layout の窓: 他スレッドの GC 時間 ms | 0.250", "GC の区間の数に有意な差がある"]) assert.ok(md.includes(s), s);
assert.ok(!md.includes("1 回の時間が違う"));
// op の窓の GC だけが違うなら (N) の結論は変わらない
const gcOpOnly = gcRun();
gcOpOnly.trace.fb = gcOpOnly.trace.fb.map((x) => ({ ...x, rows: x.rows.map((y) => ({ ...y, lay: { ...y.lay, gc_n: 0 } })) }));
md = render(judge(gcOpOnly));
assert.ok(md.includes("GC の区間の数に有意な差はない。処理の量は同じで、1 回の時間が違う"));
// 一部のラウンドだけの差（有意でない）は差としない
const gcNoise = fix(mk({ style: 0, layout: 200, gc: 0, other: 0 }));
gcNoise.trace.fb[0].rows[0].lay.gc_n = 1;
assert.equal(judge(gcNoise).gcDiffers, false);
// (G2) 不成立なら GC も回数だけ
const gcNoG2 = gcRun();
gcNoG2.trace.fb = gcNoG2.trace.fb.map((x) => ({ ...x, rows: x.rows.map((y) => ({ ...y, lay: { ...y.lay, len_us: 1000 } })) }));
md = render(judge(gcNoG2));
assert.ok(md.includes("(G2) 不成立") && md.includes("| op の窓: GC の区間の数（最も外側。sweep の断片も 1 つ） | 3.000"));
assert.ok(!md.includes("GC 時間 ms"));

// 無効ラン
const reps100 = (f) => Array.from({ length: 100 }, f);
const good = { version: "x+spike-fandhe-base", mode: "trace", chrome: "155.0.1.2", reps: 100, rows_ok: true, escape_ok: true, problems: [], mem: reps100(() => 0), rows: reps100(() => ({})) };
assert.equal(invalidReason([good], "fandhe-base", "trace"), null);
assert.ok(invalidReason([{ ...good, mem: null }], "fandhe-base", "trace"));
assert.ok(invalidReason([{ ...good, problems: ["marks 5 != 300"] }], "fandhe-base", "trace"));
assert.ok(invalidReason([{ ...good, rows: [] }], "fandhe-base", "trace"));
assert.ok(invalidReason([{ ...good, escape_ok: false }], "fandhe-base", "trace"));
assert.ok(invalidReason([{ ...good, version: "x+spike-vanilla-base" }], "fandhe-base", "trace"));
assert.equal(invalidReason([{ ...good, version: "x+spike-vanilla-base", mem: null }], "vanilla-base", "trace"), null);
assert.ok(invalidReason([{ ...good, version: "x+spike-vanilla-base" }], "vanilla-base", "trace")); // vanilla にメモリ列
for (const chrome of ["156.0.0.0", undefined]) assert.ok(invalidReason([{ ...good, chrome }], "fandhe-base", "trace"));
// totalObjects だけの差は (N) の結論に入れず、dirtyObjects の差は入れる
for (const [key, same] of [["objects", true], ["dirty", false]]) {
  const r = fix(mk({ style: 0, layout: 200, gc: 0, other: 0 }));
  r.trace.fb = r.trace.fb.map((x) => ({ ...x, rows: x.rows.map((y) => ({ ...y, lay: { ...y.lay, [key]: y.lay[key] - 1 } })) }));
  md = render(judge(r));
  assert.ok(md.includes("[-1, -1]"));
  assert.equal(md.includes("処理の量は同じで、1 回の時間が違う"), same, key);
}
console.log("layout-cause.test: ok");
