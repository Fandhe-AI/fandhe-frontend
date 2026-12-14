#!/usr/bin/env node
// run.mjs の JSONL を段階別の表へ集計する（#4366）。
//
//   node bench/stage-timing/aggregate.mjs --plain <jsonl> --marks <jsonl> --full <jsonl>
//
// ランごとに反復の平均を出し、ラウンド k の marks と full の対から行の値を作って、ラウンド間の中央値と範囲で示す。
// 個々の反復・呼び出しの値は使わない（per-call 計時は約 5 µs 刻みの量子化を受け、平均だけが意味を持つ）。
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

export const mean = (a) => (a.length === 0 ? 0 : a.reduce((x, y) => x + y, 0) / a.length);

/** 下側中央値（偶数個は小さい方）。 */
export function median(a) {
  const s = [...a].sort((x, y) => x - y);
  return s.length === 0 ? 0 : s[Math.floor((s.length - 1) / 2)];
}

export const range = (a) => [Math.min(...a), Math.max(...a)];

export function p50(a) {
  const s = [...a].sort((x, y) => x - y);
  return s.length === 0 ? 0 : s[Math.floor(0.5 * (s.length - 1))];
}

export function readJsonl(path) {
  return readFileSync(path, "utf8")
    .split("\n")
    .filter((l) => l.trim() !== "")
    .map((l) => JSON.parse(l));
}

const SECTION_GROUPS = {
  rows: ["rows"],
  tree: ["tree"],
  reconcile: ["prep_old", "prep_new", "ops", "parent_attrs", "cache", "compose"],
  old_drop: ["old_drop"],
  other: ["entry", "store_rows", "lookup", "commit", "exit"],
};

/** 1 ランの op ごとの平均。 */
export function summarizeRun(run, op) {
  const o = run.ops[op];
  const tMean = o.t ? run.sections.map((_, s) => mean(o.t.map((row) => row[s]))) : null;
  const ctMean = o.ct_sum ? o.ct_sum.map((x) => x / run.reps) : null;
  const cnMean = o.cn_sum ? o.cn_sum.map((x) => x / run.reps) : null;
  return { op_mean: mean(o.op_ms), op_p50: p50(o.op_ms), layout_mean: mean(o.layout_ms), tMean, ctMean, cnMean };
}

/** marks ラン k と full ラン k の対から、段階別の行（ms と呼び出し回数）を作る。 */
export function buildRows(marksRun, fullRun, op) {
  const m = summarizeRun(marksRun, op);
  const f = summarizeRun(fullRun, op);
  const cats = marksRun.categories;
  const secs = marksRun.sections;
  const nc = cats.length;
  const ci = (name) => cats.indexOf(name);
  const si = (name) => secs.indexOf(name);
  // ラッパーが no-op でも記録する 1 回あたりの時間を、回数分だけ差し引いた補正値。
  const innerMs = fullRun.calibration.wrapper.inner_recorded_ns_per_call / 1e6;
  const dom = (s, c) => {
    const raw = f.ctMean[s * nc + c];
    const n = f.cnMean[s * nc + c];
    return { raw, corr: Math.max(0, raw - n * innerMs), n };
  };
  const domSection = (s) => cats.reduce((a, _, c) => a + dom(s, c).corr, 0);
  const cat = (c, key) => secs.reduce((a, _, s) => a + dom(s, c)[key], 0);
  const sec = (names) => names.map(si);
  const resid = (names) => sec(names).reduce((a, s) => a + m.tMean[s] - domSection(s), 0);
  const rows = {
    rows: resid(SECTION_GROUPS.rows),
    tree: resid(SECTION_GROUPS.tree),
    reconcile: resid(SECTION_GROUPS.reconcile),
    dom_read_incl_attr: cat(ci("dom_read"), "corr") + cat(ci("attr_enum"), "corr"),
    attr_enum: cat(ci("attr_enum"), "corr"),
    dom_write: cat(ci("dom_write"), "corr"),
    boundary: cat(ci("boundary_internal"), "corr") + cat(ci("unclassified"), "corr"),
    observer: cat(ci("observer"), "corr"),
    old_drop: resid(SECTION_GROUPS.old_drop),
    other: resid(SECTION_GROUPS.other),
  };
  const counts = {
    dom_read_incl_attr: cat(ci("dom_read"), "n") + cat(ci("attr_enum"), "n"),
    attr_enum: cat(ci("attr_enum"), "n"),
    dom_write: cat(ci("dom_write"), "n"),
    boundary: cat(ci("boundary_internal"), "n") + cat(ci("unclassified"), "n"),
    observer: cat(ci("observer"), "n"),
  };
  // 補正前の DOM 時間（参考）。
  const uncorrected = {
    dom_read_incl_attr: cat(ci("dom_read"), "raw") + cat(ci("attr_enum"), "raw"),
    dom_write: cat(ci("dom_write"), "raw"),
  };
  const reconcileUncorrected = sec(SECTION_GROUPS.reconcile).reduce(
    (a, s) => a + m.tMean[s] - cats.reduce((x, _, c) => x + dom(s, c).raw, 0),
    0,
  );
  // 偏り比（較正 3、ラッパー補正後）で DOM 時間を割った場合の照合。補正が一様な倍率だと仮定した上側の見積り。
  const cal = fullRun.calibration;
  const biasRatio = Math.max(
    1,
    (cal.bias.per_call_sum_ms_median - (cal.bias.calls * cal.wrapper.inner_recorded_ns_per_call) / 1e6) / cal.bias.bulk_ms_median,
  );
  const reconcileScaled = sec(SECTION_GROUPS.reconcile).reduce((a, s) => a + m.tMean[s] - domSection(s) / biasRatio, 0);
  const total = rows.rows + rows.tree + rows.reconcile + rows.dom_read_incl_attr + rows.dom_write + rows.boundary + rows.observer + rows.old_drop + rows.other;
  return {
    rows,
    counts,
    uncorrected,
    reconcileUncorrected,
    reconcileScaled,
    total,
    marks_op_mean: m.op_mean,
    full_op_mean: f.op_mean,
    marks_sections_sum: m.tMean.reduce((a, b) => a + b, 0),
  };
}

