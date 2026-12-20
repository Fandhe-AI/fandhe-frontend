// marking-cause.mjs の判定の自己テスト（素の node 実行）。
import assert from "node:assert/strict";
import { hits, invalidReason, judge, judgeWith, render } from "./marking-cause.mjs";

const win = (gc_n, len = 1000, gc_inc = gc_n) => ({ len_us: len, style_us: 0, layout_us: 0, gc_us: 0, other_us: len, style_n: 1, layout_n: 1, elements: 10, dirty: 5, objects: 9, gc_n, gc_major: 0, gc_minor: 0, gc_inc, gc_sweep: 0 });
/** 100 反復のうち hit 回だけ layout の窓に GC が重なる trace ラン。窓の長さは len µs。 */
const trace = (hit, len = 5000, mem = null) => ({
  mode: "trace",
  chrome: "155.0.1.2",
  mem: mem === null ? null : Array.from({ length: 100 }, () => mem),
  rows: Array.from({ length: 100 }, (_, i) => ({ op: win(0), lay: win(i < hit ? 3 : 0, len), other_thread_gc_us: 0 })),
});
const plain = (ms) => ({ ops: { create: { op_ms: [1], layout_ms: [ms] } } });
const N = 10;
const rep = (f) => Array.from({ length: N }, (_, i) => f(i));
// 各対で差が同じ向きになるよう、ラウンドごとにわずかにずらす（符号検定は同方向なら有意）。
const mk = ({ plainGap = 0.2, traceGap = 300, fbHit = 33, vbHit = 8 } = {}) => ({
  plain: { fb: rep((i) => plain(5 + plainGap + i * 0.001)), vb: rep(() => plain(5)) },
  trace: { fb: rep((i) => trace(fbHit + (i % 3), 5000 + traceGap, 0)), vb: rep((i) => trace(vbHit + (i % 3), 5000)) },
});

// 続いている
let j = judge(mk());
assert.equal(j.status, "continues");
assert.equal(j.g1.kind, "pos");
assert.equal(j.g2.kind, "pos");
assert.equal(j.rate.kind, "pos");
assert.equal(j.rate.median, 25);
assert.ok(render(j).includes("続いている"));
// GC の重なりはあるが incremental・marking ではない場合は、「marking」の語を使わない注意を出す
const sweepOnly = mk();
sweepOnly.trace.fb = sweepOnly.trace.fb.map((x) => ({ ...x, rows: x.rows.map((y) => ({ ...y, lay: { ...y.lay, gc_inc: 0 } })) }));
assert.equal(judge(sweepOnly).status, "continues");
assert.ok(render(judge(sweepOnly)).includes("「marking」の語は使わず"));
assert.ok(!render(judge(mk())).includes("「marking」の語は使わず"));
// 差が消えた（layout_ms）
j = judge(mk({ plainGap: 0 }));
assert.equal(j.status, "gone");
assert.ok(render(j).includes("続いていない"));
// 差が逆（fandhe が速い）でも「続いていない」
j = judge(mk({ plainGap: -0.2 }));
assert.equal(j.status, "gone");
assert.equal(j.g1.kind, "neg");
// しきい値未満の layout_ms の差
j = judge(mk({ plainGap: 0.03 }));
assert.equal(j.status, "gone");
assert.equal(j.g1.kind, "sub");
// trace の窓の差が再現しない
j = judge(mk({ traceGap: 0 }));
assert.equal(j.status, "unverified");
// layout の差は残るが重なり率の差は無い
j = judge(mk({ fbHit: 8, vbHit: 8 }));
assert.equal(j.status, "no-marking");
// 重なり率の差が有意でも 10 pt 未満ならしきい値未満（差あり扱いにしない）
j = judge(mk({ fbHit: 16, vbHit: 8 }));
assert.equal(j.rate.kind, "sub");
assert.equal(j.status, "no-marking");
// 重なり率が逆向き（fandhe が低い）
j = judge(mk({ fbHit: 2, vbHit: 30 }));
assert.equal(j.rate.kind, "neg");
assert.equal(j.status, "no-marking");
// n 不足
j = judge({ plain: { fb: mk().plain.fb.slice(0, 9), vb: mk().plain.vb }, trace: mk().trace });
assert.equal(j.status, "undecided");
assert.equal(j.n, 9);
assert.ok(render(j).includes("未完・未検証"));
// 差 0 の対だけ（全ラウンドで同じ値）は検定から除かれ、差なしになる（浮動小数の誤差で崩れない）
j = judge({ plain: mk().plain, trace: { fb: rep(() => trace(20, 5300, 0)), vb: rep(() => trace(20, 5000)) } });
assert.equal(j.rate.kind, "none");
assert.equal(j.rate.n, 0);
// 重なりの数え方: 窓の中で始まった GC が 1 つ以上ある反復の数（整数）
assert.equal(hits("lay", "gc_n")(trace(37)), 37);
assert.equal(hits("lay", "gc_inc")({ rows: [{ lay: win(2, 1000, 0) }, { lay: win(2, 1000, 1) }] }), 1);
assert.equal(judgeWith([10, 11, 12, 13, 14, 15, 16, 17, 18, 19], 10).kind, "pos");
assert.equal(judgeWith([9, 9, 9, 9, 9, 9, 9, 9, 9, 9], 10).kind, "sub");
// メモリの伸長の合計
assert.equal(judge(mk()).memTotal, 0);
const grown = mk();
grown.trace.fb[0] = trace(33, 5300, 1);
assert.equal(judge(grown).memTotal, 100);
assert.ok(render(judge(grown)).includes("合計 100 ページ"));

// 無効ラン（layout-cause.mjs の検証を使う）
const valid = (name) => ({
  mode: "trace", version: `0.15.0+spike-${name}`, chrome: "155.0.8059.80", reps: 100, rows_ok: true, escape_ok: true, problems: [],
  mem: name.startsWith("fandhe") ? Array.from({ length: 100 }, () => 0) : null,
  rows: Array.from({ length: 100 }, () => ({})),
});
assert.equal(invalidReason([valid("fandhe-base")], "fandhe-base", "trace"), null);
assert.equal(invalidReason([valid("vanilla-base")], "vanilla-base", "trace"), null);
assert.match(invalidReason([{ ...valid("fandhe-base"), chrome: "159.0.1.2" }], "fandhe-base", "trace"), /chrome 159/);
assert.match(invalidReason([{ ...valid("fandhe-base"), problems: ["x"] }], "fandhe-base", "trace"), /trace problems/);
assert.match(invalidReason([{ ...valid("fandhe-base"), mem: null }], "fandhe-base", "trace"), /wasm memory/);
assert.match(invalidReason([valid("fandhe-base")], "fandhe-base", "relayout"), /not used by stage 1/);
// 手元の動作確認用の版の差し替え（計測では設定しない）
process.env.MARKING_CHROME_MAJOR = "159";
assert.equal(invalidReason([{ ...valid("fandhe-base"), chrome: "159.0.1.2" }], "fandhe-base", "trace"), null);
assert.match(invalidReason([{ ...valid("fandhe-base"), chrome: "158.0.1.2" }], "fandhe-base", "trace"), /chrome 158/);
assert.match(invalidReason([{ ...valid("fandhe-base"), chrome: "159.0.1.2", problems: ["x"] }], "fandhe-base", "trace"), /trace problems/);
delete process.env.MARKING_CHROME_MAJOR;
console.log("marking-cause: ok");
