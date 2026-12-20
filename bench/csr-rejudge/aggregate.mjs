#!/usr/bin/env node
// create・update・clear の再判定の集計（#4560・#4577）。判定規則は報告の §59.1・§66.1 が正。
//
//   node bench/csr-rejudge/aggregate.mjs <ディレクトリ> [--payload-baseline <s52|s59>] [--scope <all|leaders>]
//
// --payload-baseline は payload の非退行の基準（BASELINES の名前）。既定は s52 で、§59 の出力を再現できる。§66 の計測では s59 を渡す（session.sh が必須で渡す）。
// --scope は組 S の対象（order.mjs の SCOPES。既定 all）。leaders は組 F を使わず、payload.jsonl だけを読む。
// ディレクトリ内: 組 S = s<試行>-r<ラウンド>-<fw>.jsonl（1 ファイル 1 ラン）、組 F = csr-F<組>-run<k>.jsonl（1 ファイル 7 種）と
// payload-F<組>.jsonl、任意で leptos-sha.txt・F-hits.txt（採った組 F の当たり数）。値は各ランの要約統計（p50_ms・p95_ms・mean_ms）から求め、個々の反復は使わない。
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { mean, median, range, readJsonl } from "../stage-timing/aggregate.mjs";
import { signTest } from "../clear-stage-timing/aggregate.mjs";
import { before, FRAMEWORKS, ROUNDS, scopeOf } from "./order.mjs";

export const ALPHA = 0.05;
export const ADDITIVE_TOL_MS = 1e-6;
export const SESSIONS_REQUIRED = 3;
export const OUTLIER_FACTOR = 10;
export const SERIES = ["create", "update", "clear"];
/** 参考の対（fandhe − ref）。update は lit、create・clear は vanilla。 */
export const REF = { create: "vanilla", update: "lit", clear: "vanilla" };
const LEPTOS_SHA = "37f1dd8fdd2420123b2be36be06681a8d74878c2637c1c39b82ea083d406401b";
/**
 * payload の非退行の基準。label は出力に出す節名、base は fandhe の total_gzip（基準）、leptos は leptos の sha・gzip、
 * refs は参考として差を書く過去の値。s52 は §59 の判定（§59.1）、s59 は §66 の判定（§66.1。§59.5 の値）。
 */
export const BASELINES = {
  s52: { label: "§52", baseGzip: 35925, leptosGzip: 41572, tolPct: 2, leptosSha: LEPTOS_SHA, refs: [{ label: "§47", gzip: 34353 }] },
  s59: { label: "§59", baseGzip: 36240, leptosGzip: 41572, tolPct: 2, leptosSha: LEPTOS_SHA, refs: [{ label: "§52", gzip: 35925 }, { label: "§47", gzip: 34353 }] },
};
/** 既定（引数なし）の基準。§59 の再現のため s52 のまま変えない。 */
export const PAYLOAD = BASELINES.s52;
/** 基準の名前から基準を引く。未知の名前は失敗させる。 */
export function baselineOf(name) {
  const b = Object.hasOwn(BASELINES, name) ? BASELINES[name] : undefined;
  if (!b) throw new Error(`unknown payload baseline: ${name} (known: ${Object.keys(BASELINES).join(", ")})`);
  return b;
}
const signed = (n) => `${n >= 0 ? "+" : ""}${n}`;
const grouped = (n) => n.toLocaleString("en-US");

export const fmt = (x, d = 3) => x.toFixed(d);
export const round1 = (x) => Math.round(x * 10) / 10;
const fmtRange = (r) => `[${fmt(r[0])}, ${fmt(r[1])}]`;
/** 系列 s の部位（total・op・layout）のキー。 */
export const key = (s, part = "total") => (part === "total" ? `${s}_ms` : `${s}_${part}_ms`);
/** 偶数個は中央 2 値の平均（異常値の判定用。代表値の下側中央値とは別）。 */
export function midMedian(a) {
  const s = [...a].sort((x, y) => x - y);
  const n = s.length;
  return n === 0 ? 0 : n % 2 ? s[(n - 1) / 2] : (s[n / 2 - 1] + s[n / 2]) / 2;
}

// ---- 組 S ----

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

