#!/usr/bin/env node
// 1 ランの JSONL が §59.1・§66.1 の 6 の無効ランの条件に当たらないかを確かめる（session.sh 専用、#4560・#4577）。
//
//   node bench/csr-rejudge/validate-run.mjs <file> <fw|ALL> --reps <25|100> [--meta <fandhe の meta.json> --client <版> --full <版>]
//
// fw は組 S の 1 ラン、ALL は組 F の 1 ラン（7 種 1 周）。終了コード 0 = 有効、1 = 無効（理由を stderr へ 1 行）。lit の clear は条件に使わない。
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readJsonl } from "../stage-timing/aggregate.mjs";
import { FRAMEWORKS } from "./order.mjs";

const SERIES = ["create_ms", "update_ms", "clear_ms", "create_op_ms", "create_layout_ms", "update_op_ms", "update_layout_ms", "clear_op_ms", "clear_layout_ms"];
const CLEAR_SERIES = new Set(["clear_ms", "clear_op_ms", "clear_layout_ms"]);
const isFandhe = (n) => n === "fandhe" || n === "fandhe-frontend";

/** 1 ランの無効理由。有効なら null。meta は fandhe のときだけ渡す。 */
export function runReason(run, fw, reps, meta) {
  if (run.framework !== fw && !(fw === "fandhe" && isFandhe(run.framework))) return `framework ${run.framework} != ${fw}`;
  if (run.rows_ok !== true || run.escape_ok !== true) return `${fw}: rows_ok/escape_ok is not true`;
  for (const s of SERIES) {
    if (fw === "lit" && CLEAR_SERIES.has(s)) continue;
    if (run[s]?.iters !== reps) return `${fw}: ${s}.iters != ${reps}`;
  }
  if (fw === "fandhe" && meta) {
    if (run.version !== meta.client) return `version ${run.version} != ${meta.client}`;
    const j = meta.json;
    if (j?.version !== meta.client) return `meta version ${j?.version} != ${meta.client}`;
    if (j?.wasm_full_version !== meta.full) return `wasm_full_version ${j?.wasm_full_version} != ${meta.full}`;
    if (j?.api !== "owned") return `api ${j?.api} != owned`;
    if (String(j?.wasm_opt) !== "116") return `wasm_opt ${j?.wasm_opt} != 116`;
  }
  return null;
}

/** ファイル全体の無効理由。fw が "ALL" なら 7 種が 1 回ずつ並ぶこと。 */
export function invalidReason(runs, fw, reps, meta) {
  if (fw === "ALL") {
    if (runs.length !== FRAMEWORKS.length) return `expected ${FRAMEWORKS.length} runs, got ${runs.length}`;
    const names = runs.map((r) => (isFandhe(r.framework) ? "fandhe" : r.framework)).sort();
    if (names.join() !== [...FRAMEWORKS].sort().join()) return `framework set mismatch: ${names.join(",")}`;
    for (const r of runs) {
      const n = isFandhe(r.framework) ? "fandhe" : r.framework;
      const why = runReason(r, n, reps, meta);
      if (why) return why;
    }
    return null;
  }
  if (runs.length !== 1) return `expected 1 run, got ${runs.length}`;
  return runReason(runs[0], fw, reps, meta);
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
    const reps = Number(a.reps);
    if (reps !== 25 && reps !== 100) throw new Error(`--reps must be 25 or 100, got ${a.reps}`);
    const meta = a.meta ? { json: JSON.parse(readFileSync(a.meta, "utf8")), client: a.client, full: a.full } : undefined;
    const reason = invalidReason(readJsonl(a.file), a.fw, reps, meta);
    if (reason) {
      console.error(`[csr-rejudge-validate] ${reason}`);
      process.exitCode = 1;
    }
  } catch (e) {
    console.error(`[csr-rejudge-validate] ${e.message}`);
    process.exitCode = 1;
  }
}
