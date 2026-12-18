#!/usr/bin/env node
// clear の内訳（run.mjs --profile clear / vanilla-clear の JSONL）を markdown へ集計する（#4531）。
//
//   node bench/clear-stage-timing/aggregate.mjs --fandhe-base f --fandhe-marks f --vanilla-base f --vanilla-marks f \
//     [--vanilla-shape f] [--vanilla-clone f] [--vanilla-like f] [--vanilla-like-plain f]
//
// 各ファイルは 1 行 = 1 ラン（ラウンド順）。値は反復の平均をランごとに出し、ラウンド間の下側中央値と範囲で示す。
// 対はラウンド単位（同じ行番号どうし）で組み、正確な両側の符号検定（p < 0.05）で判定する。判定規則は報告（docs/reports/perf-baseline-2026-12-clear-stage-remeasure.md）の判定規則が正。
import { fileURLToPath } from "node:url";
import { mean, median, range, readJsonl } from "../stage-timing/aggregate.mjs";
import { SECTIONS, VANILLA_SECTIONS } from "./profile.mjs";

export const MIN_EFFECT_MS = 0.005;
export const MIN_GAP_MS = 0.03;
export const ALPHA = 0.05;
/** 判定に使う最小の対の数（2 セッション × 5 ラウンド）。符号検定の n（0 の対を除く）がこれ未満なら undecided。 */
export const MIN_N = 10;
export const IDENTITY_TOL = 0.01;
const OP = "clear";

export const fmt = (x, d = 3) => x.toFixed(d);
export const opMean = (run) => mean(run.ops[OP].op_ms);

/** 区間ごとの反復平均（ms）。 */
export function sectionMeans(run) {
  const t = run.ops[OP].t;
  return Object.fromEntries(run.sections.map((n, s) => [n, mean(t.map((r) => r[s]))]));
}

/** 区間の合計が op 平均から tol（割合）以内か。 */
export function identityOk(run, tol = IDENTITY_TOL) {
  const sum = Object.values(sectionMeans(run)).reduce((a, b) => a + b, 0);
  const op = opMean(run);
  return Math.abs(sum - op) <= tol * op;
}

/** 正確な両側の符号検定。0 の対は除く。 */
export function signTest(d) {
  const nz = d.filter((x) => x !== 0);
  const pos = nz.filter((x) => x > 0).length;
  const neg = nz.length - pos;
  const n = nz.length;
  if (n === 0) return { n: 0, pos: 0, neg: 0, p: 1 };
  const k = Math.max(pos, neg);
  let tail = 0;
  // C(n, i) を漸化式で出す（n は小さい）。
  let c = 1;
  const comb = [1];
  for (let i = 1; i <= n; i += 1) {
    c = (c * (n - i + 1)) / i;
    comb.push(c);
  }
  for (let i = k; i <= n; i += 1) tail += comb[i];
  return { n, pos, neg, p: Math.min(1, (2 * tail) / 2 ** n) };
}

/** ラウンド単位の差 a − b。長さは短い方に合わせる。 */
export function pairDiffs(a, b, pick) {
  const n = Math.min(a.length, b.length);
  const d = [];
  for (let k = 0; k < n; k += 1) d.push(pick(a[k]) - pick(b[k]));
  return d;
}

export function summarize(d) {
  const st = signTest(d);
  const decided = st.n >= MIN_N;
  return { median: median(d), range: range(d), ...st, decided, sig: decided && st.p < ALPHA };
}

/** (G): fandhe-base − vanilla-base。有意かつ中央値が MIN_GAP_MS 以上なら再現。 */
export function gap(fb, vb) {
  const s = summarize(pairDiffs(fb, vb, opMean));
  return { ...s, reproduced: s.sig && s.median >= MIN_GAP_MS };
}

const VANILLA_TEXT = "text_content";
/** (S): ラウンドごとの帰属。text_content の差、fandhe だけの段、vanilla の text 以外の和、マーク構成の差の合計。 */
export function attribution(fm, vm) {
  const n = Math.min(fm.length, vm.length);
  const out = [];
  for (let k = 0; k < n; k += 1) {
    const f = sectionMeans(fm[k]);
    const v = sectionMeans(vm[k]);
    const fOther = Object.entries(f).filter(([s]) => s !== "text_content").reduce((a, [, x]) => a + x, 0);
    const vOther = Object.entries(v).filter(([s]) => s !== VANILLA_TEXT).reduce((a, [, x]) => a + x, 0);
    out.push({ text: f.text_content - v[VANILLA_TEXT], other: fOther - vOther, f, v });
  }
  return out;
}

const mr = (v) => ({ median: median(v), range: range(v) });
const cell = (x) => `${fmt(x.median)} [${fmt(x.range[0])}, ${fmt(x.range[1])}]`;

/** text_content 区間の反復平均（ms）。 */
export const textMean = (run) => sectionMeans(run)[VANILLA_TEXT];

/** (T) の段の順序。各段は「前の構成 − この構成」ではなく「この構成 − 前の構成」の text_content の差。 */
export const STEPS = [
  ["shape", "外枠を fandhe にそろえる", "vanilla-shape − vanilla-timed"],
  ["clone", "雛形の複製・走査・nodeValue で組み立てる", "vanilla-clone − vanilla-shape"],
  ["like", "tr とテキスト 2 個の参照を保持する", "vanilla-like − vanilla-clone"],
  ["resid", "残差（fandhe − vanilla-like）", "fandhe-timed − vanilla-like"],
];

/**
 * (T): text_content 区間の階段。段の差が有意かつ中央値 MIN_EFFECT_MS 以上なら「差あり」。
 * 結論は最初に「差あり」となった段（境界の判定は full の import 分類を使うので、ここでは扱わない）。
 * 構成が足りない段は未実施（null）。
 */
