#!/usr/bin/env node
// create の後の GC の重なりの原因の確保の特定（段階 2）の判定。規則は docs/reports/perf-baseline-2026-12-create-marking-stage2.md（§68.10 以降）が正。
//
//   node bench/create-marking/stage2/judge.mjs --dir <agg> [--relaxed]          判定の markdown を出す（状態は標準エラーの status=）。構成・ランの妥当性・長さを検査し、合わなければ終了コード 1。--relaxed は規則を緩めた実行の印
//   node bench/create-marking/stage2/judge.mjs --check-session <fb-plain> <vb-plain> <fb-trace> <vb-trace>   1 セッション分の元の差の再現（§68.14）。再現しなければ終了コード 1
//   node bench/create-marking/stage2/judge.mjs --validate <file> <構成名> <plain|trace>                       無効ランなら終了コード 1
//
// <agg> には <構成>-trace.jsonl と fandhe-base・vanilla-base の <構成>-plain.jsonl（1 行 = 1 ラン、セッション・ラウンド順）を置く。値は「layout の窓で GC が重なった反復の数（/100）」。
import { fileURLToPath } from "node:url";
import { mean, median, readJsonl } from "../../stage-timing/aggregate.mjs";
import { fmt, layoutMean, signTest } from "../../create-stage-timing/aggregate.mjs";
import { chromeMajor, hits, invalidReason as stage1Invalid } from "../marking-cause.mjs";

/** 重なり率の差の下限（pt）。段階 1 の差 29.0 pt の約 17%。§68.14。 */
export const MIN_EFFECT_PT = 5;
/** 元の差（fandhe-base − vanilla-base）が各ラウンドで満たすべき重なり率の下限（pt）。段階 1 の (R) のしきい値と同じ。 */
export const MIN_BASE_GAP_PT = 10;
/** layout の窓・layout_ms の差のしきい値（ms）。段階 1 の (G1)(G2) と同じ。 */
export const MIN_GAP_MS = 0.05;
/** 判定に要る対の数（2 セッション × 8 ラウンド）。 */
export const MIN_N = 16;
export const ALPHA = 0.05;
/** A/A（fandhe-keep3 − fandhe-base）の差の許容（pt）。これ以上で有意なら、パッチの機構が重なりを変えている。 */
export const MAX_AA_PT = 5;

export const TRACE_CONFIGS = [
  "fandhe-base", "fandhe-keep3", "fandhe-noroot", "fandhe-notext", "fandhe-noret", "fandhe-noout", "fandhe-nowrap",
  "vanilla-base", "vanilla-addwrap", "vanilla-addtable", "vanilla-addout", "vanilla-addstr",
];
/** plain で採る構成（元の差の (G1) だけに使う）。 */
export const PLAIN_CONFIGS = ["fandhe-base", "vanilla-base"];

/**
 * 主要な対比（Holm の家族）。a − b の符号の期待 dir（-1: 外すと下がる、+1: 足すと上がる）。
 * needs: 比較相手が元の構成でない対比（条件つき）が「寄与あり」になるために、同時に期待の向きで p < 0.05 かつ
 * MIN_EFFECT_PT 以上を満たすべき、元の構成との対（REFERENCES の id。家族に足さない。§68.14）。
 */
