// profile.mjs の整合テスト（素の node 実行）。
import assert from "node:assert/strict";
import { CATEGORIES, IGNORED, SECTIONS, TIMED_MARK } from "./profile.mjs";

assert.equal(new Set(SECTIONS).size, SECTIONS.length);
assert.equal(SECTIONS[0], "entry");
assert.equal(SECTIONS[SECTIONS.length - 1], "exit");
// マーク番号は update-marks.patch が使う 1〜14 と一致する。
assert.equal(SECTIONS.length, 15);
assert.equal(SECTIONS[2], "action");
assert.equal(SECTIONS[8], "rows_build");
assert.equal(SECTIONS[11], "assemble");
assert.equal(CATEGORIES[CATEGORIES.length - 1], "unclassified");
assert.ok(IGNORED.has("mark"));
const marks = [TIMED_MARK, "+spike-timed", "+spike-owned-timed", "+spike-clear-timed", "+spike-create-timed", "+spike-vcreate-timed"];
for (const a of marks) for (const b of marks) if (a !== b) assert.ok(!`0.1.0${a}`.endsWith(b), `${a} ends with ${b}`);
console.log("profile.test ok");
