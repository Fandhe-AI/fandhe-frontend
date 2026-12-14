#!/usr/bin/env node
// 新 API の工程別計測（run.mjs --profile owned の JSONL）を markdown の表へ集計する。
//
//   node bench/owned-stage-timing/aggregate.mjs --plain f --marks f --full f \
//     [--nochecked f] [--checkedx8 f] [--nostrip f] [--both f] [--legacy f]
//
// 行の順がラウンド順。値は反復の平均をラウンドごとに出し、ラウンド間の中央値と範囲で示す。
// 除去構成の差は同じラウンドの plain との対で取る（run_csr の p50 は 0.1 ms 刻みで差を分解できない）。
import { fileURLToPath } from "node:url";
import { mean, median, p50, range, readJsonl } from "../stage-timing/aggregate.mjs";
import { CATEGORIES, SECTIONS } from "./profile.mjs";

export const fmt = (x, d = 3) => x.toFixed(d);
const OPS = ["create", "update", "clear"];
/** create の `checked` 呼び出し回数（行 1,000 × 束縛 2）。 */
export const CHECKED_CALLS_CREATE = 2000;
/** checked-x8 が足す追加呼び出しの倍数（計 8 回 = 本来 1 + 追加 7）。 */
export const X8_EXTRA = 7;

export function opMean(run, op) {
  return mean(run.ops[op].op_ms);
}

function sectionMeans(run, op) {
  const o = run.ops[op];
  return run.sections.map((_, s) => mean(o.t.map((r) => r[s])));
}

/** marks ラン k と full ラン k から op の工程別の値（ms・呼び出し回数）を作る。合計は marks の op 平均に一致する。 */
export function buildStages(marksRun, fullRun, op) {
  const secs = marksRun.sections;
  const cats = marksRun.categories;
  const nc = cats.length;
  const si = (n) => secs.indexOf(n);
  const ci = (n) => cats.indexOf(n);
  const t = sectionMeans(marksRun, op);
  const f = fullRun.ops[op];
  const innerMs = fullRun.calibration.wrapper.inner_recorded_ns_per_call / 1e6;
  const cn = (s, c) => f.cn_sum[s * nc + c] / fullRun.reps;
  const dom = (s, c) => Math.max(0, f.ct_sum[s * nc + c] / fullRun.reps - cn(s, c) * innerMs);
  const domAll = (s) => cats.reduce((a, _, c) => a + dom(s, c), 0);
  const callsAll = (s) => cats.reduce((a, _, c) => a + cn(s, c), 0);
  const resid = (s) => t[si(s)] - domAll(si(s));
  const rb = si("rows_build");
  const rows = [
    { key: "action", label: "状態更新（action: Component::update）", ms: t[si("action")] },
    { key: "keys", label: "キー列の収集", ms: t[si("keys")] },
    { key: "validate", label: "キー検証（validate_keys）", ms: t[si("validate")] },
    { key: "reconcile", label: "照合・行の組み立て（Rust + 残る行の fill）", ms: t[si("reconcile")] + t[si("assemble")], calls: callsAll(si("reconcile")) + callsAll(si("assemble")) },
    ...[
      ["clone", "行の実体化: 複製（cloneNode）"],
      ["resolve", "行の実体化: 束縛点の解決（走査・型確認）"],
      ["write", "行の実体化: 束縛点への書き込み"],
      ["insert", "行の実体化: fragment への追加"],
    ].map(([c, label]) => ({ key: `rb_${c}`, label, ms: dom(rb, ci(c)), calls: cn(rb, ci(c)) })),
    {
      key: "rb_other",
      label: "行の実体化: その他の DOM・境界",
      ms: ["dom_read_other", "attr_scan", "clear", "boundary_internal", "observer", "unclassified"].reduce((a, c) => a + dom(rb, ci(c)), 0),
      calls: ["dom_read_other", "attr_scan", "clear", "boundary_internal", "observer", "unclassified"].reduce((a, c) => a + cn(rb, ci(c)), 0),
    },
    { key: "rb_rust", label: "行の実体化: Rust のみ・推定（checked・find_slot・前回値コピー・割り当て）", ms: resid("rows_build") },
    { key: "insert", label: "DOM への挿入（insertBefore）", ms: t[si("insert")] },
    { key: "commit_keys", label: "キー列の確定（to_owned）", ms: t[si("commit_keys")] },
    { key: "strip", label: "strip_dangerous_attrs", ms: t[si("strip")], calls: callsAll(si("strip")) },
    { key: "other", label: "その他（入口・lookup・tail・出口）", ms: t[si("entry")] + t[si("lookup")] + t[si("tail")] + t[si("exit")] },
  ];
  const total = rows.reduce((a, r) => a + r.ms, 0);
  return { rows, total, marks_op_mean: opMean(marksRun, op), strip_dom: domAll(si("strip")) };
}

