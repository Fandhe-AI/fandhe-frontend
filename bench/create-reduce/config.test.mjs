// config.mjs の自己テスト（素の node 実行）。
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { ADOPT, CANDIDATES, DROP_ORDER, HYDRATED, PARTS, PAYLOAD_DROP_ORDER, PLAN, allProblem, parseAllList } from "./config.mjs";

for (const order of [DROP_ORDER, PAYLOAD_DROP_ORDER]) assert.deepEqual([...order].sort(), [...CANDIDATES].sort(), "外す順は全案を 1 回ずつ含む");
assert.equal(PARTS.length, CANDIDATES.length + 1);
assert.ok(HYDRATED.every((c) => ADOPT.includes(c)));
assert.ok(PLAN.interim < PLAN.sessions);

const text = (drop = []) => CANDIDATES.map((c) => (drop.includes(c) ? `-${c}` : c)).join("\n");
assert.deepEqual(parseAllList("# 重ねた順\nB-handles\n-F-keys # 注釈\n\n"), { used: ["B-handles"], dropped: ["F-keys"] });
assert.equal(allProblem(parseAllList(text())), null);
assert.equal(allProblem(parseAllList(text(["D2-shrink", "F-keys"]))), null, "規則で外した案は - で残す");
assert.match(allProblem(parseAllList("B-handles\nF-keys")), /not in all.list: A-doubling, C-record/);
assert.match(allProblem(parseAllList(text(CANDIDATES.slice(0, 3)))), /max 2/);
assert.throws(() => parseAllList("G-unknown"), /unknown candidate/);
assert.throws(() => parseAllList("F-keys\n-F-keys"), /twice/);
assert.equal(allProblem(parseAllList(readFileSync(new URL("patches/all.list", import.meta.url), "utf8"))), null, "置いてある all.list");
console.log("ok: config");
