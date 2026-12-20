#!/usr/bin/env node
// 行の一括生成（ADR-4）の効果を配布物に近い wasm で確かめる判定（#4593）。規則は
// docs/reports/perf-baseline-2026-12-batch-dist-effect.md の「判定規則」が正。
//
//   node bench/batch-dist-effect/judge.mjs --batch f --batch-aa f --rowwise f --h-batch f --h-batch-aa f --h-rowwise f \
//     [--payload <batch gzip B>:<rowwise gzip B>] [--safety ok|fail]
//
// 各ファイルは 1 行 = 1 ラン（セッション, ラウンド順。1 セッション 5 ラウンド）。差は同じラウンドの対で取り、両側の正確な符号検定をかける。
// rows-judge.mjs（§63・§65）の道具（符号検定・しきい値・集計）だけを借り、構成名と A/A の取り方はここで決める。
import { fileURLToPath } from "node:url";
import { runsProblem } from "../run-data.mjs";
import { readJsonl } from "../stage-timing/aggregate.mjs";
import { invalidReason } from "./validate-run.mjs";
import { MIN_N, THRESH, fmt, opMean, pairDiffs, sessionMedians, summarize, totalMean } from "../create-batch/rows-judge.mjs";

export const CONFIGS = ["batch", "batch-aa", "rowwise", "h-batch", "h-batch-aa", "h-rowwise"];
/** §65.6 の同じ指標の値（bench/csr/fandhe 相当のアプリ、main − split）。効果の保持率を出すためだけに使い、判定には使わない。 */
export const REFERENCE_65 = { createOp: 0.416, create: 0.438 };

const gain = (s, min) => s.sig && s.median >= min;
const material = (s, min) => s.sig && Math.abs(s.median) >= min;

/**
 * 差（正なら左が遅い）の読み。しきい値は規則 3 と同じ（op 0.005 ms、total 0.05 ms。有意かつ以上）。
 * slower が優先。slower: 遅い向きの差、faster: 速い向きの差、same: どちらでもない。
 */
export function status(o, t) {
  if (gain(o, THRESH.nonregOp) || gain(t, THRESH.nonregTotal)) return "slower";
  if ((o.sig && o.median <= -THRESH.nonregOp) || (t.sig && t.median <= -THRESH.nonregTotal)) return "faster";
  return "same";
}

/** op の非退行の 1 行。a は A/A（batch-aa − batch）の読み。 */
function nonreg(runs, label, [bat, aa, row], opName) {
  const diff = (x, y, pick) => summarize(pairDiffs(runs[x], runs[y], pick(opName)));
  const o = diff(bat, row, opMean);
  const t = diff(bat, row, totalMean);
  const ao = diff(aa, bat, opMean);
  const at = diff(aa, bat, totalMean);
  const s = status(o, t);
  const aaStatus = status(ao, at);
  return { label, o, t, status: s, aa: { o: ao, t: at, status: aaStatus }, verdict: aaStatus !== "same" ? "undecided" : s === "slower" ? "slower" : "ok" };
}

/**
 * 判定（規則 0〜6）。runs は CONFIGS の名前 → ランの配列。ext = { payload: {batch, rowwise} | null, safety: "ok" | "fail" | null }。
 * decision: undecided | unsafe | regression | confirmed | op-only | absent。
 */
export function decide(runs, ext = {}) {
  const n = Math.min(...CONFIGS.map((c) => runs[c]?.length ?? 0));
  const d = (pick, a, b) => pairDiffs(runs[a], runs[b], pick);
  const op = summarize(d(opMean("create"), "rowwise", "batch"));
  const total = summarize(d(totalMean("create"), "rowwise", "batch"));
  const perSession = sessionMedians(d(totalMean("create"), "rowwise", "batch"));
  const aaOp = summarize(d(opMean("create"), "batch-aa", "batch"));
  const aaTotal = summarize(d(totalMean("create"), "batch-aa", "batch"));
  const layout = summarize(d((r) => r.ops.create.layout_ms.reduce((s, v) => s + v, 0) / r.ops.create.layout_ms.length, "rowwise", "batch"));
  const nonregs = [
    nonreg(runs, "update", ["batch", "batch-aa", "rowwise"], "update"),
    nonreg(runs, "clear", ["batch", "batch-aa", "rowwise"], "clear"),
    nonreg(runs, "update（引き継いだ行）", ["h-batch", "h-batch-aa", "h-rowwise"], "update"),
  ];
  const out = { n, op, total, perSession, aaOp, aaTotal, layout, nonregs, payload: ext.payload ?? null, safety: ext.safety ?? null, fails: [], notes: [] };
  const retention = { op: op.median / REFERENCE_65.createOp, total: total.median / REFERENCE_65.create };
  Object.assign(out, { retention });
  if (n < MIN_N) return { ...out, decision: "undecided", reason: `n=${n} < ${MIN_N}（未検証）` };
  if (material(aaOp, THRESH.createOp) || material(aaTotal, THRESH.create)) {
    return { ...out, decision: "undecided", reason: "create の A/A（batch-aa − batch）が有意かつ閾値以上で、環境が静かでない（未検証）" };
  }
  if (!ext.payload || !ext.safety) return { ...out, decision: "undecided", reason: "payload または安全面の入力が無い（未検証）" };
  if (ext.safety !== "ok") return { ...out, decision: "unsafe", reason: "規則 6（安全面）を満たさない。数値より優先する" };
  const slower = nonregs.filter((r) => r.verdict === "slower");
  if (slower.length > 0) return { ...out, decision: "regression", reason: `規則 3・4 を満たさない（${slower.map((r) => r.label).join("、")} が遅い向き）` };
  const unsettled = nonregs.filter((r) => r.verdict === "undecided");
  if (unsettled.length > 0) {
    return { ...out, decision: "undecided", reason: `${unsettled.map((r) => r.label).join("、")} の A/A（batch-aa − batch）が有意かつ閾値以上で、非退行を判定できない（未検証）` };
  }
  for (const r of nonregs.filter((x) => x.status === "faster")) out.notes.push(`${r.label} は速い向きの差（予期しない差。非退行には影響しないが、原因を確かめるまで解釈しない）`);
  const op1 = gain(op, THRESH.createOp);
  const op2 = gain(total, THRESH.create) && perSession.every((m) => m > 0);
  if (op1 && op2) return { ...out, decision: "confirmed", reason: "規則 1・2 を満たし、規則 3・4 に当たらない" };
  if (op1) return { ...out, decision: "op-only", reason: "規則 1 は満たすが規則 2 を満たさない（op の外へ移っただけの可能性を排除できない）。規則 3・4 には当たらない" };
  return { ...out, decision: "absent", reason: "規則 1 を満たさない（create の効果が出ていない）。規則 3・4 には当たらない" };
}