const across = (rounds, pick) => {
  const v = rounds.map(pick);
  return { median: median(v), range: range(v) };
};

/** 除去・増幅構成の差。ラウンドごとの（構成 − plain）の中央値と範囲、plain 中央値に対する割合。 */
export function diffs(plain, other, op) {
  const n = Math.min(plain.length, other.length);
  const d = [];
  for (let k = 0; k < n; k += 1) d.push(opMean(other[k], op) - opMean(plain[k], op));
  const base = median(plain.slice(0, n).map((r) => opMean(r, op)));
  const m = median(d);
  return { median: m, range: range(d), pct: (m / base) * 100, rounds: n };
}

/** checked 1 回あたりの費用（ns）。(x8 − plain) / 追加回数 / 呼び出し回数。 */
export function checkedPerCallNs(plain, x8) {
  const n = Math.min(plain.length, x8.length);
  const v = [];
  for (let k = 0; k < n; k += 1) v.push(((opMean(x8[k], "create") - opMean(plain[k], "create")) / X8_EXTRA / CHECKED_CALLS_CREATE) * 1e6);
  return { median: median(v), range: range(v) };
}

export function validateRuns(runs, name, expect) {
  runs.forEach((r, i) => {
    const where = `${name} run ${i + 1}`;
    if (expect.mode && r.mode !== expect.mode) throw new Error(`${where}: mode is ${r.mode}, expected ${expect.mode}`);
    // 構成名は互いの部分文字列になりうる（owned-nochecked と owned-nochecked-nostrip）ので末尾一致で照合する。
    if (expect.version && !(r.version ?? "").endsWith(expect.version)) throw new Error(`${where}: version ${r.version} does not end with ${expect.version}`);
    if (expect.profile && r.profile !== expect.profile) throw new Error(`${where}: profile is ${r.profile}, expected ${expect.profile}`);
    if (!r.rows_ok || !r.escape_ok) throw new Error(`${where}: rows_ok/escape_ok is not true`);
    if (expect.sections && JSON.stringify(r.sections) !== JSON.stringify(expect.sections)) throw new Error(`${where}: sections differ`);
    if (expect.categories && JSON.stringify(r.categories) !== JSON.stringify(expect.categories)) throw new Error(`${where}: categories differ`);
  });
}