/** ちょうど SESSIONS_REQUIRED セッション × ROUNDS ラウンド × fws が過不足なく揃うこと。 */
export function checkComplete(runs, fws = FRAMEWORKS) {
  const sessions = [...new Set(runs.map((r) => r.session))];
  if (sessions.length !== SESSIONS_REQUIRED) throw new Error(`need ${SESSIONS_REQUIRED} sessions, got ${sessions.length}`);
  const seen = new Set();
  for (const r of runs) {
    if (!fws.includes(r.fw)) throw new Error(`unknown framework ${r.fw}`);
    if (!Number.isInteger(r.round) || r.round < 1 || r.round > ROUNDS) throw new Error(`bad round ${r.round} in session ${r.session}`);
    const k = `${r.session}/${r.round}/${r.fw}`;
    if (seen.has(k)) throw new Error(`duplicate run ${k}`);
    seen.add(k);
  }
  const want = SESSIONS_REQUIRED * ROUNDS * fws.length;
  if (runs.length !== want) throw new Error(`need ${want} runs, got ${runs.length}`);
}

const pick = (runs, fw, k, stat) => runs.filter((r) => r.fw === fw).map((r) => r.run[k][stat]);

/** FW ごとの代表値（p50_ms の下側中央値の 0.1 丸め）と補助値。 */
export function stats(runs, s) {
  return FRAMEWORKS.filter((fw) => runs.some((r) => r.fw === fw)).map((fw) => {
    const p50s = pick(runs, fw, key(s), "p50_ms");
    return { fw, n: p50s.length, rep: round1(median(p50s)), p50Range: range(p50s), p95: median(pick(runs, fw, key(s), "p95_ms")), meanMedian: median(pick(runs, fw, key(s), "mean_ms")) };
  });
}

/** 他の FW の代表値の中央値（中央 2 値の平均）の OUTLIER_FACTOR 倍を超える FW。 */
export function outliers(st) {
  return st.filter((r) => r.rep > OUTLIER_FACTOR * midMedian(st.filter((o) => o.fw !== r.fw).map((o) => o.rep))).map((r) => r.fw);
}

/** 異常値を除いた順位。順位は (代表値, mean_ms の中央値) の昇順。 */
export function rank(runs, s) {
  const st = stats(runs, s);
  const out = outliers(st);
  return { ranking: st.filter((r) => !out.includes(r.fw)).sort((a, b) => a.rep - b.rep || a.meanMedian - b.meanMedian), outliers: st.filter((r) => out.includes(r.fw)) };
}

/** 比較相手 X: 順位表で fandhe 以外の先頭。 */
export function pickX(ranking) {
  const x = ranking.find((r) => r.fw !== "fandhe");
  return x ? x.fw : null;
}

/** (A) セッション別の合否。 */
export function perSession(runs, s) {
  return [...new Set(runs.map((r) => r.session))].sort((a, b) => a - b).map((n) => {
    const { ranking } = rank(runs.filter((r) => r.session === n), s);
    const f = ranking.find((r) => r.fw === "fandhe");
    return { session: n, ranking, pass: f !== undefined && f.rep <= Math.min(...ranking.map((r) => r.rep)) };
  });
}

/** (B) fandhe の位置づけ: sole・tie・worse。 */
export function standing(ranking) {
  const f = ranking.find((r) => r.fw === "fandhe");
  if (!f) return "worse";
  const best = Math.min(...ranking.filter((r) => r.fw !== "fandhe").map((r) => r.rep));
  return f.rep < best ? "sole" : f.rep === best ? "tie" : "worse";
}

/** ラウンドごとの対（fandhe − other）の系列 s・部位 part。 */
export function pairs(runs, other, s, part = "total") {
  const k = key(s, part);
  const idx = new Map(runs.map((r) => [`${r.session}/${r.round}/${r.fw}`, r]));
  const out = [];
  for (const r of runs.filter((x) => x.fw === "fandhe")) {
    const o = idx.get(`${r.session}/${r.round}/${other}`);
    if (o) out.push({ session: r.session, round: r.round, d: r.run[k].mean_ms - o.run[k].mean_ms });
  }
  return out;
}

/** 対の検定。判定: slower / faster / jitter。 */
export function testPairs(ps) {
  const d = ps.map((p) => p.d);
  const st = signTest(d);
  const sig = st.p < ALPHA;
  const bySession = [...new Set(ps.map((p) => p.session))].sort((a, b) => a - b).map((n) => ({ session: n, median: median(ps.filter((p) => p.session === n).map((p) => p.d)) }));
  let verdict = "jitter";
  if (sig && st.pos > st.neg && bySession.every((x) => x.median > 0)) verdict = "slower";
  if (sig && st.neg > st.pos && bySession.every((x) => x.median < 0)) verdict = "faster";
  return { ...st, sig, mean: mean(d), median: median(d), range: d.length ? range(d) : [0, 0], bySession, verdict };
}