function across(rounds, pick) {
  const v = rounds.map(pick);
  return { median: median(v), range: range(v) };
}

export const fmt = (x) => x.toFixed(3);

const ROW_LABELS = [
  ["rows", "行データ（生成・更新・破棄）"],
  ["tree", "Node 木の構築"],
  ["reconcile", "照合（Rust のみ・推定）"],
  ["dom_read_incl_attr", "DOM 読み出し"],
  ["attr_enum", "　うち属性列挙（下限）"],
  ["dom_write", "DOM 書き込み"],
  ["boundary", "境界の内部処理"],
  ["observer", "MutationObserver 呼び出し"],
  ["old_drop", "旧木の drop"],
  ["other", "その他（入口・出口・束縛点解決・commit）"],
];

/** 各ランの mode・sections・categories が期待どおりか確かめ、違えば失敗させる。 */
export function validateRuns(runs, mode, ref) {
  runs.forEach((r, i) => {
    const where = `${mode} run ${i + 1}`;
    if (r.mode !== mode) throw new Error(`${where}: mode is ${JSON.stringify(r.mode)}, expected ${JSON.stringify(mode)} (wrong file passed for --${mode}?)`);
    for (const key of ["sections", "categories"]) {
      if (!Array.isArray(r[key]) || r[key].length === 0) throw new Error(`${where}: ${key} is missing or empty`);
      if (ref && JSON.stringify(r[key]) !== JSON.stringify(ref[key])) throw new Error(`${where}: ${key} differ from the first marks run`);
    }
  });
}

