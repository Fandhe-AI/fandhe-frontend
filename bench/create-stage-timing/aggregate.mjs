#!/usr/bin/env node
// create の内訳（run.mjs --profile create / vanilla-create の JSONL）を markdown へ集計する（#4530）。
//
//   node bench/create-stage-timing/aggregate.mjs --fandhe-base f --fandhe-marks f --vanilla-base f --vanilla-marks f \
//     [--fandhe-full f] [--vanilla-clone f] [--vanilla-shape f] [--vanilla-page f] [--clonex8 f] [--resolvex8 f] [--writex8 f] [--callx8 f] [--callnoargx8 f] [--allocx8 f]
//
// 各ファイルは 1 行 = 1 ラン（ラウンド順）。値は反復の平均をランごとに出し、ラウンド間の中央値と範囲で示す。
// 対はラウンド単位（同じ行番号どうし）で組み、正確な両側の符号検定（p < 0.05）で判定する。判定規則は報告の §50.1 が正。
import { fileURLToPath } from "node:url";
import { mean, median, range, readJsonl } from "../stage-timing/aggregate.mjs";
import { signTest } from "../clear-stage-timing/aggregate.mjs";
import { SECTIONS, VANILLA_SECTIONS } from "./profile.mjs";

export { signTest };
export const ALPHA = 0.05;
export const IDENTITY_TOL = 0.01;
export const MIN_OP_GAP_MS = 0.1;
export const MIN_LAYOUT_GAP_MS = 0.05;
export const MIN_EFFECT_MS = 0.014;
export const RESIDUAL_MS = 0.04;
const OP = "create";
/** 判定に使う最小の対の数。§53.1 の規則（2 セッション × 5 ラウンド = n=10）による。 */
export const MIN_N = 10;

export const fmt = (x, d = 3) => x.toFixed(d);
export const opMean = (run) => mean(run.ops[OP].op_ms);
export const layoutMean = (run) => mean(run.ops[OP].layout_ms);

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

export function summarize(d) {
  const st = signTest(d);
  return { median: median(d), range: range(d), ...st, sig: st.p < ALPHA };
}

/** (G): 差の再現。minMs 以上かつ有意なら再現。 */
export function gap(a, b, pick, minMs) {
  const s = summarize(pairDiffs(a, b, pick));
  return { ...s, reproduced: s.sig && s.median >= minMs };
}

/** (C): 増幅 x8 の見込み。(x8 − base) / 7 が 1 op あたりの当該段の費用。範囲の下端 > 0 かつ中央値 ≥ MIN_EFFECT_MS で見込みあり。 */
export function amplified(x8, base) {
  const d = pairDiffs(x8, base, opMean).map((x) => x / 7);
  const s = summarize(d);
  return { ...s, promising: s.median >= MIN_EFFECT_MS && s.range[0] > 0 };
}

/** fandhe と vanilla の段の対応（区間名の配列）。残りは固定費。 */
export const STAGE_MAP = [
  ["状態の生成（action）", ["action"], ["gen"]],
  ["行の実体化（複製・解決・書き込み・fragment 追加）", ["rows_build"], ["build"]],
  ["挿入（コンテナへ 1 回）", ["insert"], ["append"]],
  ["固定費（上記以外）", ["entry", "lookup", "apply_pre", "keys", "validate", "reconcile_pre", "post", "tail", "exit"], ["entry", "query", "text_content", "exit"]],
];

const sumOf = (m, names) => names.reduce((a, n) => a + m[n], 0);
const mr = (v) => ({ median: median(v), range: range(v) });
const cell = (x) => `${fmt(x.median)} [${fmt(x.range[0])}, ${fmt(x.range[1])}]`;

/** (S): ラウンドごとの段の対応と残差（マーク構成どうしの op 差 − 段の差の合計）。 */
export function attribution(fm, vm) {
  const n = Math.min(fm.length, vm.length);
  const out = [];
  for (let k = 0; k < n; k += 1) {
    const f = sectionMeans(fm[k]);
    const v = sectionMeans(vm[k]);
    const stages = STAGE_MAP.map(([, fs, vs]) => ({ f: sumOf(f, fs), v: sumOf(v, vs) }));
    const resid = opMean(fm[k]) - opMean(vm[k]) - stages.reduce((a, s) => a + s.f - s.v, 0);
    out.push({ f, v, stages, resid });
  }
  return out;
}