export const VERDICT_TEXT = { slower: "実差（fandhe が遅い）", faster: "実差（fandhe が速い）", jitter: "揺れ（実差は確認できない）" };

/** 合否。「揺れ」を理由に合格へ上げる規則はない。 */
export function passFail(stand, verdict) {
  if (stand === "sole") return { pass: true, label: "合格（単独 1 位）" };
  if (stand === "tie") return verdict === "slower" ? { pass: false, label: "不合格（刻み未満の実差あり）" } : { pass: true, label: "合格（同率）" };
  return { pass: false, label: "不合格" };
}

/** lit の clear を少ない反復数で測ったのに順位へ残った（10 倍を超えない）なら、条件がそろわないので clear は未完とする（§66.1 の 3）。 */
export function litClearUndecided(runs, s, rankedFws) {
  if (s !== "clear" || !rankedFws.includes("lit")) return null;
  const reduced = runs.some((r) => r.fw === "lit" && r.run.clear_ms.iters !== r.run.create_ms.iters);
  return reduced ? { pass: false, label: "未完（lit の clear が 10 倍を超えず、反復数が違う）" } : null;
}

/** 各対で d_total と d_op + d_layout が許容内か。外れた対を返す。 */
export function additivityViolations(runs, other, s) {
  const t = pairs(runs, other, s, "total");
  const o = pairs(runs, other, s, "op");
  const l = pairs(runs, other, s, "layout");
  return t.flatMap((p, i) => {
    const diff = Math.abs(p.d - (o[i].d + l[i].d));
    return diff > ADDITIVE_TOL_MS ? [{ session: p.session, round: p.round, diff }] : [];
  });
}

/** 差の所在。total と同じ向きで有意な系列を探す。 */
export function locate(total, op, layout, s) {
  const dir = Math.sign(total.mean);
  const hit = (t) => t.sig && Math.sign(t.mean) === dir && dir !== 0;
  if (hit(op) && hit(layout)) {
    const sh = (100 * op.mean) / (op.mean + layout.mean);
    return { where: "both", text: `op と layout の両方（d の平均の比で op ${fmt(sh, 0)}% / layout ${fmt(100 - sh, 0)}%）` };
  }
  if (hit(op)) return { where: "op", text: `${s}_op` };
  if (hit(layout)) return { where: "layout", text: `${s}_layout` };
  return { where: "none", text: "所在は確認できない" };
}

/** ADR-1 §3.5 の仮置き基準。 */
export function adrTie(f, x) {
  const tol = Math.max(f.p95 - f.rep, x.p95 - x.rep);
  return { diff: Math.abs(f.rep - x.rep), tol, tie: Math.abs(f.rep - x.rep) <= tol };
}

const pairLine = (name, t) => `| ${name} | ${fmt(t.mean)} | ${fmt(t.median)} | ${fmtRange(t.range)} | ${t.bySession.map((x) => fmt(x.median)).join(" / ")} | ${t.pos}/${t.neg}/${t.n} | ${fmt(t.p, 4)} | ${VERDICT_TEXT[t.verdict]} |`;
const PAIR_HEAD = ["| 系列 | d の平均 ms | 中央値 | 範囲 | セッション別の中央値 | 正/負/n | p | 判定 |", "|---|---|---|---|---|---|---|---|"];
const STAND_TEXT = { sole: "単独 1 位", tie: "1 位と一致", worse: "1 位より大きい" };

