#!/usr/bin/env node
// update の対検定の集計（#4553）。入力はディレクトリ内の s<セッション>-r<ラウンド>-<fw>.jsonl（1 ファイル = 1 ラン）。
//
//   node bench/update-jitter/aggregate.mjs <ディレクトリ>
//
// 判定規則は報告の §54.1 が正。値は各ランの JSON の要約統計（p50_ms・p95_ms・mean_ms）から求め、個々の反復は使わない。
import { readdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { mean, median, range, readJsonl } from "../stage-timing/aggregate.mjs";
import { signTest } from "../clear-stage-timing/aggregate.mjs";
import { before, FRAMEWORKS, ROUNDS } from "./order.mjs";

export const ALPHA = 0.05;
export const ADDITIVE_TOL_MS = 1e-6;
export const SESSIONS_REQUIRED = 3;
const SERIES = { total: "update_ms", op: "update_op_ms", layout: "update_layout_ms" };

export const fmt = (x, d = 3) => x.toFixed(d);
/** 0.1 ms 丸め（代表値用）。 */
export const round1 = (x) => Math.round(x * 10) / 10;
const fmtRange = (r) => `[${fmt(r[0])}, ${fmt(r[1])}]`;

/** ディレクトリから runs[{session, round, fw, run}] を読む。 */
export function loadRuns(dir) {
  const out = [];
  for (const f of readdirSync(dir).sort()) {
    const m = /^s(\d+)-r(\d+)-([a-z]+)\.jsonl$/.exec(f);
    if (!m) continue;
    const rows = readJsonl(join(dir, f));
    if (rows.length !== 1) throw new Error(`${f}: expected 1 run, got ${rows.length}`);
    out.push({ session: Number(m[1]), round: Number(m[2]), fw: m[3], run: rows[0] });
  }
  return out;
}

/** 集計の前提: ちょうど SESSIONS_REQUIRED セッション × ROUNDS ラウンド × FRAMEWORKS が重複・過不足なく揃う。崩れていれば throw する。 */
export function checkComplete(runs) {
  const sessions = [...new Set(runs.map((r) => r.session))].sort((a, b) => a - b);
  if (sessions.length !== SESSIONS_REQUIRED) throw new Error(`need ${SESSIONS_REQUIRED} sessions, got ${sessions.length}`);
  const seen = new Set();
  for (const r of runs) {
    if (!FRAMEWORKS.includes(r.fw)) throw new Error(`unknown framework ${r.fw}`);
    if (!Number.isInteger(r.round) || r.round < 1 || r.round > ROUNDS) throw new Error(`bad round ${r.round} in session ${r.session}`);
    const key = `${r.session}/${r.round}/${r.fw}`;
    if (seen.has(key)) throw new Error(`duplicate run ${key}`);
    seen.add(key);
  }
  const want = SESSIONS_REQUIRED * ROUNDS * FRAMEWORKS.length;
  if (runs.length !== want) throw new Error(`need ${want} runs (${SESSIONS_REQUIRED} sessions x ${ROUNDS} rounds x ${FRAMEWORKS.length} frameworks), got ${runs.length}`);
}

const pick = (runs, fw, key, stat) => runs.filter((r) => r.fw === fw).map((r) => r.run[key][stat]);

/** FW ごとの代表値（p50_ms の下側中央値の 0.1 丸め）と補助値。順位は (代表値, mean_ms の中央値) の昇順。 */
export function rank(runs, fws = FRAMEWORKS) {
  return fws
    .filter((fw) => runs.some((r) => r.fw === fw))
    .map((fw) => {
      const p50s = pick(runs, fw, "update_ms", "p50_ms");
      return {
        fw,
        n: p50s.length,
        rep: round1(median(p50s)),
        p50Range: range(p50s),
        p95: median(pick(runs, fw, "update_ms", "p95_ms")),
        meanMedian: median(pick(runs, fw, "update_ms", "mean_ms")),
      };
    })
    .sort((a, b) => a.rep - b.rep || a.meanMedian - b.meanMedian);
}

/** 比較相手 X: 順位表で fandhe 以外の先頭（fandhe が単独 1 位なら 2 番目、そうでなければ 1 位）。 */
export function pickX(ranking) {
  const x = ranking.find((r) => r.fw !== "fandhe");
  return x ? x.fw : null;
}

/** (A) セッション別の合否。 */
export function perSession(runs) {
  const sessions = [...new Set(runs.map((r) => r.session))].sort((a, b) => a - b);
  return sessions.map((s) => {
    const rk = rank(runs.filter((r) => r.session === s));
    const f = rk.find((r) => r.fw === "fandhe");
    return { session: s, rk, pass: f.rep <= Math.min(...rk.map((r) => r.rep)) };
  });
}

/** (B) 合算で fandhe の位置づけ: "sole"（単独 1 位）、"tie"（1 位と一致）、"worse"。 */
export function standing(ranking) {
  const f = ranking.find((r) => r.fw === "fandhe");
  const others = ranking.filter((r) => r.fw !== "fandhe").map((r) => r.rep);
  const best = Math.min(...others);
  if (f.rep < best) return "sole";
  return f.rep === best ? "tie" : "worse";
}

/** ラウンドごとの対（fandhe − other）。{session, round, d(series)} を返す。 */
export function pairs(runs, other, series = "total") {
  const key = SERIES[series];
  const idx = new Map(runs.map((r) => [`${r.session}/${r.round}/${r.fw}`, r]));
  const out = [];
  for (const r of runs.filter((x) => x.fw === "fandhe")) {
    const o = idx.get(`${r.session}/${r.round}/${other}`);
    if (!o) continue;
    out.push({ session: r.session, round: r.round, d: r.run[key].mean_ms - o.run[key].mean_ms });
  }
  return out;
}

/** 対の検定。判定: slower / faster / jitter。 */
export function testPairs(ps) {
  const d = ps.map((p) => p.d);
  const st = signTest(d);
  const sig = st.p < ALPHA;
  const bySession = [...new Set(ps.map((p) => p.session))].sort((a, b) => a - b).map((s) => ({ session: s, median: median(ps.filter((p) => p.session === s).map((p) => p.d)) }));
  let verdict = "jitter";
  if (sig && st.pos > st.neg && bySession.every((s) => s.median > 0)) verdict = "slower";
  if (sig && st.neg > st.pos && bySession.every((s) => s.median < 0)) verdict = "faster";
  return { ...st, sig, mean: mean(d), median: median(d), range: d.length ? range(d) : [0, 0], bySession, verdict };
}

export const VERDICT_TEXT = { slower: "実差（fandhe が遅い）", faster: "実差（fandhe が速い）", jitter: "揺れ（実差は確認できない）" };

/** 合否。(B) の位置づけと (C) の判定から決める。「揺れ」を理由に合格へ上げる規則はない。 */
export function passFail(stand, verdict) {
  if (stand === "sole") return { pass: true, label: "合格（単独 1 位）" };
  if (stand === "tie") return verdict === "slower" ? { pass: false, label: "不合格（刻み未満の実差あり）" } : { pass: true, label: "合格（同率）" };
  return { pass: false, label: "不合格" };
}

/** 各対で d_total と d_op + d_layout が許容内か。外れた対を返す（空なら加法的）。 */
export function additivityViolations(runs, other) {
  const t = pairs(runs, other, "total");
  const o = pairs(runs, other, "op");
  const l = pairs(runs, other, "layout");
  const bad = [];
  t.forEach((p, i) => {
    const diff = Math.abs(p.d - (o[i].d + l[i].d));
    if (diff > ADDITIVE_TOL_MS) bad.push({ session: p.session, round: p.round, diff });
  });
  return bad;
}

/** 差の所在。total と同じ向きで有意な系列を探す。 */
export function locate(total, op, layout) {
  const dir = Math.sign(total.mean);
  const hit = (t) => t.sig && Math.sign(t.mean) === dir && dir !== 0;
  const o = hit(op);
  const l = hit(layout);
  if (o && l) return { where: "both", opShare: op.mean / (op.mean + layout.mean), text: `op と layout の両方（d の平均の比で op ${fmt((100 * op.mean) / (op.mean + layout.mean), 0)}% / layout ${fmt((100 * layout.mean) / (op.mean + layout.mean), 0)}%）` };
  if (o) return { where: "op", text: "update_op" };
  if (l) return { where: "layout", text: "update_layout" };
  return { where: "none", text: "所在は確認できない" };
}

/** ADR-1 §3.5 の仮置きの同率基準: 代表値の差が、双方の（p95 − 代表値）のうち大きい方以内か。 */
export function adrTie(f, x) {
  const tol = Math.max(f.p95 - f.rep, x.p95 - x.rep);
  return { diff: Math.abs(f.rep - x.rep), tol, tie: Math.abs(f.rep - x.rep) <= tol };
}

const pairLine = (name, t) => `| ${name} | ${fmt(t.mean)} | ${fmt(t.median)} | ${fmtRange(t.range)} | ${t.bySession.map((s) => fmt(s.median)).join(" / ")} | ${t.pos}/${t.neg}/${t.n} | ${fmt(t.p, 4)} | ${VERDICT_TEXT[t.verdict]} |`;
const PAIR_HEAD = ["| 系列 | d の平均 ms | 中央値 | 範囲 | セッション別の中央値 | 正/負/n | p | 判定 |", "|---|---|---|---|---|---|---|---|"];

export function render(runs) {
  checkComplete(runs);
  const sessions = [...new Set(runs.map((r) => r.session))].sort((a, b) => a - b);
  const L = [];
  const fws = FRAMEWORKS.filter((fw) => runs.some((r) => r.fw === fw));
  L.push(`セッション ${sessions.join(", ")}（試行番号）、ラン ${runs.length}`, "");
  L.push("### (A) セッション別の代表値（update_ms の p50_ms の下側中央値、0.1 ms 丸め）", "");
  L.push(`| セッション | ${fws.join(" | ")} | fandhe の合否 |`, `|---|${fws.map(() => "---").join("|")}|---|`);
  for (const s of perSession(runs)) L.push(`| ${s.session} | ${fws.map((fw) => fmt(s.rk.find((r) => r.fw === fw).rep, 1)).join(" | ")} | ${s.pass ? "合格" : "不合格"} |`);
  const ranking = rank(runs);
  const stand = standing(ranking);
  const x = pickX(ranking);
  L.push("", "### (B) 合算の代表値と順位", "", "| 順位 | FW | 代表値 ms | p50 の範囲 | p95 の中央値 | mean の中央値 | n |", "|---|---|---|---|---|---|---|");
  ranking.forEach((r, i) => L.push(`| ${i + 1} | ${r.fw} | ${fmt(r.rep, 1)} | ${fmtRange(r.p50Range)} | ${fmt(r.p95)} | ${fmt(r.meanMedian)} | ${r.n} |`));
  L.push("", `比較相手 X = ${x}。fandhe の位置づけ: ${{ sole: "単独 1 位", tie: "1 位と一致", worse: "1 位より大きい" }[stand]}。`);
  const wantPairs = SESSIONS_REQUIRED * ROUNDS;
  for (const other of [x, "lit"]) {
    const n = pairs(runs, other, "total").length;
    if (n !== wantPairs) throw new Error(`need ${wantPairs} pairs against ${other}, got ${n}`);
  }
  const bad = additivityViolations(runs, x);
  if (bad.length) throw new Error(`total != op + layout in ${bad.length} pair(s): ${JSON.stringify(bad[0])}`);
  const total = testPairs(pairs(runs, x, "total"));
  const op = testPairs(pairs(runs, x, "op"));
  const layout = testPairs(pairs(runs, x, "layout"));
  L.push("", `### (C) 対の符号検定（d = fandhe − ${x} の mean_ms、n = ${total.n}）`, "", ...PAIR_HEAD, pairLine("update（total）", total));
  const pf = passFail(stand, total.verdict);
  L.push("", `判定: ${VERDICT_TEXT[total.verdict]}。合否: ${pf.label}。`);
  const f = ranking.find((r) => r.fw === "fandhe");
  const xr = ranking.find((r) => r.fw === x);
  const adr = adrTie(f, xr);
  L.push(`参考（判定外）: ADR-1 §3.5 の仮置き基準では、代表値の差 ${fmt(adr.diff, 1)} ms、許容 ${fmt(adr.tol)} ms で ${adr.tie ? "同率" : "同率でない"}。`);
  L.push("", "### 差の所在（判定外）", "", ...PAIR_HEAD, pairLine("update_op", op), pairLine("update_layout", layout));
  L.push("", `所在: ${locate(total, op, layout).text}。各対で d_total と d_op + d_layout は ${ADDITIVE_TOL_MS} ms 以内で一致した。`);
  L.push("", "### 参考（判定外）: fandhe − lit", "");
  if (fws.includes("lit")) {
    const lit = testPairs(pairs(runs, "lit", "total"));
    L.push(...PAIR_HEAD, pairLine("update（total）", lit), pairLine("update_op", testPairs(pairs(runs, "lit", "op"))), pairLine("update_layout", testPairs(pairs(runs, "lit", "layout"))));
  }
  L.push("", `### 順序の感度（判定外。d = fandhe − ${x} を、fandhe が ${x} より先に走ったか後かで分ける）`, "", "| 群 | n | d の中央値 ms | 範囲 |", "|---|---|---|---|");
  const ps = pairs(runs, x, "total");
  for (const [name, flag] of [["先", true], ["後", false]]) {
    const g = ps.filter((p) => before(p.session, p.round, "fandhe", x) === flag).map((p) => p.d);
    L.push(`| fandhe が ${name} | ${g.length} | ${g.length ? fmt(median(g)) : "-"} | ${g.length ? fmtRange(range(g)) : "-"} |`);
  }
  return L.join("\n");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    console.log(render(loadRuns(process.argv[2])));
  } catch (e) {
    console.error(`[update-jitter-aggregate] ${e.message}`);
    process.exitCode = 1;
  }
}
