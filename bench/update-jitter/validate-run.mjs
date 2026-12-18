#!/usr/bin/env node
// 1 ランの JSONL が §53.1 の無効ランの条件に当たらないかを確かめる（session.sh 専用、#4553）。
//
//   node bench/update-jitter/validate-run.mjs <file> <fw> [--meta <fandhe の meta.json> --client <wasm-client の版> --full <wasm-full の版>]
//
// 終了コード 0 = 有効、1 = 無効（理由を stderr へ 1 行）。lit の clear の値は条件に使わない。
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readJsonl } from "../stage-timing/aggregate.mjs";

export const REPS = 100;
const SERIES = ["create_ms", "update_ms", "clear_ms", "update_op_ms", "update_layout_ms"];

/** 無効の理由を返す。有効なら null。meta は fandhe のときだけ渡す。 */
export function invalidReason(runs, fw, meta) {
  if (runs.length !== 1) return `expected 1 run, got ${runs.length}`;
  const run = runs[0];
  if (run.framework !== fw && !(fw === "fandhe" && run.framework === "fandhe-frontend")) return `framework ${run.framework} != ${fw}`;
  if (run.rows_ok !== true || run.escape_ok !== true) return "rows_ok/escape_ok is not true";
  for (const s of SERIES) if (run[s]?.iters !== REPS) return `${s}.iters != ${REPS}`;
  if (meta) {
    if (run.version !== meta.client) return `version ${run.version} != ${meta.client}`;
    if (meta.json?.version !== meta.client) return `meta version ${meta.json?.version} != ${meta.client}`;
    if (meta.json?.wasm_full_version !== meta.full) return `wasm_full_version ${meta.json?.wasm_full_version} != ${meta.full}`;
    if (meta.json?.api !== "owned") return `api ${meta.json?.api} != owned`;
    if (String(meta.json?.wasm_opt) !== "116") return `wasm_opt ${meta.json?.wasm_opt} != 116`;
  }
  return null;
}

function parseArgs(argv) {
  const [file, fw, ...rest] = argv;
  const o = { file, fw };
  for (let i = 0; i < rest.length; i += 2) o[rest[i].replace(/^--/, "")] = rest[i + 1];
  return o;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    const a = parseArgs(process.argv.slice(2));
    const meta = a.meta ? { json: JSON.parse(readFileSync(a.meta, "utf8")), client: a.client, full: a.full } : undefined;
    const reason = invalidReason(readJsonl(a.file), a.fw, meta);
    if (reason) {
      console.error(`[update-jitter-validate] ${reason}`);
      process.exitCode = 1;
    }
  } catch (e) {
    console.error(`[update-jitter-validate] ${e.message}`);
    process.exitCode = 1;
  }
}
