// profile.mjs の整合テスト（素の node 実行）。
import assert from "node:assert/strict";
import { CATEGORIES, IGNORED, SECTIONS, TIMED_MARK, VANILLA_SECTIONS, VANILLA_TIMED_MARK } from "./profile.mjs";

for (const s of [SECTIONS, VANILLA_SECTIONS]) {
  assert.equal(new Set(s).size, s.length);
  assert.equal(s[0], "entry");
  assert.equal(s[s.length - 1], "exit");
  assert.ok(s.includes("text_content"));
}
// マーク番号は clear-marks.patch が使う 1〜15 と一致する。
assert.equal(SECTIONS.length, 16);
assert.equal(SECTIONS[8], "text_content");
assert.equal(SECTIONS[11], "row_drop");
assert.equal(SECTIONS[13], "keys_drop");
assert.equal(VANILLA_SECTIONS.length, 7);
assert.equal(VANILLA_SECTIONS[4], "text_content");
assert.equal(CATEGORIES[CATEGORIES.length - 1], "unclassified");
assert.ok(IGNORED.has("mark"));
// 版数の印は互いに末尾一致しない（run.mjs の照合が取り違えない）。
for (const a of [TIMED_MARK, VANILLA_TIMED_MARK, "+spike-timed", "+spike-owned-timed"]) {
  for (const b of [TIMED_MARK, VANILLA_TIMED_MARK, "+spike-timed", "+spike-owned-timed"]) {
    if (a !== b) assert.ok(!`0.1.0${a}`.endsWith(b), `${a} ends with ${b}`);
  }
}
console.log("profile.test ok");
