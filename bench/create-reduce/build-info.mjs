#!/usr/bin/env node
// 計測したビルドの控えを JSON で出す（#4594）。配布物の合計・使ったパッチの sha256・base-aa が base と同一バイトか。
//
//   node bench/create-reduce/build-info.mjs <ビルド出力ディレクトリ> <パッチの場所> <構成> ...
//
// 大きさの数え方は create-batch/rows-sizes.mjs と同じ（wasm・glue・bootstrap・snippets/ の JS）。引き継いだ行のアプリ（<出力>-hyd）があれば、同一バイトかだけを見る。
import { createHash } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { listAssets, measureConfig } from "../create-batch/rows-sizes.mjs";

export const sha256 = (buf) => createHash("sha256").update(buf).digest("hex");

/** 2 つの配布物の wasm・JS が、名前も中身も同じか。 */
function identical(a, b) {
  const [x, y] = [listAssets(a), listAssets(b)];
  return x.join("\n") === y.join("\n") && x.every((f) => readFileSync(join(a, f)).equals(readFileSync(join(b, f))));
}

const [root, patchDir, ...names] = process.argv.slice(2);
if (!root || !patchDir || names.length === 0) throw new Error("usage: build-info.mjs <dir> <patch-dir> <config> ...");
const out = { sizes: {}, patches: {}, aaIdentical: null };
for (const c of names) {
  if (c === "vanilla-base") continue;
  const { gzip, brotli } = measureConfig(join(root, c));
  out.sizes[c] = { gzip, brotli };
  if (!["base", "base-aa"].includes(c)) out.patches[c] = sha256(readFileSync(join(patchDir, `${c}.patch`)));
}
if (names.includes("base") && names.includes("base-aa")) {
  out.aaIdentical = [root, `${root}-hyd`].filter((d) => existsSync(join(d, "base-aa"))).every((d) => identical(join(d, "base"), join(d, "base-aa")));
}
console.log(JSON.stringify(out, null, 2));
