#!/usr/bin/env node
// create の行の一括生成（rows.patch）の採否判定（#4575）。規則は docs/reports/perf-baseline-2026-12-create-rows-batch.md の「判定規則」が正。
//
//   node bench/create-batch/rows-judge.mjs --main f --main-aa f --batch f [--payload <batch gzip B>:<leptos gzip B>] [--safety ok|fail]
//
// 各ファイルは 1 行 = 1 ラン（セッション, ラウンド順。1 セッション 5 ラウンド）。差 d = main − batch（正なら batch が速い）に両側の符号検定をかける。
import { fileURLToPath } from "node:url";
import { mean, median, range, readJsonl } from "../stage-timing/aggregate.mjs";
import { signTest } from "../clear-stage-timing/aggregate.mjs";

export { signTest };
export const ALPHA = 0.05;
export const MIN_N = 10;
export const ROUNDS_PER_SESSION = 5;
export const THRESH = { createOp: 0.014, create: 0.05, nonregOp: 0.005, nonregTotal: 0.05 };
export const CONFIGS = ["main", "main-aa", "batch"];

/** 1 ランの op の反復平均（ms）。 */
export const opMean = (op) => (run) => mean(run.ops[op].op_ms);
/** 1 ランの op + layout の反復平均（ms）。 */
export const totalMean = (op) => (run) => mean(run.ops[op].op_ms.map((v, i) => v + (run.ops[op].layout_ms?.[i] ?? 0)));
export const fmt = (x, d = 3) => x.toFixed(d);

/** ラウンド単位の差 a − b。長さは短い方に合わせる。 */
export function pairDiffs(a, b, pick) {
  const n = Math.min(a.length, b.length);
  const d = [];
  for (let k = 0; k < n; k += 1) d.push(pick(a[k]) - pick(b[k]));
  return d;
}

export function summarize(d) {
  const st = signTest(d);
  return { median: d.length ? median(d) : 0, range: d.length ? range(d) : [0, 0], ...st, n: d.length, sig: st.p < ALPHA };
}

/** d を 5 ラウンドずつのセッションに分けた各中央値。 */
export function sessionMedians(d) {
  const out = [];
  for (let i = 0; i < d.length; i += ROUNDS_PER_SESSION) out.push(median(d.slice(i, i + ROUNDS_PER_SESSION)));
  return out;
}

const gain = (s, min) => s.sig && s.median >= min;
const material = (s, min) => s.sig && Math.abs(s.median) >= min;

/**
 * 採否を決める（規則 0〜5）。runs は構成名 → ランの配列。
 * ext = { payload: {batch, leptos} | null, safety: "ok" | "fail" | null }
 * decision: adopt | reject | undecided。
 */
export function decide(runs, ext = {}) {
  const n = Math.min(...CONFIGS.map((c) => runs[c].length));
  const d = (pick, a = "main", b = "batch") => pairDiffs(runs[a], runs[b], pick);
  const op = summarize(d(opMean("create")));
  const total = summarize(d(totalMean("create")));
  const perSession = sessionMedians(d(totalMean("create")));
  const aaOp = summarize(d(opMean("create"), "main-aa", "main"));
  const aaTotal = summarize(d(totalMean("create"), "main-aa", "main"));
  const slower = (name) => {
    const o = summarize(d(opMean(name), "batch", "main"));
    const t = summarize(d(totalMean(name), "batch", "main"));
    return { name, o, t, bad: gain(o, THRESH.nonregOp) || gain(t, THRESH.nonregTotal) };
  };
  const nonreg = [slower("update"), slower("clear")];
  const payload = ext.payload ?? null;
  const out = { n, op, total, perSession, aaOp, aaTotal, nonreg, payload, safety: ext.safety ?? null, fails: [] };
  if (n < MIN_N) return { ...out, decision: "undecided", reason: `n=${n} < ${MIN_N}（未検証）` };
  if (material(aaOp, THRESH.createOp) || material(aaTotal, THRESH.create)) {
    return { ...out, decision: "undecided", reason: "A/A（main-aa − main）が有意かつ閾値以上で、環境が静かでない（未検証）" };
  }
  if (!payload || !ext.safety) return { ...out, decision: "undecided", reason: "payload または安全面の入力が無い（未検証）" };
  if (!gain(op, THRESH.createOp)) out.fails.push("規則 1（create_op）");
  if (!gain(total, THRESH.create) || !perSession.every((m) => m > 0)) out.fails.push("規則 2（create の op + layout）");
  for (const r of nonreg) if (r.bad) out.fails.push(`規則 3（${r.name} の悪化）`);
  if (!(payload.batch < payload.leptos)) out.fails.push("規則 4（payload）");
  if (ext.safety !== "ok") out.fails.push("規則 5（安全面）");
  return out.fails.length === 0
    ? { ...out, decision: "adopt", reason: "規則 1〜5 をすべて満たす" }
    : { ...out, decision: "reject", reason: `${out.fails.join("、")} を満たさない` };
}

