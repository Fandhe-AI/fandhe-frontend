// check.mjs の純関数テスト（素の node 実行。ブラウザは使わない）。
import assert from "node:assert/strict";
import { compare, wrapSnippet } from "./check.mjs";

// minify 済みの snippet の書き出しを包める。入口が見つからなければ失敗する。
const wrapped = wrapSnippet("function S(a){return a}export{S as fw_build_rows};");
assert.match(wrapped, /const __orig = S;/);
assert.match(wrapped, /export function fw_build_rows/);
assert.match(wrapped, /window\.__batchRows\.push/);
assert.throws(() => wrapSnippet("export{S as other};"), /snippet export not found/);

const base = { tree_create: "a", tree_side: "b", tree_hydrated: "a", tree_recreated: "a" };
const batch = { name: "batch", ...base, create_calls: 1, fill_calls: 1, hydrated_recreate_calls: 1 };
const rowwise = { name: "rowwise", ...base, create_calls: 0, fill_calls: 0, hydrated_recreate_calls: 0 };
assert.deepEqual(compare([batch, rowwise]), []);
// DOM の差
assert.deepEqual(compare([batch, { ...rowwise, tree_create: "x" }]), ["tree_create: rowwise differs from batch"]);
// rowwise が一括の経路を通った・batch が通らなかった
assert.equal(compare([batch, { ...rowwise, fill_calls: 1 }]).length, 1);
assert.equal(compare([{ ...batch, create_calls: 0 }, rowwise]).length, 1);
console.log("check.test.mjs ok");