const cell = (s) => `${fmt(s.median)} [${fmt(s.range[0])}, ${fmt(s.range[1])}]`;
const STATUS = { slower: "遅い向き", faster: "速い向き", same: "-" };

export function render(runs, ext = {}) {
  const r = decide(runs, ext);
  const L = [`n（ラウンドの対）= ${r.n}`, ""];
  L.push("| 比較（差 d = rowwise − batch、正なら batch が速い） | 中央値 [範囲] ms | 正/負 | p | 閾値 |", "|---|---|---|---|---|");
  for (const [label, s, t] of [
    ["create_op", r.op, THRESH.createOp],
    ["create（op + layout）", r.total, THRESH.create],
    ["A/A create_op（batch-aa − batch）", r.aaOp, THRESH.createOp],
    ["A/A create（batch-aa − batch）", r.aaTotal, THRESH.create],
  ]) {
    L.push(`| ${label} | ${cell(s)} | ${s.pos}/${s.neg} | ${fmt(s.p, 4)} | ${t} |`);
  }
  L.push("", `- create のセッションごとの中央値: ${r.perSession.map((m) => fmt(m)).join(", ")}`);
  L.push(`- §65.6 の値（create_op ${REFERENCE_65.createOp} ms、create ${REFERENCE_65.create} ms）に対する保持率（参考。判定に使わない）: create_op ${fmt(r.retention.op, 2)}、create ${fmt(r.retention.total, 2)}`);
  L.push(`- create の layout（\`layout_ms\`）の rowwise − batch（参考。判定に使わない）: ${cell(r.layout)}、p=${fmt(r.layout.p, 4)}`);
  L.push("", "| 非退行（batch − rowwise、正なら batch が遅い） | op 中央値 [範囲] ms | op p | total 中央値 [範囲] ms | total p | 読み | A/A（batch-aa − batch）の読み | 判定 |", "|---|---|---|---|---|---|---|---|");
  for (const x of r.nonregs) {
    L.push(`| ${x.label} | ${cell(x.o)} | ${fmt(x.o.p, 4)} | ${cell(x.t)} | ${fmt(x.t.p, 4)} | ${STATUS[x.status]} | ${STATUS[x.aa.status]}（op ${cell(x.aa.o)}、total ${cell(x.aa.t)}） | ${{ ok: "-", slower: "退行", undecided: "判定なし" }[x.verdict]} |`);
  }
  const p = r.payload;
  L.push("", `- payload（gzip B、batch / rowwise。記録だけで合否に使わない）: ${p ? `${p.batch} / ${p.rowwise}（差 ${p.batch - p.rowwise}）` : "未入力"}`);
  L.push(`- 安全面: ${r.safety ?? "未入力"}`);
  for (const note of r.notes) L.push(`- 注記: ${note}`);
  L.push(`- 判定: ${r.decision}（${r.reason}）`);
  return L.join("\n");
}

export function parse(argv) {
  const runs = {};
  const ext = {};
  for (let i = 0; i < argv.length; i += 2) {
    const name = argv[i].replace(/^--/, "");
    const value = argv[i + 1];
    if (!value) throw new Error(`incomplete option ${argv[i]}`);
    if (name === "payload") {
      const [b, w] = value.split(":").map(Number);
      if (!(b > 0) || !(w > 0)) throw new Error("--payload needs <batch>:<rowwise>");
      ext.payload = { batch: b, rowwise: w };
    } else if (name === "safety") {
      if (!["ok", "fail"].includes(value)) throw new Error("--safety needs ok|fail");
      ext.safety = value;
    } else if (CONFIGS.includes(name)) runs[name] = readJsonl(value);
    else throw new Error(`unknown option ${argv[i]}`);
  }
  for (const c of CONFIGS) if (!runs[c]) throw new Error(`--${c} is required`);
  return [runs, ext];
}

/** 集計に入れてよいデータか（bench/run-data.mjs）。5 ラウンド × 3 セッション（§69.4）より多いデータも拒む。理由を返し、問題が無ければ null。 */
export function dataProblem(runs) {
  const why = runsProblem(runs, { rounds: 5, invalid: (run, name, kind) => invalidReason([run], name, kind) });
  if (why) return why;
  return runs.batch.length <= 15 ? null : `${runs.batch.length} runs is more than 3 sessions of 5 rounds`;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    const [runs, ext] = parse(process.argv.slice(2));
    const why = dataProblem(runs);
    if (why) throw new Error(`bad data: ${why}`);
    console.log(render(runs, ext));
  } catch (e) {
    console.error(`[batch-dist-effect-judge] ${e.message}`);
    process.exitCode = 1;
  }
}
