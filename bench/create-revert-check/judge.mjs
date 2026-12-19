#!/usr/bin/env node
// #4564・#4565 の効果の判定（#4574）。規則は docs/reports/perf-baseline-2026-12-create-revert-check.md の「判定規則」が正。
//
//   node bench/create-revert-check/judge.mjs --main f --main-aa f --no4564 f --no4565 f --none f
//
// 各ファイルは 1 行 = 1 ラン（セッション, ラウンド順）。差 d = 戻した構成 − 残した構成（正なら変更が効いている）に、両側の符号検定をかける。
import { fileURLToPath } from "node:url";
import { mean } from "../stage-timing/aggregate.mjs";
import { readJsonl } from "../stage-timing/aggregate.mjs";
import { signTest } from "../clear-stage-timing/aggregate.mjs";
import { median, range } from "../stage-timing/aggregate.mjs";

export { signTest };
export const ALPHA = 0.05;
export const MIN_EFFECT_MS = 0.005;
export const MIN_N = 10;
export const CONFIGS = ["main", "main-aa", "no4564", "no4565", "none"];

/** 1 ランの op の反復平均（ms）。 */
export const opMean = (op) => (run) => mean(run.ops[op].op_ms);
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

/** 実差の改善（正の方向）。 */
export const improved = (s) => s.sig && s.median >= MIN_EFFECT_MS;
/** 有意かつ中央値の絶対値が閾値以上（方向を問わない）。 */
export const material = (s) => s.sig && Math.abs(s.median) >= MIN_EFFECT_MS;
/** 有意かつ中央値が閾値以上の悪化（正 = 遅い）。 */
export const worse = (s) => s.sig && s.median >= MIN_EFFECT_MS;

const diff = (runs, a, b, op) => summarize(pairDiffs(runs[a], runs[b], opMean(op)));

/**
 * 採否を決める（規則 1〜6）。runs は構成名 → ランの配列。
 * decision: undecided | keep-both | revert-4564 | revert-4565 | revert-both。
 */
export function decide(runs) {
  const n = Math.min(...CONFIGS.map((c) => runs[c].length));
  const stats = {
    aa: diff(runs, "main-aa", "main", "create"),
    e4564: diff(runs, "no4564", "main", "create"),
    e4565: diff(runs, "no4565", "main", "create"),
    // #4564 を残す効果は none − no4565、#4565 を残す効果は none − no4564。
    s4564: diff(runs, "none", "no4565", "create"),
    s4565: diff(runs, "none", "no4564", "create"),
    both: diff(runs, "none", "main", "create"),
  };
  const out = { n, stats, regressions: [] };
  if (n < MIN_N) return { ...out, decision: "undecided", reason: `n=${n} < ${MIN_N}（未検証）` };
  if (material(stats.aa)) return { ...out, decision: "undecided", reason: "A/A（main-aa − main）が有意かつ 0.005 ms 以上で、環境が静かでない（未検証）" };

  let keep4564;
  let keep4565;
  let reason;
  const i4564 = improved(stats.e4564);
  const i4565 = improved(stats.e4565);
  if (i4564 && i4565) {
    keep4564 = true;
    keep4565 = true;
    reason = "両方に個別の改善あり";
  } else if (i4564 || i4565) {
    const one = i4564 ? "4564" : "4565";
    const confirmed = improved(i4564 ? stats.s4564 : stats.s4565);
    keep4564 = i4564 && confirmed;
    keep4565 = i4565 && confirmed;
    reason = confirmed ? `#${one} だけに改善あり（単独でも確認）` : `#${one} の個別の改善は単独で確認できず、両方戻す`;
  } else {
    const c4564 = improved(stats.s4564);
    const c4565 = improved(stats.s4565);
    if (c4564 || c4565) {
      const pick4564 = c4564 && (!c4565 || stats.s4564.median >= stats.s4565.median);
      keep4564 = pick4564;
      keep4565 = !pick4564;
      reason = `個別には無いが単独の比較で #${pick4564 ? "4564" : "4565"} に改善あり`;
    } else if (improved(stats.both)) {
      keep4564 = true;
      keep4565 = true;
      reason = "合わせた効果で、分けられない";
    } else {
      keep4564 = false;
      keep4565 = false;
      reason = "どの比較にも改善なし";
    }
  }

  // 規則 6: 戻した後の構成が main より update・clear で有意に遅いなら戻さない。
  if (!keep4564 || !keep4565) {
    const cfg = !keep4564 && !keep4565 ? "none" : !keep4564 ? "no4564" : "no4565";
    for (const op of ["update", "clear"]) {
      const s = diff(runs, cfg, "main", op);
      if (worse(s)) out.regressions.push({ config: cfg, op, ...s });
    }
    if (out.regressions.length > 0) {
      keep4564 = true;
      keep4565 = true;
      reason += `。戻した構成（${cfg}）が ${out.regressions.map((r) => r.op).join("・")} で悪化するため戻さない`;
    }
  }
  const decision = keep4564 && keep4565 ? "keep-both" : !keep4564 && !keep4565 ? "revert-both" : !keep4564 ? "revert-4564" : "revert-4565";
  return { ...out, decision, reason };
}

