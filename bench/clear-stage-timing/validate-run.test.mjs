// validate-run.mjs の純関数テスト（素の node 実行）。
import assert from "node:assert/strict";
import { SECTIONS } from "./profile.mjs";
import { CATEGORIES } from "../owned-stage-timing/profile.mjs";
import { invalidReason, runUnclassifiedTotal, suffixOf, unclassifiedCalls } from "./validate-run.mjs";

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
assert.equal(suffixOf("vanilla-like-timed"), "+spike-vanilla-like-timed+spike-vclear-timed");
assert.equal(suffixOf("fandhe-norefs-timed"), "+spike-fandhe-norefs-timed+spike-clear-timed");
assert.equal(suffixOf("vanilla-page-timed"), "+spike-vanilla-page-timed+spike-vclear-timed");
assert.equal(suffixOf("vanilla-like"), "+spike-vanilla-like");
assert.equal(suffixOf("fandhe-base"), "+spike-fandhe-base");

assert.equal(invalidReason([ok()], "fandhe-timed", "marks"), null);
assert.notEqual(invalidReason([], "fandhe-timed", "marks"), null);
assert.notEqual(invalidReason([ok({ escape_ok: false })], "fandhe-timed", "marks"), null);
assert.notEqual(invalidReason([ok({ reps: 50 })], "fandhe-timed", "marks"), null);
assert.notEqual(invalidReason([ok()], "fandhe-base", "marks"), null, "版数の印が構成と合わない");
assert.equal(invalidReason([ok({ version: "n/a+spike-vanilla-shape-timed+spike-vclear-timed" })], "vanilla-shape-timed", "marks"), null);
assert.notEqual(invalidReason([ok({ version: "n/a+spike-vclear-timed" })], "vanilla-shape-timed", "marks"), null, "変種の印が無い");
assert.notEqual(invalidReason([ok()], "fandhe-timed", "plain"), null, "mode が合わない");

// 恒等式: 区間合計が op 平均から 1% を超えてずれる
const off = ok();
off.ops.clear.op_ms = new Array(100).fill(0.6);
assert.notEqual(invalidReason([off], "fandhe-timed", "marks"), null);

// full: unclassified の呼び出しが 1 以上
const full = ok({ mode: "full", unclassified: { __wbg_x: 0 } });
assert.equal(invalidReason([full], "fandhe-timed", "full"), null);
full.ops.clear.cn_sum[2 * CATEGORIES.length + CATEGORIES.indexOf("unclassified")] = 1;
assert.equal(unclassifiedCalls(full), 1);
assert.notEqual(invalidReason([full], "fandhe-timed", "full"), null);


// full: 数えるのに要るデータが欠けていれば無効（fail-closed）
const fullOk = (over = {}) => ok({ mode: "full", unclassified: { __wbg_x: 0 }, ...over });
const noCn = fullOk();
noCn.ops.clear.cn_sum = null;
assert.equal(unclassifiedCalls(noCn), null);
assert.notEqual(invalidReason([noCn], "fandhe-timed", "full"), null, "cn_sum が null");
const missingCn = fullOk();
delete missingCn.ops.clear.cn_sum;
assert.notEqual(invalidReason([missingCn], "fandhe-timed", "full"), null, "cn_sum が欠落");
const shortCn = fullOk();
shortCn.ops.clear.cn_sum = shortCn.ops.clear.cn_sum.slice(1);
assert.notEqual(invalidReason([shortCn], "fandhe-timed", "full"), null, "cn_sum の長さが区間 × 分類と合わない");
const noCat = fullOk({ categories: CATEGORIES.filter((c) => c !== "unclassified") });
noCat.ops.clear.cn_sum = new Array(SECTIONS.length * noCat.categories.length).fill(0);
assert.equal(unclassifiedCalls(noCat), null);
assert.notEqual(invalidReason([noCat], "fandhe-timed", "full"), null, "unclassified の分類が無い");
const nanCn = fullOk();
nanCn.ops.clear.cn_sum[CATEGORIES.indexOf("unclassified")] = NaN;
assert.notEqual(invalidReason([nanCn], "fandhe-timed", "full"), null, "cn_sum に数でない値");

// full: ラン全体の unclassified も見る
const noMap = ok({ mode: "full" });
assert.equal(runUnclassifiedTotal(noMap), null);
assert.notEqual(invalidReason([noMap], "fandhe-timed", "full"), null, "unclassified の集計が欠落");
const mapHit = fullOk();
mapHit.unclassified.__wbg_x = 2;
assert.equal(runUnclassifiedTotal(mapHit), 2);
assert.notEqual(invalidReason([mapHit], "fandhe-timed", "full"), null, "ラン全体に unclassified の呼び出し");
// plain・marks は unclassified を見ない
assert.equal(invalidReason([ok()], "fandhe-timed", "marks"), null);

console.log("ok: validate-run");