export const CONTRASTS = [
  { id: "C1", a: "fandhe-noroot", b: "fandhe-base", dir: -1, label: "根の参照を持ち帰らない（K1）" },
  { id: "C2", a: "fandhe-notext", b: "fandhe-base", dir: -1, label: "Text の参照を持ち帰らない（K3）" },
  { id: "C3", a: "fandhe-noret", b: "fandhe-base", dir: -1, label: "根・Text とも持ち帰らない（K1+K3、表のスロット）" },
  { id: "C4", a: "fandhe-noout", b: "fandhe-noret", dir: -1, needs: "R1", label: "返す配列も作らない（K5、スロットなしの条件で）" },
  { id: "C5", a: "vanilla-addwrap", b: "vanilla-base", dir: 1, label: "vanilla へ Text の wrapper の生成を足す（K6）" },
  { id: "C6", a: "vanilla-addout", b: "vanilla-base", dir: 1, label: "vanilla へ 3 要素 × 行数の配列を足す（K5）" },
  { id: "C7", a: "vanilla-addstr", b: "vanilla-base", dir: 1, label: "vanilla へ連結した 1 本の復号文字列を足す（K2）" },
  { id: "C8", a: "vanilla-addtable", b: "vanilla-addwrap", dir: 1, needs: "R2", label: "vanilla へ externref 表への登録を足す（K1+K3、wrapper がある条件で）" },
  { id: "C9", a: "fandhe-nowrap", b: "fandhe-noret", dir: -1, needs: "R3", label: "Text を作らず td の textContent で書く（K6、参照を持ち帰らない条件で）" },
];
/** 参考の対比（家族に含めず、調整せず、単位の結論には条件としてだけ使う）。 */
export const REFERENCES = [
  { id: "R1", a: "fandhe-noout", b: "fandhe-base", dir: -1, label: "C4 の元の構成との対（K1+K3+K5 の合計）" },
  { id: "R2", a: "vanilla-addtable", b: "vanilla-base", dir: 1, label: "C8 の元の構成との対（K6+K1+K3 の合計）" },
  { id: "R3", a: "fandhe-nowrap", b: "fandhe-base", dir: -1, label: "C9 の元の構成との対（K1+K3+K6 の合計）" },
  { id: "R4", a: "fandhe-keep3", b: "fandhe-base", dir: 0, label: "A/A（パッチの機構。動作は元と同じ）" },
  { id: "R5", a: "fandhe-base", b: "vanilla-base", dir: 1, label: "元の差" },
];

/** 単位ごとの結論の対応。remove・add は対比 id（無ければ null）。 */
export const UNITS = [
  { id: "slots", label: "K1+K3 表のスロット", remove: "C3", add: "C8" },
  { id: "K1", label: "K1 行の根の参照", remove: "C1", add: null },
  { id: "K3", label: "K3 Text の参照", remove: "C2", add: null },
  { id: "K2", label: "K2 境界を越える文字列", remove: null, add: "C7" },
  { id: "K5", label: "K5 JS の返す配列", remove: "C4", add: "C6" },
  { id: "K6", label: "K6 JS の走査による wrapper の生成（新規）", remove: "C9", add: "C5" },
];

const rate = hits("lay", "gc_n");
const rateInc = hits("lay", "gc_inc");
const rateOp = hits("op", "gc_n");
const layMs = (run) => mean(run.rows.map((r) => r.lay.len_us)) / 1000;
const plainMs = (run) => layoutMean(run);

/** 無効の理由（有効なら null）。plain・trace の検証は段階 1（marking-cause.mjs）と同じ。 */
export function invalidReason(runs, name, mode) {
  if (mode === "plain" ? !PLAIN_CONFIGS.includes(name) : !TRACE_CONFIGS.includes(name)) return `unknown config ${name} for ${mode}`;
  const reason = stage1Invalid(runs, name, mode);
  if (reason !== null) return reason;
  if (mode === "plain") {
    // plain のランは版を notes に「chrome 155.…」と残す。
    const major = /^chrome (\d+)\./.exec(String(runs[0].notes ?? ""))?.[1];
    return major === chromeMajor() ? null : `chrome in notes (${runs[0].notes}) is not ${chromeMajor()}`;
  }
  const m = runs[0].mstart;
  const ok = m && ["n_total", "n_op", "n_lay", "n_other", "n_cppgc", "range_us"].every((k) => Number.isFinite(m[k])) && m.n_op + m.n_lay + m.n_other === m.n_total;
  return ok ? null : "marking start counts are missing or inconsistent";
}

