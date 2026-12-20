// judge.mjs の自己テスト（素の node 実行）。作ったデータで、中間判定（打ち切り・追加・境目・A/A の無効）と、採用・不合格・未確定のそれぞれを確かめる。
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { ADOPT, CANDIDATES, PLAN, STOP, VANILLA_CLEAR, VANILLA_SKIP } from "./config.mjs";
import { adopt, afterUnsettled, dataProblem, interim, lowerBound, nextStep, parse, renderAdopt, safetyOf, sessionMedians, upperBound, vanillaGate } from "./judge.mjs";
import { readBaseline } from "./safety-record.mjs";

const N = PLAN.sessions * PLAN.rounds;
const MID = PLAN.interim * PLAN.rounds;
assert.deepEqual([N, MID], [15, 10]);
const mk = (op, layout) => ({ op_ms: [op], layout_ms: [layout] });

// ---- 統計 ----
const seq = Array.from({ length: 15 }, (_, i) => i + 1);
assert.equal(upperBound(seq), 12, "n=15 は大きい方から 4 番目");
assert.equal(lowerBound(seq), 4);
assert.equal(upperBound(seq.slice(0, 10)), 9, "n=10 は大きい方から 2 番目");
assert.equal(upperBound([1, 2, 3, 4, 5]), Infinity, "n が足りない");
assert.deepEqual(sessionMedians(seq), [3, 8, 13]);

// ---- 採否 ----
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

// ---- 中間判定 ----
const look = (add, n = MID) => interim(adoptRuns({ ...good, ...add }, n));
const gain = (op, layout = 0) => ({ all: { create: [-op, -layout] } });
// 追加: 中間では、どれだけ速くても採用とは言わない。
assert.equal(look(gain(0.3, 0.3)).action, "continue");
// 境目: 境ちょうどは続け、少しでも下回れば打ち切る。create_op と合計のどちらでも打ち切る。
const eps = 1e-6;
assert.equal(look(gain(STOP.op + eps)).action, "continue");
assert.equal(look(gain(STOP.op - eps)).action, "stop");
assert.equal(look(gain(0.05, STOP.total - 0.05 + eps)).action, "continue");
let m = look(gain(0.05, STOP.total - 0.05 - eps));
assert.equal(m.action, "stop");
assert.match(m.reason, /この回数では基準に届く見込みが低く、打ち切った/);
assert.doesNotMatch(m.reason, /効果が(ない|無い)/);
// A/A の確認が先: 打ち切りにも追加にも当たる形でも、A/A が動いていれば無効。
for (const all of [0.3, -0.3]) assert.equal(look({ ...gain(all), "base-aa": { create: [0.015, 0] } }).action, "invalid");
assert.equal(look({ "base-aa": { create: [0, -0.06] } }).action, "invalid");
assert.equal(look({ "base-aa": { create: [0.013, 0] } }).action, "continue", "A/A が閾値未満なら有効");
assert.equal(look({}, MID - 1).action, "short");
// 中間は最初の 2 セッションだけを見る。後のセッションは結果を変えない。
const late = (first, rest) => (k) => (k < MID ? first : rest);
assert.equal(interim(adoptRuns({ ...good, all: { create: late([0.1, 0], [-0.3, 0]) } })).action, "stop");
// 最後の判定も同じ中間判定を通る。打ち切り・無効は、表も中間までのデータで作る。
let r = check({ all: { create: late([0.1, 0], [-0.3, 0]) } }, {}, "stopped");
assert.deepEqual([r.n, r.interim.action], [MID, "stop"]);
assert.match(r.reason, /打ち切った.*採用しない/);
r = check({ "base-aa": { create: late([0.015, 0], [0, 0]) } }, {}, "undecided");
assert.deepEqual([r.cause, r.n], ["aa", MID]);
// 続けると決めた後は、最大のセッション数まで揃わなければ判定しない。
r = adopt(adoptRuns(good, MID), ok);
assert.deepEqual([r.decision, r.cause], ["undecided", "short"]);

