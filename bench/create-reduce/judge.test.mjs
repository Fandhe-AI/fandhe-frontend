// judge.mjs の自己テスト（素の node 実行）。作ったデータで、合格・不合格・未確定・A/A の無効のそれぞれを確かめる。
import assert from "node:assert/strict";
import { ADOPT, CANDIDATES, PLAN, SCREEN } from "./config.mjs";
import { adopt, afterUnsettled, gcReference, holm, nextStep, parse, renderAdopt, renderScreen, safetyOf, screen, upperBound } from "./judge.mjs";
import { readBaseline } from "./safety-record.mjs";

const N = 15;
/** 段階 1 の対の数（3 セッション × 6 ラウンド）。 */
const M = PLAN.screen.sessions * PLAN.screen.rounds;
assert.equal(M, 18);
const mk = (op, layout) => ({ op_ms: [op], layout_ms: [layout] });
/** 正の個数が pos の差の列（大きさ d、残りは −small）。 */
const signs = (pos, d, small = 0.001, n = N) => Array.from({ length: n }, (_, k) => (k < pos ? d : -small));

// ---- 統計 ----
assert.deepEqual(holm([0.01, 0.04, 0.03]).map((p) => +p.toFixed(4)), [0.03, 0.06, 0.06]);
assert.deepEqual(holm([0.9, 0.8]), [1, 1]);
const seq = Array.from({ length: 15 }, (_, i) => i + 1);
assert.equal(upperBound(seq), 12, "n=15 は大きい方から 4 番目");
assert.equal(upperBound(seq.slice(0, 10)), 9, "n=10 は大きい方から 2 番目");
assert.equal(upperBound([1, 2, 3, 4, 5]), Infinity, "n が足りない");

// ---- 段階 1 ----
/** gain[c] = ラウンドごとの短縮（op）、lay[c] = 同（layout）。 */
function screenRuns({ gain = {}, lay = {}, n = M } = {}) {
  const runs = {};
  for (const c of SCREEN) runs[c] = Array.from({ length: n }, (_, k) => ({ ops: { create: mk(1 + 0.01 * (k % 3) - (gain[c]?.[k] ?? 0), 0.5 - (lay[c]?.[k] ?? 0)) } }));
  return runs;
}
const all = (v) => Array(M).fill(v);
const some = (pos, d) => signs(pos, d, 0.001, M);

let s = screen(screenRuns({ gain: { "B-handles": all(0.04), "F-keys": all(0.012), "E-walk": all(0.009), "A-doubling": all(-0.05) } }));
assert.equal(s.status, "selected");
assert.deepEqual(s.kept, ["B-handles", "F-keys"], "閾値未満（0.009）と遅い案は残さない");
assert.equal(screen(screenRuns()).status, "none");
// Holm の境界: 案が 7 つなら、最も小さい p は 16/18 が要り、15/18（p=0.0075）では足りない。
assert.deepEqual(screen(screenRuns({ gain: { "C-record": some(16, 0.03) } })).kept, ["C-record"]);
assert.deepEqual(screen(screenRuns({ gain: { "C-record": some(15, 0.03) } })).kept, []);
// 他の案が先に通れば、残りの補正は軽くなる（7 案のうち 6 案が 18/18 なら、15/18 も通る）。
const six = Object.fromEntries(CANDIDATES.slice(1).map((c) => [c, all(0.03)]));
assert.equal(screen(screenRuns({ gain: { ...six, "A-doubling": some(15, 0.03) } })).kept.length, 7);
// create の合計が 0.05 ms 以上悪化した案は、op が速くても残さない。0.05 未満なら残す。
s = screen(screenRuns({ gain: { "B-handles": all(0.04), "F-keys": all(0.04) }, lay: { "B-handles": all(-0.1), "F-keys": all(-0.08) } }));
assert.deepEqual(s.kept, ["F-keys"]);
assert.equal(s.rows.find((r) => r.name === "B-handles").worse, true);
// A/A の無効。どちらの向きでも、op だけでも合計だけでも無効にし、残す案を出さない。
for (const aa of [{ gain: { "base-aa": all(0.011) } }, { gain: { "base-aa": all(-0.011) } }, { lay: { "base-aa": all(0.06) } }, { gain: { "base-aa": some(14, 0.011) } }]) {
  const r = screen(screenRuns({ ...aa, gain: { "B-handles": all(0.04), ...aa.gain } }));
  assert.equal(r.status, "invalid");
  assert.equal(r.cause, "aa");
  assert.deepEqual(r.kept, []);
}
assert.equal(screen(screenRuns({ gain: { "base-aa": all(0.009), "B-handles": all(0.04) } })).status, "selected", "A/A が閾値未満なら有効");
assert.equal(screen(screenRuns({ n: 15, gain: { "B-handles": all(0.04) } })).status, "undecided");

