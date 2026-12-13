// sizes.mjs の自己テスト。実行: node bench/payload/lib/sizes.test.mjs
import assert from "node:assert/strict";
import {
  brotliCompressSync,
  brotliDecompressSync,
  constants,
  gzipSync,
} from "node:zlib";
import { BROTLI_OPTIONS, measureBuffer, summarizeFiles } from "./sizes.mjs";

const buf = Buffer.from("fandhe payload sample ".repeat(500));

// gzip は従来値（level 9）と一致する。
assert.equal(measureBuffer("a.js", buf).gzip, gzipSync(buf, { level: 9 }).length);

// quality 11・lgwin 22 が明示されている。
assert.equal(BROTLI_OPTIONS.params[constants.BROTLI_PARAM_QUALITY], 11);
assert.equal(BROTLI_OPTIONS.params[constants.BROTLI_PARAM_LGWIN], 22);

// 決定的である。
const a = measureBuffer("a.js", buf);
assert.equal(a.brotli, measureBuffer("a.js", buf).brotli);
assert.ok(a.brotli > 0 && a.brotli < a.raw);
// BROTLI_OPTIONS で圧縮した結果が元の入力へ復元できる（measureBuffer の出力ではなくオプションの妥当性の確認）。
assert.deepEqual(
  brotliDecompressSync(brotliCompressSync(buf, BROTLI_OPTIONS)),
  buf,
);

// キー順。
assert.deepEqual(Object.keys(a), ["file", "raw", "gzip", "brotli"]);

// 合計。
const files = [a, measureBuffer("b.wasm", Buffer.from("x".repeat(3000)))];
const s = summarizeFiles(files);
assert.deepEqual(Object.keys(s), ["total_raw", "total_gzip", "total_brotli"]);
assert.equal(s.total_raw, files[0].raw + files[1].raw);
assert.equal(s.total_gzip, files[0].gzip + files[1].gzip);
assert.equal(s.total_brotli, files[0].brotli + files[1].brotli);
assert.deepEqual(summarizeFiles([]), { total_raw: 0, total_gzip: 0, total_brotli: 0 });

console.log("sizes.test.mjs: all passed");
