#!/usr/bin/env node
// 計測したビルドの控えを JSON で出す（#4594）。配布物の合計・実際に当てたパッチの sha256・base-aa が base と同一バイトか。
// ビルドの meta.json に残した sha256 が、今のパッチ・監査に合格した版（patches/AUDITED）と違えば、何も出さずに失敗する。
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
const audited = () => readFileSync(join(patchDir, "AUDITED"), "utf8").split("\n");
/** 構成に当てたパッチの sha256。引き継いだ行のアプリも含め、どのビルドも同じでなければ例外。 */
function appliedPatch(c) {
  const want = ["base", "base-aa"].includes(c) ? "none" : sha256(readFileSync(join(patchDir, `${c}.patch`)));
  for (const d of [root, `${root}-hyd`].filter((x) => x === root || existsSync(x))) {
    const got = JSON.parse(readFileSync(join(d, c, "meta.json"), "utf8")).patch;
    if (got !== want) throw new Error(`${d.split("/").pop()}/${c} was built with patch ${got ?? "(not recorded)"}, not ${want}`);
  }
  if (c === "all" && !audited().includes(`${want}  all`)) throw new Error(`all.patch ${want} is not in patches/AUDITED`);
  return want;
}
const out = { sizes: {}, patches: {}, aaIdentical: null };
for (const c of names) {
  if (c === "vanilla-base") continue;
  const { gzip, brotli } = measureConfig(join(root, c));
  out.sizes[c] = { gzip, brotli };
  const patch = appliedPatch(c);
  if (patch !== "none") out.patches[c] = patch;
}
if (names.includes("base") && names.includes("base-aa")) {
  out.aaIdentical = [root, `${root}-hyd`].filter((d) => existsSync(join(d, "base-aa"))).every((d) => identical(join(d, "base"), join(d, "base-aa")));
}
console.log(JSON.stringify(out, null, 2));