const cell = (s) => `${fmt(s.median)} [${fmt(s.range[0])}, ${fmt(s.range[1])}]`;

export function render(runs) {
  const r = decide(runs);
  const L = [`n（ラウンドの対）= ${r.n}`, ""];
  L.push("| 比較（差 = 戻した − 残した、create_op） | 中央値 [範囲] ms | 正/負 | p | 改善 |", "|---|---|---|---|---|");
  const rows = [
    ["A/A: main-aa − main", r.stats.aa, material(r.stats.aa) ? "有意（環境が静かでない）" : "-"],
    ["#4564: no4564 − main", r.stats.e4564, improved(r.stats.e4564) ? "あり" : "なし"],
    ["#4565: no4565 − main", r.stats.e4565, improved(r.stats.e4565) ? "あり" : "なし"],
    ["#4564 単独: none − no4565", r.stats.s4564, improved(r.stats.s4564) ? "あり" : "なし"],
    ["#4565 単独: none − no4564", r.stats.s4565, improved(r.stats.s4565) ? "あり" : "なし"],
    ["合わせ: none − main", r.stats.both, improved(r.stats.both) ? "あり" : "なし"],
  ];
  for (const [label, s, v] of rows) L.push(`| ${label} | ${cell(s)} | ${s.pos}/${s.neg} | ${fmt(s.p, 4)} | ${v} |`);
  L.push("", "| 非退行（戻した構成 − main） | 中央値 [範囲] ms | 正/負 | p | 判定 |", "|---|---|---|---|---|");
  for (const cfg of ["no4564", "no4565", "none"]) {
    for (const op of ["update", "clear"]) {
      const s = diff(runs, cfg, "main", op);
      L.push(`| ${cfg} − main（${op}_op） | ${cell(s)} | ${s.pos}/${s.neg} | ${fmt(s.p, 4)} | ${worse(s) ? "悪化" : "-"} |`);
    }
  }
  L.push("", `- 判定: ${r.decision}（${r.reason}）`);
  return L.join("\n");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    const a = process.argv.slice(2);
    const runs = {};
    for (let i = 0; i < a.length; i += 2) {
      const name = a[i].replace(/^--/, "");
      if (!CONFIGS.includes(name) || !a[i + 1]) throw new Error(`unknown or incomplete option ${a[i]}`);
      runs[name] = readJsonl(a[i + 1]);
    }
    for (const c of CONFIGS) if (!runs[c]) throw new Error(`--${c} is required`);
    console.log(render(runs));
  } catch (e) {
    console.error(`[revert-check-judge] ${e.message}`);
    process.exitCode = 1;
  }
}