/** 系列 s の判定を markdown 行と結果で返す。 */
export function renderSeries(runs, s, scope = FRAMEWORKS) {
  const L = [];
  const { ranking, outliers: out } = rank(runs, s);
  const stand = standing(ranking);
  const x = pickX(ranking);
  const fws = ranking.map((r) => r.fw);
  L.push(`#### ${s}`, "", `(A) セッション別の代表値（${key(s)} の p50_ms の下側中央値、0.1 ms 丸め）`, "", `| セッション | ${fws.join(" | ")} | fandhe の合否 |`, `|---|${fws.map(() => "---").join("|")}|---|`);
  for (const ps of perSession(runs, s)) L.push(`| ${ps.session} | ${fws.map((fw) => { const r = ps.ranking.find((q) => q.fw === fw); return r ? fmt(r.rep, 1) : "外れ値"; }).join(" | ")} | ${ps.pass ? "合格" : "不合格"} |`);
  L.push("", "(B) 合算の代表値と順位", "", "| 順位 | FW | 代表値 ms | p50 の範囲 | p95 の中央値 | mean の中央値 | n |", "|---|---|---|---|---|---|---|");
  ranking.forEach((r, i) => L.push(`| ${i + 1} | ${r.fw} | ${fmt(r.rep, 1)} | ${fmtRange(r.p50Range)} | ${fmt(r.p95)} | ${fmt(r.meanMedian)} | ${r.n} |`));
  for (const o of out) L.push(`| 異常値（順位外） | ${o.fw} | ${fmt(o.rep, 1)} | ${fmtRange(o.p50Range)} | ${fmt(o.p95)} | ${fmt(o.meanMedian)} | ${o.n} |`);
  if (!x || !ranking.some((r) => r.fw === "fandhe")) throw new Error(`${s}: no comparison partner or fandhe missing`);
  L.push("", `比較相手 X = ${x}。fandhe の位置づけ: ${STAND_TEXT[stand]}。`);
  const want = SESSIONS_REQUIRED * ROUNDS;
  for (const other of new Set([x, REF[s]])) {
    if (out.some((o) => o.fw === other)) continue;
    const n = pairs(runs, other, s).length;
    if (n !== want) throw new Error(`${s}: need ${want} pairs against ${other}, got ${n}`);
  }
  const bad = additivityViolations(runs, x, s);
  if (bad.length) throw new Error(`${s}: total != op + layout in ${bad.length} pair(s): ${JSON.stringify(bad[0])}`);
  const total = testPairs(pairs(runs, x, s));
  const op = testPairs(pairs(runs, x, s, "op"));
  const layout = testPairs(pairs(runs, x, s, "layout"));
  L.push("", `(C) 対の符号検定（d = fandhe − ${x} の mean_ms、n = ${total.n}）`, "", ...PAIR_HEAD, pairLine(`${s}（total）`, total));
  const pf = litClearUndecided(runs, s, fws) ?? passFail(stand, total.verdict);
  L.push("", `判定: ${VERDICT_TEXT[total.verdict]}。合否: ${pf.label}。`);
  const f = ranking.find((r) => r.fw === "fandhe");
  const adr = adrTie(f, ranking.find((r) => r.fw === x));
  L.push(`参考（判定外）: ADR-1 §3.5 の仮置き基準では、代表値の差 ${fmt(adr.diff, 1)} ms、許容 ${fmt(adr.tol)} ms で ${adr.tie ? "同率" : "同率でない"}。`);
  const loc = locate(total, op, layout, s);
  L.push("", "差の所在（判定外）", "", ...PAIR_HEAD, pairLine(`${s}_op`, op), pairLine(`${s}_layout`, layout));
  L.push("", `所在: ${loc.text}。各対で d_total と d_op + d_layout は ${ADDITIVE_TOL_MS} ms 以内で一致した。`);
  const ref = REF[s];
  if (ref !== x && !out.some((o) => o.fw === ref)) {
    L.push("", `参考（判定外）: fandhe − ${ref}`, "", ...PAIR_HEAD, pairLine(`${s}（total）`, testPairs(pairs(runs, ref, s))), pairLine(`${s}_op`, testPairs(pairs(runs, ref, s, "op"))), pairLine(`${s}_layout`, testPairs(pairs(runs, ref, s, "layout"))));
  }
  L.push("", `順序の感度（判定外。d = fandhe − ${x} を、fandhe が ${x} より先に走ったか後かで分ける）`, "", "| 群 | n | d の中央値 ms | 範囲 |", "|---|---|---|---|");
  const ps = pairs(runs, x, s);
  for (const [name, flag] of [["先", true], ["後", false]]) {
    const g = ps.filter((p) => before(p.session, p.round, "fandhe", x, scope) === flag).map((p) => p.d);
    L.push(`| fandhe が ${name} | ${g.length} | ${g.length ? fmt(median(g)) : "-"} | ${g.length ? fmtRange(range(g)) : "-"} |`);
  }
  return { lines: L, s, x, stand, verdict: total.verdict, pf, loc, fRep: f.rep, nonFandheOutliers: out.map((o) => o.fw) };
}