export function staircase(r) {
  const chain = [["vanilla", r.vm], ["shape", r.vs], ["clone", r.vc], ["like", r.vl], ["fandhe", r.fm]];
  const steps = [];
  for (let i = 1; i < chain.length; i += 1) {
    const [, cur] = chain[i];
    const [, prev] = chain[i - 1];
    const key = STEPS[i - 1][0];
    if (!cur || !prev) {
      steps.push({ key, skipped: true });
      continue;
    }
    const s = summarize(pairDiffs(cur, prev, textMean));
    steps.push({ key, ...s, effect: s.sig && s.median >= MIN_EFFECT_MS });
  }
  const hit = steps.find((s) => s.effect);
  return { steps, conclusion: hit ? hit.key : null };
}

/** (T) の結論の文。G が再現したときだけ帰属を書き、それ以外は原因未検証とする（§48.1 の帰属判定）。 */
export function conclusionText(g, st) {
  if (!g.reproduced) return "原因未検証（G で差が再現していないので帰属の結論は書かない）";
  return st.conclusion ?? "どの段も差なし（または undecided）";
}

export function render(r) {
  const L = [];
  const g = gap(r.fb, r.vb);
  L.push("### 差の再現（G）", "");
  L.push(`fandhe-base − vanilla-base: ${cell(g)} ms、正 ${g.pos} / 負 ${g.neg} / n ${g.n}、p = ${fmt(g.p, 4)}。` + (!g.decided ? "対が少ないので判定しない（undecided）。" : g.reproduced ? "再現した。" : "同じランナーでは差が再現しない（帰属の結論は書かない）。"), "");
  const at = attribution(r.fm, r.vm);
  L.push("### 段の帰属（S）", "");
  const fAvg = Object.fromEntries(SECTIONS.map((s) => [s, mr(at.map((a) => a.f[s]))]));
  const vAvg = Object.fromEntries(VANILLA_SECTIONS.map((s) => [s, mr(at.map((a) => a.v[s]))]));
  L.push("| 区間 | fandhe ms 中央値 [範囲] |", "|---|---|", ...SECTIONS.map((s) => `| ${s} | ${cell(fAvg[s])} |`), "");
  L.push("| 区間 | vanilla ms 中央値 [範囲] |", "|---|---|", ...VANILLA_SECTIONS.map((s) => `| ${s} | ${cell(vAvg[s])} |`), "");
  const text = mr(at.map((a) => a.text));
  const other = mr(at.map((a) => a.other));
  const resid = mr(at.map((a, k) => (opMean(r.fm[k]) - opMean(r.vm[k])) - a.text - a.other));
  L.push(`- text_content の差（fandhe − vanilla）: ${cell(text)} ms`);
  L.push(`- fandhe だけの段 − vanilla の text 以外の段: ${cell(other)} ms`);
  L.push(`- マーク構成どうしの op 差との残差: ${cell(resid)} ms（|残差| ≤ 0.010 なら説明済み）`, "");
  const st = staircase(r);
  L.push("### text_content の差の階段（T）", "", "| 段 | 内容 | text_content の差 ms 中央値 [範囲] | 正/負 | p | 判定 |", "|---|---|---|---|---|---|");
  STEPS.forEach(([key, label, expr], i) => {
    const s = st.steps[i];
    if (s.skipped) return L.push(`| ${expr} | ${label} | 未実施 | - | - | - |`);
    const verdict = !s.decided ? "undecided" : s.effect ? "差あり" : "差なし";
    L.push(`| ${expr} | ${label} | ${cell(s)} | ${s.pos}/${s.neg} | ${fmt(s.p, 4)} | ${verdict} |`);
  });
  L.push("", `結論（境界を除く最初の「差あり」）: ${conclusionText(g, st)}`, "");
  if (r.vlp) {
    const a = summarize(pairDiffs(r.vlp, r.vb, opMean));
    const b = summarize(pairDiffs(r.fb, r.vlp, opMean));
    L.push("### clear 全体の対の差（op）", "");
    L.push(`vanilla-like − vanilla-base: ${cell(a)} ms、p = ${fmt(a.p, 4)}${a.decided ? "" : "（undecided）"}。`);
    L.push(`fandhe-base − vanilla-like: ${cell(b)} ms、p = ${fmt(b.p, 4)}${b.decided ? "" : "（undecided）"}。`, "");
  }
  return L.join("\n");
}

function parse(argv) {
  const m = { "--fandhe-base": "fb", "--fandhe-marks": "fm", "--vanilla-base": "vb", "--vanilla-marks": "vm", "--vanilla-shape": "vs", "--vanilla-clone": "vc", "--vanilla-like": "vl", "--vanilla-like-plain": "vlp" };
  const out = {};
  for (let i = 0; i < argv.length; i += 2) {
    const k = m[argv[i]];
    if (!k || argv[i + 1] === undefined) throw new Error(`unknown or incomplete option ${argv[i]}`);
    out[k] = readJsonl(argv[i + 1]);
  }
  for (const req of ["fb", "fm", "vb", "vm"]) if (!out[req]) throw new Error(`--${{ fb: "fandhe-base", fm: "fandhe-marks", vb: "vanilla-base", vm: "vanilla-marks" }[req]} is required`);
  return out;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    const r = parse(process.argv.slice(2));
    for (const k of ["fm", "vm", "vs", "vc", "vl"]) (r[k] ?? []).forEach((run, i) => { if (!identityOk(run)) throw new Error(`${k} run ${i + 1}: section sum differs from op mean by more than 1%`); });
    console.log(render(r));
  } catch (e) {
    console.error(`[clear-aggregate] ${e.message}`);
    process.exitCode = 1;
  }
}
