// profile.mjs の整合テスト（素の node 実行）。分類は全 import を網羅し、同じ名前を 2 つの分類へ入れない。
import assert from "node:assert/strict";
import { CATEGORIES, IGNORED, RULES, SECTIONS } from "./profile.mjs";

assert.equal(new Set(SECTIONS).size, SECTIONS.length);
assert.equal(SECTIONS[0], "entry");
assert.equal(SECTIONS[SECTIONS.length - 1], "exit");
assert.ok(SECTIONS.includes("fresh_alloc"));
assert.equal(CATEGORIES[CATEGORIES.length - 1], "unclassified");
const seen = new Map();
for (const [cat, names] of Object.entries(RULES)) {
  assert.ok(CATEGORIES.includes(cat), `unknown category ${cat}`);
  for (const n of names) {
    assert.ok(!seen.has(n), `${n} is in both ${seen.get(n)} and ${cat}`);
    seen.set(n, cat);
  }
}
assert.ok(IGNORED.has("mark"));
// ビルドした glue の import 名との完全一致は IMPORTS_FILE（1 行 1 名）があるときに確かめる。
if (process.env.IMPORTS_FILE) {
  const { readFileSync } = await import("node:fs");
  const names = readFileSync(process.env.IMPORTS_FILE, "utf8").split("\n").filter(Boolean);
  const classified = new Set([...seen.keys(), ...IGNORED]);
  const un = names.filter((n) => !classified.has(n) && !n.startsWith("__wbindgen_"));
  assert.deepEqual(un, [], `unclassified imports: ${un.join(", ")}`);
}
console.log("profile.test ok");
