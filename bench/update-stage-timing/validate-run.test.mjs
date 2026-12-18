// validate-run.mjs の純関数テスト（素の node 実行）。
import assert from "node:assert/strict";
import { SECTIONS } from "./profile.mjs";
import { CATEGORIES } from "../owned-stage-timing/profile.mjs";
import { invalidReason, runUnclassifiedTotal, suffixOf, unclassifiedCalls } from "./validate-run.mjs";

const t = new Array(SECTIONS.length).fill(0);
t[SECTIONS.indexOf("assemble")] = 0.1;
const ok = (over = {}) => ({
  mode: "marks",
  version: "0.14.3+spike-update-timed",
  reps: 100,
  rows_ok: true,
  escape_ok: true,
  sections: SECTIONS,
  categories: CATEGORIES,
  ops: { update: { op_ms: new Array(100).fill(0.1), t: new Array(100).fill(t), cn_sum: new Array(SECTIONS.length * CATEGORIES.length).fill(0) } },
  ...over,
});

assert.equal(suffixOf("fandhe-timed"), "+spike-update-timed");
assert.equal(suffixOf("fandhe-fillx8"), "+spike-fandhe-fillx8");
assert.equal(invalidReason([ok()], "fandhe-timed", "marks"), null);
assert.notEqual(invalidReason([], "fandhe-timed", "marks"), null);
assert.notEqual(invalidReason([ok({ escape_ok: false })], "fandhe-timed", "marks"), null);
assert.notEqual(invalidReason([ok({ reps: 50 })], "fandhe-timed", "marks"), null);
assert.notEqual(invalidReason([ok()], "fandhe-base", "marks"), null, "版数の印が構成と合わない");
assert.notEqual(invalidReason([ok()], "fandhe-timed", "plain"), null, "mode が合わない");

const off = ok();
off.ops.update.op_ms = new Array(100).fill(0.12);
assert.notEqual(invalidReason([off], "fandhe-timed", "marks"), null, "恒等式");

const full = ok({ mode: "full", unclassified: {} });
assert.equal(invalidReason([full], "fandhe-timed", "full"), null);
const u = CATEGORIES.indexOf("unclassified");
const bad = ok({ mode: "full", unclassified: {} });
bad.ops.update.cn_sum[u] = 3;
assert.equal(unclassifiedCalls(bad), 3);
assert.notEqual(invalidReason([bad], "fandhe-timed", "full"), null);
assert.notEqual(invalidReason([ok({ mode: "full", unclassified: { x: 1 } })], "fandhe-timed", "full"), null);
assert.equal(runUnclassifiedTotal({ unclassified: null }), null);
console.log("validate-run.test ok");
