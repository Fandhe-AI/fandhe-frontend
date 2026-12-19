#!/usr/bin/env node
// clear の内訳（run.mjs --profile clear / vanilla-clear の JSONL）を markdown へ集計する（#4531）。
//
//   node bench/clear-stage-timing/aggregate.mjs --fandhe-base f --fandhe-marks f --vanilla-base f --vanilla-marks f \
//     [--vanilla-shape f] [--vanilla-clone f] [--vanilla-like f] [--vanilla-like-plain f]
//     [--fandhe-norefs f] [--fandhe-sharedref f] [--fandhe-jsset f] [--vanilla-map f] [--vanilla-weakref f] [--vanilla-extable f] [--vanilla-page f] [--fandhe-full f]
//
// 各ファイルは 1 行 = 1 ラン（ラウンド順）。値は反復の平均をランごとに出し、ラウンド間の下側中央値と範囲で示す。
// 対はラウンド単位（同じ行番号どうし）で組み、正確な両側の符号検定（p < 0.05）で判定する。判定規則は報告（docs/reports/perf-baseline-2026-12-clear-stage-remeasure.md）の判定規則が正。
// 原因の判定（P1・P2・Holm・境界）は docs/reports/perf-baseline-2026-12-clear-text-content-cause.md の §62.1 が正。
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


/**
 * text_content 区間の対の差の判定。adj は Holm 補正後の p（省略時は素の p）。
 * - 戻り値の label: "差あり"（正の向き） | "逆向き"（負の向き） | "差なし" | "undecided" | "未実施"
 */
export function textVerdict(a, b, adj) {
  if (!a || !b) return { label: "未実施", skipped: true };
  const s = summarize(pairDiffs(a, b, textMean));
  const p = adj === undefined ? s.p : adj(s.p);
  return { ...s, p, label: verdictLabel(s, p) };
}

function verdictLabel(s, p) {
  if (!s.decided) return "undecided";
  if (p >= ALPHA || Math.abs(s.median) < MIN_EFFECT_MS) return "差なし";
  return s.median > 0 ? "差あり" : "逆向き";
}

/** Holm 補正（2 検定）。小さい方の p を 2 倍、大きい方は max(補正後の小さい方, 自分)。 */
export function holm2(p1, p2) {
  const lo = Math.min(p1, p2);
  const adjLo = Math.min(1, 2 * lo);
  const adjHi = Math.max(adjLo, Math.max(p1, p2));
  return p1 <= p2 ? [adjLo, adjHi] : [adjHi, adjLo];
}

/** P1・P2 がどちらも「差あり」のとき、残り（fandhe-norefs − vanilla-clone）のラベルで全部か一部かを分ける。 */
const REST_TEXT = {
  差なし: "参照の保持が原因の全部（fandhe-norefs − vanilla-clone が差なし）",
  差あり: "参照の保持が原因の一部（fandhe-norefs − vanilla-clone が差あり。残差を併記）",
  逆向き: "参照の保持が原因に含まれる（fandhe-norefs − vanilla-clone が逆向きなので、全部か一部かは未検証）",
};

/** 結論の表（報告の判定規則）。P1/P2 のラベルから文を返す。「逆向き」は原因の結論へ入れない。 */
export function causeConclusion(p1, p2, restLabel) {
  if (p1 === "undecided" || p2 === "undecided") return "未検証";
  const reversed = [p1 === "逆向き" && "P1", p2 === "逆向き" && "P2"].filter(Boolean);
  if (reversed.length > 0) return `仮説と逆向きの差がある（${reversed.join("・")}）。原因の結論は書かない。機構は未検証`;
  if (p1 === "差あり" && p2 === "差あり") return REST_TEXT[restLabel] ?? "参照の保持が原因に含まれる（残りが判定できないので、全部か一部かは未検証）";
  if (p1 === "差あり") return "fandhe 側の参照が効くが、vanilla の模擬では再現しない。機構は未検証";
  if (p2 === "差あり") return "保持は vanilla では効くが、fandhe の差の原因とは言えない";
  return "仮説は支持されない";
}