export function render(input) {
  const { plain, marks, full } = input;
  if (!plain?.length || !marks?.length || !full?.length) throw new Error("plain, marks and full each need at least 1 line");
  validateRuns(plain, "plain", { mode: "plain", version: "+spike-owned-base" });
  const owned = { profile: "owned", sections: SECTIONS, categories: CATEGORIES };
  validateRuns(marks, "marks", { mode: "marks", version: "+spike-owned-timed", ...owned });
  validateRuns(full, "full", { mode: "full", version: "+spike-owned-timed", ...owned });
  const opt = [
    ["nochecked", "owned-nochecked"],
    ["checkedx8", "owned-checkedx8"],
    ["nostrip", "owned-nostrip"],
    ["both", "owned-nochecked-nostrip"],
    ["legacy", "legacy-base"],
  ];
  for (const [k, v] of opt) if (input[k]?.length) validateRuns(input[k], k, { mode: "plain", version: `+spike-${v}` });
  const out = [];
  const nr = Math.min(marks.length, full.length);
  out.push(`ラウンド数: plain ${plain.length} / marks ${marks.length} / full ${full.length}（工程別の行は marks と full の同順位の対）`);
  out.push("");
  out.push("### op_ms（ms、ランごとの反復平均のラウンド間中央値 [範囲]）");
  out.push("");
  const cfgs = [["plain（owned-base）", plain], ["marks", marks], ["full", full], ...opt.filter(([k]) => input[k]?.length).map(([k, v]) => [v, input[k]])];
  out.push("| 構成 | create | update | clear |");
  out.push("|---|---|---|---|");
  for (const [name, runs] of cfgs) {
    const cells = OPS.map((op) => {
      const v = runs.map((r) => opMean(r, op));
      const [lo, hi] = range(v);
      return `${fmt(median(v))} [${fmt(lo)}〜${fmt(hi)}]`;
    });
    out.push(`| ${name} | ${cells.join(" | ")} |`);
  }
  out.push("");
  out.push(`plain の p50（反復 p50 の中央値）: create ${fmt(median(plain.map((r) => p50(r.ops.create.op_ms))))} / update ${fmt(median(plain.map((r) => p50(r.ops.update.op_ms))))} / clear ${fmt(median(plain.map((r) => p50(r.ops.clear.op_ms))))} ms`);
  for (const op of OPS) {
    const rounds = [];
    for (let k = 0; k < nr; k += 1) rounds.push(buildStages(marks[k], full[k], op));
    const tot = across(rounds, (r) => r.marks_op_mean).median;
    out.push("");
    out.push(`### ${op} の工程別（ms、marks の op 平均 ${fmt(tot)} ms に対する割合）`);
    out.push("");
    out.push("| 工程 | 平均 ms（中央値） | 範囲 | 割合 | 呼び出し回数 |");
    out.push("|---|---|---|---|---|");
    rounds[0].rows.forEach((row, i) => {
      const v = across(rounds, (r) => r.rows[i].ms);
      const c = row.calls === undefined ? "—" : across(rounds, (r) => r.rows[i].calls).median.toFixed(0);
      out.push(`| ${row.label} | ${fmt(v.median)} | ${fmt(v.range[0])}〜${fmt(v.range[1])} | ${((v.median / tot) * 100).toFixed(1)}% | ${c} |`);
    });
    const t = across(rounds, (r) => r.total);
    out.push(`| 合計 | ${fmt(t.median)} | ${fmt(t.range[0])}〜${fmt(t.range[1])} | ${((t.median / tot) * 100).toFixed(1)}% | — |`);
  }
  out.push("");
  out.push("### 除去・増幅構成と plain の差（同じラウンドの対、ms）");
  out.push("");
  out.push("| 構成 | create 差（中央値 [範囲]） | create 割合 | update 差 | clear 差 |");
  out.push("|---|---|---|---|---|");
  for (const [k, v] of opt) {
    if (!input[k]?.length) continue;
    const dc = diffs(plain, input[k], "create");
    const du = diffs(plain, input[k], "update");
    const dl = diffs(plain, input[k], "clear");
    out.push(`| ${v} | ${fmt(dc.median)} [${fmt(dc.range[0])}〜${fmt(dc.range[1])}] | ${dc.pct.toFixed(1)}% | ${fmt(du.median)} | ${fmt(dl.median)} |`);
  }
  if (input.checkedx8?.length) {
    const c = checkedPerCallNs(plain, input.checkedx8);
    out.push("");
    out.push(`checked 1 回あたりの費用（create、(x8 − plain) / ${X8_EXTRA} / ${CHECKED_CALLS_CREATE} 回）: ${c.median.toFixed(1)} ns [${c.range[0].toFixed(1)}〜${c.range[1].toFixed(1)}]（create 全体で ${fmt((c.median * CHECKED_CALLS_CREATE) / 1e6)} ms）`);
  }
  if (input.legacy?.length && input.both?.length) {
    const gap = diffs(input.legacy, plain, "create");
    const removed = diffs(plain, input.both, "create");
    out.push("");
    out.push(`新 − 旧（create）: ${fmt(gap.median)} ms。両方を外した差 ${fmt(removed.median)} ms は、この差の ${((-removed.median / gap.median) * 100).toFixed(0)}% に当たる`);
  }
  out.push("");
  out.push("### 較正（full ラン、ラウンド間の中央値）");
  out.push("");
  const cal = (pick) => median(full.map(pick));
  out.push(`- crossOriginIsolated: ${full.every((r) => r.calibration.resolution.crossOriginIsolated)}`);
  out.push(`- performance.now() の正の差分の最小: ${fmt(cal((r) => r.calibration.resolution.min_ms))} ms`);
  out.push(`- ラッパー 1 回あたり: 素 ${cal((r) => r.calibration.wrapper.raw_ns_per_call).toFixed(1)} ns、包み ${cal((r) => r.calibration.wrapper.wrapped_ns_per_call).toFixed(1)} ns、ラッパー自身の記録 ${cal((r) => r.calibration.wrapper.inner_recorded_ns_per_call).toFixed(1)} ns`);
  out.push(`- 偏り（createTextNode）: per-call 合計 / 一括 = ${cal((r) => r.calibration.bias.ratio_per_call_over_bulk).toFixed(2)}`);
  const unc = {};
  for (const r of full) for (const [k, v] of Object.entries(r.unclassified)) unc[k] = (unc[k] ?? 0) + v;
  out.push(`- 未分類の import: ${Object.keys(unc).length === 0 ? "なし" : Object.keys(unc).join(", ")}`);
  return out.join("\n");
}

function main() {
  const a = process.argv.slice(2);
  const get = (k, req) => {
    const i = a.indexOf(k);
    if (i < 0 || a[i + 1] === undefined) {
      if (req) throw new Error(`missing ${k}`);
      return null;
    }
    return a[i + 1];
  };
  const input = { plain: readJsonl(get("--plain", true)), marks: readJsonl(get("--marks", true)), full: readJsonl(get("--full", true)) };
  for (const k of ["nochecked", "checkedx8", "nostrip", "both", "legacy"]) {
    const p = get(`--${k}`, false);
    if (p) input[k] = readJsonl(p);
  }
  console.log(render(input));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    main();
  } catch (err) {
    console.error(`[owned-stage-timing] ${err.message ?? err}`);
    process.exitCode = 1;
  }
}