/** 3 構成の JSONL から markdown を作る。 */
export function render({ plain, marks, full }) {
  const out = [];
  const nr = Math.min(marks.length, full.length);
  if (nr === 0) throw new Error(`no rounds to aggregate: marks has ${marks.length} lines, full has ${full.length} lines (need at least 1 each)`);
  validateRuns(marks, "marks", marks[0]);
  validateRuns(full, "full", marks[0]);
  if (plain.length === 0) throw new Error("plain has 0 lines (need at least 1; pass --plain with a plain-mode JSONL)");
  validateRuns(plain, "plain");
  out.push(`ラウンド数: plain ${plain.length} / marks ${marks.length} / full ${full.length}（行の値は marks と full の同順位の対）`);
  out.push("");
  out.push("### op_ms と計測の負荷（ms、ランごとの反復平均の中央値。p50 は反復 p50 の中央値）");
  out.push("");
  out.push("| 操作 | plain 平均 | marks 平均 | full 平均 | plain p50 | marks p50 | full p50 |");
  out.push("|---|---|---|---|---|---|---|");
  for (const op of ["create", "update", "clear"]) {
    const g = (runs) => runs.map((r) => summarizeRun(r, op));
    const cell = (runs, key) => fmt(median(g(runs).map((s) => s[key])));
    out.push(
      `| ${op} | ${cell(plain, "op_mean")} | ${cell(marks, "op_mean")} | ${cell(full, "op_mean")} | ${cell(plain, "op_p50")} | ${cell(marks, "op_p50")} | ${cell(full, "op_p50")} |`,
    );
  }
  for (const op of ["create", "update", "clear"]) {
    const rounds = [];
    for (let k = 0; k < nr; k += 1) rounds.push(buildRows(marks[k], full[k], op));
    const tot = across(rounds, (r) => r.marks_op_mean).median;
    out.push("");
    out.push(`### ${op} の段階別（ms、marks の op 平均 ${fmt(tot)} ms に対する割合）`);
    out.push("");
    out.push("| 段階 | 平均 ms（中央値） | 範囲 | 割合 | 呼び出し回数 |");
    out.push("|---|---|---|---|---|");
    for (const [key, label] of ROW_LABELS) {
      const v = across(rounds, (r) => r.rows[key]);
      const n = rounds[0].counts[key];
      const cn = n === undefined ? "—" : across(rounds, (r) => r.counts[key]).median.toFixed(0);
      out.push(`| ${label} | ${fmt(v.median)} | ${fmt(v.range[0])}〜${fmt(v.range[1])} | ${((v.median / tot) * 100).toFixed(1)}% | ${cn} |`);
    }
    const t = across(rounds, (r) => r.total);
    out.push(`| 合計 | ${fmt(t.median)} | ${fmt(t.range[0])}〜${fmt(t.range[1])} | ${((t.median / tot) * 100).toFixed(1)}% | — |`);
    const ru = across(rounds, (r) => r.reconcileUncorrected);
    const dr = across(rounds, (r) => r.uncorrected.dom_read_incl_attr);
    const dw = across(rounds, (r) => r.uncorrected.dom_write);
    const rs = across(rounds, (r) => r.reconcileScaled);
    out.push("");
    out.push(
      `照合の見積りの幅: 補正済み ${fmt(across(rounds, (r) => r.rows.reconcile).median)} ms〜偏り比で割った場合 ${fmt(rs.median)} ms`,
    );
    out.push("");
    out.push(
      `補正前（ラッパーが記録する no-op 1 回分を差し引かない値）: 照合 ${fmt(ru.median)} ms、DOM 読み出し ${fmt(dr.median)} ms、DOM 書き込み ${fmt(dw.median)} ms`,
    );
  }
  out.push("");
  out.push("### 較正（full ラン、ラウンド間の中央値）");
  out.push("");
  const cal = (pick) => median(full.map(pick));
  out.push(`- crossOriginIsolated: ${full.every((r) => r.calibration.resolution.crossOriginIsolated)}`);
  out.push(`- performance.now() の正の差分の最小: ${fmt(cal((r) => r.calibration.resolution.min_ms))} ms`);
  out.push(`- ラッパー 1 回あたり: 素 ${cal((r) => r.calibration.wrapper.raw_ns_per_call).toFixed(1)} ns、包み ${cal((r) => r.calibration.wrapper.wrapped_ns_per_call).toFixed(1)} ns、ラッパー自身の記録 ${cal((r) => r.calibration.wrapper.inner_recorded_ns_per_call).toFixed(1)} ns`);
  const ratio = cal((r) => r.calibration.bias.ratio_per_call_over_bulk);
  const corrRatio = cal(
    (r) =>
      (r.calibration.bias.per_call_sum_ms_median - (r.calibration.bias.calls * r.calibration.wrapper.inner_recorded_ns_per_call) / 1e6) /
      r.calibration.bias.bulk_ms_median,
  );
  out.push(`- 偏りの確認（createTextNode ${full[0].calibration.bias.calls} 回）: per-call 合計 / 一括 = ${ratio.toFixed(2)}、補正後 ${corrRatio.toFixed(2)}`);
  const unc = {};
  for (const r of full) for (const [k, v] of Object.entries(r.unclassified)) unc[k] = (unc[k] ?? 0) + v;
  out.push(`- 未分類の import: ${Object.keys(unc).length === 0 ? "なし" : Object.keys(unc).join(", ")}`);
  return out.join("\n");
}

function main() {
  const a = process.argv.slice(2);
  const get = (k) => {
    const i = a.indexOf(k);
    if (i < 0 || a[i + 1] === undefined) throw new Error(`missing ${k}`);
    return a[i + 1];
  };
  const text = render({ plain: readJsonl(get("--plain")), marks: readJsonl(get("--marks")), full: readJsonl(get("--full")) });
  console.log(text);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    main();
  } catch (err) {
    console.error(`[stage-timing] ${err.message ?? err}`);
    process.exitCode = 1;
  }
}