/** full の create の分類別の 1 op あたり時間（ms）と呼び出し数。区間は全体の合計。 */
export function categoryTotals(full) {
  const nc = full.categories.length;
  const reps = full.reps;
  const ct = full.ops[OP].ct_sum;
  const cn = full.ops[OP].cn_sum;
  return full.categories.map((c, j) => {
    let t = 0;
    let n = 0;
    for (let s = 0; s < full.sections.length; s += 1) {
      t += ct[s * nc + j];
      n += cn[s * nc + j];
    }
    return { category: c, ms: t / reps, calls: n / reps };
  });
}

/** full の create の 6 段と補助の other_import（1 op あたり ms。ラッパー込みの上限）。Rust のみは rows_build 区間から同区間の全 import 時間を引いた推定。 */
export function sixStages(full) {
  const nc = full.categories.length;
  const reps = full.reps;
  const ct = full.ops[OP].ct_sum;
  const at = (sec, cat) => {
    const s = full.sections.indexOf(sec);
    const j = full.categories.indexOf(cat);
    return s < 0 || j < 0 ? 0 : ct[s * nc + j] / reps;
  };
  const sec = sectionMeans(full);
  const rb = full.sections.indexOf("rows_build");
  let rbImport = 0;
  for (let j = 0; j < nc; j += 1) rbImport += ct[rb * nc + j] / reps;
  const named = ["clone", "resolve", "write", "insert"].reduce((a, c) => a + at("rows_build", c), 0);
  return {
    clone: at("rows_build", "clone"),
    resolve: at("rows_build", "resolve"),
    write: at("rows_build", "write"),
    append: at("rows_build", "insert"),
    insert: sec.insert,
    other_import: rbImport - named,
    rust_only: sec.rows_build - rbImport,
  };
}

export const STAGES6 = [
  ["clone", "テンプレートの複製（cloneNode）"],
  ["resolve", "束縛点の解決（走査 + 型確認）"],
  ["write", "値の書き込み（set_nodeValue 等）"],
  ["append", "fragment への追加（appendChild）"],
  ["insert", "コンテナへの挿入（insert 区間の全体）"],
  ["other_import", "補助: その他の import（rows_build 区間。6 段の外）"],
  ["rust_only", "Rust のみ（推定: rows_build − 同区間の import 合計）"],
];

/**
 * (L): layout の差の原因を段階的に判定する。引数は構成ごとのラン配列。
 * 外枠（vs）→ ページ骨格（vp）→ 組み立て方（vc）の順に、残りが無視できる（無効または MIN_LAYOUT_GAP_MS 未満）かつその段の差が有意なら帰属する。
 */
export function layoutCause({ fb, vb, vs, vp, vc }) {
  if (Math.min(fb.length, vb.length) < MIN_N) return { cause: "undecided", detail: `n < ${MIN_N}（規則の最小）のため判定しない（未検証）` };
  const g = gap(fb, vb, layoutMean, MIN_LAYOUT_GAP_MS);
  if (!g.reproduced) return { cause: "not-reproduced", detail: "layout の差が再現しない" };
  const small = (s) => !s.sig || Math.abs(s.median) < MIN_LAYOUT_GAP_MS;
  const big = (s) => s.sig && s.median >= MIN_LAYOUT_GAP_MS;
  const d = (a, b) => summarize(pairDiffs(a, b, layoutMean));
  if (vs) {
    const rest1 = d(fb, vs);
    const frame = d(vs, vb);
    if (small(rest1) && big(frame)) return { cause: "table-frame", detail: "表の外枠の差に帰属", rest: rest1, step: frame };
  }
  if (vs && vp) {
    const rest2 = d(fb, vp);
    const page = d(vp, vs);
    if (small(rest2) && big(page)) return { cause: "page-skeleton", detail: "ページの骨格の差に帰属", rest: rest2, step: page };
  }
  if (vc) {
    const asm = d(vc, vb);
    if (big(asm)) return { cause: "assembly", detail: "組み立て方（複製と走査）に帰属", step: asm };
  }
  return { cause: "unexplained", detail: "外枠・ページ骨格・組み立て方では説明できない（原因は未検証）" };
}

/** (S): 段の差の判定。符号検定が有意（p < ALPHA）かつ |中央値| ≥ MIN_EFFECT_MS を「差あり」とする。 */
export function stageGap(d) {
  const s = summarize(d);
  return { ...s, differs: s.sig && Math.abs(s.median) >= MIN_EFFECT_MS };
}

/** (B): 境界の呼び出しの費用の計算で使う回数（1 op あたりの Text 束縛の数。引数なし呼び出しは 1 束縛につき 2 回、文字列付きは 1 回ずつ）。 */
export const BOUND_BINDINGS = 2000;

