#!/usr/bin/env node
// 構成ごとの成果物（wasm・glue・bootstrap）の raw / gzip / Brotli を測る（#4574）。条件は bench/payload/measure.mjs と同じ。
//
//   node bench/create-revert-check/sizes.mjs <spike.sh build の出力ディレクトリ>
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { measureBuffer } from "../payload/lib/sizes.mjs";

const CONFIGS = ["main", "no4564", "no4565", "none"];
const FILES = [
  ["wasm", "fandhe_bench_bg.wasm"],
  ["glue", "fandhe_bench.js"],
  ["bootstrap", "bootstrap.js"],
];

const root = process.argv[2];
if (!root) {
  console.error("usage: sizes.mjs <dir>");
  process.exit(2);
}
console.log("| 構成 | wasm raw | wasm gzip | wasm brotli | glue gzip | bootstrap gzip | 合計 gzip |", "\n|---|---|---|---|---|---|---|");
for (const c of CONFIGS) {
  const m = Object.fromEntries(FILES.map(([k, f]) => [k, measureBuffer(f, readFileSync(join(root, c, f)))]));
  const total = m.wasm.gzip + m.glue.gzip + m.bootstrap.gzip;
  console.log(`| ${c} | ${m.wasm.raw} | ${m.wasm.gzip} | ${m.wasm.brotli} | ${m.glue.gzip} | ${m.bootstrap.gzip} | ${total} |`);
}
