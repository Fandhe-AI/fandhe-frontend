#!/usr/bin/env node
// 打ち切りの境・回数の模擬計算（#4594、§70.5）。過去の差のばらつきを、真の差だけずらして引き直し、判定がどう出るかを数える。計測はしない。
//
//   node bench/create-reduce/power.mjs [--assets-4593 <dir>]    <dir> は docs/reports/assets/batch-dist-effect-4593 の場所
//
// - 資料ごとに中央値を 0 に揃え、セッションを引いてから、その中の対を引く。対の数が少ないので、正規分布の揺らし（Silverman の幅）で滑らかにする
// - op と合計は同じ対から引く。乱数の種は固定なので、何度走らせても同じ表が出る
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { mean, median, readJsonl } from "../stage-timing/aggregate.mjs";
import { THRESH, fmt, opMean, pairDiffs, signTest, summarize, totalMean } from "../create-batch/rows-judge.mjs";
import { ALPHA, PLAN, STOP, VANILLA_CLEAR, VANILLA_SKIP } from "./config.mjs";
import { lowerBound, upperBound } from "./judge.mjs";

const assets = fileURLToPath(new URL("../../docs/reports/assets/", import.meta.url));
const at = process.argv.indexOf("--assets-4593");
const D4593 = at > 0 ? process.argv[at + 1] : `${assets}batch-dist-effect-4593`;
const D4591 = `${assets}create-stage-batch-4591/agg`;
const SETS = {
  "§61 A/A": [`${assets}create-revert-check-4574`, "main-aa", "main"],
  "§63 A/A": [`${assets}create-rows-batch-4575`, "main-aa", "main"],
  "§65 A/A": [`${assets}create-rows-split-4582`, "main-aa", "main"],
  "§67 base − vanilla": [D4591, "fandhe-base-plain", "vanilla-base-plain"],
  "§69 A/A": [`${D4593}/agg`, "batch-aa", "batch"],
  "§69 rowwise − batch": [`${D4593}/agg`, "rowwise", "batch"],
};
const PER_SESSION = 5;
const BOUND_TRIALS = 40000;
const TRIALS = 10000;
/** 打ち切りの境の候補と、誤って打ち切ってよい割合。 */
const GRID = { op: range(-0.004, 0.008, 0.001), total: range(-0.04, 0.02, 0.005) };
const MAX_WRONG_STOP = 0.05;
/** 1 ラウンド（4 構成）の秒数と、セッション以外の分（§70.6）。 */
const ROUND_S = 127;
const FIXED_MIN = 18;
const GAP_MIN = 20;

function range(from, to, step) {
  return Array.from({ length: Math.round((to - from) / step) + 1 }, (_, i) => Number((from + i * step).toFixed(4)));
}
let seed = 4594;
/** mulberry32。 */
function random() {
  seed = (seed + 0x6d2b79f5) | 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32;
}
const gauss = () => Math.sqrt(-2 * Math.log(1 - random())) * Math.cos(2 * Math.PI * random());
const one = (a) => a[Math.floor(random() * a.length)];
const sd = (d) => Math.sqrt(d.reduce((s, x) => s + (x - mean(d)) ** 2, 0) / (d.length - 1));
const pct = (x) => `${(x * 100).toFixed(x < 0.0995 ? 1 : 0)}%`;
const row = (...cells) => console.log(`| ${cells.join(" | ")} |`);
const head = (...cells) => { row(...cells); console.log(`|${"---|".repeat(cells.length)}`); };

