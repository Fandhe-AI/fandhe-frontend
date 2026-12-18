#!/usr/bin/env node
// create の行の複製方法の比較（#4557）。判定規則は docs/reports/perf-baseline-2026-12-create-clone-method.md の「判定規則」が正。
//
//   node bench/create-stage-timing/clone-method.mjs --base f --createel f --direct f --importnode f --shape-same createel,direct,importnode
//
// --shape-same は dom-shape.mjs --diff が same を返した構成の列挙。無い・列挙に無い構成は除外する（fail-closed）。
// 各ファイルは 1 行 = 1 ラン（セッション, ラウンド順）。ラウンド単位の差 d = base − X（正なら X が速い）に両側の符号検定をかける。
import { fileURLToPath } from "node:url";
import { median, range, readJsonl } from "../stage-timing/aggregate.mjs";
import { ALPHA, fmt, layoutMean, opMean, pairDiffs, summarize, MIN_N } from "./aggregate.mjs";

/** 「速い」と見なす中央値の下限（create_op の 1%）と、create 全体・layout の悪化の許容上限（ms）。 */
export const MIN_GAIN_MS = 0.014;
export const MAX_REGRESS_MS = 0.05;
export const CANDIDATES = [
  ["createel", "createElement 組み立て + 走査"],
  ["direct", "createElement 組み立て + 走査省略"],
  ["importnode", "importNode（生きた文書へ直接複製）"],
];
const totalMean = (run) => opMean(run) + layoutMean(run);

/** 1 構成の判定。shapeOk が true（dom-shape の同一を確認済み）でなければ除外。 */
export function judgeOne(base, x, shapeOk = false) {
  const n = Math.min(base.length, x.length);
  if (n < MIN_N) return { verdict: "undecided", reason: `n=${n} < ${MIN_N}（未検証）` };
  if (shapeOk !== true) return { verdict: "excluded", reason: "dom-shape が fandhe-base と同一と確認されていない" };
  const d = summarize(pairDiffs(base, x, opMean));
  const total = summarize(pairDiffs(x, base, totalMean));
  const layout = summarize(pairDiffs(x, base, layoutMean));
  const worse = (s) => s.sig && s.median >= MAX_REGRESS_MS;
  const faster = d.sig && d.median >= MIN_GAIN_MS;
  const guard = !worse(total) && !worse(layout);
  return { verdict: faster && guard ? "faster" : "no", d, total, layout, faster, guard };
}

export function decide(results) {
  const ok = Object.entries(results).filter(([, r]) => r.verdict === "faster");
  if (ok.length > 0) {
    ok.sort((a, b) => b[1].d.median - a[1].d.median);
    return { adopt: ok[0][0], order: ok.map(([k]) => k) };
  }
  const und = Object.values(results).some((r) => r.verdict === "undecided");
  return { adopt: null, undecided: und };
}

const cell = (x) => `${fmt(x.median)} [${fmt(x.range[0])}, ${fmt(x.range[1])}]`;

/** shapeSame は dom-shape が同一の構成名の配列。null・未指定なら全構成を除外する。 */
export function render(runs, shapeSame = null) {
  const L = [];
  const results = {};
  for (const [k] of CANDIDATES) results[k] = judgeOne(runs.base, runs[k], Array.isArray(shapeSame) && shapeSame.includes(k));
  L.push(`n（対の数）= ${Math.min(...Object.values(runs).map((r) => r.length))}`, "");
  L.push("| 構成 | create_op の差 base−X ms 中央値 [範囲] | 正/負 | p | create 全体 X−base | layout X−base | 判定 |", "|---|---|---|---|---|---|---|");
  for (const [k, label] of CANDIDATES) {
    const r = results[k];
    if (!r.d) {
      L.push(`| ${label} | - | - | - | - | - | ${r.verdict}: ${r.reason} |`);
      continue;
    }
    L.push(`| ${label} | ${cell(r.d)} | ${r.d.pos}/${r.d.neg} | ${fmt(r.d.p, 4)} | ${cell(r.total)}（p=${fmt(r.total.p, 4)}） | ${cell(r.layout)}（p=${fmt(r.layout.p, 4)}） | ${r.verdict === "faster" ? "速い" : "速くない（または悪化あり）"} |`);
  }
  const dec = decide(results);
  L.push("", dec.adopt ? `- 候補: ${dec.adopt}（規則を満たす順: ${dec.order.join(", ")}）。安全面の確認（direct は security-auditor）が条件。` : dec.undecided ? "- 判定: 未検証（対の数が足りない構成あり）。替えない。" : "- 判定: 規則を満たす構成なし。cloneNode のまま替えない。");
  return L.join("\n");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    const a = process.argv.slice(2);
    const m = { "--base": "base", "--createel": "createel", "--direct": "direct", "--importnode": "importnode" };
    const runs = {};
    let shape = null;
    for (let i = 0; i < a.length; i += 2) {
      if (a[i] === "--shape-same" && a[i + 1] !== undefined) shape = a[i + 1].split(",").filter((k) => k !== "");
      else if (m[a[i]] && a[i + 1]) runs[m[a[i]]] = readJsonl(a[i + 1]);
      else throw new Error(`unknown or incomplete option ${a[i]}`);
    }
    for (const k of ["base", "createel", "direct", "importnode"]) if (!runs[k]) throw new Error(`--${k} is required`);
    console.log(render(runs, shape));
  } catch (e) {
    console.error(`[clone-method] ${e.message}`);
    process.exitCode = 1;
  }
}
