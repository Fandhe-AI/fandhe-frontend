// validate-run.mjs の純関数テスト（素の node 実行）。
import assert from "node:assert/strict";
import { SECTIONS } from "./profile.mjs";
import { CATEGORIES } from "../owned-stage-timing/profile.mjs";
import { invalidReason, suffixOf, unclassifiedCalls } from "./validate-run.mjs";

const t = new Array(SECTIONS.length).fill(0);
t[SECTIONS.indexOf("text_content")] = 0.5;
const ok = (over = {}) => ({
  mode: "marks",
  version: "0.13.0+spike-clear-timed",
  reps: 100,
  rows_ok: true,
  escape_ok: true,
  sections: SECTIONS,
  categories: CATEGORIES,
  ops: { clear: { op_ms: new Array(100).fill(0.5), t: new Array(100).fill(t), cn_sum: new Array(SECTIONS.length * CATEGORIES.length).fill(0) } },
  ...over,
});

assert.equal(suffixOf("fandhe-timed"), "+spike-clear-timed");
assert.equal(suffixOf("vanilla-timed"), "+spike-vclear-timed");
assert.equal(suffixOf("fandhe-base"), "+spike-fandhe-base");

assert.equal(invalidReason([ok()], "fandhe-timed", "marks"), null);
assert.notEqual(invalidReason([], "fandhe-timed", "marks"), null);
assert.notEqual(invalidReason([ok({ escape_ok: false })], "fandhe-timed", "marks"), null);
assert.notEqual(invalidReason([ok({ reps: 50 })], "fandhe-timed", "marks"), null);
assert.notEqual(invalidReason([ok()], "fandhe-base", "marks"), null, "版数の印が構成と合わない");
assert.notEqual(invalidReason([ok()], "fandhe-timed", "plain"), null, "mode が合わない");

// 恒等式: 区間合計が op 平均から 1% を超えてずれる
const off = ok();
off.ops.clear.op_ms = new Array(100).fill(0.6);
assert.notEqual(invalidReason([off], "fandhe-timed", "marks"), null);

// full: unclassified の呼び出しが 1 以上
const full = ok({ mode: "full" });
assert.equal(invalidReason([full], "fandhe-timed", "full"), null);
full.ops.clear.cn_sum[2 * CATEGORIES.length + CATEGORIES.indexOf("unclassified")] = 1;
assert.equal(unclassifiedCalls(full), 1);
assert.notEqual(invalidReason([full], "fandhe-timed", "full"), null);

console.log("ok: validate-run");