/** 1 つの資料の、1 つの操作の差。draw(セッション数, ラウンド数) は [op, 合計] の対をセッションごとに返す。 */
function pool([dir, a, b], op, prefix = "") {
  const [x, y] = [a, b].map((n) => readJsonl(join(dir, `${prefix}${n}.jsonl`)));
  const ops = pairDiffs(x, y, opMean(op));
  const totals = pairDiffs(x, y, totalMean(op));
  const [mo, mt] = [median(ops), median(totals)];
  const pairs = ops.map((v, i) => [v - mo, totals[i] - mt]);
  const sessions = [];
  for (let i = 0; i < pairs.length; i += PER_SESSION) sessions.push(pairs.slice(i, i + PER_SESSION));
  const c = 1.06 * pairs.length ** -0.2;
  const [ho, hl] = [c * sd(pairs.map((p) => p[0])), c * sd(pairs.map((p) => p[1] - p[0]))];
  const draw = (s, r) => Array.from({ length: s }, () => {
    const src = one(sessions);
    return Array.from({ length: r }, () => {
      const [o, t] = one(src);
      const [a1, b1] = [ho * gauss(), hl * gauss()];
      return [o + a1, t + a1 + b1];
    });
  });
  return { ops: summarize(ops), totals: summarize(totals), sdOp: sd(ops), sdTotal: sd(totals), draw };
}
const rate = (n, test) => {
  let hit = 0;
  for (let i = 0; i < n; i += 1) if (test()) hit += 1;
  return hit / n;
};
const col = (d, i, shift) => d.flat().map((p) => p[i] + shift);
const moved = (d, min) => signTest(d).p < ALPHA && Math.abs(median(d)) >= min;

const create = Object.entries(SETS).map(([name, set]) => [name, pool(set, "create")]);
console.log("使った資料（create の差、ms。n は各 15）\n");
head("資料", "create_op 中央値", "標準偏差", "合計 中央値", "標準偏差");
for (const [name, p] of create) row(name, fmt(p.ops.median, 4), fmt(p.sdOp, 4), fmt(p.totals.median, 4), fmt(p.sdTotal, 4));

/** 資料ごとに、最初の interim セッションの中央値を引く。 */
const interimMedians = (rounds) => create.map(([, p]) => Array.from({ length: BOUND_TRIALS }, () => {
  const d = p.draw(PLAN.interim, rounds);
  return [median(col(d, 0, 0)), median(col(d, 1, 0))];
}));
/** 真の短縮が基準の f 倍のとき、境 b で打ち切る割合（資料ごと）。 */
const stops = (meds, b, f) => meds.map((m) => m.filter(([o, t]) => o + THRESH.createOp * f < b.op || t + THRESH.create * f < b.total).length / m.length);
/** 誤って打ち切る割合がどの資料でも上限以下の境のうち、効果 0 と半分を最もよく打ち切るもの。 */
function bestBound(meds) {
  let best = null;
  for (const op of GRID.op) for (const total of GRID.total) {
    const b = { op, total };
    if (Math.max(...stops(meds, b, 1)) > MAX_WRONG_STOP) continue;
    const score = mean(stops(meds, b, 0)) + mean(stops(meds, b, 0.5));
    if (!best || score > best.score) best = { ...b, score };
  }
  return best;
}
/** 規則 1・2 と打ち切りを通って採用になる割合。create_op と合計の真の短縮は、どちらも基準の f 倍。 */
const detect = (p, s, r, b, f) => rate(TRIALS, () => {
  const d = p.draw(s, r);
  const two = d.slice(0, PLAN.interim);
  const [so, st] = [THRESH.createOp * f, THRESH.create * f];
  if (median(col(two, 0, so)) < b.op || median(col(two, 1, st)) < b.total) return false;
  const [o, t] = [col(d, 0, so), col(d, 1, st)];
  return signTest(o).p < ALPHA && median(o) >= THRESH.createOp && signTest(t).p < ALPHA && median(t) >= THRESH.create && d.every((x) => median(x.map((v) => v[1] + st)) > 0);
});

console.log("\n計画の比較（検出率は、資料 6 組の最悪 / 平均。時間は静かなときの最短、分）\n");
head("ラウンド", "最大のセッション", "n", "打ち切る境 op / 合計", "基準ちょうど", "1.5 倍", "2 倍", "3 倍", "打ち切り", "最大まで");
let meds = null;
for (const r of [3, 4, 5, 6]) {
  const m = interimMedians(r);
  const b = bestBound(m);
  if (r === PLAN.rounds) {
    meds = m;
    if (b.op !== STOP.op || b.total !== STOP.total) throw new Error(`STOP in config.mjs differs from the best bound: ${JSON.stringify(b)}`);
  }
  for (const s of [3, 4, 5]) {
    const d = [1, 1.5, 2, 3].map((f) => create.map(([, p]) => detect(p, s, r, b, f)));
    const time = (k) => Math.round(FIXED_MIN + (k * r * ROUND_S) / 60 + (k - 1) * GAP_MIN);
    row(r, s, r * s, `${fmt(b.op)} / ${fmt(b.total)}`, ...d.map((v) => `${pct(Math.min(...v))} / ${pct(mean(v))}`), time(PLAN.interim), time(s));
  }
}

