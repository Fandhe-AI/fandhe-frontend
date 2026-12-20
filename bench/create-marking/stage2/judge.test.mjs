// judge.mjs の自己テスト（素の node 実行）。
import assert from "node:assert/strict";
import { baseGap, CONTRASTS, holm, invalidReason, judge, render, TRACE_CONFIGS, UNITS } from "./judge.mjs";

const N = 16;
const win = (gc_n, len) => ({ len_us: len, gc_n, gc_inc: gc_n, style_us: 0, layout_us: 0, gc_us: 0, other_us: len, style_n: 1, layout_n: 1, elements: 1, dirty: 1, objects: 1 });
/** 100 反復のうち h 回だけ layout の窓に GC が重なる trace ラン。窓の長さは len µs。 */
const run = (h, len = 5000, mem = null) => ({ mode: "trace", chrome: "155.0.1.2", mem, rows: Array.from({ length: 100 }, (_, i) => ({ op: win(0, 1000), lay: win(i < h ? 1 : 0, len) })) });
const plainRun = (ms) => ({ ops: { create: { op_ms: [1], layout_ms: [ms] } } });
// 重なり数。元の差（fandhe-base − vanilla-base）は 28 pt。
const base = { "fandhe-base": 33, "fandhe-keep3": 33, "fandhe-noroot": 33, "fandhe-notext": 33, "fandhe-noret": 33, "fandhe-noout": 33, "fandhe-rowstr": 33, "vanilla-base": 5, "vanilla-addwrap": 5, "vanilla-addtable": 5, "vanilla-addout": 5, "vanilla-addstr": 5 };
// 差は全ラウンドで同じ向き（符号検定は同方向なら有意）。
const mk = (over = {}, { n = N, gap = true } = {}) => ({
  runs: Object.fromEntries(TRACE_CONFIGS.map((c) => [c, Array.from({ length: n }, () => run(over[c] ?? base[c], c === "fandhe-base" && gap ? 5300 : 5000, c.startsWith("fandhe") ? 0 : null))])),
  plain: { "fandhe-base": Array.from({ length: n }, () => plainRun(gap ? 5.2 : 5.0)), "vanilla-base": Array.from({ length: n }, () => plainRun(5.0)) },
});
const status = (over, o) => {
  const m = mk(over, o);
  return judge(m.runs, m.plain);
};

// どれも効かない
let j = status({});
assert.equal(j.status, "none");
assert.ok(j.units.every((u) => u.kind === "none"));
assert.ok(render(j).includes("どの K でも説明できない"));
// 表のスロットだけが両側で効く: 外すと 11 pt 下がり、足すと（addwrap に対して）10 pt 上がる
j = status({ "fandhe-noret": 22, "vanilla-addtable": 15 });
assert.equal(j.status, "single");
assert.equal(j.units.find((u) => u.id === "slots").kind, "attributed");
assert.equal(j.units.find((u) => u.id === "K2").kind, "none");
const c3 = j.contrasts.find((c) => c.id === "C3");
assert.equal(c3.verdict, "yes");
assert.ok(Math.abs(c3.share.median - 11 / 28) < 1e-9);
// 比較相手: 外す側は fandhe-base、足す側は vanilla-base（C4・C8 だけが条件つき）
assert.deepEqual(CONTRASTS.filter((c) => c.b !== "fandhe-base" && c.b !== "vanilla-base").map((c) => c.id), ["C4", "C8"]);
assert.ok(CONTRASTS.every((c) => !c.cond || c.b.endsWith("noret") || c.b.endsWith("addwrap")));
// 外す側だけ効く: 片側のみ
j = status({ "fandhe-noret": 22 });
assert.equal(j.status, "partial");
assert.equal(j.units.find((u) => u.id === "slots").kind, "one-side");
// 片側しか作れない単位（K6）で足す側が効く
j = status({ "vanilla-addwrap": 15 });
assert.equal(j.units.find((u) => u.id === "K6").kind, "single-side");
assert.equal(j.status, "partial");
// K2 は足す側だけ。rowstr（参考）は単位の結論に使わない
j = status({ "fandhe-rowstr": 10, "vanilla-addstr": 15 });
assert.equal(j.units.find((u) => u.id === "K2").kind, "single-side");
assert.equal(j.units.find((u) => u.id === "K2").remove, null);
j = status({ "fandhe-rowstr": 10 });
assert.equal(j.status, "none");
// 2 つ以上が両側で効く: スロットと K5
j = status({ "fandhe-noret": 22, "vanilla-addtable": 15, "fandhe-noout": 15, "vanilla-addout": 12 });
assert.equal(j.status, "multi");
assert.ok(render(j).includes("主因を 1 つに決めず"));
// 向きが逆（K5 の外す側が増える）は割れる
j = status({ "fandhe-noout": 45, "vanilla-addout": 12 });
assert.equal(j.units.find((u) => u.id === "K5").kind, "split");
assert.equal(j.status, "split");
// しきい値（5 pt）未満は寄与なし
j = status({ "fandhe-notext": 29 });
assert.equal(j.contrasts.find((c) => c.id === "C2").verdict, "sub");
assert.equal(j.status, "none");
// C3 は効くが C1・C2 は効かない: 単独の結論を書かない
j = status({ "fandhe-noret": 22 });
assert.equal(j.slotsNonlinear, true);
assert.ok(render(j).includes("単独の結論は書かない"));
// A/A（fandhe-keep3）が許容を超える: 対照の系統が無効
j = status({ "fandhe-keep3": 42 });
assert.equal(j.status, "control-invalid");
// 元の差が再現しない（plain の差なし）
j = status({}, { gap: false });
assert.equal(j.status, "gap-lost");
// n 不足
j = status({}, { n: N - 1 });
assert.equal(j.status, "undecided");
assert.ok(render(j).includes("未完・未検証"));
// wasm メモリの伸長
const g = mk();
g.runs["fandhe-noret"][0] = run(33, 5000, 1);
assert.equal(judge(g.runs, g.plain).mem, 1);
assert.ok(render(judge(g.runs, g.plain)).includes("K4 は未検証"));
assert.ok(render(status({})).includes("K4 は起きていない"));

