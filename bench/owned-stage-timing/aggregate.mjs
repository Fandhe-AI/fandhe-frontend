#!/usr/bin/env node
// 新 API の工程別計測（run.mjs --profile owned の JSONL）を markdown の表へ集計する。
//
//   node bench/owned-stage-timing/aggregate.mjs --plain f --marks f --full f \
//     [--nochecked f] [--checkedx8 f] [--findslotx8 f] [--allocx8 f] [--vecx8 f]
//
// 行の順がラウンド順。値は反復の平均をラウンドごとに出し、ラウンド間の中央値と範囲で示す。
// 除去構成の差は同じラウンドの plain との対で取る（run_csr の p50 は 0.1 ms 刻みで差を分解できない）。
import { fileURLToPath } from "node:url";
import { mean, median, p50, range, readJsonl } from "../stage-timing/aggregate.mjs";
import { CATEGORIES, SECTIONS } from "./profile.mjs";

export const fmt = (x, d = 3) => x.toFixed(d);
const OPS = ["create", "update", "clear"];
/** 増幅構成が足す追加回数（計 8 回 = 本来 1 + 追加 7）。 */
export const X8_EXTRA = 7;
/**
 * op あたりの呼び出し回数（行 1,000 × 束縛 2。束縛は `bench/csr/fandhe/src/owned.rs` の ROW の id・label）。
 * create・update とも全行・全束縛で `write` → `checked` → `set`（`find_slot` を 1 回）が走る。
 * instantiate は create の新規 1,000 行だけ（update は新規行なし）。apply は op あたり 1 回。
 */
export const CALLS = {
  checked: { create: 2000, update: 2000 },
  findslot: { create: 2000, update: 2000 },
  instantiate: { create: 1000, update: 0 },
  applyvec: { create: 1, update: 1 },
};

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
  const asm = si("assemble");
  const otherCats = ["dom_read_other", "attr_scan", "clear", "boundary_internal", "observer", "unclassified"];
  const rows = [
    { key: "action", label: "状態更新（action: Component::update）", ms: t[si("action")] },
    { key: "keys", label: "キー列の収集", ms: t[si("keys")] },
    { key: "validate", label: "キー列の検証（同一列の比較 + validate_keys）", ms: t[si("validate")] },
    { key: "reconcile", label: "照合（reconcile）と行の除去・移動", ms: t[si("reconcile")], calls: callsAll(si("reconcile")) },
    ...[
      ["clone", "行の実体化: 複製（cloneNode）"],
      ["resolve", "行の実体化: 束縛点の解決（走査・型確認）"],
      ["write", "行の実体化: 束縛点への書き込み"],
      ["insert", "行の実体化: fragment への追加"],
    ].map(([c, label]) => ({ key: `rb_${c}`, label, ms: dom(rb, ci(c)), calls: cn(rb, ci(c)) })),
    {
      key: "rb_other",
      label: "行の実体化: その他の DOM・境界",
      ms: otherCats.reduce((a, c) => a + dom(rb, ci(c)), 0),
      calls: otherCats.reduce((a, c) => a + cn(rb, ci(c)), 0),
    },
    { key: "rb_rust", label: "行の実体化: Rust のみ・推定（checked・find_slot・前回値コピー・確保）", ms: resid("rows_build") },
    { key: "insert", label: "DOM への挿入（insertBefore）", ms: t[si("insert")] },
    { key: "fresh_alloc", label: "apply の fresh の確保（host.fresh）", ms: t[si("fresh_alloc")] },
    { key: "assemble_prep", label: "apply の Vec 準備（old_slots・rows の確保と fresh の受け取り）", ms: t[si("assemble_prep")] },
    { key: "asm_write", label: "行の組み立て: 残る行の書き込み（DOM）", ms: dom(asm, ci("write")), calls: cn(asm, ci("write")) },
    {
      key: "asm_other",
      label: "行の組み立て: その他の DOM・境界",
      ms: domAll(asm) - dom(asm, ci("write")),
      calls: callsAll(asm) - cn(asm, ci("write")),
    },
    { key: "asm_rust", label: "行の組み立て: Rust のみ・推定（fill・find_slot・needs_write・前回値の比較）", ms: resid("assemble") },
    { key: "commit_keys", label: "キー列の確定（to_owned。同一列なら移すだけ）", ms: t[si("commit_keys")] },
    { key: "other", label: "その他（入口・lookup・tail・出口）", ms: t[si("entry")] + t[si("lookup")] + t[si("tail")] + t[si("exit")] },
  ];
  const total = rows.reduce((a, r) => a + r.ms, 0);
  return { rows, total, marks_op_mean: opMean(marksRun, op), sections: Object.fromEntries(secs.map((n, i) => [n, t[i]])) };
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