console.log(`\n打ち切る割合（${PLAN.interim} セッション × ${PLAN.rounds} ラウンド、境は create_op ${STOP.op} ms・合計 ${STOP.total} ms）\n`);
head("真の短縮（create_op / 合計）", ...create.map(([n]) => n));
for (const f of [0, 0.5, 1, 1.5, 2]) row(`${fmt(THRESH.createOp * f)} / ${fmt(THRESH.create * f)} ms`, ...stops(meds, STOP, f).map(pct));

console.log("\nA/A が動いたことになる割合（真の差 0）\n");
head("時点", ...create.map(([n]) => n));
for (const [label, s] of [["中間", PLAN.interim], ["最後", PLAN.sessions]]) row(label, ...create.map(([, p]) => pct(rate(TRIALS, () => { const d = p.draw(s, PLAN.rounds); return moved(col(d, 0, 0), THRESH.createOp) || moved(col(d, 1, 0), THRESH.create); }))));

console.log("\n#4595 に進むか（打ち切りにならないとき。資料 6 組の最小〜最大）\n");
head("all が vanilla より遅い量", "中間で「省ける」", "最後に「省ける」", "#4595 で測る");
const slow = (d, gap) => signTest(col(d, 1, gap)).p < ALPHA && d.every((x) => median(x.map((v) => v[1] + gap)) > 0);
for (const gap of [0, 0.05, 0.1, 0.15, 0.2, 0.3]) {
  const c = create.map(([, p]) => {
    const n = { mid: 0, end: 0, go: 0 };
    for (let i = 0; i < TRIALS; i += 1) {
      const d = p.draw(PLAN.sessions, PLAN.rounds);
      const two = d.slice(0, PLAN.interim);
      n[slow(two, gap) && lowerBound(col(two, 1, gap)) > VANILLA_CLEAR ? "mid" : slow(d, gap) && lowerBound(col(d, 1, gap)) > VANILLA_SKIP ? "end" : "go"] += 1;
    }
    return n;
  });
  const span = (k) => { const v = c.map((x) => x[k] / TRIALS); return `${pct(Math.min(...v))}〜${pct(Math.max(...v))}`; };
  row(`${fmt(gap, 2)} ms`, span("mid"), span("end"), span("go"));
}

console.log(`\n非退行（n=${PLAN.sessions * PLAN.rounds}。A/A が動いた場合は含まない。資料の最小〜最大）\n`);
head("指標", "真の悪化", "悪化と判定", "上端が閾値以上（参考）");
const AA = Object.entries(SETS).filter(([n]) => n.endsWith("A/A")).map(([, set]) => set);
const groups = [["update の op", "update", 0], ["clear の op", "clear", 0], ["update の合計", "update", 1], ["clear の合計", "clear", 1], ["引き継いだ行の update の op", "update", 0, "h-"], ["引き継いだ行の update の合計", "update", 1, "h-"]];
for (const [label, op, i, prefix = ""] of groups) {
  const min = i === 0 ? THRESH.nonregOp : THRESH.nonregTotal;
  const pools = (prefix ? [SETS["§69 A/A"]] : AA).map((set) => pool(set, op, prefix));
  for (const f of [0, 1, 2]) {
    const c = pools.map((p) => {
      let [worse, open] = [0, 0];
      for (let k = 0; k < TRIALS; k += 1) {
        const d = col(p.draw(PLAN.sessions, PLAN.rounds), i, min * f);
        if (signTest(d).p < ALPHA && median(d) >= min) worse += 1;
        else if (upperBound(d) >= min) open += 1;
      }
      return [worse / TRIALS, open / TRIALS];
    });
    const span = (k) => { const v = c.map((x) => x[k]); return v.length === 1 ? pct(v[0]) : `${pct(Math.min(...v))}〜${pct(Math.max(...v))}`; };
    row(label, `${fmt(min * f)} ms`, span(0), span(1));
  }
}