/** ラン列の長さがすべて等しいことを確かめる。違えば対がずれているので、短い方へ切り詰めずエラーにする。lists = [名前, ラン列] の列。 */
function assertSameLength(lists) {
  if (new Set(lists.map(([, a]) => a?.length ?? 0)).size > 1) throw new Error(`run counts differ: ${lists.map(([k, a]) => `${k}=${a?.length ?? 0}`).join(", ")}`);
}

/** --dir の入力の問題（空なら合格）。全ランを、計測中と同じ条件（構成名の印・妥当性・Chrome の版）で検査する。 */
export function inputProblems(runs, plain) {
  const out = [];
  for (const [mode, set] of [["trace", runs], ["plain", plain]]) {
    for (const [name, list] of Object.entries(set)) {
      list.forEach((run, i) => {
        const reason = invalidReason([run], name, mode);
        if (reason) out.push(`${name}-${mode} run ${i + 1}: ${reason}`);
      });
    }
  }
  return out;
}

function pairs(a, b, pick) {
  assertSameLength([["a", a], ["b", b]]);
  return Array.from({ length: a.length }, (_, i) => pick(a[i]) - pick(b[i]));
}

/** Holm 法の調整 p 値（入力順を保つ）。 */
export function holm(ps) {
  const idx = ps.map((p, i) => [p, i]).sort((x, y) => x[0] - y[0]);
  const adj = new Array(ps.length);
  let run = 0;
  idx.forEach(([p, i], r) => {
    run = Math.max(run, Math.min(1, (ps.length - r) * p));
    adj[i] = run;
  });
  return adj;
}

/** 1 セッション（または全体）の元の差の再現。(G1) plain の layout_ms、(G2) trace の窓、(R) 重なり率。§68.14。 */
export function baseGap({ fbPlain, vbPlain, fbTrace, vbTrace }) {
  assertSameLength(Object.entries({ fbPlain, vbPlain, fbTrace, vbTrace }));
  const g1 = pairs(fbPlain, vbPlain, plainMs);
  const g2 = pairs(fbTrace, vbTrace, layMs);
  const r = pairs(fbTrace, vbTrace, rate);
  const ms = (d) => d.length > 0 && d.every((x) => x > 0) && median(d) >= MIN_GAP_MS;
  const out = { g1: ms(g1), g2: ms(g2), r: r.length > 0 && r.every((x) => x >= MIN_BASE_GAP_PT), n: r.length, g1Median: median(g1), g2Median: median(g2), rMin: Math.min(...r) };
  out.ok = out.g1 && out.g2 && out.r;
  return out;
}

/** marking の開始回数の差（参考値。判定に使わない）。回数の差か時機の差かの読みは §68.14 の規則による。 */
function startsDiff(ra, rb, rateD, dir) {
  const d = (k) => median(pairs(ra, rb, (r) => r.mstart[k]));
  const tot = d("n_total");
  const den = Math.max(median(ra.map((r) => r.mstart.n_total)), median(rb.map((r) => r.mstart.n_total)), 1);
  const rel = Math.abs(tot) / den;
  const rm = median(rateD);
  const same = tot * rm > 0;
  const reading = rel >= 0.25 ? (same ? "回数の差を伴う" : "回数は逆向き（回数の差では説明できない）") : rel < 0.1 ? "回数は同程度（時機の差）" : "どちらとも言えない";
  return { total: tot, op: d("n_op"), lay: d("n_lay"), other: d("n_other"), rel, reading, dir };
}

const verdictOf = (c, median, adjP) => {
  const eff = median * c.dir;
  if (adjP >= ALPHA) return "none";
  if (eff >= MIN_EFFECT_PT) return "yes";
  if (eff <= -MIN_EFFECT_PT) return "rev";
  return "sub";
};