// ---- #4595 に進むか ----
/** all − vanilla の合計が gap になる形。 */
const gate = (gap, action = "continue", n = N, add = {}) => vanillaGate(adoptRuns({ "vanilla-base": { create: (k) => [-(typeof gap === "function" ? gap(k) : gap), 0] }, ...add }, n), action);
assert.deepEqual([gate(VANILLA_CLEAR + 0.01).verdict, gate(VANILLA_CLEAR + 0.01).at], ["skip", "中間"]);
assert.match(gate(0.3).reason, /まだ最速ではない/);
assert.deepEqual([gate(0.05).verdict, gate(0.05).at], ["skip", "最後"], "境目は最後まで見てから決める");
assert.equal(gate(0.05, "stop", MID).verdict, "open", "境目のまま打ち切ったら決めない");
assert.equal(gate(0.3, "stop", MID).verdict, "skip", "打ち切りでも、明らかに遅ければ決まる");
assert.equal(gate(0.05, "continue", MID).verdict, "open");
assert.equal(gate(0.3, "invalid").verdict, "open");
assert.equal(gate(0.05, "continue", N, { "base-aa": { create: [0.02, 0] } }).verdict, "open");
for (const gap of [0, -0.2]) assert.equal(gate(gap).verdict, "rejudge");
assert.match(gate(-0.2).reason, /最速になったとは書かない/);
assert.equal(gate((k) => (k >= MID ? -0.01 : 0.05)).verdict, "rejudge", "セッションの向きが揃わなければ遅いとは言わない");
assert.equal(gate((k) => (k >= MID ? -0.5 : 0.3)).verdict, "skip", "中間で決まったら変えない");
// 最後は、差の下端（小さい方から 4 番目）が VANILLA_SKIP を超えなければ省かない。ちょうども省かない。
const low = (v) => (k) => (k % PLAN.rounds === 4 || k === 0 ? v : 0.05);
assert.equal(gate(low(VANILLA_SKIP + eps)).verdict, "skip");
assert.equal(gate(low(VANILLA_SKIP - eps)).verdict, "rejudge", "§66.1 の条件は通るが、下端が足りない");
const exact = adoptRuns({ ...good, all: { create: [0, 0] }, "vanilla-base": { create: [0, 0] } });
for (const n of ["all", "vanilla-base"]) for (const x of exact[n]) x.ops.create = mk(n === "all" ? VANILLA_SKIP : 0, 0);
assert.equal(vanillaGate(exact, "continue").verdict, "rejudge", "ちょうど");
// 採否とは独立: vanilla に負けていても、base より速ければ採用の判定は続く。
r = check({}, {}, "adopt");
assert.equal(r.gate.verdict, "skip");

// ---- 最後の判定 ----
r = check({}, {}, "adopt");
assert.ok(Math.abs(r.vanilla[0].all.op.median - 0.2) < 1e-9, "vanilla との残りの差");
// 不合格
check({ all: { create: [-0.013, -0.1] } }, {}, "reject", ["effect"]); // 境は越えても基準に届かない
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
check({ all: { create: [0.1, 0] } }, { safety: "fail" }, "reject", ["safety"]); // 打ち切りより安全面を優先する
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
assert.equal(adopt(adoptRuns(good, 14), ok).decision, "undecided");

// ---- 不合格の後の手順 ----
const used = { used: CANDIDATES, dropped: [] };
assert.deepEqual([nextStep("reject", ["regression"], used).name, nextStep("reject", ["regression", "payload"], used).name], ["D2-shrink", "D2-shrink"]);
assert.equal(nextStep("reject", ["regression"], { used: CANDIDATES.filter((c) => c !== "D2-shrink"), dropped: ["D2-shrink"] }).name, "F-keys");
assert.equal(nextStep("reject", ["payload"], used).name, "C-record");
assert.equal(nextStep("reject", ["regression"], { used: CANDIDATES.slice(2), dropped: CANDIDATES.slice(0, 2) }).action, "stop", "上限");
for (const [d, kinds] of [["reject", ["regression", "effect"]], ["reject", ["safety"]], ["stopped", []], ["adopt", []]]) assert.equal(nextStep(d, kinds, used).action, "stop");
// 未確定: 1 回だけ測り直し、2 回続いたら止める（中間でも最後でも合わせて 1 回）。記録が足りないだけなら測り直さない。
const bad = { decision: "undecided", cause: "aa", patches: { all: "1" } };
assert.equal(afterUnsettled(bad).action, "remeasure");
for (const cause of ["aa", "short"]) assert.deepEqual([afterUnsettled({ ...bad, cause }, bad).action, /未確定/.test(afterUnsettled({ ...bad, cause }, bad).reason)], ["stop", true]);
assert.equal(afterUnsettled({ ...bad, cause: "input" }).action, "rejudge");
for (const decision of ["adopt", "stopped", "reject"]) assert.equal(afterUnsettled({ ...bad, decision }, bad), null);
assert.throws(() => afterUnsettled(bad, { ...bad, patches: { all: "2" } }), /different patches/);
assert.throws(() => afterUnsettled(bad, { ...bad, decision: "reject" }), /does not count/);

