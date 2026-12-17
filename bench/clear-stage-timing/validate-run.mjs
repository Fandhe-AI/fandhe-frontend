#!/usr/bin/env node
// 1 ランの JSONL が §48.1 の無効ランの条件に当たらないかを確かめる（session.sh 専用、#4531）。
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
  if (name === "vanilla-timed") return "+spike-vclear-timed";
  return `+spike-${name}`;
}

/** clear の op で `unclassified` に分類された呼び出しの数（full のみ）。 */
export function unclassifiedCalls(run) {
  const nc = run.categories.length;
  const u = run.categories.indexOf("unclassified");
  const cn = run.ops.clear.cn_sum ?? [];
  let n = 0;
  for (let i = u; i < cn.length; i += nc) n += cn[i];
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
  if (mode === "full" && unclassifiedCalls(run) > 0) return "clear has unclassified calls";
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