/** 判定。runs = trace の構成名 → ラン列、plain = plain の構成名 → ラン列（セッション・ラウンド順）。 */
export function judge(runs, plain) {
  assertSameLength([...TRACE_CONFIGS.map((c) => [`${c}-trace`, runs[c]]), ...PLAIN_CONFIGS.map((c) => [`${c}-plain`, plain[c]])]);
  const n = runs[TRACE_CONFIGS[0]]?.length ?? 0;
  const out = { n };
  if (n < MIN_N) return { ...out, status: "undecided" };
  out.gap = baseGap({ fbPlain: plain["fandhe-base"], vbPlain: plain["vanilla-base"], fbTrace: runs["fandhe-base"], vbTrace: runs["vanilla-base"] });
  const gapD = pairs(runs["fandhe-base"], runs["vanilla-base"], rate);
  out.base = { median: median(gapD), range: [Math.min(...gapD), Math.max(...gapD)] };
  const aaD = pairs(runs["fandhe-keep3"], runs["fandhe-base"], rate);
  const aa = signTest(aaD);
  out.aa = { ...aa, median: median(aaD), range: [Math.min(...aaD), Math.max(...aaD)] };
  out.aaOk = !(aa.p < ALPHA && Math.abs(out.aa.median) >= MAX_AA_PT);
  const calc = (c) => {
    const d = pairs(runs[c.a], runs[c.b], rate);
    const st = signTest(d);
    const share = d.map((x, i) => (x * c.dir) / gapD[i]);
    const msD = pairs(runs[c.a], runs[c.b], layMs);
    const ms = signTest(msD);
    return { ...c, median: median(d), range: [Math.min(...d), Math.max(...d)], ...st, share: { median: median(share), range: [Math.min(...share), Math.max(...share)] },
      starts: startsDiff(runs[c.a], runs[c.b], d, c.dir),
      ms: { median: median(msD), p: ms.p, pos: ms.pos, neg: ms.neg, kind: ms.p < ALPHA && Math.abs(median(msD)) >= MIN_GAP_MS ? (median(msD) * c.dir > 0 ? "あり" : "逆向き") : "なし" }, inc: median(pairs(runs[c.a], runs[c.b], rateInc)), op: median(pairs(runs[c.a], runs[c.b], rateOp)) };
  };
  out.contrasts = CONTRASTS.map(calc);
  out.refs = REFERENCES.map(calc);
  const adj = holm(out.contrasts.map((c) => c.p));
  const refById = Object.fromEntries(out.refs.map((r) => [r.id, r]));
  // 元の構成との対が、期待の向きで p < 0.05 かつ MIN_EFFECT_PT 以上か（調整しない。家族に含めない）。
  const refOk = (r) => r.p < ALPHA && r.median * r.dir >= MIN_EFFECT_PT;
  out.contrasts.forEach((c, i) => {
    c.adjP = adj[i];
    c.verdict = verdictOf(c, c.median, c.adjP);
    if (c.needs) {
      c.needsOk = refOk(refById[c.needs]);
      if (c.verdict === "yes" && !c.needsOk) c.verdict = "needs";
    }
  });
  const byId = Object.fromEntries(out.contrasts.map((c) => [c.id, c]));
  out.units = UNITS.map((u) => {
    const sides = [u.remove, u.add].filter(Boolean).map((id) => byId[id].verdict);
    const yes = sides.filter((v) => v === "yes").length;
    const rev = sides.includes("rev");
    const kind = rev ? "split" : sides.length === 2 ? (yes === 2 ? "attributed" : yes === 1 ? "one-side" : "none") : yes === 1 ? "single-side" : "none";
    return { ...u, kind, sides };
  });
  // 割合の合計（K1・K3 は表のスロットの内訳なので数えない）。寄与ありの側の中央値の平均を単位ごとに出して足す。
  const shareOf = (u) => {
    const v = [u.remove, u.add].filter((id) => id && byId[id].verdict === "yes").map((id) => byId[id].share.median);
    return v.length === 0 ? null : v.reduce((a, b) => a + b, 0) / v.length;
  };
  const shares = out.units.filter((u) => !["K1", "K3"].includes(u.id)).map(shareOf).filter((x) => x !== null);
  out.shareTotal = shares.length === 0 ? null : shares.reduce((a, b) => a + b, 0);
  out.slotsNonlinear = byId.C3.verdict === "yes" && byId.C1.verdict !== "yes" && byId.C2.verdict !== "yes";
  out.startsByConfig = Object.fromEntries(TRACE_CONFIGS.map((c) => [c, Object.fromEntries(["n_total", "n_op", "n_lay", "n_other", "n_cppgc", "range_us"].map((k) => [k, median(runs[c].map((r) => r.mstart[k]))]))]));
  out.mem = TRACE_CONFIGS.filter((c) => c.startsWith("fandhe")).reduce((s, c) => s + runs[c].flatMap((x) => x.mem ?? []).reduce((a, m) => a + m, 0), 0);
  if (!out.gap.ok) out.status = "gap-lost";
  else if (!out.aaOk) out.status = "control-invalid";
  else {
    const att = out.units.filter((u) => u.kind === "attributed").length;
    const partial = out.units.filter((u) => u.kind === "one-side" || u.kind === "single-side").length;
    const split = out.units.filter((u) => u.kind === "split").length;
    out.status = att === 1 ? "single" : att >= 2 ? "multi" : partial > 0 ? "partial" : split > 0 ? "split" : "none";
  }
  return out;
}

