#!/usr/bin/env node
// create の後の layout の差の帰属（#4573）。判定規則は docs/reports/perf-baseline-2026-12-create-layout-cause.md の §64.1 が正。
//
//   node bench/create-stage-timing/layout-cause.mjs --dir <agg>           判定の markdown を出す
//   node bench/create-stage-timing/layout-cause.mjs --validate <file> <構成名> <plain|trace|relayout>   無効ランなら終了コード 1
//
// <agg> には <構成>-<モード>.jsonl（1 行 = 1 ラン、セッション・ラウンド順）を置く。差は fandhe − vanilla（正なら fandhe が遅い）。
import { fileURLToPath } from "node:url";
import { mean, readJsonl } from "../stage-timing/aggregate.mjs";
import { fmt, layoutMean, MIN_N, pairDiffs, summarize } from "./aggregate.mjs";
import { invalidReason as plainInvalid, REPS, suffixOf } from "./validate-run.mjs";

/** §60 の計測と同じ Chrome のメジャー版。違う版のランは無効にする。 */
export const CHROME_MAJOR = "155";
/** 「差あり」の中央値の下限（ms）。MIN_LAYOUT_GAP_MS と同じ値。 */
export const MIN_GAP_MS = 0.05;
export const CATS = ["style", "layout", "gc", "other"];
const LABEL = { style: "style 再計算", layout: "layout", gc: "GC", other: "その他" };
const COUNTS = [["style_n", "UpdateLayoutTree 回数"], ["layout_n", "Layout 回数"], ["elements", "elementCount"], ["dirty", "dirtyObjects"], ["objects", "totalObjects（参考値。ページの骨格の差を含む）"]];
const GC_COUNTS = [["gc_n", "GC の区間の数（最も外側。sweep の断片も 1 つ）"], ["gc_major", "major GC のイベント数"], ["gc_minor", "minor GC のイベント数"], ["gc_inc", "incremental・marking のイベント数"], ["gc_sweep", "sweep のイベント数"]];
const WINDOWS = [["lay", "layout の窓"], ["op", "op の窓"]];

/** 差の判定。pos・neg: 差あり、sub: 有意だがしきい値未満、none: 有意でない。 */
export function judgeDiff(d) {
  const s = summarize(d);
  const kind = !s.sig ? "none" : Math.abs(s.median) < MIN_GAP_MS ? "sub" : s.median > 0 ? "pos" : "neg";
  return { ...s, kind };
}

const traceCat = (cat, win = "lay") => (run) => mean(run.rows.map((r) => r[win][`${cat}_us`])) / 1000;
const traceCount = (key, win = "lay") => (run) => mean(run.rows.map((r) => r[win][key]));
const otherThreadGc = (run) => mean(run.rows.map((r) => r.other_thread_gc_us)) / 1000;
const relayout = (run) => mean(run.rows.map((r) => r.relayout_ms));
const firstLayout = (run) => mean(run.rows.map((r) => r.layout_ms));
const diffOf = (a, b, pick) => judgeDiff(pairDiffs(a, b, pick));

/** 無効の理由（有効なら null）。plain は validate-run.mjs と同じ。 */
export function invalidReason(runs, name, mode) {
  if (mode === "plain") return plainInvalid(runs, name, mode);
  if (runs.length !== 1) return `expected 1 run, got ${runs.length}`;
  const run = runs[0];
  if (run.mode !== mode) return `mode ${run.mode} != ${mode}`;
  if (run.rows_ok !== true || run.escape_ok !== true) return "rows_ok/escape_ok is not true";
  if (run.reps !== REPS || run.rows?.length !== REPS) return `reps != ${REPS}`;
  if (!String(run.version ?? "").endsWith(suffixOf(name))) return `version ${run.version} does not end with ${suffixOf(name)}`;
  if (String(run.chrome ?? "").split(".")[0] !== CHROME_MAJOR) return `chrome ${run.chrome} is not ${CHROME_MAJOR}`;
  if (mode === "trace") {
    if (!Array.isArray(run.problems) || run.problems.length > 0) return `trace problems: ${(run.problems ?? ["missing"])[0]}`;
    const wasm = name.startsWith("fandhe");
    if (wasm && !(Array.isArray(run.mem) && run.mem.length === REPS && run.mem.every(Number.isInteger))) return "wasm memory was not read";
    if (!wasm && run.mem !== null) return "vanilla run has a memory series";
  }
  if (mode === "relayout" && !run.rows.every((r) => Number.isFinite(r.layout_ms) && Number.isFinite(r.relayout_ms))) return "relayout series is not finite";
  return null;
}

