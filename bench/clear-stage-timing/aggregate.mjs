#!/usr/bin/env node
// clear の内訳（run.mjs --profile clear / vanilla-clear の JSONL）を markdown へ集計する（#4531）。
//
//   node bench/clear-stage-timing/aggregate.mjs --fandhe-base f --fandhe-marks f --vanilla-base f --vanilla-marks f \
//     [--fandhe-full f] [--vanilla-retain f] [--deferdrop f] [--dropfirst f] [--fastpath f] [--statedefer f]
//
// 各ファイルは 1 行 = 1 ラン（ラウンド順）。値は反復の平均をランごとに出し、ラウンド間の下側中央値と範囲で示す。
// 対はラウンド単位（同じ行番号どうし）で組み、正確な両側の符号検定（p < 0.05）で判定する。判定規則は報告の §N.1 が正。
import { fileURLToPath } from "node:url";
import { mean, median, range, readJsonl } from "../stage-timing/aggregate.mjs";
import { SECTIONS, VANILLA_SECTIONS } from "./profile.mjs";

export const MIN_EFFECT_MS = 0.005;
export const MIN_GAP_MS = 0.03;
export const ALPHA = 0.05;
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
  return { median: median(d), range: range(d), ...st, sig: st.p < ALPHA };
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

/** (C): 構成 other の見込み。d = fandhe-base − other（正なら other が速い）。 */
export function candidate(fb, other) {
  const s = summarize(pairDiffs(fb, other, opMean));
  return { ...s, promising: s.sig && s.median > 0 && s.median >= MIN_EFFECT_MS };
}

export function render(r) {
  const L = [];
  const g = gap(r.fb, r.vb);
  L.push("### 差の再現（G）", "");
  L.push(`fandhe-base − vanilla-base: ${cell(g)} ms、正 ${g.pos} / 負 ${g.neg} / n ${g.n}、p = ${fmt(g.p, 4)}。` + (g.reproduced ? "再現した。" : "同じランナーでは差が再現しない（帰属の結論は書かない）。"), "");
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
  if (r.vr) {
    const s = summarize(pairDiffs(r.vr, r.vb, opMean));
    L.push("### ハンドル保持の影響（R）", "");
    L.push(`vanilla-retain − vanilla-base（clear の op）: ${cell(s)} ms、正 ${s.pos} / 負 ${s.neg}、p = ${fmt(s.p, 4)}。` + (s.sig && s.median > 0 ? "保持された参照が clear を遅くする。" : "有意な遅延は見えない。"), "");
  }
  const cands = [["deferdrop", "行・キーの解放を次の op へ回す（窓の外へ移すだけ）"], ["dropfirst", "状態を解放してから textContent（apply を通らない近道。順序の影響は fastpath と比べる）"], ["fastpath", "N→0 の近道（apply を通らず clear と同じ）"], ["statedefer", "アプリ側の状態の解放を次の op へ回す（アプリ側。対象外）"]];
  L.push("### 候補の見込み（C）", "", "| 構成 | 内容 | fandhe-base − 構成 ms 中央値 [範囲] | 正/負 | p | 判定 |", "|---|---|---|---|---|---|");
  for (const [key, label] of cands) {
    if (!r[key]) continue;
    const c = candidate(r.fb, r[key]);
    L.push(`| ${key} | ${label} | ${cell(c)} | ${c.pos}/${c.neg} | ${fmt(c.p, 4)} | ${c.promising ? "見込みあり" : "見込みなし"} |`);
  }
  if (r.dropfirst && r.fastpath) {
    const c = summarize(pairDiffs(r.fastpath, r.dropfirst, opMean));
    L.push("", `順序だけの差（fastpath − dropfirst）: ${cell(c)} ms、p = ${fmt(c.p, 4)}。`);
  }
  return L.join("\n");
}

function parse(argv) {
  const m = { "--fandhe-base": "fb", "--fandhe-marks": "fm", "--fandhe-full": "ff", "--vanilla-base": "vb", "--vanilla-marks": "vm", "--vanilla-retain": "vr", "--deferdrop": "deferdrop", "--dropfirst": "dropfirst", "--fastpath": "fastpath", "--statedefer": "statedefer" };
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
    for (const k of ["fm", "vm"]) r[k].forEach((run, i) => { if (!identityOk(run)) throw new Error(`${k} run ${i + 1}: section sum differs from op mean by more than 1%`); });
    console.log(render(r));
  } catch (e) {
    console.error(`[clear-aggregate] ${e.message}`);
    process.exitCode = 1;
  }
}