const cell = (s, d = 1) => `${fmt(s.median, d)} [${fmt(s.range[0], d)}, ${fmt(s.range[1], d)}]`;
const VERDICT = { yes: "寄与あり", rev: "逆向き", sub: "しきい値未満", none: "差なし", needs: "元の構成との対が条件を満たさない" };
const KIND = { attributed: "帰属（両側）", "one-side": "片側のみ（未確定）", "single-side": "片側のみ（もう一方は構成できない。未確定）", none: "寄与は検出されない", split: "向きが割れた（未検証）" };
const CONCLUSION = {
  single: "帰属は 1 つ。元の差に対する割合を併記する。主因とは書かず、片側のみの単位と割合の合計も併記する。",
  multi: "帰属は 2 つ以上。主因を 1 つに決めず、すべて割合つきで挙げる。",
  partial: "両側がそろう帰属はなく、片側のみの単位がある。未確定として挙げる。",
  split: "向きが割れた単位がある。未検証。",
  none: "どの構成でも重なり率は 6 pt 以上は変わらなかった。確保量への寄与がないとは限らない（周期が変わらないだけの可能性がある。§68.17）。K 以外の要因（§68.16）を次の候補にする。",
  "gap-lost": "元の差（G1・G2・R）が全体で再現しない。段階 2 は未検証。",
  "control-invalid": "A/A の差が許容を超えた。パッチの機構そのものが重なりを変えているので、fandhe 側の結論は製品の fandhe へ読み替えない（未検証）。vanilla 側の対比だけを参考として読む。",
};

