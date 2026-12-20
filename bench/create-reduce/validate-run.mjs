#!/usr/bin/env node
// 1 ランの JSONL が無効ランの条件に当たらないかを確かめる（session.sh 専用、#4594）。
//
//   node bench/create-reduce/validate-run.mjs <file> <構成名> <create|mount|hydrated|trace> [反復数]
//
// create・mount は bench/stage-timing/run.mjs、hydrated は bench/batch-dist-effect/run-hydrated.mjs、trace は create-stage-timing/layout-probe.mjs の出力。
// 反復数の引数は手元の試走専用。終了コード 0 = 有効、1 = 無効（理由を stderr へ 1 行）。
import { fileURLToPath } from "node:url";
import { readJsonl } from "../stage-timing/aggregate.mjs";
import { ADOPT, REPS, SCREEN, suffixOf } from "./config.mjs";

const OPS = { create: ["create"], mount: ["create", "update", "clear"], hydrated: ["update"] };
const NAMES = new Set([...SCREEN, ...ADOPT]);

/** 無効の理由を返す。有効なら null。 */
export function invalidReason(runs, name, kind, reps = kind === "trace" ? REPS.trace : REPS.plain) {
  if (!NAMES.has(name)) return `unknown config ${name}`;
  if (kind !== "trace" && !OPS[kind]) return `unknown kind ${kind}`;
  if (runs.length !== 1) return `expected 1 run, got ${runs.length}`;
  const run = runs[0];
  const mode = kind === "trace" ? "trace" : "plain";
  if (run.mode !== mode) return `mode ${run.mode} != ${mode}`;
  if (run.rows_ok !== true || run.escape_ok !== true) return "rows_ok/escape_ok is not true";
  if (run.reps !== reps) return `reps ${run.reps} != ${reps}`;
  if (!String(run.version ?? "").endsWith(suffixOf(name))) return `version ${run.version} does not end with ${suffixOf(name)}`;
  if (kind === "trace") {
    if (run.problems?.length !== 0) return `trace problems: ${run.problems?.[0] ?? "missing"}`;
    return run.rows?.length === reps ? null : `rows length != ${reps}`;
  }
  for (const op of OPS[kind]) {
    for (const key of ["op_ms", "layout_ms"]) {
      const v = run.ops?.[op]?.[key];
      if (v?.length !== reps || !v.every(Number.isFinite)) return `${op} ${key} is not ${reps} numbers`;
    }
  }
  const extra = Object.keys(run.ops).filter((op) => !OPS[kind].includes(op));
  if (extra.length > 0) return `unexpected ops ${extra.join(", ")}`;
  if (kind === "hydrated") {
    if (run.profile !== "hydrated") return `profile ${run.profile} != hydrated`;
    // 引き継いだ行のまま測れたこと（作り直されていれば mount を測ったことになる）。
    for (const key of ["adopted", "adopted_after"]) if (run[key]?.main !== true || run[key]?.side !== true) return `${key} is not true`;
  }
  return null;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [file, name, kind, reps] = process.argv.slice(2);
  try {
    const reason = invalidReason(readJsonl(file), name, kind, reps === undefined ? undefined : Number(reps));
    if (reason) throw new Error(reason);
  } catch (e) {
    console.error(`[create-reduce-validate] ${e.message}`);
    process.exitCode = 1;
  }
}
