// validate-run.mjs の純関数テスト（素の node 実行、合成データ）。
import assert from "node:assert/strict";
import { invalidReason } from "./validate-run.mjs";
import { FRAMEWORKS } from "./order.mjs";

const st = (iters) => ({ iters, mean_ms: 1, p50_ms: 1, p95_ms: 1, min_ms: 0 });
const SERIES = ["create_ms", "update_ms", "clear_ms", "create_op_ms", "create_layout_ms", "update_op_ms", "update_layout_ms", "clear_op_ms", "clear_layout_ms"];
const mk = (fw, iters, over = {}) => ({ framework: fw === "fandhe" ? "fandhe-frontend" : fw, version: "0.14.3", rows_ok: true, escape_ok: true, ...Object.fromEntries(SERIES.map((s) => [s, st(iters)])), ...over });
const meta = { json: { version: "0.14.3", wasm_full_version: "0.61.3", api: "owned", wasm_opt: "116" }, client: "0.14.3", full: "0.61.3" };

// 組 S（reps 100）
assert.equal(invalidReason([mk("vanilla", 100)], "vanilla", 100), null);
assert.equal(invalidReason([mk("fandhe", 100)], "fandhe", 100, meta), null);
assert.match(invalidReason([mk("vanilla", 25)], "vanilla", 100), /iters/);
assert.match(invalidReason([mk("vanilla", 100, { rows_ok: false })], "vanilla", 100), /rows_ok/);
assert.match(invalidReason([mk("vanilla", 100, { escape_ok: false })], "vanilla", 100), /escape_ok/);
assert.match(invalidReason([mk("react", 100)], "vanilla", 100), /framework/);
assert.match(invalidReason([], "vanilla", 100), /expected 1 run/);
// fandhe の版・api・wasm_opt
assert.match(invalidReason([mk("fandhe", 100, { version: "0.14.2" })], "fandhe", 100, meta), /version/);
assert.match(invalidReason([mk("fandhe", 100)], "fandhe", 100, { ...meta, full: "0.61.2" }), /wasm_full_version/);
assert.match(invalidReason([mk("fandhe", 100)], "fandhe", 100, { ...meta, json: { ...meta.json, api: "legacy" } }), /api/);
assert.match(invalidReason([mk("fandhe", 100)], "fandhe", 100, { ...meta, json: { ...meta.json, wasm_opt: "117" } }), /wasm_opt/);
// lit の clear は条件に使わない（iters が違っても、その系列だけは無効にならない）
const litBad = mk("lit", 100, { clear_ms: st(3), clear_op_ms: st(3), clear_layout_ms: st(3) });
assert.equal(invalidReason([litBad], "lit", 100), null);
assert.match(invalidReason([mk("lit", 100, { update_ms: st(3) })], "lit", 100), /update_ms/);
assert.match(invalidReason([mk("vanilla", 100, { clear_ms: st(3) })], "vanilla", 100), /clear_ms/);

// 組 F（reps 25、7 種 1 周）
const all = FRAMEWORKS.map((fw) => mk(fw, 25));
assert.equal(invalidReason(all, "ALL", 25, meta), null);
assert.match(invalidReason(all.slice(1), "ALL", 25, meta), /expected 7 runs/);
assert.match(invalidReason([...all.slice(1), mk("vanilla", 25)], "ALL", 25, meta), /framework set/);
assert.match(invalidReason(FRAMEWORKS.map((fw) => mk(fw, fw === "svelte" ? 100 : 25)), "ALL", 25, meta), /svelte/);

console.log("validate-run.test.mjs: ok");