/**
 * (B): 境界の呼び出しの費用が op 差に占める割合。ラウンドごとに計算し、中央値と範囲を返す。
 * c0 = callnoargx8 の傾き / (2 × BOUND_BINDINGS)、cs = callx8 の傾き / BOUND_BINDINGS − c0。
 * 下限の目安 = (N0 × c0 + Ns × cs) / op 差（N0 = full の clone・resolve・insert の呼び出し数、Ns = write）。
 * 上限の目安 = (fandhe-base − vanilla-clone) / op 差。
 */
export function boundaryShare({ fb, vb, vc, callx8, callnoargx8, ff }) {
  const n = Math.min(fb.length, vb.length, vc.length, callx8.length, callnoargx8.length, ff.length);
  const slope0 = pairDiffs(callnoargx8, fb, opMean).map((x) => x / 7);
  const slopeS = pairDiffs(callx8, fb, opMean).map((x) => x / 7);
  const sig0 = summarize(slope0);
  const sigS = summarize(slopeS);
  const rounds = [];
  for (let k = 0; k < n; k += 1) {
    const gapMs = opMean(fb[k]) - opMean(vb[k]);
    if (gapMs <= 0) continue;
    const c0 = slope0[k] / (2 * BOUND_BINDINGS);
    const cs = slopeS[k] / BOUND_BINDINGS - c0;
    const cat = Object.fromEntries(categoryTotals(ff[k]).map((c) => [c.category, c.calls]));
    const n0 = (cat.clone ?? 0) + (cat.resolve ?? 0) + (cat.insert ?? 0);
    const ns = cat.write ?? 0;
    rounds.push({ c0, cs, n0, ns, lower: (n0 * c0 + ns * cs) / gapMs, upper: (opMean(fb[k]) - opMean(vc[k])) / gapMs });
  }
  const st = { c0: mr(rounds.map((x) => x.c0)), cs: mr(rounds.map((x) => x.cs)), lower: mr(rounds.map((x) => x.lower)), upper: mr(rounds.map((x) => x.upper)), n0: median(rounds.map((x) => x.n0)), ns: median(rounds.map((x) => x.ns)) };
  const g = gap(fb, vb, opMean, MIN_OP_GAP_MS);
  let verdict;
  if (n < MIN_N || rounds.length === 0) verdict = ["unverified", `n < ${MIN_N}（規則の最小）または op 差が正のラウンドが無いため判定しない（未検証）`];
  else if (!g.reproduced) verdict = ["unverified", "op 差が再現しないため判定しない（未検証）"];
  else if (!sig0.sig || !sigS.sig) verdict = ["unverified", "境界の呼び出しの傾きが有意でないため判定しない（未検証）"];
  else if (st.cs.median <= 0) verdict = ["unverified", "文字列 1 回の費用 cs の中央値が 0 以下のため判定しない（未検証）"];
  else if (st.lower.range[0] >= 0.5) verdict = ["majority", "下限の範囲の下端が 50% 以上のため、op 差の過半を占める"];
  else if (st.upper.range[1] < 0.5) verdict = ["minority", "上限の範囲の上端が 50% 未満のため、op 差の半分に満たない"];
  else verdict = ["range", "下限〜上限の範囲だけを書き、過半かどうかは未検証とする"];
  return { rounds, n, sig0, sigS, ...st, verdict: verdict[0], detail: verdict[1] };
}