const cell = (s) => `${fmt(s.median)} [${fmt(s.range[0])}, ${fmt(s.range[1])}]`;

export function render(runs, ext = {}) {
  const r = decide(runs, ext);
  const L = [`n（ラウンドの対）= ${r.n}`, ""];
  L.push("| 比較（差 d = main − batch、正なら batch が速い） | 中央値 [範囲] ms | 正/負 | p | 閾値 |", "|---|---|---|---|---|");
  const rows = [
    ["create_op", r.op, THRESH.createOp],
    ["create（op + layout）", r.total, THRESH.create],
    ["A/A create_op（main-aa − main）", r.aaOp, THRESH.createOp],
    ["A/A create（main-aa − main）", r.aaTotal, THRESH.create],
  ];
  for (const [label, s, t] of rows) L.push(`| ${label} | ${cell(s)} | ${s.pos}/${s.neg} | ${fmt(s.p, 4)} | ${t} |`);
  L.push("", `- create のセッションごとの中央値: ${r.perSession.map((m) => fmt(m)).join(", ")}`);
  L.push("", "| 非退行（batch − main、正なら batch が遅い） | op 中央値 [範囲] ms | op p | total 中央値 [範囲] ms | total p | 判定 |", "|---|---|---|---|---|---|");
  for (const x of r.nonreg) L.push(`| ${x.name} | ${cell(x.o)} | ${fmt(x.o.p, 4)} | ${cell(x.t)} | ${fmt(x.t.p, 4)} | ${x.bad ? "悪化" : "-"} |`);
  L.push("", `- payload（gzip B、batch / leptos）: ${r.payload ? `${r.payload.batch} / ${r.payload.leptos}` : "未入力"}`);
  L.push(`- 安全面: ${r.safety ?? "未入力"}`);
  L.push(`- 判定: ${r.decision}（${r.reason}）`);
  return L.join("\n");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    const a = process.argv.slice(2);
    const runs = {};
    const ext = {};
    for (let i = 0; i < a.length; i += 2) {
      const name = a[i].replace(/^--/, "");
      if (!a[i + 1]) throw new Error(`incomplete option ${a[i]}`);
      if (name === "payload") {
        const [b, l] = a[i + 1].split(":").map(Number);
        if (!Number.isFinite(b) || !Number.isFinite(l)) throw new Error("--payload needs <batch>:<leptos>");
        ext.payload = { batch: b, leptos: l };
      } else if (name === "safety") {
        if (!["ok", "fail"].includes(a[i + 1])) throw new Error("--safety needs ok|fail");
        ext.safety = a[i + 1];
      } else if (CONFIGS.includes(name)) runs[name] = readJsonl(a[i + 1]);
      else throw new Error(`unknown option ${a[i]}`);
    }
    for (const c of CONFIGS) if (!runs[c]) throw new Error(`--${c} is required`);
    console.log(render(runs, ext));
  } catch (e) {
    console.error(`[rows-judge] ${e.message}`);
    process.exitCode = 1;
  }
}
