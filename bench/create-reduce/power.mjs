#!/usr/bin/env node
// 検出できる差の見積もり（#4594、§70.5）。過去の A/A（同じバイト列どうし）の差のばらつきを、真の差だけずらして引き直し、判定がどう出るかを数える。
//
//   node bench/create-reduce/power.mjs
//
// 乱数の種は固定なので、何度走らせても同じ表が出る。計測はしない。
import { fileURLToPath } from "node:url";
import { median, readJsonl } from "../stage-timing/aggregate.mjs";
import { THRESH, fmt, opMean, pairDiffs, signTest, summarize, totalMean } from "../create-batch/rows-judge.mjs";
import { ALPHA, CANDIDATES, SCREEN_THRESH } from "./config.mjs";
import { upperBound } from "./judge.mjs";

const assets = fileURLToPath(new URL("../../docs/reports/assets/", import.meta.url));
const SETS = { "§61": "create-revert-check-4574", "§63": "create-rows-batch-4575", "§65": "create-rows-split-4582" };
const TRIALS = 10000;
let seed = 4594;
const random = () => (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 2 ** 32;

const raw = Object.fromEntries(Object.entries(SETS).map(([k, dir]) => [k, ["main-aa", "main"].map((c) => readJsonl(`${assets}${dir}/${c}.jsonl`))]));
const diffs = (pick) => Object.entries(raw).map(([k, [aa, main]]) => [k, pairDiffs(aa, main, pick)]);
/** 節ごとに中央値を 0 に揃えた差。 */
const centred = (pick) => diffs(pick).map(([, d]) => d.map((x) => x - median(d)));
/** 1 つの節を選び、その中から n 対を引き直して shift を足す。 */
function draw(pool, n, shift) {
  const src = pool[Math.floor(random() * pool.length)];
  return Array.from({ length: n }, () => src[Math.floor(random() * src.length)] + shift);
}
const share = (n, test) => {
  let hit = 0;
  for (let i = 0; i < n; i += 1) if (test()) hit += 1;
  return `${Math.round((hit / n) * 100)}%`;
};

console.log("過去の A/A の差 create_op（ms）\n\n| 節 | 中央値 [範囲] | 標準偏差 | p |\n|---|---|---|---|");
for (const [k, d] of diffs(opMean("create"))) {
  const s = summarize(d);
  const m = d.reduce((a, b) => a + b, 0) / d.length;
  const sd = Math.sqrt(d.reduce((a, b) => a + (b - m) ** 2, 0) / (d.length - 1));
  console.log(`| ${k} | ${fmt(s.median, 4)} [${fmt(s.range[0])}, ${fmt(s.range[1])}] | ${fmt(sd, 4)} | ${fmt(s.p, 4)} |`);
}

const shifts = [0, 0.005, 0.01, 0.0125, 0.015, 0.02, 0.025, 0.03];
console.log(`\n段階 1 で「速い」と判定する割合（補正が最も厳しい場合 p < 0.05/${CANDIDATES.length}）\n\n| n | ${shifts.map((s) => `${s} ms`).join(" | ")} |\n|---|${shifts.map(() => "---|").join("")}`);
const op = centred(opMean("create"));
for (const n of [10, 15, 18, 30, 45]) {
  console.log(`| ${n} | ${shifts.map((s) => share(TRIALS, () => { const d = draw(op, n, s); return signTest(d).p < ALPHA / CANDIDATES.length && median(d) >= SCREEN_THRESH.op; })).join(" | ")} |`);
}

console.log("\n段階 2 の短縮を合格と判定する割合（n=15）\n\n| 指標 | 真の差 | 割合 |\n|---|---|---|");
for (const [label, pick, min] of [["create_op", opMean("create"), THRESH.createOp], ["create 合計", totalMean("create"), THRESH.create]]) {
  const pool = centred(pick);
  for (const f of [1, 1.2, 1.5, 2]) console.log(`| ${label} | ${fmt(min * f)} ms | ${share(TRIALS, () => { const d = draw(pool, 15, min * f); return signTest(d).p < ALPHA && median(d) >= min; })} |`);
}

console.log("\n段階 2 の非退行（n=15。A/A が動いた場合は含まない）\n\n| 指標 | 真の悪化 | 悪化と判定 | 悪化と判定しない | うち、上端が閾値以上（参考） |\n|---|---|---|---|---|");
for (const [label, pick, min] of [["update の op", opMean("update"), THRESH.nonregOp], ["clear の op", opMean("clear"), THRESH.nonregOp], ["update の合計", totalMean("update"), THRESH.nonregTotal], ["clear の合計", totalMean("clear"), THRESH.nonregTotal]]) {
  const pool = centred(pick);
  for (const f of [0, 0.4, 1, 2]) {
    const c = { ok: 0, open: 0, slower: 0 };
    for (let i = 0; i < TRIALS; i += 1) {
      const d = draw(pool, 15, min * f);
      c[signTest(d).p < ALPHA && median(d) >= min ? "slower" : upperBound(d) >= min ? "open" : "ok"] += 1;
    }
    const pc = (x) => `${Math.round((x / TRIALS) * 100)}%`;
    console.log(`| ${label} | ${fmt(min * f)} ms | ${pc(c.slower)} | ${pc(c.ok + c.open)} | ${pc(c.open)} |`);
  }
}
