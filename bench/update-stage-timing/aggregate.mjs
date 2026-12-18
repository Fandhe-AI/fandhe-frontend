#!/usr/bin/env node
// update の Rust のみの部分の内訳（run.mjs --profile update の JSONL）を markdown へ集計する（#4556）。
//
//   node bench/update-stage-timing/aggregate.mjs --base f --marks f [--full f] \
//     [--value f] [--checked f] [--findslot f] [--compare f] [--setprev f] [--fill f] [--move f]
//
// 各ファイルは 1 行 = 1 ラン（ラウンド順）。値は反復の平均をランごとに出し、ラウンド間の中央値と範囲で示す。
// 対はラウンド単位（同じ行番号どうし）で組む。判定（verdict）は §57.1 の規則（n、中央値の割合、範囲の下端）だけで行い、
// 正確な両側の符号検定の p は参考表示で判定に使わない。判定規則は報告の §57.1 が正。
import { fileURLToPath } from "node:url";
import { mean, median, range, readJsonl } from "../stage-timing/aggregate.mjs";
import { signTest } from "../clear-stage-timing/aggregate.mjs";
import { SECTIONS } from "./profile.mjs";

export { signTest };
export const ALPHA = 0.05;
export const IDENTITY_TOL = 0.01;
/** 判定に使う最小の対の数（2 セッション × 5 ラウンド）。 */
export const MIN_N = 10;
/** 「後続で実装して測る候補」にする下限: update の plain 平均に対する割合。 */
export const PROMISING_SHARE = 0.05;
const OP = "update";

export const fmt = (x, d = 4) => x.toFixed(d);
export const opMean = (run) => mean(run.ops[OP].op_ms);
const mr = (v) => ({ median: median(v), range: range(v) });
const cell = (x) => `${fmt(x.median)} [${fmt(x.range[0])}, ${fmt(x.range[1])}]`;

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

/** ラウンド単位の差 a − b。長さは短い方に合わせる。 */
export function pairDiffs(a, b, pick) {
  const n = Math.min(a.length, b.length);
  const d = [];
  for (let k = 0; k < n; k += 1) d.push(pick(a[k]) - pick(b[k]));
  return d;
}

/** 増幅 x8 の 1 op あたりの当該段の費用: (x8 − base) / 7 のラウンド別の値と要約。 */
export function slope(x8, base) {
  const d = pairDiffs(x8, base, opMean).map((x) => x / 7);
  const st = signTest(d);
  return { d, median: median(d), range: range(d), ...st, sig: st.p < ALPHA };
}

/**
 * 段の判定。n < MIN_N は undecided（参考値）。
 * 後続候補: 中央値が base 平均の PROMISING_SHARE 以上で、範囲の下端が 0 より大きい。
 */
export function verdict(s, baseMs) {
  if (s.n < MIN_N) return "undecided";
  return s.median >= PROMISING_SHARE * baseMs && s.range[0] > 0 ? "candidate" : "small";
}

/** full の update の import 時間（1 op あたり ms）。区間 sec の全分類の合計と、分類別。 */
export function importMs(full, sec) {
  const nc = full.categories.length;
  const s = full.sections.indexOf(sec);
  const ct = full.ops[OP].ct_sum;
  const by = {};
  let total = 0;
  full.categories.forEach((c, j) => {
    const v = s < 0 ? 0 : ct[s * nc + j] / full.reps;
    by[c] = v;
    total += v;
  });
  return { total, by };
}

/** full の update の import 呼び出し数（1 op あたり）。分類別。 */
export function importCalls(full, sec) {
  const nc = full.categories.length;
  const s = full.sections.indexOf(sec);
  const cn = full.ops[OP].cn_sum;
  return Object.fromEntries(full.categories.map((c, j) => [c, s < 0 ? 0 : cn[s * nc + j] / full.reps]));
}

/** assemble 区間の Rust のみ（推定）= assemble 区間 − 同区間の import 時間。full 1 ランぶん。 */
export function rustOnly(full) {
  return sectionMeans(full).assemble - importMs(full, "assemble").total;
}

/** 段の表。calls はコードの数え上げ（1 op あたり）。 */
export const STAGES = [
  ["value", "行の値の取得（row_value）", 2000],
  ["checked", "検証（Binding::checked）", 2000],
  ["findslot", "束縛の位置確認（find_slot_at）", 2000],
  ["compare", "前回値の読み出しと比較（read_prev + needs_write）", 2000],
  ["setprev", "前回値の更新（set_prev_from。同長の下限）", 100],
  ["fill", "変わらない行の fill 全体（参考: 段の和との照合用）", 1000],
  ["move", "行の取り出しと戻し（ループの骨格の下限）", 1000],
];

