#!/usr/bin/env node
// 各構成の meta.json の wasm_opt が pin の版と一致することを確かめる（PROTOCOL.md §2.3）。
// BENCH_SKIP_WASM_OPT=1 のビルドを計測と判定へ通さないため、precheck.sh と session.sh（再開を含む）が呼ぶ。
// 使い方: node check-opt.mjs <ビルド出力ディレクトリ> <pin の版> <構成>...。終了コード: 0 = 一致、1 = 不一致・読めない、2 = 引数の誤り。
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

/** 一致しない構成の理由を返す（空なら合格）。`read` は構成名から meta.json の文字列を返す。 */
export function optProblems(configs, pin, read) {
  const problems = [];
  for (const name of configs) {
    let value;
    try {
      value = JSON.parse(read(name))?.wasm_opt;
    } catch {
      problems.push(`${name}: meta.json を読めない`);
      continue;
    }
    if (typeof value !== "string" || value !== pin) problems.push(`${name}: wasm_opt=${JSON.stringify(value) ?? "無し"}（pin ${pin}）`);
  }
  return problems;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [dir, pin, ...configs] = process.argv.slice(2);
  if (!dir || !pin || configs.length === 0) {
    console.error("usage: check-opt.mjs <build-dir> <pin> <config>...");
    process.exit(2);
  }
  const problems = optProblems(configs, pin, (name) => readFileSync(join(dir, name, "meta.json"), "utf8"));
  for (const p of problems) console.error(`[batch-dist-effect-opt] ${p}`);
  if (problems.length > 0) process.exit(1);
  console.log(`wasm_opt ${pin}: ${configs.join(", ")}`);
}