export function renderS(runs, scope = FRAMEWORKS) {
  checkComplete(runs, scope);
  const L = [`セッション ${[...new Set(runs.map((r) => r.session))].sort((a, b) => a - b).join(", ")}（試行番号）、ラン ${runs.length}`, ""];
  const res = SERIES.map((s) => renderSeries(runs, s, scope));
  L.push("| 系列 | fandhe の代表値 ms | X | 位置づけ | (C) | 合否 | 所在 |", "|---|---|---|---|---|---|---|");
  for (const r of res) L.push(`| ${r.s} | ${fmt(r.fRep, 1)} | ${r.x} | ${STAND_TEXT[r.stand]} | ${VERDICT_TEXT[r.verdict]} | ${r.pf.label} | ${r.loc.text} |`);
  for (const r of res) L.push("", ...r.lines);
  return L.join("\n");
}

// ---- 組 F・payload ----

/** csr-F<組>-run<k>.jsonl を読み、{set, runs: [{k, byFw}]} を返す。組が複数あれば throw。 */
export function loadF(dir) {
  const sets = new Map();
  for (const f of readdirSync(dir).sort()) {
    const m = /^csr-F(\d+)-run(\d+)\.jsonl$/.exec(f);
    if (!m) continue;
    const byFw = new Map();
    for (const r of readJsonl(join(dir, f))) byFw.set(r.framework === "fandhe-frontend" ? "fandhe" : r.framework, r);
    if (!sets.has(m[1])) sets.set(m[1], []);
    sets.get(m[1]).push({ k: Number(m[2]), byFw });
  }
  if (sets.size === 0) return null;
  if (sets.size !== 1) throw new Error(`expected one F set, got ${sets.size}`);
  const [[set, runs]] = [...sets];
  return { set, runs };
}

/** 組 F の系列 s（key で指す）の FW ごとの代表値・範囲・異常値。 */
export function fStats(runs, k) {
  const st = FRAMEWORKS.map((fw) => {
    const p50s = runs.map((r) => r.byFw.get(fw)[k].p50_ms);
    return { fw, n: p50s.length, rep: round1(median(p50s)), range: range(p50s), p95: median(runs.map((r) => r.byFw.get(fw)[k].p95_ms)), mean: median(runs.map((r) => r.byFw.get(fw)[k].mean_ms)) };
  });
  const out = outliers(st);
  return { st, out, ranking: st.filter((r) => !out.includes(r.fw)).sort((a, b) => a.rep - b.rep) };
}

/** §44.1: fandhe の代表値が 1 位の値と一致すれば合格。 */
export function fVerdict(fs) {
  const f = fs.ranking.find((r) => r.fw === "fandhe");
  const best = fs.ranking[0].rep;
  return { pass: f.rep <= best, best, leaders: fs.ranking.filter((r) => r.rep === best).map((r) => r.fw) };
}

/** payload の判定。条件付きの条件と非退行を返す。base は BASELINES の値（既定は s52）。 */
export function payloadVerdict(rows, leptosSha, base = PAYLOAD) {
  const by = Object.fromEntries(rows.map((r) => [r.framework, r]));
  const f = by.fandhe.total_gzip;
  const l = by.leptos.total_gzip;
  const pass = f <= l;
  const limit = base.baseGzip + Math.floor((base.tolPct * base.baseGzip) / 100);
  const conditions = [];
  if (!leptosSha) conditions.push("leptos の wasm の sha256 が未確認（leptos-sha.txt なし）");
  else if (leptosSha !== base.leptosSha) conditions.push(`leptos の wasm の sha256 が ${base.label} と違う`);
  if (l !== base.leptosGzip) conditions.push(`leptos の gzip が ${base.leptosGzip} B と違う（${l} B）`);
  const regression = !pass ? "退行" : f <= limit ? "非退行" : "合格だが増加あり";
  return { fandhe: f, leptos: l, pass, limit, conditions, regression, label: base.label, diffBase: f - base.baseGzip, diffRefs: base.refs.map((r) => ({ label: r.label, gzip: r.gzip, diff: f - r.gzip })) };
}

