#!/usr/bin/env node
// rows-split.patch の採否判定（#4582）。規則は docs/reports/perf-baseline-2026-12-create-rows-split.md の「判定規則」が正。
//
//   node bench/create-batch/rows-split-judge.mjs --main f --main-aa f --split f --inert f [--payload <split gzip B>:<leptos gzip B>] [--safety ok|fail]
//
// 採否は rows-judge.mjs の decide をそのまま使い、対象を split に読み替える。inert は原因の切り分けの参考表だけに使い、採否には渡さない。
import { fileURLToPath } from "node:url";
import { mean, readJsonl } from "../stage-timing/aggregate.mjs";
import { THRESH, decide as decideBatch, fmt, opMean, pairDiffs, render as renderBatch, summarize, totalMean } from "./rows-judge.mjs";

export const CONFIGS = ["main", "main-aa", "split", "inert"];
const asBatch = (runs) => ({ main: runs.main, "main-aa": runs["main-aa"], batch: runs.split });

export const decide = (runs, ext = {}) => decideBatch(asBatch(runs), ext);

/** 差 a − b が規則 3 と同じ基準（有意かつ閾値以上）で遅ければ真。 */
const slower = (o, t) => (o.sig && o.median >= THRESH.nonregOp) || (t.sig && t.median >= THRESH.nonregTotal);

/** 1 ランの create の layout の反復平均（ms）。 */
const layoutMean = (run) => mean(run.ops.create.layout_ms);

/** create の layout だけの差 a − b の参考値。正なら b が速い。採否に使わない。 */
export const layoutReference = (runs) =>
  [["main", "split"], ["main", "inert"], ["inert", "split"]].map(([a, b]) => ({ pair: `${a} − ${b}`, s: summarize(pairDiffs(runs[a], runs[b], layoutMean)) }));

/** op ごとの参考値。正なら左の構成が遅い。最後の main-aa − main は A/A で、update の読み方には使わない。 */
export function reference(runs) {
  const pairs = [["split", "main"], ["inert", "main"], ["split", "inert"], ["main-aa", "main"]];
  return ["create", "update", "clear"].map((op) => ({
    op,
    cells: pairs.map(([a, b]) => {
      const o = summarize(pairDiffs(runs[a], runs[b], opMean(op)));
      const t = summarize(pairDiffs(runs[a], runs[b], totalMean(op)));
      return { pair: `${a} − ${b}`, o, t, slower: slower(o, t) };
    }),
  }));
}

/** update の差の読み方（報告の「原因の切り分け」の表と同じ）。 */
export function readUpdate(ref) {
  const [split, inert, between] = ref.find((r) => r.op === "update").cells.map((c) => c.slower);
  if (!split && !inert) return "split・inert とも悪化なし";
  if (split && inert) return between ? "コードの追加の影響に、一括で作った行の状態の影響が重なる" : "コードの追加（配置・インライン化）の影響";
  if (split) return between ? "一括で作った行の状態の影響" : "切り分け不能（split と inert の差が基準未満）";
  return "inert だけが悪化（切り分け不能）";
}

export function render(runs, ext = {}) {
  const L = [renderBatch(asBatch(runs), ext).replaceAll("batch", "split"), ""];
  L.push("参考（採否に使わない。正なら左の構成が遅い）", "", "| op | 比較 | op 中央値 [範囲] ms | op p | total 中央値 [範囲] ms | total p | 基準以上に遅い |", "|---|---|---|---|---|---|---|");
  const cell = (s) => `${fmt(s.median)} [${fmt(s.range[0])}, ${fmt(s.range[1])}]`;
  const ref = reference(runs);
  for (const r of ref) {
    for (const c of r.cells) L.push(`| ${r.op} | ${c.pair} | ${cell(c.o)} | ${fmt(c.o.p, 4)} | ${cell(c.t)} | ${fmt(c.t.p, 4)} | ${c.slower ? "はい" : "-"} |`);
  }
  L.push("", `- update の差の読み方: ${readUpdate(ref)}`);
  L.push("", "参考: create の layout（`layout_ms`）だけの差（採否に使わない。正なら右の構成が速い）", "", "| 比較 | 中央値 [範囲] ms | 正/負 | p |", "|---|---|---|---|");
  for (const { pair, s } of layoutReference(runs)) L.push(`| ${pair} | ${cell(s)} | ${s.pos}/${s.neg} | ${fmt(s.p, 4)} |`);
  return L.join("\n");
}

function parse(argv) {
  const runs = {};
  const ext = {};
  for (let i = 0; i < argv.length; i += 2) {
    const name = argv[i].replace(/^--/, "");
    const value = argv[i + 1];
    if (!value) throw new Error(`incomplete option ${argv[i]}`);
    if (name === "payload") {
      const [batch, leptos] = value.split(":").map(Number);
      if (!(batch > 0) || !(leptos > 0)) throw new Error("--payload needs <split>:<leptos>");
      ext.payload = { batch, leptos };
    } else if (name === "safety") {
      if (!["ok", "fail"].includes(value)) throw new Error("--safety needs ok|fail");
      ext.safety = value;
    } else if (CONFIGS.includes(name)) runs[name] = readJsonl(value);
    else throw new Error(`unknown option ${argv[i]}`);
  }
  for (const c of CONFIGS) if (!runs[c]) throw new Error(`--${c} is required`);
  return [runs, ext];
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    console.log(render(...parse(process.argv.slice(2))));
  } catch (e) {
    console.error(`[rows-split-judge] ${e.message}`);
    process.exitCode = 1;
  }
}