/** 説明できた量 ÷ (fandhe-timed − vanilla-timed) をラウンドごとに出す。分母が 0 以下のラウンドは除く。 */
export function explainedFractions(num, fm, vm) {
  const n = Math.min(num.length, fm.length, vm.length);
  const out = [];
  for (let k = 0; k < n; k += 1) {
    const den = textMean(fm[k]) - textMean(vm[k]);
    if (den > 0) out.push(num[k] / den);
  }
  return out;
}

/** 境界の判定のしきい値（set の内側の時間が区間の差に占める割合）。 */
export const BOUNDARY_MIN = 0.8;

/** full のランで、text_content 区間の set_textContent（分類 `clear`）の内側の時間の反復平均（ms）。呼び出しが 1 反復 1 回でなければ例外。 */
export function innerSetMean(run) {
  const o = run.ops[OP];
  const c = run.categories.indexOf("clear");
  const s = run.sections.indexOf(VANILLA_TEXT);
  const i = s * run.categories.length + c;
  const reps = o.op_ms.length;
  if (c < 0 || s < 0 || o.cn_sum?.[i] !== reps || !Number.isFinite(o.ct_sum?.[i])) throw new Error("full run does not have exactly one set_textContent per clear in text_content");
  return o.ct_sum[i] / reps;
}

/**
 * 境界・glue を原因から外せるか。ラウンドごとの
 * (full の set の内側 − vanilla-timed の区間) ÷ (fandhe-timed marks の区間 − vanilla-timed の区間) の中央値で判定する。
 */
export function boundary(ff, fm, vm, premise) {
  if (!ff) return { fractions: [], label: "未実施" };
  const n = Math.min(ff.length, fm.length, vm.length);
  const num = Array.from({ length: n }, (_, k) => innerSetMean(ff[k]) - textMean(vm[k]));
  const fractions = explainedFractions(num, fm, vm);
  if (!premise) return { fractions, label: "判定しない（前提が不成立）" };
  if (fractions.length < MIN_N) return { fractions, label: "undecided" };
  return { fractions, label: median(fractions) >= BOUNDARY_MIN ? "境界・glue は原因から外す" : "境界・glue は原因から外せない（寄与は未検証）" };
}

/** 原因の判定（P1・P2・内訳・補助・境界）。必要な構成が足りなければ null を返す。 */
export function cause(r) {
  const g = gap(r.fb, r.vb);
  const prem = textVerdict(r.fm, r.vm);
  const base = { premise: g.reproduced && prem.label === "差あり", g, prem };
  base.boundary = boundary(r.ff, r.fm, r.vm, base.premise);
  if (!r.fn || !r.vc || !r.vx) return { ...base, conclusion: "未検証（構成が揃っていない）" };
  const raw1 = textVerdict(r.fm, r.fn);
  const raw2 = textVerdict(r.vx, r.vc);
  const [a1, a2] = holm2(raw1.p ?? 1, raw2.p ?? 1);
  const p1 = textVerdict(r.fm, r.fn, () => a1);
  const p2 = textVerdict(r.vx, r.vc, () => a2);
  const rest = textVerdict(r.fn, r.vc);
  const conclusion = base.premise ? causeConclusion(p1.label, p2.label, rest.label) : "原因未検証（G の再現と fandhe − vanilla の text_content の差が前提）";
  const aux = {
    sharedref: p1.label === "差あり" ? textVerdict(r.fm, r.fs) : null,
    map: textVerdict(r.vmap, r.vc),
    weakref: textVerdict(r.vw, r.vc),
    extable: textVerdict(r.vx, r.vc),
    page: textVerdict(r.vpg, r.vx),
    jsset: textVerdict(r.fm, r.fj),
  };
  const frac = {
    refs: explainedFractions(pairDiffs(r.fm, r.fn, textMean), r.fm, r.vm),
    holdVanilla: explainedFractions(pairDiffs(r.vx, r.vc, textMean), r.fm, r.vm),
  };
  return { ...base, p1, p2, rest, aux, frac, conclusion };
}