/** hits は採った組 F の静かさの当たり数。1 以上なら組 F を「条件付き」と書く（§59.1 の 2）。 */
export function renderF(f, payloadRows, leptosSha, hits = 0, base = PAYLOAD) {
  const cond = hits > 0 ? `。条件付き（静かさの当たり ${hits} 回の組を採った）` : "";
  const L = [`組 F（csr-F${f.set}）: 有効なラン ${f.runs.length}、7 種${cond}`, ""];
  L.push("| 系列 | " + FRAMEWORKS.join(" | ") + " | fandhe の合否（参考） |", `|---|${FRAMEWORKS.map(() => "---").join("|")}|---|`);
  for (const s of SERIES) {
    const fs = fStats(f.runs, key(s));
    const v = fVerdict(fs);
    L.push(`| ${s} | ${fs.st.map((r) => (fs.out.includes(r.fw) ? `${fmt(r.rep, 1)}（異常値）` : `${fmt(r.rep, 1)}（${fmt(r.range[0], 1)}〜${fmt(r.range[1], 1)}）`)).join(" | ")} | ${v.pass ? "合格" : "不合格"}（1 位 ${fmt(v.best, 1)}: ${v.leaders.join("・")}） |`);
  }
  for (const s of SERIES) for (const part of ["op", "layout"]) {
    const fs = fStats(f.runs, key(s, part));
    const flagged = part === "op" ? fs.out : []; // layout は 0 ms 前後で 10 倍則が意味を持たない
    L.push(`| ${s}_${part} | ${fs.st.map((r) => (flagged.includes(r.fw) ? `${fmt(r.rep, 1)}（異常値）` : `${fmt(r.rep, 1)}（${fmt(r.range[0], 1)}〜${fmt(r.range[1], 1)}）`)).join(" | ")} | - |`);
  }
  if (payloadRows) L.push(...payloadLines(payloadRows, leptosSha, hits, base));
  return L.join("\n");
}

/** payload の表と判定の行。 */
export function payloadLines(payloadRows, leptosSha, hits = 0, base = PAYLOAD) {
  const L = [];
  const p = payloadVerdict(payloadRows, leptosSha, base);
  L.push("", "payload（total_gzip）", "", "| FW | gzip B |", "|---|---|", ...payloadRows.map((r) => `| ${r.framework} | ${r.total_gzip} |`));
  const pc = hits > 0 ? [`組 F が静かさに ${hits} 回当たった`, ...p.conditions] : p.conditions;
  L.push("", `fandhe ${p.fandhe} B、leptos ${p.leptos} B。判定: ${p.pass ? "合格" : "不合格"}${pc.length ? `（条件付き: ${pc.join("、")}）` : ""}。${p.label} からの差 ${signed(p.diffBase)} B（上限 ${p.limit} B）で「${p.regression}」。${p.diffRefs.map((r) => `${r.label} の ${grouped(r.gzip)} B との差 ${signed(r.diff)} B（参考）`).join("。")}。`);
  return L;
}

export function render(dir, base = PAYLOAD, scope = "all") {
  const parts = [];
  const fws = scopeOf(scope);
  const f = loadF(dir);
  if (scope !== "all") {
    if (f) throw new Error(`scope ${scope} does not use an F set`);
    parts.push("### payload", ...payloadLines(readJsonl(join(dir, "payload.jsonl")), readFileSync(join(dir, "leptos-sha.txt"), "utf8").trim(), 0, base));
  }
  if (f) {
    const pf = readdirSync(dir).find((n) => /^payload-F\d+\.jsonl$/.test(n));
    const sha = existsSync(join(dir, "leptos-sha.txt")) ? readFileSync(join(dir, "leptos-sha.txt"), "utf8").trim() : undefined;
    const hp = join(dir, "F-hits.txt");
    const hits = existsSync(hp) ? Number(readFileSync(hp, "utf8").trim()) : 0;
    if (!Number.isInteger(hits) || hits < 0) throw new Error(`invalid F-hits.txt: ${readFileSync(hp, "utf8").trim()}`);
    parts.push("### 組 F", "", renderF(f, pf ? readJsonl(join(dir, pf)) : null, sha, hits, base));
  }
  const runs = loadRuns(dir);
  if (runs.length) parts.push("", "### 組 S", "", renderS(runs, fws));
  return parts.join("\n");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    const [dir, ...rest] = process.argv.slice(2);
    if (!dir) throw new Error("usage: aggregate.mjs <dir> [--payload-baseline <s52|s59>] [--scope <all|leaders>]");
    const opts = { "--payload-baseline": "s52", "--scope": "all" };
    for (let i = 0; i < rest.length; i += 2) {
      if (!Object.hasOwn(opts, rest[i]) || rest[i + 1] === undefined) throw new Error(`unexpected arguments: ${rest.join(" ")}`);
      opts[rest[i]] = rest[i + 1];
    }
    console.log(render(dir, baselineOf(opts["--payload-baseline"]), opts["--scope"]));
  } catch (e) {
    console.error(`[csr-rejudge-aggregate] ${e.message}`);
    process.exitCode = 1;
  }
}
