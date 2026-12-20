#!/usr/bin/env node
// 構成ごとの配布物（wasm・glue・bootstrap・snippets/ の JS）の合計を JSON で出す（#4594）。数え方は create-batch/rows-sizes.mjs と同じ。
//
//   node bench/create-reduce/sizes.mjs <ビルド出力ディレクトリ> <構成> ...
import { join } from "node:path";
import { measureConfig } from "../create-batch/rows-sizes.mjs";

const [root, ...names] = process.argv.slice(2);
if (!root || names.length === 0) throw new Error("usage: sizes.mjs <dir> <config> ...");
const out = {};
for (const c of names) {
  const { gzip, brotli } = measureConfig(join(root, c));
  out[c] = { gzip, brotli };
}
console.log(JSON.stringify(out, null, 2));
