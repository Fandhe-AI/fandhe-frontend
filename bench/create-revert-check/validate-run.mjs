#!/usr/bin/env node
// 1 ランの JSONL が無効ランの条件に当たらないかを確かめる（session.sh 専用、#4574）。
//
//   node bench/create-revert-check/validate-run.mjs <file> <構成名>
//
// 終了コード 0 = 有効、1 = 無効（理由を stderr へ 1 行）。
import { fileURLToPath } from "node:url";
import { readJsonl } from "../stage-timing/aggregate.mjs";

export const REPS = 300;
export const CONFIGS = ["main", "main-aa", "no4564", "no4565", "none"];

/** spike.sh の suffix_of と同じ印。 */
export const suffixOf = (name) => `+spike-${name}`;

/** 無効の理由を返す。有効なら null。 */
export function invalidReason(runs, name) {
  if (!CONFIGS.includes(name)) return `unknown config ${name}`;
  if (runs.length !== 1) return `expected 1 run, got ${runs.length}`;
  const run = runs[0];
  if (run.mode !== "plain") return `mode ${run.mode} != plain`;
  if (run.rows_ok !== true || run.escape_ok !== true) return "rows_ok/escape_ok is not true";
  if (run.reps !== REPS) return `reps ${run.reps} != ${REPS}`;
  for (const op of ["create", "update", "clear"]) {
    if (run.ops?.[op]?.op_ms?.length !== REPS) return `${op} op_ms length != ${REPS}`;
  }
  if (!String(run.version ?? "").endsWith(suffixOf(name))) return `version ${run.version} does not end with ${suffixOf(name)}`;
  return null;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [file, name] = process.argv.slice(2);
  try {
    const reason = invalidReason(readJsonl(file), name);
    if (reason) {
      console.error(`[revert-check-validate] ${reason}`);
      process.exitCode = 1;
    }
  } catch (e) {
    console.error(`[revert-check-validate] ${e.message}`);
    process.exitCode = 1;
  }
}
