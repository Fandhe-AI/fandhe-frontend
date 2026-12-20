#!/usr/bin/env node
// 1 ランの JSONL が無効ランの条件に当たらないかを確かめる（session.sh 専用、#4593）。
//
//   node bench/batch-dist-effect/validate-run.mjs <file> <構成名> <mount|hydrated>
//
// mount は bench/stage-timing/run.mjs の出力（create・update・clear）、hydrated は run-hydrated.mjs の出力（update だけ）。
// 終了コード 0 = 有効、1 = 無効（理由を stderr へ 1 行）。
import { fileURLToPath } from "node:url";
import { readJsonl } from "../stage-timing/aggregate.mjs";

export const REPS = 300;
export const CONFIGS = ["batch", "batch-aa", "rowwise"];

/** variants.sh の suffix_of と同じ印。 */
export const suffixOf = (name) => `+bde-${name}`;

const OPS = { mount: ["create", "update", "clear"], hydrated: ["update"] };

/** 無効の理由を返す。有効なら null。 */
export function invalidReason(runs, name, kind) {
  if (!CONFIGS.includes(name)) return `unknown config ${name}`;
  if (!OPS[kind]) return `unknown kind ${kind}`;
  if (runs.length !== 1) return `expected 1 run, got ${runs.length}`;
  const run = runs[0];
  if (run.mode !== "plain") return `mode ${run.mode} != plain`;
  if (run.rows_ok !== true || run.escape_ok !== true) return "rows_ok/escape_ok is not true";
  if (run.reps !== REPS) return `reps ${run.reps} != ${REPS}`;
  for (const op of OPS[kind]) {
    if (run.ops?.[op]?.op_ms?.length !== REPS) return `${op} op_ms length != ${REPS}`;
    if (run.ops?.[op]?.layout_ms?.length !== REPS) return `${op} layout_ms length != ${REPS}`;
  }
  if (kind === "hydrated") {
    // 引き継いだ行のまま測れたこと（作り直されていれば mount を測ったことになる）。
    for (const key of ["adopted", "adopted_after"]) {
      if (run[key]?.main !== true || run[key]?.side !== true) return `${key} is not true`;
    }
    if (run.profile !== "hydrated") return `profile ${run.profile} != hydrated`;
  }
  if (!String(run.version ?? "").endsWith(suffixOf(name))) return `version ${run.version} does not end with ${suffixOf(name)}`;
  return null;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [file, name, kind] = process.argv.slice(2);
  try {
    const reason = invalidReason(readJsonl(file), name, kind);
    if (reason) {
      console.error(`[validate-run] ${reason}`);
      process.exitCode = 1;
    }
  } catch (e) {
    console.error(`[validate-run] ${e.message}`);
    process.exitCode = 1;
  }
}