export function render(j) {
  if (j.status === "undecided") return `n（対の数）= ${j.n}\n\n- 判定: n=${j.n} < ${MIN_N}。未完・未検証（値を判定に使わない）。`;
  const L = [`n（対の数）= ${j.n}`, ""];
  L.push(`- 元の差（fandhe-base − vanilla-base）: 重なり ${cell(j.base)} pt、(G1) plain の layout_ms 中央値 ${fmt(j.gap.g1Median)} ms（${j.gap.g1 ? "全ラウンド正で再現" : "再現しない"}）、(G2) trace の窓 ${fmt(j.gap.g2Median)} ms（${j.gap.g2 ? "再現" : "再現しない"}）、(R) 全ラウンド ${MIN_BASE_GAP_PT} pt 以上: ${j.gap.r ? "再現" : `再現しない（最小 ${j.gap.rMin} pt）`}。`);
  L.push(`- A/A（fandhe-keep3 − fandhe-base）: ${cell(j.aa)} pt（正 ${j.aa.pos} / 負 ${j.aa.neg}、p=${fmt(j.aa.p, 4)}）。${j.aaOk ? "許容内。" : `許容（${MAX_AA_PT} pt）を超えた。`}`);
  L.push(`- 結論: ${CONCLUSION[j.status]}`, "");
  L.push("| 対比 | 差 a − b（pt）中央値 [範囲] | 正/負 | p | Holm 調整 p | 期待 | 判定 | 元の差に対する割合（中央値 [範囲]） | layout の窓の差 ms（中央値、p、G2 の基準。参考） |", "|---|---|---|---|---|---|---|---|---|");
  for (const c of j.contrasts) L.push(`| ${c.id}${c.needs ? `（条件つき。元の構成との対 ${c.needs}: ${c.needsOk ? "条件を満たす" : "満たさない"}）` : ""} ${c.a} − ${c.b}: ${c.label} | ${cell(c)} | ${c.pos}/${c.neg} | ${fmt(c.p, 4)} | ${fmt(c.adjP, 4)} | ${c.dir < 0 ? "下がる" : "上がる"} | ${VERDICT[c.verdict]} | ${cell(c.share, 2)} | ${fmt(c.ms.median)}（p=${fmt(c.ms.p, 4)}、${c.ms.kind}） |`);
  L.push("", "| 単位 | 外す側 | 足す側 | 結論 |", "|---|---|---|---|");
  const byId = Object.fromEntries(j.contrasts.map((c) => [c.id, c]));
  for (const u of j.units) L.push(`| ${u.label} | ${u.remove ? `${u.remove}: ${VERDICT[byId[u.remove].verdict]}` : "構成できない"} | ${u.add ? `${u.add}: ${VERDICT[byId[u.add].verdict]}` : "構成できない"} | ${KIND[u.kind]} |`);
  if (j.shareTotal !== null) L.push("", `- 寄与ありの単位の割合の合計（K1・K3 を除く）: ${fmt(j.shareTotal * 100, 0)}%。${j.shareTotal < 0.7 || j.shareTotal > 1.3 ? "70〜130% の外: 相互作用または K 以外の寄与がありうる。説明済みの割合は未検証。" : "70〜130% の内。"}`);
  if (j.slotsNonlinear) L.push("- C3 は寄与ありだが C1・C2 はどちらも寄与ありでない: 表のスロットの個数に依存して効く可能性があるので、K1・K3 の単独の結論は書かない。");
  L.push("", "参考の対比（家族に含めず、単位の結論に使わない）:", "", "| 対比 | 差（pt）中央値 [範囲] | 正/負 | p |", "|---|---|---|---|");
  for (const r of j.refs) L.push(`| ${r.id} ${r.a} − ${r.b}: ${r.label} | ${cell(r)} | ${r.pos}/${r.neg} | ${fmt(r.p, 4)} |`);
  L.push("", "| 対比 | gc_inc の重なり反復の差（pt、中央値） | op の窓の重なり反復の差（pt、中央値） |", "|---|---|---|");
  for (const c of j.contrasts) L.push(`| ${c.id} | ${fmt(c.inc, 1)} | ${fmt(c.op, 1)} |`);
  L.push("", "marking の開始回数（参考値。判定に使わない。1 ラン = 計測した 100 反復の全区間、中央値）:", "", "| 構成 | 開始回数 | op の窓 | layout の窓 | それ以外 | Oilpan の開始 | 範囲の長さ（s） |", "|---|---|---|---|---|---|---|");
  for (const [c, m] of Object.entries(j.startsByConfig)) L.push(`| ${c} | ${fmt(m.n_total, 1)} | ${fmt(m.n_op, 1)} | ${fmt(m.n_lay, 1)} | ${fmt(m.n_other, 1)} | ${fmt(m.n_cppgc, 1)} | ${fmt(m.range_us / 1e6, 2)} |`);
  L.push("", "| 対比 | 開始回数の差 | op の窓 | layout の窓 | それ以外 | 開始回数の差 ÷ 多い方（絶対値） | 読み（重なり率の差が寄与ありのときだけ使う） |", "|---|---|---|---|---|---|---|");
  for (const c of [...j.contrasts, ...j.refs.filter((r) => r.id === "R5")]) L.push(`| ${c.id} | ${fmt(c.starts.total, 1)} | ${fmt(c.starts.op, 1)} | ${fmt(c.starts.lay, 1)} | ${fmt(c.starts.other, 1)} | ${fmt(c.starts.rel, 2)} | ${c.starts.reading} |`);
  const lines = [];
  const r5 = j.refs.find((r) => r.id === "R5");
  lines.push(`元の差: ${r5.starts.reading}（開始回数の差 ${fmt(r5.starts.total, 1)}、layout の窓 ${fmt(r5.starts.lay, 1)}）`);
  for (const u of j.units) for (const id of [u.remove, u.add].filter(Boolean)) if (byId[id].verdict === "yes") lines.push(`${u.label}（${id}）: ${byId[id].starts.reading}`);
  L.push("", "- 回数の差か時機の差か（寄与ありの対比と元の差だけ。開始回数の差が多い方の 10% 未満なら同程度、25% 以上なら回数の差を境にする）: " + lines.join("。 "));
  L.push("", j.mem === 0 ? "- wasm メモリの伸長: 全構成の計測した反復で 0 ページ（K4 は起きていない）。" : `- wasm メモリの伸長: 全構成の合計で ${j.mem} ページ。K4 を対象外とした前提が崩れたので、K4 は未検証。`);
  return L.join("\n");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    const a = process.argv.slice(2);
    if (a[0] === "--validate") {
      const reason = invalidReason(readJsonl(a[1]), a[2], a[3]);
      if (reason) {
        console.error(`[marking-stage2] ${reason}`);
        process.exitCode = 1;
      }
    } else if (a[0] === "--check-session") {
      const [fbPlain, vbPlain, fbTrace, vbTrace] = a.slice(1, 5).map(readJsonl);
      const r = baseGap({ fbPlain, vbPlain, fbTrace, vbTrace });
      console.error(`[marking-stage2] base gap over ${r.n} rounds: G1 ${fmt(r.g1Median)} ms (${r.g1}), G2 ${fmt(r.g2Median)} ms (${r.g2}), R min ${r.rMin} pt (${r.r})`);
      if (!r.ok) process.exitCode = 1;
    } else if (a[0] === "--dir") {
      const runs = Object.fromEntries(TRACE_CONFIGS.map((c) => [c, readJsonl(`${a[1]}/${c}-trace.jsonl`)]));
      const plain = Object.fromEntries(PLAIN_CONFIGS.map((c) => [c, readJsonl(`${a[1]}/${c}-plain.jsonl`)]));
      const problems = inputProblems(runs, plain);
      if (problems.length > 0) throw new Error(`invalid input (${problems.length}): ${problems.slice(0, 5).join("; ")}`);
      const j = judge(runs, plain);
      const relaxed = a.includes("--relaxed") || process.env.MARKING_CHROME_MAJOR;
      if (!relaxed && j.n > MIN_N) throw new Error(`n=${j.n}, more than the fixed ${MIN_N} (2 sessions of 8 rounds)`);
      if (relaxed) console.log("**RELAXED: 規則を緩めた実行（手元の動作確認）で、計測ではない。以下の値を判定に使わない。**\n");
      console.log(render(j));
      console.error(`[marking-stage2] status=${j.status} n=${j.n}`);
      const chromes = new Set(Object.values(runs).flat().map((x) => String(x.chrome ?? "")));
      console.log(`\n- Chrome: ${[...chromes].join("、")}`);
    } else throw new Error("usage: --dir <agg> [--relaxed] | --check-session <fb-plain> <vb-plain> <fb-trace> <vb-trace> | --validate <file> <name> <plain|trace>");
  } catch (e) {
    console.error(`[marking-stage2] ${e.message}`);
    process.exitCode = 1;
  }
}
