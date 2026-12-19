#!/usr/bin/env node
// 構成ごとの成果物（wasm・glue・bootstrap・snippets/ の JS）の raw / gzip / Brotli を再帰で数える（#4575）。条件は bench/payload/measure.mjs と同じ。
//
//   node bench/create-batch/rows-sizes.mjs <rows-spike.sh build の出力ディレクトリ> [--json]
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import { measureBuffer } from "../payload/lib/sizes.mjs";

const CONFIGS = ["main", "batch"];

/** dir 配下の .js・.wasm を再帰で集める（相対パスの昇順）。 */
export function listAssets(dir) {
  const out = [];
  const walk = (d) => {
    for (const name of readdirSync(d).sort()) {
      const p = join(d, name);
      if (statSync(p).isDirectory()) walk(p);
      else if (/\.(js|wasm)$/.test(name)) out.push(relative(dir, p));
    }
  };
  walk(dir);
  return out;
}

export function measureConfig(dir) {
  const files = listAssets(dir).map((f) => [f, measureBuffer(f, readFileSync(join(dir, f)))]);
  return { files, gzip: files.reduce((s, [, m]) => s + m.gzip, 0), brotli: files.reduce((s, [, m]) => s + m.brotli, 0) };
}

const root = process.argv[2];
if (root) {
  const res = {};
  console.log("| 構成 | ファイル | raw | gzip | brotli |", "\n|---|---|---|---|---|");
  for (const c of CONFIGS) {
    res[c] = measureConfig(join(root, c));
    for (const [f, m] of res[c].files) console.log(`| ${c} | ${f} | ${m.raw} | ${m.gzip} | ${m.brotli} |`);
    console.log(`| ${c} | 合計 | - | ${res[c].gzip} | ${res[c].brotli} |`);
  }
  if (process.argv.includes("--json")) console.log(JSON.stringify({ main: res.main.gzip, batch: res.batch.gzip }));
} else {
  console.error("usage: rows-sizes.mjs <dir> [--json]");
  process.exitCode = 2;
}
