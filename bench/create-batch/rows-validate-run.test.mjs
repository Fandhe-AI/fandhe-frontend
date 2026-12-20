// rows-validate-run.mjs の純関数テスト（素の node 実行）。
import assert from "node:assert/strict";
import { invalidReason, suffixOf } from "./rows-validate-run.mjs";

const series = () => new Array(300).fill(0.5);
const op = () => ({ op_ms: series(), layout_ms: series() });
const ok = (over = {}) => ({
  mode: "plain",
  version: "0.14.4+spike-main",
  reps: 300,
  rows_ok: true,
  escape_ok: true,
  ops: { create: op(), update: op(), clear: op() },
  ...over,
});

assert.equal(suffixOf("batch"), "+spike-batch");
assert.equal(invalidReason([ok()], "main"), null);
assert.notEqual(invalidReason([ok()], "main-aa"), null, "main の印は main-aa として通らない");
assert.equal(invalidReason([ok({ version: "0.14.4+spike-main-aa" })], "main-aa"), null);
assert.equal(invalidReason([ok({ version: "0.14.4+spike-batch" })], "batch"), null);
assert.notEqual(invalidReason([ok({ version: "0.14.4+spike-batch" })], "main"), null);
assert.equal(invalidReason([ok({ version: "0.14.4+spike-split" })], "split"), null);
assert.notEqual(invalidReason([ok({ version: "0.14.4+spike-split" })], "inert"), null);
assert.notEqual(invalidReason([], "main"), null);
assert.notEqual(invalidReason([ok(), ok()], "main"), null);
assert.notEqual(invalidReason([ok({ mode: "marks" })], "main"), null);
assert.notEqual(invalidReason([ok({ escape_ok: false })], "main"), null);
assert.notEqual(invalidReason([ok({ rows_ok: false })], "main"), null);
assert.notEqual(invalidReason([ok({ reps: 100 })], "main"), null);
assert.notEqual(invalidReason([ok({ ops: { create: op(), update: op(), clear: { op_ms: [], layout_ms: series() } } })], "main"), null);
assert.notEqual(invalidReason([ok({ ops: { create: { op_ms: series() }, update: op(), clear: op() } })], "main"), null, "layout_ms 欠落");
assert.notEqual(invalidReason([ok()], "nope"), null);
console.log("rows-validate-run.test: ok");