// ---- 集計に入れてよいデータか ----
const raw = (name, kind, over = {}) => {
  const s = { op_ms: [1, 1], layout_ms: [1, 1] };
  const hyd = { profile: "hydrated", adopted: { main: true, side: true }, adopted_after: { main: true, side: true } };
  return { mode: "plain", version: `0+cr-${name}`, reps: 2, rows_ok: true, escape_ok: true, notes: "chrome 155.0.1.2 (x)", ...(kind === "h" ? { ...hyd, ops: { update: s } } : { ops: { create: s, update: s, clear: s } }), ...over };
};
const data = () => Object.fromEntries([...ADOPT.map((c) => [c, Array.from({ length: 10 }, () => raw(c))]), ...["base", "base-aa", "all"].map((c) => [`h-${c}`, Array.from({ length: 10 }, () => raw(c, "h"))])]);
const problem = (change, o = {}) => { const d = data(); change(d); return dataProblem(d, { relaxed: true, ...o }); };
assert.equal(problem(() => {}), null);
assert.equal(problem(() => {}, { chrome: "155.0.1.2" }), null);
assert.match(problem(() => {}, { relaxed: false }), /reps 2 != 300/);
assert.match(problem((d) => d.all.pop()), /all has 9 runs, not 10/);
assert.match(problem((d) => Object.values(d).forEach((v) => v.pop())), /not a multiple of 5 rounds/);
assert.match(problem((d) => Object.values(d).forEach((v) => (v.length = 0))), /0 runs/);
assert.match(problem((d) => ([d.base, d.all] = [d.all, d.base])), /base run 1: version/);
assert.match(problem((d) => (d["h-all"][3] = raw("base", "h"))), /h-all run 4: version/);
assert.match(problem((d) => (d.all[2].rows_ok = false)), /all run 3: rows_ok/);
assert.match(problem((d) => (d.all[2].ops.create.op_ms = [1])), /create op_ms is not 2 numbers/);
assert.match(problem((d) => (d.base[9].notes = "chrome 156.0.0.1")), /base run 10: chrome 156.0.0.1, not 155.0.1.2/);
assert.match(problem((d) => delete d.base[0].notes), /chrome unknown/);
assert.match(problem(() => {}, { chrome: "156.0.0.1" }), /not 156.0.0.1/);

