// profile.mjs の整合テスト（素の node 実行）。
import assert from "node:assert/strict";
import { CATEGORIES, IGNORED, SECTIONS, TIMED_MARK, VANILLA_SECTIONS, VANILLA_TIMED_MARK } from "./profile.mjs";

for (const s of [SECTIONS, VANILLA_SECTIONS]) {
  assert.equal(new Set(s).size, s.length);
  assert.equal(s[0], "entry");
  assert.equal(s[s.length - 1], "exit");
}
// マーク番号は create-marks.patch が使う 1〜11 と一致する。
assert.equal(SECTIONS.length, 12);
assert.equal(SECTIONS[2], "action");
assert.equal(SECTIONS[7], "rows_build");
assert.equal(SECTIONS[8], "insert");
// vanilla-marks.patch が使う 1〜6。
assert.equal(VANILLA_SECTIONS.length, 7);
assert.equal(VANILLA_SECTIONS[3], "build");
assert.equal(VANILLA_SECTIONS[5], "append");
assert.equal(CATEGORIES[CATEGORIES.length - 1], "unclassified");
assert.ok(IGNORED.has("mark"));
// 版数の印は互いに末尾一致しない（run.mjs の照合が取り違えない）。
const marks = [TIMED_MARK, VANILLA_TIMED_MARK, "+spike-timed", "+spike-owned-timed", "+spike-clear-timed", "+spike-vclear-timed"];
for (const a of marks) for (const b of marks) if (a !== b) assert.ok(!`0.1.0${a}`.endsWith(b), `${a} ends with ${b}`);
console.log("profile.test ok");