/** 増幅構成 1 回あたりの費用（ns）。(x8 − plain) / 追加回数 / 呼び出し回数。呼び出しが 0 回の op は null。 */
export function perCallNs(plain, x8, op, calls) {
  if (calls === 0) return null;
  const n = Math.min(plain.length, x8.length);
  const v = [];
  for (let k = 0; k < n; k += 1) v.push(((opMean(x8[k], op) - opMean(plain[k], op)) / X8_EXTRA / calls) * 1e6);
  return { median: median(v), range: range(v) };
}

/** 候補の寄与（ms）。ラウンドごとの値から中央値と範囲を返す。 */
function contribution(plain, x8, op, calls) {
  const n = Math.min(plain.length, x8.length);
  const v = [];
  for (let k = 0; k < n; k += 1) v.push((opMean(x8[k], op) - opMean(plain[k], op)) / X8_EXTRA);
  return calls === 0 ? null : { median: median(v), range: range(v) };
}

export function validateRuns(runs, name, expect) {
  runs.forEach((r, i) => {
    const where = `${name} run ${i + 1}`;
    if (expect.mode && r.mode !== expect.mode) throw new Error(`${where}: mode is ${r.mode}, expected ${expect.mode}`);
    // 構成名は互いの部分文字列になりうるので末尾一致で照合する。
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
    ["findslotx8", "owned-findslotx8"],
    ["allocx8", "owned-allocx8"],
    ["vecx8", "owned-vecx8"],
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
  const amp = [
    ["checkedx8", "checked", "checked（検証の呼び出し）"],
    ["findslotx8", "findslot", "C2 find_slot"],
    ["allocx8", "instantiate", "C3 instantiate の確保（上限の目安）"],
    ["vecx8", "applyvec", "C4 apply の Vec 3 本（fresh・old_slots・rows）"],
  ].filter(([k]) => input[k]?.length);
  if (amp.length) {
    out.push("");
    out.push("### 増幅構成の傾きから推定した 1 回あたりの費用");
    out.push("");
    out.push("| 項目 | op | 1 回あたり ns（中央値 [範囲]） | 回数 | 推定 ms（中央値 [範囲]） |");
    out.push("|---|---|---|---|---|");
    for (const [k, c, label] of amp) {
      for (const op of ["create", "update"]) {
        const calls = CALLS[c][op];
        const p = perCallNs(plain, input[k], op, calls);
        const e = contribution(plain, input[k], op, calls);
        if (!p) continue;
        out.push(`| ${label} | ${op} | ${p.median.toFixed(1)} [${p.range[0].toFixed(1)}〜${p.range[1].toFixed(1)}] | ${calls} | ${fmt(e.median)} [${fmt(e.range[0])}〜${fmt(e.range[1])}] |`);
      }
    }
  }
  out.push("");
  out.push("### 候補別の寄与（op の plain 平均に対する割合）");
  out.push("");
  out.push("| 候補 | op | 推定 ms（中央値） | 範囲 | 割合 | 備考 |");
  out.push("|---|---|---|---|---|---|");
  const cands = [];
  for (const [k, c, label] of [["findslotx8", "findslot", "C2 find_slot の添字渡し"], ["allocx8", "instantiate", "C3 instantiate の確保集約（上限）"], ["vecx8", "applyvec", "C4 apply の Vec 削減（判定値）"]]) {
    if (!input[k]?.length) continue;
    for (const op of ["create", "update"]) {
      const e = contribution(plain, input[k], op, CALLS[c][op]);
      if (e) cands.push({ label, op, v: e, note: k === "vecx8" ? "増幅の傾き（判定に使う）" : "増幅の傾き" });
    }
  }
  for (const op of ["create", "update"]) {
    const v = across(
      Array.from({ length: nr }, (_, k) => buildStages(marks[k], full[k], op)),
      (r) => r.sections.assemble_prep + r.sections.fresh_alloc,
    );
    cands.push({ label: "C4 区間の直接計時（fresh_alloc + assemble_prep）", op, v: { median: v.median, range: v.range }, note: "照合用（判定に使わない）" });
  }
  for (const { label, op, v, note } of cands) {
    const base = median(plain.map((r) => opMean(r, op)));
    out.push(`| ${label} | ${op} | ${fmt(v.median)} | ${fmt(v.range[0])}〜${fmt(v.range[1])} | ${((v.median / base) * 100).toFixed(1)}% | ${note} |`);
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
  const hit = Object.entries(unc).filter(([, n]) => n > 0).map(([k, n]) => `${k}（${n}）`);
  out.push(`- 未分類で呼ばれた import: ${hit.length === 0 ? "なし" : hit.join(", ")}`);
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
  for (const k of ["nochecked", "checkedx8", "findslotx8", "allocx8", "vecx8"]) {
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