export function render(r) {
  const L = [];
  const n = r.base.length;
  const baseMs = median(r.base.map(opMean));
  if (n < MIN_N) L.push(`> 注意: 対の数が ${n} で、規則の最小（2 セッション・n=10）に届かない。以下は参考値で、判定は undecided とする。`, "");
  L.push(`- update の plain 平均（base）: ${cell(mr(r.base.map(opMean)))} ms（n=${n}）`, "");
  const sm = r.marks.map(sectionMeans);
  L.push("### 粗い区間（marks、ms 中央値 [範囲]）", "", "| 区間 | ms | update plain 平均に対する % |", "|---|---|---|");
  for (const s of SECTIONS) {
    const v = mr(sm.map((m) => m[s]));
    L.push(`| ${s} | ${cell(v)} | ${fmt((v.median / baseMs) * 100, 1)} |`);
  }
  L.push("");
  let ro = null;
  if (r.full) {
    const as = r.full.map((f) => sectionMeans(f).assemble);
    const dom = r.full.map((f) => importMs(f, "assemble").total);
    const rs = r.full.map(rustOnly);
    ro = mr(rs);
    L.push("### assemble 区間の分解（full。DOM 時間は per-call 計時の偏りを持つ上限の参考値）", "", "| 項目 | ms | update plain 平均に対する % |", "|---|---|---|");
    for (const [label, v] of [["assemble 区間", mr(as)], ["うち import（DOM）の合計", mr(dom)], ["Rust のみ（推定: assemble − import）", ro]]) {
      L.push(`| ${label} | ${cell(v)} | ${fmt((v.median / baseMs) * 100, 1)} |`);
    }
    const calls = importCalls(r.full[0], "assemble");
    L.push("", "assemble 区間の import 呼び出し数（1 op あたり、1 ランめ）: " + Object.entries(calls).filter(([, v]) => v > 0).map(([k, v]) => `${k}=${v}`).join("、"), "");
  }
  L.push("### 段ごとの時間（x8 の傾き (x8 − base) / 7。ms 中央値 [範囲]）", "", "| 段 | 構成 | 回数 / op | ms | plain 平均に対する % | Rust のみの推定に対する % | 正/負 | p | 判定 |", "|---|---|---|---|---|---|---|---|---|");
  const parts = [];
  for (const [k, label, calls] of STAGES) {
    if (!r[k]) continue;
    const s = slope(r[k], r.base);
    const roPct = ro ? fmt((s.median / ro.median) * 100, 1) : "n/a";
    L.push(`| ${label} | ${k}-x8 | ${calls} | ${cell(s)} | ${fmt((s.median / baseMs) * 100, 1)} | ${roPct} | ${s.pos}/${s.neg} | ${fmt(s.p, 4)} | ${verdict(s, baseMs)} |`);
    parts.push([k, s]);
  }
  L.push("");
  const get = (k) => parts.find(([x]) => x === k)?.[1];
  const four = ["value", "checked", "findslot", "compare"].map(get);
  if (four.every(Boolean) && get("fill")) {
    const sum = four.reduce((a, s) => a + s.median, 0);
    const f = get("fill").median;
    L.push("### 照合", "", `- value + checked + findslot + compare の和: ${fmt(sum)} ms、fill-x8 の傾き: ${fmt(f)} ms、差（fill − 和）: ${fmt(f - sum)} ms`);
    L.push("- 差は fill のクロージャ呼び出し・束縛ごとの反復・`write` の match などの合計（4 段に入らない部分）。段の和を 100% に合わせ込まない。");
  }
  if (ro) {
    const all = parts.filter(([k]) => k !== "fill").reduce((a, [, s]) => a + s.median, 0);
    L.push(`- Rust のみの推定: ${cell(ro)} ms − 段の和（fill を除く）${fmt(all)} ms = 説明できない残差 ${fmt(ro.median - all)} ms`, "");
  }
  return L.join("\n");
}

function parse(argv) {
  const m = { "--base": "base", "--marks": "marks", "--full": "full", "--value": "value", "--checked": "checked", "--findslot": "findslot", "--compare": "compare", "--setprev": "setprev", "--fill": "fill", "--move": "move" };
  const out = {};
  for (let i = 0; i < argv.length; i += 2) {
    const k = m[argv[i]];
    if (!k || argv[i + 1] === undefined) throw new Error(`unknown or incomplete option ${argv[i]}`);
    out[k] = readJsonl(argv[i + 1]);
  }
  for (const req of ["base", "marks"]) if (!out[req]) throw new Error(`--${req} is required`);
  return out;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    const r = parse(process.argv.slice(2));
    r.marks.forEach((run, i) => {
      if (!identityOk(run)) throw new Error(`marks run ${i + 1}: section sum differs from op mean by more than 1%`);
    });
    console.log(render(r));
  } catch (e) {
    console.error(`[update-aggregate] ${e.message}`);
    process.exitCode = 1;
  }
}