// ---- 段階 2 ----
const HY = ["h-base", "h-base-aa", "h-all"];
/** add[構成][操作] = [op の加算, layout の加算]（正は遅い。関数ならラウンドごと）。 */
function adoptRuns(add = {}, n = N) {
  const runs = {};
  const at = (c, o, k) => {
    const v = add[c]?.[o] ?? [0, 0];
    return typeof v === "function" ? v(k) : v;
  };
  for (const c of [...ADOPT, ...HY]) {
    const ops = c.startsWith("h-") ? ["update"] : ["create", "update", "clear"];
    runs[c] = Array.from({ length: n }, (_, k) => ({ ops: Object.fromEntries(ops.map((o) => [o, mk(1 + 0.001 * (k % 4) + at(c, o, k)[0], 0.5 + at(c, o, k)[1])])) }));
  }
  return runs;
}
const sizes = (gzip, brotli = 34000) => ({ base: { gzip: 39500, brotli: 33700 }, all: { gzip, brotli } });
const ok = { sizes: sizes(40000), safety: "ok" };
const good = { all: { create: [-0.1, 0] }, "vanilla-base": { create: [-0.3, -0.1] } };
const check = (add, ext, decision, kinds = []) => {
  const r = adopt(adoptRuns({ ...good, ...add }), { ...ok, ...ext });
  assert.equal(r.decision, decision, r.reason);
  assert.deepEqual(r.fails.map((f) => f.kind), kinds);
  return r;
};

let r = check({}, {}, "adopt");
assert.ok(Math.abs(r.vanilla[0].all.op.median - 0.2) < 1e-9, "vanilla との残りの差");
// 不合格
check({ all: { create: [-0.013, -0.1] } }, {}, "reject", ["effect"]);
check({ all: { create: [-0.1, 0.06] } }, {}, "reject", ["effect"]);
// 合計はセッションの中央値がすべて正であること（3 つ目のセッションだけ 3 回悪い）。
check({ all: { create: (k) => (k >= 12 ? [-0.1, 0.2] : [-0.1, 0]) } }, {}, "reject", ["effect"]);
check({ all: { ...good.all, update: [0.006, 0] } }, {}, "reject", ["regression"]);
check({ all: { ...good.all, clear: [0, 0.06] } }, {}, "reject", ["regression"]);
check({ "h-all": { update: [0.006, 0] } }, {}, "reject", ["regression"]);
check({}, { sizes: sizes(41572) }, "reject", ["payload"]);
check({}, { sizes: sizes(41571) }, "adopt");
check({}, { sizes: sizes(40000, 99999) }, "adopt"); // Brotli は合否に使わない
check({}, { safety: "fail" }, "reject", ["safety"]);
// 有意でも閾値未満の悪化は合格（§69.4 と同じ）。
check({ all: { ...good.all, update: [0.004, 0] } }, {}, "adopt");
// 有意差は無いが悪化を否定できない（15 対中 5 対が +0.02）ときは、§69.4 と同じく合格にし、注記だけを残す。
r = check({ all: { ...good.all, clear: (k) => [k % 3 === 0 ? 0.02 : 0, 0] } }, {}, "adopt");
assert.match(r.nonregs[1].why, /否定はできない/);
// 未確定: 操作ごとの A/A、create の A/A、入力不足、対の数の不足。
check({ "base-aa": { update: [-0.006, 0] } }, {}, "undecided");
check({ "h-base-aa": { update: [0.006, 0] } }, {}, "undecided");
check({ "base-aa": { create: [0.015, 0] } }, {}, "undecided");
check({ "base-aa": { create: [0, -0.06] } }, {}, "undecided");
assert.equal(check({}, { sizes: null }, "undecided").cause, "input");
assert.equal(check({}, { safety: null }, "undecided").cause, "input");

// 安全面の記録: 無い・sha256 が違うなら未確定、落ちた記録なら不合格、揃っていれば採用。
const files = { "tests/x.rs": { passed: 3, failed: 0, ignored: 0 } };
const baseline = readBaseline();
const good6 = { ...baseline, name: "all", patch: "abc" };
const safe = (record, sha = "abc", pre = "ok") => safetyOf(pre, record, sha);
assert.equal(safe(good6).safety, "ok");
assert.equal(check({}, safe(good6), "adopt").safety, "ok");
assert.match(check({}, safe(null), "undecided").reason, /記録（all.safety.json）が無い/);
assert.match(check({}, safe(good6, "def"), "undecided").reason, /sha256 が、計測したパッチと違う/);
assert.equal(safe({ ...good6, patch: null }, undefined).safety, null, "sha256 が両方無くても合格にしない");
check({}, safe({ ...good6, phases: { ...good6.phases, host: { rc: 101, files } } }), "reject", ["safety"]);
check({}, safe(good6, "abc", "fail"), "reject", ["safety"]);
assert.equal(safe(good6, "abc", null).safety, null);
assert.equal(adopt(adoptRuns(good, 9), ok).decision, "undecided");
assert.equal(adopt(adoptRuns(good, 10), ok).decision, "adopt");