export function render(r) {
  const L = [];
  const g = gap(r.fb, r.vb, opMean, MIN_OP_GAP_MS);
  const gl = gap(r.fb, r.vb, layoutMean, MIN_LAYOUT_GAP_MS);
  if (Math.min(r.fb.length, r.vb.length) < MIN_N) L.push(`> 注意: 対の数が ${Math.min(r.fb.length, r.vb.length)} で、規則の最小（2 セッション・n=10）に届かない。以下の「再現しない」「有意」の語は判定として使わず、中央値と範囲を参考値として読む。`, "");
  L.push("### 差の再現（G）", "");
  L.push(`- create_op: fandhe-base − vanilla-base = ${cell(g)} ms、正 ${g.pos} / 負 ${g.neg} / n ${g.n}、p = ${fmt(g.p, 4)}。` + (g.reproduced ? "再現した。" : "再現しない（帰属の結論は書かない）。"));
  L.push(`- create の layout_ms: ${cell(gl)} ms、正 ${gl.pos} / 負 ${gl.neg} / n ${gl.n}、p = ${fmt(gl.p, 4)}。` + (gl.reproduced ? "op の外の差が再現した。" : "op の外の差は再現しない。"), "");
  const at = attribution(r.fm, r.vm);
  L.push("### 段の帰属（S）", "");
  const fAvg = Object.fromEntries(SECTIONS.map((s) => [s, mr(at.map((a) => a.f[s]))]));
  const vAvg = Object.fromEntries(VANILLA_SECTIONS.map((s) => [s, mr(at.map((a) => a.v[s]))]));
  L.push("| 区間 | fandhe ms 中央値 [範囲] |", "|---|---|", ...SECTIONS.map((s) => `| ${s} | ${cell(fAvg[s])} |`), "");
  L.push("| 区間 | vanilla ms 中央値 [範囲] |", "|---|---|", ...VANILLA_SECTIONS.map((s) => `| ${s} | ${cell(vAvg[s])} |`), "");
  L.push("| 段 | fandhe | vanilla | 差（fandhe − vanilla） | 正/負 | p | 判定 |", "|---|---|---|---|---|---|---|");
  STAGE_MAP.forEach(([name], i) => {
    const f = mr(at.map((a) => a.stages[i].f));
    const v = mr(at.map((a) => a.stages[i].v));
    const sg = stageGap(at.map((a) => a.stages[i].f - a.stages[i].v));
    L.push(`| ${name} | ${cell(f)} | ${cell(v)} | ${cell(sg)} | ${sg.pos}/${sg.neg} | ${fmt(sg.p, 4)} | ${sg.n < MIN_N ? "未検証（n 不足）" : sg.differs ? "差あり" : "差なし"} |`);
  });
  const resid = mr(at.map((a) => a.resid));
  L.push("", `- マーク構成どうしの op 差との残差: ${cell(resid)} ms（|残差| ≤ ${RESIDUAL_MS} なら説明済み。超えたら未検証の残差）`, "");
  if (r.ff) {
    L.push("### import 分類（full、1 op あたり。ラッパー込みなので時間は上限）", "", "| 分類 | ms | 呼び出し数 |", "|---|---|---|");
    const rows = r.ff.map(categoryTotals);
    const cats = rows[0].map((c) => c.category);
    cats.forEach((c, j) => {
      const ms = mr(rows.map((x) => x[j].ms));
      const n = median(rows.map((x) => x[j].calls));
      if (n > 0) L.push(`| ${c} | ${cell(ms)} | ${n} |`);
    });
    L.push("");
  }
  if (r.vc) {
    const a = summarize(pairDiffs(r.vc, r.vb, opMean));
    const b = summarize(pairDiffs(r.fb, r.vc, opMean));
    const lb = summarize(pairDiffs(r.vc, r.vb, layoutMean));
    const lc = summarize(pairDiffs(r.fb, r.vc, layoutMean));
    L.push("### 組み立て方と境界の分離（V）", "");
    L.push(`- vanilla-clone − vanilla-base（組み立て方: 複製と走査）: op ${cell(a)} ms、正 ${a.pos}/負 ${a.neg}、p = ${fmt(a.p, 4)}。layout ${cell(lb)} ms、p = ${fmt(lb.p, 4)}`);
    L.push(`- fandhe-base − vanilla-clone（wasm の境界・Rust の管理）: op ${cell(b)} ms、正 ${b.pos}/負 ${b.neg}、p = ${fmt(b.p, 4)}。layout ${cell(lc)} ms、p = ${fmt(lc.p, 4)}`, "");
  }
  if (r.ff) {
    L.push("### create_op の 6 段（full。時間はラッパー込みの上限、Rust のみは推定）", "", "| 段 | ms 中央値 [範囲] |", "|---|---|");
    const rows = r.ff.map(sixStages);
    for (const [k, label] of STAGES6) L.push(`| ${label} | ${cell(mr(rows.map((x) => x[k])))} |`);
    L.push("");
  }
  if (r.vs || r.vp) {
    L.push("### layout の差の原因（L）", "");
    const line = (label, a, b) => {
      const s = summarize(pairDiffs(a, b, layoutMean));
      return `- ${label}: layout ${cell(s)} ms、正 ${s.pos}/負 ${s.neg}、p = ${fmt(s.p, 4)}`;
    };
    if (r.vs) L.push(line("vanilla-shape − vanilla-base（表の外枠）", r.vs, r.vb), line("fandhe-base − vanilla-shape", r.fb, r.vs));
    if (r.vp && r.vs) L.push(line("vanilla-page − vanilla-shape（ページ骨格）", r.vp, r.vs));
    if (r.vp) L.push(line("fandhe-base − vanilla-page", r.fb, r.vp));
    const lc = layoutCause({ fb: r.fb, vb: r.vb, vs: r.vs, vp: r.vp, vc: r.vc });
    L.push("", `- 判定: ${lc.cause}（${lc.detail}）`, "");
  }
  const amps = [
    ["clonex8", "複製（cloneNode）"],
    ["resolvex8", "束縛点の解決（走査 + 型確認）"],
    ["writex8", "書き込み（切り離した Text への set_nodeValue。文字列の受け渡し込み）"],
    ["callx8", "境界の固定費（引数なし no-op + &str を渡す no-op）× 束縛ごと"],
    ["callnoargx8", "境界の固定費（引数なし no-op のみ）× 束縛ごとに 2 回"],
    ["allocx8", "確保（Slot の Vec・prev_buf 相当）"],
  ].filter(([k]) => r[k]);
  if (amps.length > 0) {
    L.push("### 増幅の傾き（C）", "", "(x8 − base) / 7 が 1 op あたりの当該段の費用。", "", "| 構成 | 内容 | ms 中央値 [範囲] | 正/負 | p | 判定 |", "|---|---|---|---|---|---|");
    for (const [k, label] of amps) {
      const c = amplified(r[k], r.fb);
      L.push(`| ${k} | ${label} | ${cell(c)} | ${c.pos}/${c.neg} | ${fmt(c.p, 4)} | ${c.promising ? "見込みあり（上限の目安）" : "見込みなし"} |`);
    }
  }
  if (r.clonex8 && r.resolvex8 && r.writex8) {
    const rest = [];
    const n = Math.min(r.fm.length, r.fb.length, r.clonex8.length, r.resolvex8.length, r.writex8.length);
    for (let k = 0; k < n; k += 1) {
      const sl = (x8) => (opMean(x8[k]) - opMean(r.fb[k])) / 7;
      rest.push(sectionMeans(r.fm[k]).rows_build - sl(r.clonex8) - sl(r.resolvex8) - sl(r.writex8));
    }
    L.push("", "### 行の実体化の残り（参考値）", "", `- rows_build − (clonex8 + resolvex8 + writex8 の傾き) = ${cell(mr(rest))} ms（fragment への追加と Rust の管理。alloc は resolve と重なるので引かない。傾きは上限の目安なので残りは下限寄り）`);
  }
  if (r.callx8 && r.callnoargx8 && r.vc && r.ff) {
    const b = boundaryShare(r);
    const ns = (x) => `${fmt(x.median * 1e6, 1)} [${fmt(x.range[0] * 1e6, 1)}, ${fmt(x.range[1] * 1e6, 1)}]`;
    L.push("", "### 境界の呼び出しの費用が op 差に占める割合（B）", "");
    L.push(`- c0（引数なし 1 回）: ${ns(b.c0)} ns、cs（文字列 1 回）: ${ns(b.cs)} ns、N0 = ${b.n0}、Ns = ${b.ns}、n = ${b.rounds.length}/${b.n}`);
    L.push(`- 傾きの検定: 引数なし p = ${fmt(b.sig0.p, 4)}（正 ${b.sig0.pos}/負 ${b.sig0.neg}）、文字列 p = ${fmt(b.sigS.p, 4)}（正 ${b.sigS.pos}/負 ${b.sigS.neg}）`);
    L.push(`- 下限の目安: ${fmt(b.lower.median * 100, 1)}% [${fmt(b.lower.range[0] * 100, 1)}%, ${fmt(b.lower.range[1] * 100, 1)}%]（no-op は戻り値のハンドル化と例外の包みを含まないので下限）`);
    L.push(`- 上限の目安: ${fmt(b.upper.median * 100, 1)}% [${fmt(b.upper.range[0] * 100, 1)}%, ${fmt(b.upper.range[1] * 100, 1)}%]（Rust の管理の費用も含む）`);
    L.push(`- 判定: ${b.verdict}（${b.detail}）`);
  }
  return L.join("\n");
}

function parse(argv) {
  const m = { "--fandhe-base": "fb", "--fandhe-marks": "fm", "--fandhe-full": "ff", "--vanilla-base": "vb", "--vanilla-marks": "vm", "--vanilla-clone": "vc", "--vanilla-shape": "vs", "--vanilla-page": "vp", "--clonex8": "clonex8", "--resolvex8": "resolvex8", "--writex8": "writex8", "--callx8": "callx8", "--callnoargx8": "callnoargx8", "--allocx8": "allocx8" };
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
    console.error(`[create-aggregate] ${e.message}`);
    process.exitCode = 1;
  }
}
