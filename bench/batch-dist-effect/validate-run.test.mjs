// validate-run.mjs の純関数テスト（素の node 実行）。
import assert from "node:assert/strict";
import { invalidReason, suffixOf } from "./validate-run.mjs";

const series = () => new Array(300).fill(0.5);
const op = () => ({ op_ms: series(), layout_ms: series() });
const mount = (over = {}) => ({ mode: "plain", version: "0.15.0+bde-batch", reps: 300, rows_ok: true, escape_ok: true, ops: { create: op(), update: op(), clear: op() }, ...over });
const hydrated = (over = {}) => ({
  mode: "plain",
  profile: "hydrated",
  version: "0.15.0+bde-batch",
  reps: 300,
  rows_ok: true,
  escape_ok: true,
  adopted: { main: true, side: true },
  adopted_after: { main: true, side: true },
  ops: { update: op() },
  ...over,
});

assert.equal(suffixOf("rowwise"), "+bde-rowwise");
assert.equal(invalidReason([mount()], "batch", "mount"), null);
assert.notEqual(invalidReason([mount()], "batch-aa", "mount"), null, "batch の印は batch-aa として通らない");
assert.equal(invalidReason([mount({ version: "0.15.0+bde-batch-aa" })], "batch-aa", "mount"), null);
assert.notEqual(invalidReason([mount({ version: "0.15.0+bde-batch-aa" })], "batch", "mount"), null);
assert.equal(invalidReason([mount({ version: "0.15.0+bde-rowwise" })], "rowwise", "mount"), null);
assert.notEqual(invalidReason([mount()], "main", "mount"), null, "未知の構成");
assert.notEqual(invalidReason([mount()], "batch", "other"), null, "未知の種類");
for (const bad of [[], [mount(), mount()], [mount({ mode: "marks" })], [mount({ escape_ok: false })], [mount({ rows_ok: false })], [mount({ reps: 100 })]]) {
  assert.notEqual(invalidReason(bad, "batch", "mount"), null);
}
const noClear = mount();
delete noClear.ops.clear;
assert.notEqual(invalidReason([noClear], "batch", "mount"), null);

assert.equal(invalidReason([hydrated()], "batch", "hydrated"), null);
assert.notEqual(invalidReason([hydrated({ adopted: { main: false, side: true } })], "batch", "hydrated"), null, "作り直された");
assert.notEqual(invalidReason([hydrated({ adopted_after: { main: true, side: false } })], "batch", "hydrated"), null);
assert.notEqual(invalidReason([hydrated({ profile: "other" })], "batch", "hydrated"), null);
assert.notEqual(invalidReason([hydrated({ ops: {} })], "batch", "hydrated"), null);
console.log("validate-run.test.mjs ok");