// ---- 表示と引数 ----
const ar = adopt(adoptRuns(good), ok);
assert.match(renderAdopt(ar), /判定: adopt/);
assert.match(renderAdopt(ar), /中間判定（最初の 2 セッション）: continue/);
assert.match(renderAdopt(ar), /#4595 に進むか: skip（中間/);
assert.match(renderAdopt(ar), /Brotli 合計（all \/ base \/ leptos）: 34000 \/ 33700 \/ 34811 B/);
assert.match(renderAdopt(ar), /参考: 上端/);
assert.match(renderAdopt(ar, { aaIdentical: true }), /同一バイト。A\/A は、測り方と順番のばらつきの確認/);
assert.match(renderAdopt(ar, { aaIdentical: false }), /バイト列が違う/);
assert.doesNotMatch(renderAdopt(adopt(adoptRuns(good), { ...ok, relaxed: true })), /adopt|悪化なし|continue|skip/, "試走では判定を出さない");
const stoppedText = renderAdopt(adopt(adoptRuns({ ...good, all: { create: [0.1, 0] } }), ok));
assert.match(stoppedText, /中間判定（最初の 2 セッション）: stop（この回数では基準に届く見込みが低く、打ち切った/);
assert.match(stoppedText, /判定: stopped（.*採用しない）/);
assert.doesNotMatch(stoppedText, /効果が|悪化なし|不合格/, "打ち切りでは、採否に使う読みを出さない");
const invalidText = renderAdopt(adopt(adoptRuns({ ...good, "base-aa": { create: [0.015, 0] } }), ok));
assert.match(invalidText, /中間判定（最初の 2 セッション）: invalid（create の A\/A/);
assert.match(invalidText, /#4595 に進むか: open[^]*判定: undecided（中間の時点で/);
assert.equal(parse(["interim", "--dir", "x", "--rounds", "1"]).rounds, 1);
assert.throws(() => parse(["final", "--dir", "x", "--precheck", "ok"]), /--record is required/);
assert.throws(() => parse(["final", "--dir", "x", "--record", "r", "--precheck", "maybe"]), /ok\|fail/);
assert.throws(() => parse(["interim", "--unknown", "x"]), /unknown/);
assert.throws(() => parse(["screen", "--dir", "x"]), /usage/);

// ---- 回数の固定（§70）----
// どれだけ速くても、5 ラウンド・3 セッションまで以外のデータからは採否を出さない。
for (const [n, rounds] of [[6, 2], [9, 3], [20, 5], [30, 10], [15, 1]]) {
  assert.throws(() => adopt(adoptRuns(good, n), { ...ok, rounds }), /not the fixed plan/, `n=${n} rounds=${rounds}`);
  const t = adopt(adoptRuns(good, n), { ...ok, rounds, relaxed: true });
  assert.equal(t.decision, "relaxed");
  assert.match(renderAdopt(t), /^\*\*RELAXED/);
  assert.doesNotMatch(renderAdopt(t), /adopt|continue|skip|悪化なし/);
}
{
  const dir = mkdtempSync(join(tmpdir(), "cr-judge-"));
  try {
    const full = (name, hyd) => {
      const s = (v) => ({ op_ms: Array(300).fill(v), layout_ms: Array(300).fill(1) });
      const one = raw(name, hyd ? "h" : "m", { reps: 300 });
      return JSON.stringify({ ...one, ops: Object.fromEntries(Object.keys(one.ops).map((o) => [o, s(o === "create" && name === "all" ? 0.9 : 1)])) });
    };
    const cli = (n, cmd, ...args) => {
      for (const c of ADOPT) writeFileSync(join(dir, `${c}.jsonl`), `${full(c)}\n`.repeat(n));
      for (const c of HY) writeFileSync(join(dir, `${c}.jsonl`), `${full(c.slice(2), true)}\n`.repeat(n));
      writeFileSync(join(dir, "build.json"), JSON.stringify({ sizes: sizes(40000), patches: { all: "abc" } }));
      writeFileSync(join(dir, "record.json"), JSON.stringify(good6));
      const extra = cmd === "final" ? ["--precheck", "ok", "--record", join(dir, "record.json")] : [];
      return spawnSync(process.execPath, [fileURLToPath(new URL("./judge.mjs", import.meta.url)), cmd, "--dir", dir, ...extra, ...args], { encoding: "utf8" });
    };
    assert.match(cli(15, "final").stdout, /判定: adopt/);
    assert.equal(cli(10, "interim").stdout, "continue\n");
    for (const [n, cmd, ...args] of [[6, "final", "--rounds", "2"], [20, "final"], [4, "interim", "--rounds", "2"], [15, "interim"], [5, "interim"]]) {
      const bad = cli(n, cmd, ...args);
      assert.deepEqual([bad.status, bad.stdout], [1, ""], `${cmd} n=${n}`);
      assert.match(bad.stderr, /not the fixed plan/);
    }
    const trial = cli(6, "final", "--rounds", "2", "--relaxed");
    assert.equal(trial.status, 0, trial.stderr);
    assert.match(trial.stdout, /^\*\*RELAXED[^]*判定: 出さない/);
    assert.doesNotMatch(trial.stdout, /adopt/);
    assert.match(cli(4, "interim", "--rounds", "2", "--relaxed").stdout, /^RELAXED /);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
console.log("ok: judge");