/** 窓の差・4 分類・回数・メモリ・状態の判定。runs = { plain, trace, relayout }（構成名 fb・vb・vp・vc ごと。trace は vc を使わない）。 */
export function judge(r) {
  const n = Math.min(...[r.plain.fb, r.plain.vb, r.trace.fb, r.trace.vb, r.trace.vp].map((x) => x.length));
  const out = { n };
  if (n < MIN_N) return { ...out, status: "undecided", note: `n=${n} < ${MIN_N}（未完・未検証）` };
  out.g1 = diffOf(r.plain.fb, r.plain.vb, layoutMean);
  out.g1ok = out.g1.kind === "pos";
  out.g2 = diffOf(r.trace.fb, r.trace.vb, traceCat("len"));
  out.g2ok = out.g2.kind === "pos";
  out.ratio = out.g1.median !== 0 ? out.g2.median / out.g1.median : NaN;
  out.ratioOk = out.ratio >= 0.5 && out.ratio <= 2;
  out.cats = {};
  for (const c of CATS) {
    const vb = diffOf(r.trace.fb, r.trace.vb, traceCat(c));
    const vp = diffOf(r.trace.fb, r.trace.vp, traceCat(c));
    const kinds = [vb.kind, vp.kind];
    let verdict;
    if (kinds.every((k) => k === "pos")) verdict = "pos";
    else if (kinds.every((k) => k === "neg")) verdict = "neg";
    else if (kinds.every((k) => k === "none" || k === "sub")) verdict = kinds.includes("sub") ? "sub" : "none";
    else verdict = "split";
    out.cats[c] = { vb, vp, verdict };
  }
  out.counts = Object.fromEntries(COUNTS.map(([k]) => [k, ["vb", "vp"].map((x) => {
    const d = pairDiffs(r.trace.fb, r.trace[x], traceCount(k));
    return { min: Math.min(...d), max: Math.max(...d), same: d.every((v) => v === 0) };
  })]));
  // GC はどれも帰属（status）に使わない。layout の窓の gc_n だけは (N) の結論に使い、ほかは参考値。
  const both = (pick) => [r.trace.vb, r.trace.vp].map((x) => summarize(pairDiffs(r.trace.fb, x, pick)));
  out.gcCounts = Object.fromEntries(WINDOWS.map(([w]) => [w, Object.fromEntries(GC_COUNTS.map(([k]) => [k, both(traceCount(k, w))]))]));
  out.gcDiffers = out.gcCounts.lay.gc_n.some((s) => s.sig);
  out.gcTimes = { op: both(traceCat("gc", "op")), otherThread: both(otherThreadGc) };
  if (!out.g1ok) out.status = "no-gap";
  else if (!out.g2ok) out.status = "unverified";
  else {
    const pos = CATS.filter((c) => out.cats[c].verdict === "pos");
    out.pos = pos;
    out.split = CATS.filter((c) => out.cats[c].verdict === "split");
    out.status = pos.length === 1 ? "single" : pos.length >= 2 ? "multi" : out.split.length > 0 ? "split" : "diffuse";
  }
  const mem = r.trace.fb.flatMap((x) => x.mem.map((m, i) => ({ pages: m, lay: x.rows[i].lay.len_us / 1000 })));
  const grown = mem.filter((m) => m.pages > 0);
  const rest = mem.filter((m) => m.pages === 0);
  const layOf = (a) => (a.length > 0 ? mean(a.map((m) => m.lay)) : null);
  out.mem = { total: mem.reduce((s, m) => s + m.pages, 0), grown: grown.length, layGrown: layOf(grown), layRest: layOf(rest) };
  if (out.g1ok && r.relayout) {
    const rl = r.relayout;
    const first = [diffOf(rl.fb, rl.vp, firstLayout), diffOf(rl.fb, rl.vc, firstLayout)];
    const re = [diffOf(rl.fb, rl.vp, relayout), diffOf(rl.fb, rl.vc, relayout)];
    out.relayout = { first, re };
    out.rState = !first.every((d) => d.kind === "pos") ? "unverified" : re.every((d) => d.kind === "pos") ? "persistent" : re.every((d) => d.kind === "none") ? "transient" : "unverified";
  }
  return out;
}

