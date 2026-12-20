// judge.mjs の自己テスト（素の node 実行）。
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { baseGap, CONTRASTS, holm, invalidReason, judge, REFERENCES, render, TRACE_CONFIGS, UNITS } from "./judge.mjs";

const N = 16;
const win = (gc_n, len) => ({ len_us: len, gc_n, gc_inc: gc_n, style_us: 0, layout_us: 0, gc_us: 0, other_us: len, style_n: 1, layout_n: 1, elements: 1, dirty: 1, objects: 1 });
/** 100 反復のうち h 回だけ layout の窓に GC が重なる trace ラン。窓の長さは len µs。 */
const starts = (n) => ({ n_total: n, n_op: 0, n_lay: Math.round(n / 3), n_other: n - Math.round(n / 3), n_cppgc: n, outside: 0, range_us: 800000 });
const run = (h, len = 5000, mem = null, n = 30) => ({ mode: "trace", chrome: "155.0.1.2", mem, mstart: starts(n), rows: Array.from({ length: 100 }, (_, i) => ({ op: win(0, 1000), lay: win(i < h ? 1 : 0, len) })) });
const plainRun = (ms) => ({ ops: { create: { op_ms: [1], layout_ms: [ms] } } });
// 重なり数。元の差（fandhe-base − vanilla-base）は 28 pt。
const base = { "fandhe-base": 33, "fandhe-keep3": 33, "fandhe-noroot": 33, "fandhe-notext": 33, "fandhe-noret": 33, "fandhe-noout": 33, "fandhe-nowrap": 33, "vanilla-base": 5, "vanilla-addwrap": 5, "vanilla-addtable": 5, "vanilla-addout": 5, "vanilla-addstr": 5 };
// 開始回数（既定 30。over の構成だけ変える）。
// 差は全ラウンドで同じ向き（符号検定は同方向なら有意）。
const mk = (over = {}, { n = N, gap = true, cnt = {} } = {}) => ({
  runs: Object.fromEntries(TRACE_CONFIGS.map((c) => [c, Array.from({ length: n }, () => run(over[c] ?? base[c], c === "fandhe-base" && gap ? 5300 : 5000, c.startsWith("fandhe") ? 0 : null, cnt[c] ?? 30))])),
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
assert.ok(render(j).includes("確保量への寄与がないとは限らない"));
// 表のスロットだけが両側で効く: 外すと 11 pt 下がり、足すと（addwrap に対して）10 pt 上がる。元の構成との対（R2: addtable − vanilla-base）も 10 pt 上がる
j = status({ "fandhe-noret": 22, "fandhe-nowrap": 22, "vanilla-addtable": 15 });
assert.equal(j.status, "single");
assert.equal(j.units.find((u) => u.id === "slots").kind, "attributed");
assert.equal(j.units.find((u) => u.id === "K2").kind, "none");
const c3 = j.contrasts.find((c) => c.id === "C3");
assert.equal(c3.verdict, "yes");
assert.ok(Math.abs(c3.share.median - 11 / 28) < 1e-9);
// 比較相手: 条件つきは C4・C8・C9 だけ（needs が元の構成との対を指す）
assert.deepEqual(CONTRASTS.filter((c) => c.b !== "fandhe-base" && c.b !== "vanilla-base").map((c) => c.id), ["C4", "C8", "C9"]);
assert.ok(CONTRASTS.filter((c) => c.needs).every((c) => REFERENCES.some((r) => r.id === c.needs)));
// 条件つきの対比が主の対比だけ有意でも、元の構成との対が期待の向きに 5 pt に届かなければ「寄与あり」にしない
// addwrap が 10 pt 上がり（C5 は寄与あり）、addtable は addwrap より 6 pt 上がる（C8）が、vanilla-base との差は 4 pt しかない
j = status({ "vanilla-addwrap": 5 + 10, "vanilla-addtable": 5 + 4 });
{
  const c8 = j.contrasts.find((c) => c.id === "C8");
  assert.equal(c8.median, -6);
  assert.equal(c8.verdict, "rev");
}
j = status({ "vanilla-addwrap": 5, "vanilla-addtable": 5 + 4 });
{
  const c8 = j.contrasts.find((c) => c.id === "C8");
  assert.equal(c8.median, 4);
  assert.equal(j.refs.find((r) => r.id === "R2").median, 4);
}
// C4: noout − noret が 8 pt 下がるが、noout − fandhe-base は 4 pt しか下がらない（noret が元より 4 pt 上）→ 条件不成立
j = status({ "fandhe-noret": 37, "fandhe-noout": 29 });
{
  const c4 = j.contrasts.find((c) => c.id === "C4");
  assert.equal(c4.median, -8);
  assert.equal(c4.needsOk, false);
  assert.equal(c4.verdict, "needs");
  assert.notEqual(j.units.find((u) => u.id === "K5").kind, "attributed");
}
// 外す側だけ効く: 片側のみ
j = status({ "fandhe-noret": 22 });
assert.equal(j.status, "partial");
assert.equal(j.units.find((u) => u.id === "slots").kind, "one-side");
// K6 は両側の単位: C9（nowrap − noret）と C5（addwrap − vanilla-base）が両方効けば帰属
j = status({ "fandhe-nowrap": 24, "vanilla-addwrap": 15 });
assert.equal(j.units.find((u) => u.id === "K6").kind, "attributed");
assert.equal(j.status, "single");
assert.equal(j.contrasts.find((c) => c.id === "C9").needsOk, true);
// C9 は効くが C5 が効かない: 片側のみ
j = status({ "fandhe-nowrap": 24 });
assert.equal(j.units.find((u) => u.id === "K6").kind, "one-side");
// C9 が noret との差で効いても、nowrap が fandhe-base に対して下がらなければ（noret が高い）条件不成立
j = status({ "fandhe-noret": 40, "fandhe-nowrap": 33 });
assert.equal(j.contrasts.find((c) => c.id === "C9").verdict, "needs");
// K2 は足す側だけ
j = status({ "vanilla-addstr": 15 });
assert.equal(j.units.find((u) => u.id === "K2").kind, "single-side");
assert.equal(j.units.find((u) => u.id === "K2").remove, null);
// 2 つ以上が両側で効く: スロットと K5
j = status({ "fandhe-noret": 22, "fandhe-noout": 15, "vanilla-addtable": 15, "vanilla-addout": 12 });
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
// 対比と単位の整合: 単位が参照する対比は全部ある。家族は 9 本
const ids = new Set(CONTRASTS.map((c) => c.id));
for (const u of UNITS) for (const id of [u.remove, u.add].filter(Boolean)) assert.ok(ids.has(id), id);
assert.equal(ids.size, 9);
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
const valid = (name) => ({ mode: "trace", version: `0.15.0+spike-${name}`, chrome: "155.0.8059.80", reps: 100, rows_ok: true, escape_ok: true, problems: [], mstart: starts(10), mem: name.startsWith("fandhe") ? Array.from({ length: 100 }, () => 0) : null, rows: Array.from({ length: 100 }, () => ({})) });
assert.equal(invalidReason([valid("fandhe-noret")], "fandhe-noret", "trace"), null);
assert.equal(invalidReason([valid("vanilla-addstr")], "vanilla-addstr", "trace"), null);
assert.match(invalidReason([valid("fandhe-noret")], "fandhe-keep3", "trace"), /version/);
assert.match(invalidReason([{ ...valid("fandhe-noret"), mstart: undefined }], "fandhe-noret", "trace"), /marking start/);
assert.match(invalidReason([{ ...valid("fandhe-noret"), mstart: { ...starts(10), n_op: 5 } }], "fandhe-noret", "trace"), /inconsistent/);
// 開始回数の読み: 回数が同じなら時機の差、回数の差が 25% 以上で同じ向きなら回数の差を伴う
j = status({ "fandhe-noret": 22 }, { cnt: { "fandhe-noret": 30 } });
assert.equal(j.contrasts.find((c) => c.id === "C3").starts.reading, "回数は同程度（時機の差）");
j = status({ "fandhe-noret": 22 }, { cnt: { "fandhe-noret": 15 } });
assert.equal(j.contrasts.find((c) => c.id === "C3").starts.reading, "回数の差を伴う");
j = status({ "fandhe-noret": 22 }, { cnt: { "fandhe-noret": 45 } });
assert.match(j.contrasts.find((c) => c.id === "C3").starts.reading, /逆向き/);
j = status({ "fandhe-noret": 22 }, { cnt: { "fandhe-noret": 26 } });
assert.equal(j.contrasts.find((c) => c.id === "C3").starts.reading, "どちらとも言えない");
assert.ok(render(j).includes("回数の差か時機の差か"));
assert.match(invalidReason([valid("fandhe-x")], "fandhe-x", "trace"), /unknown config/);
assert.match(invalidReason([valid("fandhe-noret")], "fandhe-noret", "plain"), /unknown config/);
// 長さの違う列は切り詰めずエラーにする（短い方へ合わせると、セッション・ラウンドの対がずれる）
{
  const m = mk({}, { n: N + 1 });
  m.runs["vanilla-addstr"].pop();
  assert.throws(() => judge(m.runs, m.plain), /run counts differ.*vanilla-addstr-trace=16/);
  const p = mk({}, { n: N + 1 });
  p.plain["vanilla-base"].pop();
  assert.throws(() => judge(p.runs, p.plain), /run counts differ/);
}
assert.throws(() => gap({ ...fb, plain: fb.plain.slice(1) }, { ...vb, plain: vb.plain.slice(1) }), /run counts differ/);
assert.throws(() => gap({ ...fb, trace: fb.trace.slice(1) }, vb), /run counts differ/);
// plain のランの Chrome の版（notes）
const validPlain = (name) => ({ mode: "plain", version: `0.15.0+spike-${name}`, reps: 100, rows_ok: true, escape_ok: true, notes: "chrome 155.0.8059.80 (Google Chrome)", ops: { create: { op_ms: Array(100).fill(1), layout_ms: Array(100).fill(name === "fandhe-base" ? 5.2 : 5) } } });
assert.equal(invalidReason([validPlain("fandhe-base")], "fandhe-base", "plain"), null);
assert.match(invalidReason([{ ...validPlain("fandhe-base"), notes: "chrome 159.0.1.2 (Google Chrome)" }], "fandhe-base", "plain"), /not 155/);
// --dir: 入力の検査・状態・RELAXED の表示
{
  const env = { ...process.env };
  delete env.MARKING_CHROME_MAJOR;
  const cli = (edit = () => {}, args = [], n = N) => {
    const dir = mkdtempSync(join(tmpdir(), "judge-test-"));
    try {
      const m = mk({}, { n });
      const files = {};
      for (const c of TRACE_CONFIGS) files[`${c}-trace`] = m.runs[c].map((r) => ({ ...valid(c), mstart: r.mstart, rows: r.rows }));
      for (const c of ["fandhe-base", "vanilla-base"]) files[`${c}-plain`] = Array.from({ length: n }, () => validPlain(c));
      edit(files);
      for (const [k, v] of Object.entries(files)) writeFileSync(join(dir, `${k}.jsonl`), v.map((x) => `${JSON.stringify(x)}\n`).join(""));
      return spawnSync(process.execPath, [fileURLToPath(new URL("./judge.mjs", import.meta.url)), "--dir", dir, ...args], { encoding: "utf8", env });
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  };
  const okRun = cli();
  assert.equal(okRun.status, 0, okRun.stderr);
  assert.match(okRun.stderr, /status=none n=16/);
  assert.doesNotMatch(okRun.stdout, /RELAXED/);
  const few = cli(undefined, [], 1);
  assert.equal(few.status, 0);
  assert.match(few.stderr, /status=undecided n=1/);
  const many = cli(undefined, [], N + 8);
  assert.deepEqual([many.status, many.stdout], [1, ""]);
  assert.match(many.stderr, /more than the fixed 16/);
  assert.equal(cli(undefined, ["--relaxed"], N + 8).status, 0);
  const relaxed = cli(undefined, ["--relaxed"]);
  assert.match(relaxed.stdout, /^\*\*RELAXED/);
  assert.ok(relaxed.stdout.endsWith(okRun.stdout));
  const bad = [
    ["構成の取り違え", (f) => { f["fandhe-noret-trace"] = f["fandhe-noout-trace"]; }, /fandhe-noret-trace run 1: version/],
    ["無効なラン", (f) => { f["vanilla-addout-trace"][3].rows_ok = false; }, /vanilla-addout-trace run 4: rows_ok/],
    ["trace の Chrome", (f) => { f["fandhe-base-trace"][0].chrome = "159.0.1.2"; }, /chrome 159/],
    ["plain の Chrome", (f) => { f["vanilla-base-plain"][0].notes = "chrome 159.0.1.2"; }, /not 155/],
    ["長さの違い", (f) => { f["fandhe-keep3-trace"].push(f["fandhe-keep3-trace"][0]); }, /run counts differ/],
  ];
  for (const [label, edit, re] of bad) {
    const r = cli(edit);
    assert.equal(r.status, 1, label);
    assert.match(r.stderr, re, label);
    assert.equal(r.stdout, "", label);
  }
}
console.log("stage2 judge: ok");
