// wasm-surface.mjs・wasm-funcs.mjs の純関数テスト（素の node 実行）。手で組んだ最小の wasm を使う。
import assert from "node:assert/strict";
import { missing as missingFuncs, count, functionNames } from "./wasm-funcs.mjs";
import { REQUIRED_EXPORTS, missing, surface } from "./wasm-surface.mjs";

const u8 = (...b) => Uint8Array.from(b);
const str = (s) => [s.length, ...new TextEncoder().encode(s)];
/** 符号なし LEB128。 */
const leb = (n) => (n < 128 ? [n] : [(n & 0x7f) | 0x80, ...leb(n >> 7)]);
const section = (id, body) => [id, ...leb(body.length), ...body];
const HEADER = [0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
const TYPE = section(1, [1, 0x60, 0, 0]);

/** imports: 関数 import 名の配列、exports: 公開名の配列（先頭の関数 0 を指す）。 */
function module({ imports, exports, names }) {
  const imp = section(2, [imports.length, ...imports.flatMap((n) => [...str("m"), ...str(n), 0, 0])]);
  const exp = section(7, [exports.length, ...exports.flatMap((n) => [...str(n), 0, 0])]);
  const parts = [HEADER, TYPE, imp, exp];
  if (names) {
    const entries = [...names].flatMap(([i, n]) => [i, ...str(n)]);
    const sub = [1, ...leb(entries.length + 1), names.size, ...entries];
    parts.push(section(0, [...str("name"), ...sub]));
  }
  return u8(...parts.flat());
}

const full = module({ imports: ["__wbg_addEventListener_1", "fw_build_rows"], exports: [...REQUIRED_EXPORTS, "mount", "hydrate"] });
const s = surface(full);
assert.deepEqual(missing(s), []);
assert.equal(s.fw_build_rows, 1);
assert.deepEqual(s.reference_exports, ["hydrate", "mount"]);

// 公開名・import が欠ければ理由が出る（LTO で消えた場合の検出）。
assert.deepEqual(missing(surface(module({ imports: ["__wbg_addEventListener_1", "fw_build_rows"], exports: REQUIRED_EXPORTS.slice(1) }))), ["export bench_mount"]);
assert.deepEqual(missing(surface(module({ imports: ["fw_build_rows"], exports: REQUIRED_EXPORTS }))), ["import addEventListener"]);
assert.deepEqual(missing(surface(module({ imports: ["__wbg_addEventListener_1"], exports: REQUIRED_EXPORTS }))), ["import fw_build_rows (got 0)"]);

// name セクション: 型ごとの別の関数の数。
const names = new Map([
  [0, "_RNvMs1_apply_with_main_view5Bench"],
  [1, "_RNvMs1_apply_with_side_view4Side"],
  [2, "_RNvXs6_insert_new_run_main_view5Bench"],
  [3, "_RNvXs6_insert_new_run_side_view4Side"],
  [4, "_RNvMs1_apply_with_8AppState"],
]);
const withNames = module({ imports: ["a", "b"], exports: ["x"], names });
const parsed = functionNames(withNames);
assert.equal(parsed.size, 5);
assert.equal(parsed.get(3), "_RNvXs6_insert_new_run_side_view4Side");
const c = count(parsed);
assert.deepEqual(c.patterns.apply_with.by_view, { Bench: 1, Side: 1, AppState: 1 });
assert.deepEqual(missingFuncs(c), []);
names.delete(3);
assert.deepEqual(missingFuncs(count(functionNames(module({ imports: ["a", "b"], exports: ["x"], names })))), ["insert_new_run for Side"]);
assert.equal(functionNames(full).size, 0, "name セクションが無ければ空");
console.log("wasm-tools.test.mjs ok");
