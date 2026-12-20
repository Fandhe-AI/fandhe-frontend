// check-opt.mjs の自己テスト。
import assert from "node:assert/strict";
import { optProblems } from "./check-opt.mjs";

const configs = ["batch", "rowwise"];
const metas = (over) => (name) => JSON.stringify({ wasm_opt: "116", ...over[name] });
assert.deepEqual(optProblems(configs, "116", metas({})), []);
for (const bad of ["skipped", "117", "", null, 116, undefined]) {
  const r = optProblems(configs, "116", metas({ rowwise: { wasm_opt: bad } }));
  assert.equal(r.length, 1, String(bad));
  assert.match(r[0], /^rowwise: /);
}
assert.equal(optProblems(configs, "116", () => { throw new Error("ENOENT"); }).length, 2);
assert.equal(optProblems(configs, "116", () => "not json").length, 2);
assert.equal(optProblems(configs, "116", () => "null").length, 2);
console.log("check-opt.test.mjs ok");