const cell = (s) => `${fmt(s.median)} [${fmt(s.range[0])}, ${fmt(s.range[1])}]（${s.pos}/${s.neg}、p=${fmt(s.p, 4)}）`;
const KIND = { pos: "差あり（fandhe が遅い）", neg: "差あり（fandhe が速い）", sub: "有意だがしきい値未満", none: "差なし" };

export function render(j) {
  const layText = (v) => (v === null ? "該当なし" : `${fmt(v)} ms`);
  const L = [`n（対の数）= ${j.n}`, ""];
  if (j.status === "undecided") return [...L, `- 判定: ${j.note}`].join("\n");
  L.push("| 窓 | 差 fandhe-base − vanilla-base ms 中央値 [範囲]（正/負、p） | 判定 |", "|---|---|---|");
  L.push(`| plain の layout_ms (G1) | ${cell(j.g1)} | ${KIND[j.g1.kind]} |`);
  L.push(`| trace の layout の窓 (G2) | ${cell(j.g2)} | ${KIND[j.g2.kind]}。trace/plain = ${fmt(j.ratio, 2)}（${j.ratioOk ? "0.5〜2 倍の内" : "0.5〜2 倍の外: 割合は未検証"}） |`, "");
  if (j.status === "no-gap") return [...L, "- (G1) 不成立: plain の差が再現しないので帰属は書かない。"].join("\n");
  // (G2) が不成立なら分類の時間は書かず、回数だけを出す。
  if (j.g2ok) {
    L.push("| 分類 | vanilla-base との差 | vanilla-page との差 | 帰属 |", "|---|---|---|---|");
    for (const c of CATS) {
      const x = j.cats[c];
      const v = { pos: "帰属候補", neg: "fandhe が速い", sub: "しきい値未満", none: "差なし", split: "対で割れる: 未検証" }[x.verdict];
      L.push(`| ${LABEL[c]} | ${cell(x.vb)} | ${cell(x.vp)} | ${v} |`);
    }
    L.push("");
  }
  const names = (cs) => cs.map((c) => LABEL[c]).join("・");
  if (j.status === "unverified") L.push("- (G2) 不成立: trace の窓で差が再現しないので、帰属は未検証（回数だけを読む）。");
  else if (j.status === "single") L.push(`- 帰属: ${LABEL[j.pos[0]]}。${j.ratioOk ? `窓の差に対する割合 ${fmt((j.cats[j.pos[0]].vb.median / j.g2.median) * 100, 0)}%（vanilla-base 比）。` : "割合は未検証。"}`);
  else if (j.status === "multi") L.push(`- 帰属: ${j.pos.map((c) => `${LABEL[c]}${j.ratioOk ? ` ${fmt((j.cats[c].vb.median / j.g2.median) * 100, 0)}%` : ""}`).join("・")}。主因は 1 つに決めない。`);
  else if (j.status === "split") L.push("- 帰属: 未検証（両方の対で差あり（正）になる分類がなく、対で割れた分類がある）。");
  else L.push(`- 帰属: 単一の処理に帰属できない（分散）。しきい値未満で有意な分類: ${names(CATS.filter((c) => j.cats[c].verdict === "sub")) || "なし"}。`);
  if (j.split?.length > 0) L.push(`- 対で割れた分類（未検証）: ${names(j.split)}。`);
  L.push("", "| 回数・量（fandhe − 相手の対の差の範囲） | vanilla-base | vanilla-page |", "|---|---|---|");
  for (const [k, label] of COUNTS) L.push(`| ${label} | ${j.counts[k].map((c) => (c.same ? "同じ" : `[${c.min}, ${c.max}]`)).join(" | ")} |`);
  const same = COUNTS.filter(([k]) => k !== "objects").every(([k]) => j.counts[k].every((c) => c.same));
  const gcText = j.gcDiffers ? "layout の窓の GC の区間の数に有意な差がある" : "layout の窓の GC の区間の数に有意な差はない";
  if (!same) L.push("", `- (N) style・layout の回数・量が構成間で違う。${gcText}。`);
  else L.push("", `- (N) style・layout の回数・量はそろっている。${gcText}。${j.gcDiffers ? "" : "処理の量は同じで、1 回の時間が違う。"}`);
  L.push("", "| GC（1 反復あたりの平均、fandhe − 相手） | vanilla-base | vanilla-page |", "|---|---|---|");
  for (const [w, label] of WINDOWS) for (const [k, what] of GC_COUNTS) L.push(`| ${label}: ${what} | ${j.gcCounts[w][k].map(cell).join(" | ")} |`);
  if (j.g2ok) {
    L.push(`| op の窓: GC 時間 ms | ${j.gcTimes.op.map(cell).join(" | ")} |`);
    L.push(`| layout の窓: 他スレッドの GC 時間 ms | ${j.gcTimes.otherThread.map(cell).join(" | ")} |`);
  }
  L.push("");
  L.push(j.mem.total === 0 ? "- (M) 計測した反復の wasm メモリの伸長は 0 ページ。原因から外す。" : `- (M) 伸長 ${j.mem.total} ページ（${j.mem.grown} 反復）。伸びた反復の layout の窓 ${layText(j.mem.layGrown)}、伸びなかった反復 ${layText(j.mem.layRest)}（参考値）。間接の影響は未検証。`);
  if (j.relayout) {
    L.push("", "| relayout ランの差 fandhe − 相手 | vanilla-page | vanilla-clone |", "|---|---|---|");
    L.push(`| 最初の layout_ms | ${j.relayout.first.map((d) => `${cell(d)} ${KIND[d.kind]}`).join(" | ")} |`);
    L.push(`| relayout_ms | ${j.relayout.re.map((d) => `${cell(d)} ${KIND[d.kind]}`).join(" | ")} |`);
    L.push("", { persistent: "- (R) 差は create の後に残る状態（DOM・文字列など）による。", transient: "- (R) 差は op 直後の一時的な状態に向く。機構そのものは未検証。", unverified: "- (R) 未検証（結論が割れる、または最初の layout_ms の差が再現しない）。" }[j.rState]);
  }
  return L.join("\n");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    const a = process.argv.slice(2);
    if (a[0] === "--validate") {
      const reason = invalidReason(readJsonl(a[1]), a[2], a[3]);
      if (reason) {
        console.error(`[layout-cause] ${reason}`);
        process.exitCode = 1;
      }
    } else if (a[0] === "--dir") {
      const f = (name, mode) => readJsonl(`${a[1]}/${name}-${mode}.jsonl`);
      const t = {};
      for (const [k, name] of [["fb", "fandhe-base"], ["vb", "vanilla-base"], ["vp", "vanilla-page"], ["vc", "vanilla-clone"]]) t[k] = name;
      const pick = (keys, mode) => Object.fromEntries(keys.map((k) => [k, f(t[k], mode)]));
      console.log(render(judge({ plain: pick(["fb", "vb"], "plain"), trace: pick(["fb", "vb", "vp"], "trace"), relayout: pick(["fb", "vp", "vc"], "relayout") })));
    } else throw new Error("usage: --dir <agg> | --validate <file> <name> <mode>");
  } catch (e) {
    console.error(`[layout-cause] ${e.message}`);
    process.exitCode = 1;
  }
}
