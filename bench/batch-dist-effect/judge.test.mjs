// judge.mjs の純関数テスト（素の node 実行）。合成データで規則 0〜6 の分岐を固定する。
import assert from "node:assert/strict";
import { CONFIGS, dataProblem, decide, parse, render, status } from "./judge.mjs";

const N = 15;
const wiggle = (i) => ((i * 7) % 5 - 2) * 0.0002; // 対ごとに符号が混ざる小さな揺れ
const series = (v, layout) => ({ op_ms: Array.from({ length: 300 }, () => v), layout_ms: Array.from({ length: 300 }, () => layout) });

/** 構成ごとの n ラン。over[構成] で create・update・clear（mount の run）または update（h-）の加算 ms を与える。 */
function build({ over = {}, n = N } = {}) {
  const runs = {};
  for (const c of CONFIGS) {
    runs[c] = [];
    const o = over[c] ?? {};
    for (let i = 0; i < n; i += 1) {
      const j = wiggle(i + (c === "batch-aa" ? 1 : c === "rowwise" ? 2 : 0));
      if (c.startsWith("h-")) runs[c].push({ ops: { update: series(0.1 + j + (o.update ?? 0), 1.8) } });
      else {
        runs[c].push({
          ops: {
            create: series(1 + j + (o.create ?? 0), 5),
            update: series(0.1 + j + (o.update ?? 0), 1.8),
            clear: series(0.5 + j + (o.clear ?? 0), 0.03),
          },
        });
      }
    }
  }
  return runs;
}
const ext = { payload: { batch: 100, rowwise: 100 }, safety: "ok" };

// batch-aa は batch の成果物の複製なので、batch に本物の差があれば batch-aa にも同じ差が出る。
const both = (cfg, v) => ({ [cfg]: v, [`${cfg}-aa`]: v });

// 効果あり・非退行: rowwise の create が 0.4 ms 遅い。
const effect = { rowwise: { create: 0.4 } };
const ok = decide(build({ over: effect }), ext);
assert.equal(ok.decision, "confirmed", ok.reason);
assert.ok(ok.retention.op > 0.9 && ok.retention.op < 1.1);
assert.match(render(build({ over: effect }), ext), /判定: confirmed/);

// 効果なし
assert.equal(decide(build(), ext).decision, "absent");

// create_op は出るが total は閾値未満（op の外へ移っただけの可能性）
const small = decide(build({ over: { rowwise: { create: 0.03 } } }), ext);
assert.equal(small.decision, "op-only", small.reason);

// update が batch で遅い（rowwise − batch が負 = batch − rowwise が正）
const reg = decide(build({ over: { ...effect, ...both("batch", { update: 0.01 }) } }), ext);
assert.equal(reg.decision, "regression", "batch と batch-aa が同じ分遅い（A/A は 0）なら退行");
assert.match(reg.reason, /update/);
// A/A が update で有意かつ 0.005 ms 以上ずれる → 非退行を判定できない
const noisy = decide(build({ over: { ...effect, "batch-aa": { update: 0.01 } } }), ext);
assert.equal(noisy.decision, "undecided", noisy.reason);
assert.match(noisy.reason, /A\/A/);

// 引き継いだ行の update が遅い → 退行。速い向きは退行ではなく注記
assert.equal(decide(build({ over: { ...effect, ...both("h-batch", { update: 0.02 }) } }), ext).decision, "regression");
const fast = decide(build({ over: { ...effect, ...both("h-batch", { update: -0.02 }) } }), ext);
assert.equal(fast.decision, "confirmed");
assert.equal(fast.notes.length, 1);
assert.match(fast.notes[0], /速い向き/);

// clear が遅い（op のしきい値 0.005 ms を超える）
assert.equal(decide(build({ over: { ...effect, ...both("batch", { clear: 0.02 }) } }), ext).decision, "regression");

// create の A/A が有意かつ閾値以上 → 判定なし
assert.equal(decide(build({ over: { ...effect, "batch-aa": { create: 0.03 } } }), ext).decision, "undecided");

// n 不足・入力不足・安全面
assert.equal(decide(build({ over: effect, n: 9 }), ext).decision, "undecided");
assert.equal(decide(build({ over: effect }), { safety: "ok" }).decision, "undecided");
assert.equal(decide(build({ over: effect }), { payload: ext.payload }).decision, "undecided");
assert.equal(decide(build({ over: effect }), { ...ext, safety: "fail" }).decision, "unsafe");

// セッションごとの中央値に負がある → op-only（規則 2）
const mixed = build({ over: effect });
for (let i = 0; i < 5; i += 1) mixed.rowwise[i].ops.create.op_ms = mixed.rowwise[i].ops.create.op_ms.map(() => 0.9); // 1 つ目のセッションで rowwise が速い
assert.notEqual(decide(mixed, ext).decision, "confirmed");

// status の境界
const s = (median, p) => ({ median, sig: p < 0.05, p });
assert.equal(status(s(0.005, 0.01), s(0, 1)), "slower");
assert.equal(status(s(0.0049, 0.01), s(0, 1)), "same");
assert.equal(status(s(0.01, 0.2), s(0.06, 0.2)), "same", "有意でなければ差と読まない");
assert.equal(status(s(0, 1), s(0.05, 0.01)), "slower");
assert.equal(status(s(-0.005, 0.01), s(0, 1)), "faster");
assert.equal(status(s(0.01, 0.01), s(-0.06, 0.01)), "slower", "slower が優先");

// parse: すべての入力が要る
// 集計の前の検査: 保存済みの形は通し、欠け・取り違え・無効・Chrome の版違いは止める。
const valid = () => {
  const runs = build({ over: effect });
  for (const c of CONFIGS) {
    const hyd = c.startsWith("h-");
    for (const run of runs[c]) Object.assign(run, { mode: "plain", reps: 300, rows_ok: true, escape_ok: true, version: `0+bde-${hyd ? c.slice(2) : c}`, notes: "chrome 155.0.1.2" }, hyd && { profile: "hydrated", adopted: { main: true, side: true }, adopted_after: { main: true, side: true } });
  }
  return runs;
};
const problem = (change) => { const runs = valid(); change(runs); return dataProblem(runs); };
assert.equal(problem(() => {}), null);
assert.match(problem((r) => r.rowwise.pop()), /rowwise has 14 runs, not 15/);
assert.match(problem((r) => CONFIGS.forEach((c) => r[c].pop())), /14 runs is not a multiple of 5/);
assert.match(problem((r) => CONFIGS.forEach((c) => r[c].push(...r[c].slice(0, 5)))), /20 runs is more than 3 sessions/);
assert.match(problem((r) => { r.batch = r["batch-aa"]; }), /batch run 1: version/);
assert.match(problem((r) => { r["h-rowwise"][3].rows_ok = false; }), /h-rowwise run 4: rows_ok/);
assert.match(problem((r) => { r["h-batch"][2].notes = "chrome 156.0.0.1"; }), /h-batch run 3: chrome 156/);
assert.match(problem((r) => { delete r.batch[0].notes; }), /chrome unknown/);

assert.throws(() => parse(["--batch", "x"]), /ENOENT|required|no such/i);
assert.throws(() => parse(["--payload", "1:0"]), /payload/);
assert.throws(() => parse(["--safety", "maybe"]), /safety/);
assert.throws(() => parse(["--nope", "x"]), /unknown option/);
console.log("judge.test.mjs ok");