// ---- 不合格の後の手順 ----
const stage1 = { kept: ["B-handles", "D2-shrink", "F-keys"], opGain: { "B-handles": 0.04, "D2-shrink": 0.02, "F-keys": 0.03 }, gzipDelta: { "B-handles": 10, "D2-shrink": 300, "F-keys": 900 } };
const used = { used: stage1.kept, dropped: [] };
assert.deepEqual([nextStep(stage1, "reject", ["regression"], used).name, nextStep(stage1, "reject", ["regression", "payload"], used).name], ["D2-shrink", "D2-shrink"]);
assert.equal(nextStep(stage1, "reject", ["payload"], used).name, "F-keys", "30,000 B/ms が最大");
assert.equal(nextStep(stage1, "reject", ["regression", "effect"], used).action, "stop");
assert.equal(nextStep(stage1, "reject", ["safety"], used).action, "stop");
// 無効・未確定: 1 回だけ測り直し、2 回続いたら止める。記録が足りないだけなら測り直さない。
const bad1 = { outcome: "invalid", cause: "aa", patches: { "A-doubling": "1" } };
const bad2 = { outcome: "undecided", cause: "aa", patches: { all: "1" } };
for (const b of [bad1, bad2]) {
  assert.equal(afterUnsettled(b).action, "remeasure");
  assert.deepEqual([afterUnsettled(b, b).action, /未確定/.test(afterUnsettled(b, b).reason)], ["stop", true]);
}
assert.equal(afterUnsettled({ ...bad2, cause: "input" }).action, "rejudge");
assert.equal(afterUnsettled({ ...bad2, outcome: "adopt" }, bad2), null);
assert.throws(() => afterUnsettled(bad2, { ...bad2, patches: { all: "2" } }), /different patches/);
assert.throws(() => afterUnsettled(bad2, { ...bad2, outcome: "reject" }), /does not count/);
assert.equal(nextStep(stage1, "adopt", [], used).action, "stop");
assert.equal(nextStep(stage1, "reject", ["regression"], { used: ["F-keys"], dropped: ["D2-shrink"] }).action, "stop", "最後の 1 案は外さない");
assert.equal(nextStep(stage1, "reject", ["regression"], { used: ["F-keys", "B-handles"], dropped: ["D2-shrink", "E-walk"] }).action, "stop", "上限");
assert.throws(() => nextStep({ opGain: {} }, "reject", ["payload"], used), /sizes are missing/);

// ---- 表示と引数 ----
const w = (a, b) => ({ op: { gc_n: a }, lay: { gc_n: b } });
const traces = { base: [{ rows: [w(1, 0), w(3, 2)] }] };
assert.deepEqual(gcReference(traces)[0].lay, { count: 1, rate: 0.5 });
const sr = screen(screenRuns({ gain: { "B-handles": all(0.04) } }));
assert.match(renderScreen(sr, { traces }), /判定: selected（残す: B-handles）/);
assert.match(renderScreen(sr, { traces }), /GC の回数/);
assert.match(renderScreen(sr), /この回数では確かめられなかった/);
assert.match(renderScreen(sr, { aaIdentical: true }), /同一バイト。A\/A は、測り方と順番のばらつきの確認/);
assert.match(renderScreen(sr, { aaIdentical: false }), /バイト列が違う/);
assert.doesNotMatch(renderScreen(sr, { relaxed: true }), /selected|条件を満たす/, "試走では判定を出さない");
const ar = adopt(adoptRuns(good), ok);
assert.match(renderAdopt(ar), /判定: adopt/);
assert.match(renderAdopt(ar), /Brotli 合計（all \/ base \/ leptos）: 34000 \/ 33700 \/ 34811 B/);
assert.match(renderAdopt(ar), /参考: 上端/);
assert.doesNotMatch(renderAdopt(ar, { relaxed: true }), /adopt|悪化なし/);
assert.equal(parse(["screen", "--dir", "x", "--relaxed"]).relaxed, true);
assert.throws(() => parse(["adopt", "--dir", "x", "--precheck", "ok"]), /--record is required/);
assert.throws(() => parse(["adopt", "--dir", "x", "--record", "r", "--precheck", "maybe"]), /ok\|fail/);
assert.throws(() => parse(["screen", "--unknown", "x"]), /unknown/);
console.log("ok: judge");
