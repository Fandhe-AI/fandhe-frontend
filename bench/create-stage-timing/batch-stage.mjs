#!/usr/bin/env node
// 行の一括生成の経路（ADR-4）の create_op の差を段に分ける集計と判定（#4591、§67）。
//
//   node bench/create-stage-timing/batch-stage.mjs --dir <agg>
//
// <agg> の構成別 JSONL（1 行 = 1 ラン、ラウンド順。session.sh の agg/）を読む。段の判定には fandhe-base・fandhe-batch-timed・vanilla-base・vanilla-timed が要る。
// 増幅（x8）は有るものだけ使う。対はラウンド単位（同じ行番号どうし）で組み、判定の閾値・語は報告 §67.1 が正（計測の前に固定）。
// 共通の関数（符号検定・差の再現・増幅の傾き）は aggregate.mjs（§60）と同じものを使う。
import { existsSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { median, range, readJsonl } from "../stage-timing/aggregate.mjs";
import { MIN_EFFECT_MS, MIN_LAYOUT_GAP_MS, MIN_N, MIN_OP_GAP_MS, RESIDUAL_MS, amplified, fmt, gap, layoutMean, opMean, pairDiffs, sectionMeans, stageGap, summarize } from "./aggregate.mjs";
import { BATCH_SECTIONS, GROUPS } from "./batch-profile.mjs";
import { VANILLA_SECTIONS } from "./profile.mjs";

/** マークの有無による op 差の変化（(fm − vm) − (fb − vb)）の許容（ms）。超えたら段の大きさは判定に使わない。 */
export const MARK_GAP_TOL_MS = 0.03;
/** 過半の境。 */
export const SHARE_MAJORITY = 0.5;
/** 増幅の傾きの和が JS 本体の区間を超えてよい量（ms）。 */
export const SLOPE_OVER_MS = 0.03;

const mr = (v) => ({ median: median(v), range: range(v) });
const cell = (x) => `${fmt(x.median)} [${fmt(x.range[0])}, ${fmt(x.range[1])}]`;
const pct = (x) => `${fmt(x.median * 100, 1)}% [${fmt(x.range[0] * 100, 1)}%, ${fmt(x.range[1] * 100, 1)}%]`;

/** fandhe の区間を群ごとに合計した 1 op あたりの ms。 */
export function groupMeans(run) {
  const m = sectionMeans(run);
  return Object.fromEntries(Object.entries(GROUPS).map(([g, names]) => [g, names.reduce((a, n) => a + m[n], 0)]));
}

/** vanilla の区間を、fandhe と対にする 4 段へ合計する。 */
export function vanillaMeans(run) {
  const m = sectionMeans(run);
  return { gen: m.gen, build: m.build, append: m.append, fixed: m.entry + m.query + m.text_content + m.exit };
}

/** 寄与の定義（§67.1）。各 fandhe の区間はちょうど 1 つに入り、vanilla の 4 段はそれぞれ 1 つの寄与から引く。 */
export const CONTRIBS = [
  ["state", "状態の生成（action − gen）", "–", (g, v) => g.action - v.gen],
  ["fixed", "固定費（準備・キー検証・差分計算と、挿入後・後処理 − vanilla の固定費）", "(a)(f)", (g, v) => g.prep + g.rest - v.fixed],
  ["frag_plan", "fragment の作成・走査手順の平坦化", "(a)", (g) => g.frag_plan],
  ["record", "値の記録（Rust）", "(b)", (g) => g.record],
  ["encode", "連結文字列と終端の作成", "(c)", (g) => g.encode],
  ["call_args", "境界: 引数の変換", "(d1)", (g) => g.call_args],
  ["js_body", "JS 本体 − vanilla の build", "(d2)", (g, v) => g.js_body - v.build],
  ["call_ret", "境界: 戻り値の変換（配列 → Vec<Node>）", "(d3)", (g) => g.call_ret],
  ["instances", "行の実体の組み立て", "(e)", (g) => g.instances],
  ["store", "個数の確認と一覧への格納", "(f)", (g) => g.store],
  ["insert", "コンテナへの挿入 − vanilla の append", "(f)", (g, v) => g.insert - v.append],
];

/** 結論に使う 4 群（§67.1）。 */
export const VERDICT_GROUPS = [
  ["rust", "Rust 側の仕事（fragment・記録・encode・実体の組み立て・格納）", ["frag_plan", "record", "encode", "instances", "store"]],
  ["boundary", "境界（引数の変換 + 戻り値の変換）", ["call_args", "call_ret"]],
  ["js_body", "JS 本体の vanilla の build との差", ["js_body"]],
  ["other", "状態の生成・固定費・挿入", ["state", "fixed", "insert"]],
];

/** JS 本体の内訳に使う増幅（x8）。キーはファイル名の構成名。 */
export const JS_AMPS = [
  ["fandhe-batch-clonex8", "複製（cloneNode）"],
  ["fandhe-batch-appendx8", "fragment への追加（appendChild。切り離した fragment への再追加）"],
  ["fandhe-batch-walkx8", "走査（firstChild・nextSibling）と型確認（nodeType）"],
  ["fandhe-batch-writex8", "値の書き込み（substring + 切り離した Text への nodeValue）"],
];
/** 直接のマークとの突き合わせに使う増幅（任意）。最後の値は余分に行う回数（傾きの割り算に使う）。 */
export const CROSS_AMPS = [
  ["fandhe-batch-argsx64", "call_args", "引数の変換（文字列・配列の受け渡し + 境界の固定費）", 63],
  ["fandhe-batch-handlex8", "call_ret", "戻り値の変換（配列 → Vec<Node> の参照の登録 + 破棄）", 7],
];

const CROSS_JA = { agree: "一致", disagree: "食い違い", unresolvable: "突き合わせ不能" };

/**
 * 増幅（引数・戻り値）の傾きと、対応する直接のマークの区間の突き合わせ（§67.1 の (X)）。
 * 傾きが有意に正でなければ「突き合わせ不能」、有意で中央値が許容より離れていれば「食い違い」、それ以外は「一致」。
 */
export function crossRows(r) {
  return CROSS_AMPS.filter(([k]) => r[k]).map(([k, sec, label, extra]) => {
    const slope = summarize(pairDiffs(r[k], r.fb, opMean).map((x) => x / extra));
    const direct = mr(r.fm.map((run) => groupMeans(run)[sec]));
    const near = Math.abs(slope.median - direct.median) <= Math.max(MIN_EFFECT_MS, 0.5 * direct.median);
    const status = !(slope.sig && slope.range[0] > 0) ? "unresolvable" : near ? "agree" : "disagree";
    return { key: k, section: sec, label, extra, slope, direct, status };
  });
}

/** 1 ラウンドぶんの寄与。`resid` は op 差（マーク構成どうし）と寄与の合計の差。 */
export function contributions(fmRun, vmRun) {
  const g = groupMeans(fmRun);
  const v = vanillaMeans(vmRun);
  const c = Object.fromEntries(CONTRIBS.map(([k, , , f]) => [k, f(g, v)]));
  const gapM = opMean(fmRun) - opMean(vmRun);
  return { c, gapM, resid: gapM - Object.values(c).reduce((a, b) => a + b, 0) };
}

/** 割合の判定。下端 ≥ 過半の境なら majority、上端 < 過半の境なら minority、他は range。 */
export function shareVerdict(shares) {
  const r = range(shares);
  if (r[0] >= SHARE_MAJORITY) return "majority";
  if (r[1] < SHARE_MAJORITY) return "minority";
  return "range";
}

/** 読み取りの前提（§67.1 の (R0)〜(R3)）。ok でなければ段の結論は書かない。 */
export function readiness({ fb, fm, vb, vm }) {
  const reasons = [];
  const n = Math.min(fb.length, fm.length, vb.length, vm.length);
  if (n < MIN_N) reasons.push(`n = ${n} が規則の最小（${MIN_N}）に届かない`);
  const g = gap(fb, vb, opMean, MIN_OP_GAP_MS);
  if (!g.reproduced) reasons.push("op 差（fandhe-base − vanilla-base）が再現しない");
  const eff = pairDiffs(fm.slice(0, n), vm, opMean).map((x, k) => x - (opMean(fb[k]) - opMean(vb[k])));
  const marks = { effect: summarize(eff), tol: MARK_GAP_TOL_MS };
  if (eff.length > 0 && Math.abs(marks.effect.median) > MARK_GAP_TOL_MS) reasons.push(`マークが op 差を ${fmt(marks.effect.median)} ms 変える（許容 ${MARK_GAP_TOL_MS}）`);
  return { ok: reasons.length === 0, reasons, n, gap: g, marks };
}

/** 段の寄与・群の割合・JS 本体の内訳・突き合わせをまとめる。入力はラン配列（ラウンド順）。 */
export function analyze(r) {
  const rd = readiness(r);
  const n = Math.min(r.fm.length, r.vm.length);
  const rounds = [];
  for (let k = 0; k < n; k += 1) rounds.push(contributions(r.fm[k], r.vm[k]));
  const usable = rounds.filter((x) => x.gapM > 0);
  const contribs = CONTRIBS.map(([key, label, tag]) => {
    const vals = rounds.map((x) => x.c[key]);
    const sg = stageGap(vals);
    const shares = usable.map((x) => x.c[key] / x.gapM);
    return { key, label, tag, ms: sg, share: shares.length ? mr(shares) : { median: 0, range: [0, 0] }, differs: sg.differs };
  });
  const groups = VERDICT_GROUPS.map(([key, label, parts]) => {
    const vals = rounds.map((x) => parts.reduce((a, p) => a + x.c[p], 0));
    const shares = usable.map((x) => parts.reduce((a, p) => a + x.c[p], 0) / x.gapM);
    return { key, label, ms: mr(vals), share: shares.length ? mr(shares) : { median: 0, range: [0, 0] }, verdict: shares.length ? shareVerdict(shares) : "range" };
  });
  const residual = mr(rounds.map((x) => x.resid));
  const jsParts = JS_AMPS.filter(([k]) => r[k]).map(([k, label]) => ({ key: k, label, ...amplified(r[k], r.fb) }));
  const jsBody = mr(r.fm.map((run) => groupMeans(run).js_body));
  const nSlope = JS_AMPS.every(([k]) => r[k]) ? Math.min(r.fb.length, ...JS_AMPS.map(([k]) => r[k].length)) : 0;
  const slopeSum = nSlope > 0 ? mr(Array.from({ length: nSlope }, (_, k) => JS_AMPS.reduce((acc, [key]) => acc + (opMean(r[key][k]) - opMean(r.fb[k])) / 7, 0))) : null;
  const slopeExceeds = slopeSum !== null && slopeSum.median > jsBody.median + SLOPE_OVER_MS;
  const cross = crossRows(r);
  const crossDisagree = cross.some((x) => x.status === "disagree");
  let conclusion;
  if (!rd.ok) conclusion = { kind: "unverified", detail: `判定しない（未検証）: ${rd.reasons.join("、")}` };
  else if (Math.abs(residual.median) > RESIDUAL_MS) conclusion = { kind: "unverified", detail: `寄与の合計が op 差を説明しない（残差 ${fmt(residual.median)} ms > ${RESIDUAL_MS}）ため判定しない（未検証）` };
  else {
    const eff = groups.map((g) => (g.key === "boundary" && crossDisagree ? { ...g, verdict: "unverified" } : g));
    const maj = eff.filter((g) => g.verdict === "majority");
    if (maj.length > 0) conclusion = { kind: "majority", group: maj[0].key, detail: `op 差の過半は「${maj[0].label}」にある` };
    else if (eff.every((g) => g.verdict === "minority")) conclusion = { kind: "spread", detail: "どの群も op 差の半分に満たない（単一の段には集中しない）" };
    else conclusion = { kind: "range", detail: "過半を占める群は確定せず、範囲だけを書く（過半かどうかは未検証）", undecided: eff.filter((g) => g.verdict !== "minority").map((g) => g.key) };
  }
  return { rd, rounds, contribs, groups, residual, jsParts, jsBody, slopeSum, slopeExceeds, cross, crossDisagree, conclusion };
}

const VERDICT_JA = { majority: "過半を占める", minority: "半分に満たない", range: "範囲（過半かどうかは未検証）", unverified: "未検証" };

function renderCross(cross) {
  const L = ["### 直接のマークとの突き合わせ（X）", "", "| 構成 | 内容 | 傾き ms（余分 n 回で割る） | 正/負 | p | 直接のマーク ms | 判定 |", "|---|---|---|---|---|---|---|"];
  for (const x of cross) L.push(`| ${x.key} | ${x.label} | ${cell(x.slope)}（${x.extra}） | ${x.slope.pos}/${x.slope.neg} | ${fmt(x.slope.p, 4)} | ${x.section} ${cell(x.direct)} | ${CROSS_JA[x.status]} |`);
  L.push("", "- 判定: 傾きが有意に正（p < 0.05 かつ範囲の下端 > 0）でなければ「突き合わせ不能」（一致とは書かない）。有意で、中央値の差が max(0.014, マークの 50%) を超えれば「食い違い」で、境界の群を未検証にする。それ以外は「一致」。", "");
  return L;
}

/** vanilla が無いとき（突き合わせだけの構成）は、マークの費用と突き合わせだけを出す。 */
function renderPartial(r) {
  const mc = summarize(pairDiffs(r.fm, r.fb, opMean));
  const L = ["> vanilla の構成が無いため、段の寄与と結論は出さない。", "", "### マークの費用（M）", "", `- fandhe: マーク構成 − base（plain）の op = ${cell(mc)} ms`, ""];
  return [...L, ...renderCross(crossRows(r))].join("\n");
}

export function render(r) {
  if (!r.vb || !r.vm) return renderPartial(r);
  const a = analyze(r);
  const L = [];
  const n = a.rd.n;
  if (n < MIN_N) L.push(`> 注意: 対の数が ${n} で、規則の最小（2 セッション・n=${MIN_N}）に届かない。以下は参考値で、段の結論は書かない。`, "");
  const g = a.rd.gap;
  const gl = gap(r.fb, r.vb, layoutMean, MIN_LAYOUT_GAP_MS);
  L.push("### 差の再現（G）", "");
  L.push(`- create_op: fandhe-base − vanilla-base = ${cell(g)} ms、正 ${g.pos} / 負 ${g.neg} / n ${g.n}、p = ${fmt(g.p, 4)}。` + (g.reproduced ? "再現した。" : "再現しない（段の結論は書かない）。"));
  L.push(`- create の layout_ms: ${cell(gl)} ms、正 ${gl.pos} / 負 ${gl.neg}、p = ${fmt(gl.p, 4)}（参考。本節は op 側だけを判定する）`, "");
  const mc = summarize(pairDiffs(r.fm, r.fb, opMean));
  const vc = summarize(pairDiffs(r.vm, r.vb, opMean));
  L.push("### マークの費用（M）", "");
  L.push(`- fandhe: マーク構成 − base（plain）の op = ${cell(mc)} ms、vanilla: ${cell(vc)} ms`);
  L.push(`- マークによる op 差の変化 (fm − vm) − (fb − vb) = ${cell(a.rd.marks.effect)} ms（許容 ±${MARK_GAP_TOL_MS}）。` + (Math.abs(a.rd.marks.effect.median) <= MARK_GAP_TOL_MS ? "許容内。段の大きさを判定に使う。" : "許容を超えた。段の大きさは判定に使わない。"), "");
  const fSec = BATCH_SECTIONS.map((s) => [s, mr(r.fm.map((run) => sectionMeans(run)[s]))]);
  const vSec = VANILLA_SECTIONS.map((s) => [s, mr(r.vm.map((run) => sectionMeans(run)[s]))]);
  L.push("### 区間（1 op あたり ms、中央値 [範囲]）", "", "| fandhe の区間 | ms |", "|---|---|", ...fSec.map(([s, x]) => `| ${s} | ${cell(x)} |`), "");
  L.push("| vanilla の区間 | ms |", "|---|---|", ...vSec.map(([s, x]) => `| ${s} | ${cell(x)} |`), "");
  const gm = r.fm.map(groupMeans);
  const vm = r.vm.map(vanillaMeans);
  const sum = (o, ks) => ks.reduce((x, k) => x + o[k], 0);
  const rows6 = [
    ["(a) 準備・キー検証・差分計算・fragment", gm.map((x) => sum(x, ["prep", "frag_plan"])), "固定費の一部"],
    ["(b) 値の記録", gm.map((x) => x.record), "（無し）"],
    ["(c) encode", gm.map((x) => x.encode), "（無し）"],
    ["(d) 境界と JS 本体", gm.map((x) => sum(x, ["call_args", "js_body", "call_ret"])), "build"],
    ["(e) 行の実体の組み立て", gm.map((x) => x.instances), "（無し）"],
    ["(f) 格納・挿入・後処理", gm.map((x) => sum(x, ["store", "insert", "rest"])), "append と固定費の一部"],
    ["（状態の生成）", gm.map((x) => x.action), "gen"],
  ];
  L.push("### 依頼の段 (a)〜(f)（1 op あたり ms、中央値 [範囲]）", "", "| 段 | fandhe | vanilla の対応 |", "|---|---|---|", ...rows6.map(([k, v, c]) => `| ${k} | ${cell(mr(v))} | ${c} |`), "");
  L.push(`- vanilla の対応する段の合計: gen ${cell(mr(vm.map((x) => x.gen)))}、build ${cell(mr(vm.map((x) => x.build)))}、append ${cell(mr(vm.map((x) => x.append)))}、固定費 ${cell(mr(vm.map((x) => x.fixed)))}`, "");
  L.push("### 段の寄与（S。op 差（マーク構成どうし）への寄与、fandhe − vanilla）", "", "| 寄与 | 段 | ms 中央値 [範囲] | 正/負 | p | 判定 | op 差への割合 |", "|---|---|---|---|---|---|---|");
  for (const c of a.contribs) L.push(`| ${c.label} | ${c.tag} | ${cell(c.ms)} | ${c.ms.pos}/${c.ms.neg} | ${fmt(c.ms.p, 4)} | ${c.ms.n < MIN_N ? "未検証（n 不足）" : c.differs ? (c.ms.median > 0 ? "差あり（fandhe が大きい）" : "差あり（fandhe が小さい）") : "差なし"} | ${pct(c.share)} |`);
  L.push("", `- マーク構成どうしの op 差と寄与の合計の残差: ${cell(a.residual)} ms（|中央値| ≤ ${RESIDUAL_MS} なら説明済み）`, "");
  L.push("### 群ごとの割合（結論に使う）", "", "| 群 | ms 中央値 [範囲] | op 差への割合 | 判定 |", "|---|---|---|---|");
  for (const x of a.groups) {
    const v = x.key === "boundary" && a.crossDisagree ? "unverified" : x.verdict;
    L.push(`| ${x.label} | ${cell(x.ms)} | ${pct(x.share)} | ${VERDICT_JA[v]} |`);
  }
  L.push("", `- 結論（${a.conclusion.kind}）: ${a.conclusion.detail}`, "");
  if (a.jsParts.length > 0) {
    L.push("### JS 本体の内訳（C。増幅の傾き (x8 − base) / 7、1 op あたり。上限の目安）", "", "| 構成 | 内容 | ms 中央値 [範囲] | 正/負 | p | 判定 |", "|---|---|---|---|---|---|");
    for (const p of a.jsParts) L.push(`| ${p.key} | ${p.label} | ${cell(p)} | ${p.pos}/${p.neg} | ${fmt(p.p, 4)} | ${p.promising ? "見込みあり（上限の目安）" : "見込みなし"} |`);
    L.push("", `- JS 本体の区間（js_body）: ${cell(a.jsBody)} ms`);
    if (a.slopeSum) L.push(`- 4 つの傾きの和: ${cell(a.slopeSum)} ms。` + (a.slopeExceeds ? `js_body を ${SLOPE_OVER_MS} ms 超えて上回る。増幅は上限として読み、内訳は大きさの順序だけを使う。` : `js_body − 傾きの和 = ${fmt(a.jsBody.median - a.slopeSum.median)} ms が残り（ループ・配列・走査状態の管理ほか）。`));
    L.push("");
  }
  if (a.cross.length > 0) L.push(...renderCross(a.cross));
  return L.join("\n");
}

const FILES = {
  fb: "fandhe-base-plain",
  fm: "fandhe-batch-timed-marks",
  vb: "vanilla-base-plain",
  vm: "vanilla-timed-marks",
  ...Object.fromEntries([...JS_AMPS.map(([k]) => k), ...CROSS_AMPS.map(([k]) => k)].map((k) => [k, `${k}-plain`])),
};

/** `dir` の JSONL を読む。fandhe-base とマーク構成は必須（vanilla が無ければ突き合わせだけ出す）、増幅は有るものだけ。 */
export function load(dir) {
  const out = {};
  for (const [k, name] of Object.entries(FILES)) {
    const f = join(dir, `${name}.jsonl`);
    if (existsSync(f)) out[k] = readJsonl(f);
  }
  for (const k of ["fb", "fm"]) if (!out[k]) throw new Error(`${FILES[k]}.jsonl is required`);
  return out;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    if (process.argv[2] !== "--dir" || process.argv[3] === undefined) throw new Error("usage: --dir <agg>");
    console.log(render(load(process.argv[3])));
  } catch (e) {
    console.error(`[batch-stage] ${e.message}`);
    process.exitCode = 1;
  }
}