const frow = (name, v) => `| ${name} | ${v.skipped ? "未実施" : `${fmt(v.median)} [${fmt(v.range[0])}, ${fmt(v.range[1])}]`} | ${v.skipped ? "-" : `${v.pos}/${v.neg}`} | ${v.skipped ? "-" : fmt(v.p, 4)} | ${v.label} |`;
const fracCell = (f) => (f.length === 0 ? "算出不可" : `${fmt(median(f), 2)} [${fmt(Math.min(...f), 2)}, ${fmt(Math.max(...f), 2)}]`);

function renderCause(r) {
  const c = cause(r);
  const L = ["### text_content の差の原因", ""];
  L.push(`前提（G が再現し、fandhe-timed − vanilla-timed が差あり）: ${c.premise ? "成立" : "不成立"}`, "");
  if (c.p1) {
    L.push("| 検定 | text_content の差 ms 中央値 [範囲] | 正/負 | p（Holm 補正後） | 判定 |", "|---|---|---|---|---|");
    L.push(frow("P1: fandhe-timed − fandhe-norefs", c.p1), frow("P2: vanilla-extable − vanilla-clone", c.p2), "");
    L.push("| 補助（補正なし。単独では原因と断定しない） | text_content の差 ms 中央値 [範囲] | 正/負 | p | 判定 |", "|---|---|---|---|---|");
    L.push(frow("残り: fandhe-norefs − vanilla-clone", c.rest));
    if (c.aux.sharedref) L.push(frow("内訳: fandhe-timed − fandhe-sharedref", c.aux.sharedref));
    L.push(frow("持ち方: vanilla-map − vanilla-clone", c.aux.map), frow("持ち方: vanilla-weakref − vanilla-clone", c.aux.weakref), frow("持ち方: vanilla-extable − vanilla-clone", c.aux.extable));
    L.push(frow("ページ骨格: vanilla-page − vanilla-extable", c.aux.page), frow("呼ぶ側: fandhe-timed − fandhe-jsset", c.aux.jsset), "");
    L.push(`説明できた割合（÷ fandhe-timed − vanilla-timed、ラウンドごとの中央値 [範囲]。要因どうしは重なりうるので足し合わせない）: 参照を外す ${fracCell(c.frac.refs)}、vanilla に同じ持ち方 ${fracCell(c.frac.holdVanilla)}。`, "");
  }
  L.push(`境界（set_textContent の内側の時間で説明できる割合。ラウンドごとの中央値 [範囲]、${fmt(BOUNDARY_MIN, 1)} 以上で外す）: ${fracCell(c.boundary.fractions)}、n ${c.boundary.fractions.length}。${c.boundary.label}`, "");
  L.push(`結論: ${c.conclusion}`, "");
  return L;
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
  L.push(...renderCause(r));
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
  const m = { "--fandhe-base": "fb", "--fandhe-marks": "fm", "--vanilla-base": "vb", "--vanilla-marks": "vm", "--vanilla-shape": "vs", "--vanilla-clone": "vc", "--vanilla-like": "vl", "--vanilla-like-plain": "vlp", "--fandhe-norefs": "fn", "--fandhe-sharedref": "fs", "--fandhe-jsset": "fj", "--vanilla-map": "vmap", "--vanilla-weakref": "vw", "--vanilla-extable": "vx", "--vanilla-page": "vpg", "--fandhe-full": "ff" };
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
    for (const k of ["fm", "vm", "vs", "vc", "vl", "fn", "fs", "fj", "vmap", "vw", "vx", "vpg"]) (r[k] ?? []).forEach((run, i) => { if (!identityOk(run)) throw new Error(`${k} run ${i + 1}: section sum differs from op mean by more than 1%`); });
    console.log(render(r));
  } catch (e) {
    console.error(`[clear-aggregate] ${e.message}`);
    process.exitCode = 1;
  }
}
