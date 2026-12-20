// config.mjs の自己テスト（素の node 実行）。
import assert from "node:assert/strict";
import { ADOPT, CANDIDATES, DROP_ORDER, HYDRATED, SCREEN, allMismatch, parseAllList } from "./config.mjs";

assert.deepEqual([...DROP_ORDER].sort(), [...CANDIDATES].sort(), "外す順は全候補を 1 回ずつ含む");
assert.equal(SCREEN.length, CANDIDATES.length + 2);
assert.ok(HYDRATED.every((c) => ADOPT.includes(c)));

const sel = { status: "selected", kept: ["B-handles", "F-keys"] };
const list = parseAllList("# 重ねた順\nB-handles\nF-keys # 注釈\n\n");
assert.deepEqual(list, { used: ["B-handles", "F-keys"], dropped: [] });
assert.equal(allMismatch(sel, list), null);
assert.equal(allMismatch(sel, parseAllList("B-handles\n-F-keys")), null, "規則で外した案は - で残す");
assert.match(allMismatch(sel, parseAllList("B-handles")), /not in all.list: F-keys/);
assert.match(allMismatch(sel, parseAllList("B-handles\nF-keys\nE-walk")), /not kept in stage 1: E-walk/);
assert.match(allMismatch(sel, parseAllList("-B-handles\n-F-keys")), /no candidate left/);
assert.match(allMismatch({ status: "invalid", kept: [] }, list), /invalid/);
const four = { status: "selected", kept: CANDIDATES.slice(0, 4) };
assert.match(allMismatch(four, parseAllList(CANDIDATES.slice(0, 4).map((c, i) => (i < 3 ? `-${c}` : c)).join("\n"))), /max 2/);
assert.throws(() => parseAllList("G-unknown"), /unknown candidate/);
assert.throws(() => parseAllList("F-keys\n-F-keys"), /twice/);
console.log("ok: config");
