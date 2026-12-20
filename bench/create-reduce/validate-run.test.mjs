// validate-run.mjs の自己テスト（素の node 実行）。
import assert from "node:assert/strict";
import { invalidReason } from "./validate-run.mjs";

const series = (n) => ({ op_ms: Array(n).fill(1), layout_ms: Array(n).fill(1) });
const run = (ops, over = {}) => ({ mode: "plain", version: "0.15.0+cr-base", reps: 300, rows_ok: true, escape_ok: true, ops: Object.fromEntries(ops.map((o) => [o, series(300)])), ...over });
const mount = run(["create", "update", "clear"]);
const adopted = { main: true, side: true };
const hyd = run(["update"], { profile: "hydrated", adopted, adopted_after: adopted });

assert.equal(invalidReason([mount], "base", "mount"), null);
assert.equal(invalidReason([hyd], "base", "hydrated"), null);
assert.equal(invalidReason([run(["update"], { ...hyd, reps: 3, ops: { update: series(3) } })], "base", "hydrated", 3), null, "試走の反復数");

const bad = [
  [[{ ...mount, ops: { ...mount.ops, extra: series(300) } }], "base", "mount", /unexpected ops extra/],
  [[run(["create"])], "base", "mount", /update op_ms/],
  [[mount, mount], "base", "mount", /expected 1 run/],
  [[mount], "base-aa", "mount", /version/],
  [[mount], "unknown", "mount", /unknown config/],
  [[mount], "base", "other", /unknown kind/],
  [[{ ...mount, mode: "marks" }], "base", "mount", /mode/],
  [[{ ...mount, rows_ok: false }], "base", "mount", /rows_ok/],
  [[{ ...mount, escape_ok: undefined }], "base", "mount", /rows_ok/],
  [[{ ...mount, reps: 100 }], "base", "mount", /reps/],
  [[{ ...mount, ops: { ...mount.ops, create: { op_ms: Array(300).fill(null), layout_ms: Array(300).fill(1) } } }], "base", "mount", /op_ms is not/],
  [[{ ...hyd, adopted_after: { main: false, side: true } }], "base", "hydrated", /adopted_after/],
  [[{ ...hyd, profile: "create" }], "base", "hydrated", /profile/],
];
for (const [runs, name, kind, re] of bad) assert.match(invalidReason(runs, name, kind) ?? "valid", re);
console.log("ok: validate-run");
