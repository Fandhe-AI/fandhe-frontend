// validate-run.mjs の自己テスト（素の node 実行）。
import assert from "node:assert/strict";
import { invalidReason } from "./validate-run.mjs";

const series = (n) => ({ op_ms: Array(n).fill(1), layout_ms: Array(n).fill(1) });
const run = (ops, over = {}) => ({ mode: "plain", version: "0.15.0+cr-base", reps: 300, rows_ok: true, escape_ok: true, ops: Object.fromEntries(ops.map((o) => [o, series(300)])), ...over });
const mount = run(["create", "update", "clear"]);
const create = run(["create"]);
const adopted = { main: true, side: true };
const hyd = run(["update"], { profile: "hydrated", adopted, adopted_after: adopted });
const trace = { mode: "trace", version: "0.15.0+cr-F-keys", reps: 100, rows_ok: true, escape_ok: true, problems: [], rows: Array(100).fill({}) };

assert.equal(invalidReason([create], "base", "create"), null);
assert.equal(invalidReason([mount], "base", "mount"), null);
assert.equal(invalidReason([hyd], "base", "hydrated"), null);
assert.equal(invalidReason([trace], "F-keys", "trace"), null);
assert.equal(invalidReason([run(["create"], { reps: 3, ops: { create: series(3) } })], "base", "create", 3), null, "試走の反復数");

const bad = [
  [[mount], "base", "create", /unexpected ops update, clear/],
  [[create], "base", "mount", /update op_ms/],
  [[create, create], "base", "create", /expected 1 run/],
  [[create], "base-aa", "create", /version/],
  [[create], "unknown", "create", /unknown config/],
  [[create], "base", "other", /unknown kind/],
  [[{ ...create, mode: "marks" }], "base", "create", /mode/],
  [[{ ...create, rows_ok: false }], "base", "create", /rows_ok/],
  [[{ ...create, escape_ok: undefined }], "base", "create", /rows_ok/],
  [[{ ...create, reps: 100 }], "base", "create", /reps/],
  [[{ ...create, ops: { create: { op_ms: Array(300).fill(null), layout_ms: Array(300).fill(1) } } }], "base", "create", /op_ms is not/],
  [[{ ...hyd, adopted_after: { main: false, side: true } }], "base", "hydrated", /adopted_after/],
  [[{ ...hyd, profile: "create" }], "base", "hydrated", /profile/],
  [[{ ...trace, problems: ["x"] }], "F-keys", "trace", /trace problems: x/],
  [[{ ...trace, problems: undefined }], "F-keys", "trace", /trace problems/],
  [[{ ...trace, rows: [] }], "F-keys", "trace", /rows length/],
];
for (const [runs, name, kind, re] of bad) assert.match(invalidReason(runs, name, kind) ?? "valid", re);
console.log("ok: validate-run");