// Holm
assert.deepEqual(holm([0.001, 0.04, 0.03]).map((x) => +x.toFixed(6)), [0.003, 0.06, 0.06]);
assert.deepEqual(holm([0.5]), [0.5]);
// 対比と単位の整合: 単位が参照する対比は全部ある。家族は 8 本
const ids = new Set(CONTRASTS.map((c) => c.id));
for (const u of UNITS) for (const id of [u.remove, u.add].filter(Boolean)) assert.ok(ids.has(id), id);
assert.equal(ids.size, 8);
// セッション単位の元の差: (G1)(G2)(R) がすべて全ラウンドで成り立つこと
const rounds = (h, len, ms, k = 8) => ({ trace: Array.from({ length: k }, () => run(h, len)), plain: Array.from({ length: k }, () => plainRun(ms)) });
const fb = rounds(33, 5300, 5.2);
const vb = rounds(5, 5000, 5.0);
const gap = (f, v) => baseGap({ fbPlain: f.plain, vbPlain: v.plain, fbTrace: f.trace, vbTrace: v.trace });
assert.equal(gap(fb, vb).ok, true);
assert.equal(gap(rounds(33, 5300, 5.0), vb).g1, false);
assert.equal(gap(rounds(33, 5010, 5.2), vb).g2, false);
assert.equal(gap(rounds(14, 5300, 5.2), vb).r, false);
assert.equal(gap({ ...fb, trace: [...fb.trace.slice(0, 7), run(14, 5300)] }, vb).r, false);
// 無効ラン
const valid = (name) => ({ mode: "trace", version: `0.15.0+spike-${name}`, chrome: "155.0.8059.80", reps: 100, rows_ok: true, escape_ok: true, problems: [], mem: name.startsWith("fandhe") ? Array.from({ length: 100 }, () => 0) : null, rows: Array.from({ length: 100 }, () => ({})) });
assert.equal(invalidReason([valid("fandhe-noret")], "fandhe-noret", "trace"), null);
assert.equal(invalidReason([valid("vanilla-addstr")], "vanilla-addstr", "trace"), null);
assert.match(invalidReason([valid("fandhe-noret")], "fandhe-keep3", "trace"), /version/);
assert.match(invalidReason([valid("fandhe-x")], "fandhe-x", "trace"), /unknown config/);
assert.match(invalidReason([valid("fandhe-noret")], "fandhe-noret", "plain"), /unknown config/);
console.log("stage2 judge: ok");
