#!/usr/bin/env node
// 1 ランの JSONL が 報告の判定規則の無効ランの条件に当たらないかを確かめる（session.sh 専用）。
//
//   node bench/clear-stage-timing/validate-run.mjs <file> <構成名> <plain|marks|full>
//
// 終了コード 0 = 有効、1 = 無効（理由を stderr へ 1 行）。終了コードの確認は呼び出し側が行う。
import { fileURLToPath } from "node:url";
import { readJsonl } from "../stage-timing/aggregate.mjs";
import { identityOk } from "./aggregate.mjs";

export const REPS = 100;

/** spike.sh の suffix_of と同じ印。 */
export function suffixOf(name) {
  if (name === "fandhe-timed") return "+spike-clear-timed";
  if (/^fandhe-.+-timed$/.test(name)) return `+spike-${name}+spike-clear-timed`;
  if (name === "vanilla-timed") return "+spike-vclear-timed";
  if (/^vanilla-.+-timed$/.test(name)) return `+spike-${name}+spike-vclear-timed`;
  return `+spike-${name}`;
}

/**
 * clear の op で `unclassified` に分類された呼び出しの数（full のみ）。
 * 数えるのに要るデータ（`unclassified` の分類・区間 × 分類の長さの `cn_sum`）が欠けていれば null を返す。
 */
export function unclassifiedCalls(run) {
  const nc = run.categories?.length ?? 0;
  const ns = run.sections?.length ?? 0;
  const u = run.categories?.indexOf("unclassified") ?? -1;
  const cn = run.ops?.clear?.cn_sum;
  if (u < 0 || nc === 0 || ns === 0 || !Array.isArray(cn) || cn.length !== ns * nc) return null;
  let n = 0;
  for (let i = u; i < cn.length; i += nc) {
    if (!Number.isFinite(cn[i])) return null;
    n += cn[i];
  }
  return n;
}

/** ラン全体の `unclassified`（import 名 → 呼び出し数）の合計。形が崩れていれば null。 */
export function runUnclassifiedTotal(run) {
  const m = run.unclassified;
  if (m === null || typeof m !== "object" || Array.isArray(m)) return null;
  let n = 0;
  for (const v of Object.values(m)) {
    if (!Number.isFinite(v)) return null;
    n += v;
  }
  return n;
}

/** 無効の理由を返す。有効なら null。 */
export function invalidReason(runs, name, mode) {
  if (runs.length !== 1) return `expected 1 run, got ${runs.length}`;
  const run = runs[0];
  if (run.mode !== mode) return `mode ${run.mode} != ${mode}`;
  if (run.rows_ok !== true || run.escape_ok !== true) return "rows_ok/escape_ok is not true";
  if (run.reps !== REPS || run.ops?.clear?.op_ms?.length !== REPS) return `reps != ${REPS}`;
  if (!String(run.version ?? "").endsWith(suffixOf(name))) return `version ${run.version} does not end with ${suffixOf(name)}`;
  if (mode !== "plain" && !identityOk(run)) return "section sum differs from op mean by more than 1%";
  if (mode === "full") {
    const n = unclassifiedCalls(run);
    if (n === null) return "clear cn_sum or the unclassified category is missing";
    if (n > 0) return "clear has unclassified calls";
    const total = runUnclassifiedTotal(run);
    if (total === null) return "run unclassified map is missing";
    if (total > 0) return "run has unclassified calls";
  }
  return null;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [file, name, mode] = process.argv.slice(2);
  try {
    const reason = invalidReason(readJsonl(file), name, mode);
    if (reason) {
      console.error(`[clear-validate] ${reason}`);
      process.exitCode = 1;
    }
  } catch (e) {
    console.error(`[clear-validate] ${e.message}`);
    process.exitCode = 1;
  }
}
