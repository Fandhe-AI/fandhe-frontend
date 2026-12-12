#!/usr/bin/env node
// stages.mjs / stage-stats.mjs の自己テスト（`node bench/csr/lib/stage-stats.test.mjs`、全件通過で exit 0）。
import assert from "node:assert/strict";
import { CATEGORY_BY_KEY, DOM_COUNTER_TARGETS, counterKey } from "./dom-counters.mjs";
import { STAGE_NAMES, UNCLASSIFIED, classifyCounts, classifyKey } from "./stages.mjs";
import { summarizeStages, sumMatches, sumSnapshots } from "./stage-stats.mjs";

// 受け手区分で同じ API が別工程へ分かれる。
assert.equal(classifyKey("Node.appendChild@detached"), "子の組み立て");
assert.equal(classifyKey("Node.appendChild@fragment"), "子の組み立て");
assert.equal(classifyKey("Node.appendChild@connected"), "挿入");
assert.equal(classifyKey("Node.textContent:set@connected#empty"), "一括削除");
assert.equal(classifyKey("Node.textContent:set@connected"), "テキスト書き込み");
assert.equal(classifyKey("Element.innerHTML:set@connected#empty"), "一括削除");
assert.equal(classifyKey("Element.innerHTML:set@connected"), "子の組み立て");
assert.equal(classifyKey("Attr.name:get@connected"), "差分のための読み出し");
assert.equal(classifyKey("Node.textContent:set@detached"), "テキスト書き込み");
assert.equal(classifyKey("Node.firstChild:get@detached"), "束縛点の走査");
assert.equal(classifyKey("Node.firstChild:get@connected"), "差分のための読み出し");
assert.equal(classifyKey("Node.cloneNode@detached"), "複製");
assert.equal(classifyKey("Document.getElementById"), "要素の解決");
// 受け手区分なしで曖昧なキーと、表に無いキーは未分類へ退避する。
assert.equal(classifyKey("Node.appendChild"), UNCLASSIFIED);
assert.equal(classifyKey("Foo.bar"), UNCLASSIFIED);

// 全ターゲットが（区分有無とも）既知の工程名へ分類され、未分類は区分なしの曖昧キーに限る。
for (const tg of DOM_COUNTER_TARGETS) {
  const k = counterKey(tg);
  for (const r of ["", "@detached", "@connected", "@fragment", "@connected#empty"]) assert.ok(STAGE_NAMES.includes(classifyKey(k + r)));
}

// 分類の合計は入力の合計と一致する（捨てない）。
const counts = { "Node.appendChild@connected": 2, "Foo.bar": 3, "Node.cloneNode@detached": 5 };
const cls = classifyCounts(counts);
assert.deepEqual(cls, { 挿入: 2, [UNCLASSIFIED]: 3, 複製: 5 });

// 合計一致の判定。
const s1 = { dom: { a: 1, b: 2 }, alloc: { allocs: 3, bytes: 10 } };
const s2 = { dom: { a: 2, c: 0 }, alloc: { allocs: 1, bytes: 5 } };
assert.deepEqual(sumSnapshots([s1, s2]), { dom: { a: 3, b: 2, c: 0 }, alloc: { allocs: 4, bytes: 15 } });
const bulk = { dom: { a: 3, b: 2 }, alloc: { allocs: 4, bytes: 15 } };
assert.equal(sumMatches(bulk, [s1, s2]), true);
assert.equal(sumMatches({ ...bulk, alloc: { allocs: 4, bytes: 16 } }, [s1, s2]), false);
assert.equal(sumMatches({ ...bulk, dom: { a: 3, b: 3 } }, [s1, s2]), false);
assert.equal(sumMatches({ dom: { a: 3, b: 2 }, alloc: null }, [{ dom: s1.dom, alloc: null }, { dom: s2.dom, alloc: null }]), true);

// 集計: 受け手区分つきキーでも category が引ける。不一致は stage_sum_matches=false。
const rep = (extra = 0) => ({
  bulk: { dom: { "Node.cloneNode@detached": 3 + extra }, alloc: null },
  stages: { x: { dom: { "Node.cloneNode@detached": 3 }, alloc: null } },
});
const ok = summarizeStages([rep(), rep()], CATEGORY_BY_KEY);
assert.equal(ok.stage_sum_matches, true);
assert.equal(ok.stages.x.dom_by_category.create.median, 3);
assert.equal(ok.bulk_classes["複製"].median, 3);
// #empty 付きキーも category を引け、dom_by_category.write へ計上される（dom_total と一致する）。
const repEmpty = () => ({
  bulk: { dom: { "Node.textContent:set@connected#empty": 1 }, alloc: null },
  stages: { x: { dom: { "Node.textContent:set@connected#empty": 1 }, alloc: null } },
});
const emp = summarizeStages([repEmpty(), repEmpty()], CATEGORY_BY_KEY);
assert.equal(emp.stage_sum_matches, true);
assert.equal(emp.stages.x.dom_total.median, 1);
assert.equal(emp.stages.x.dom_by_category.write.median, 1);
assert.equal(emp.bulk.dom_by_category.write.median, 1);
assert.equal(summarizeStages([rep(), rep(1)], CATEGORY_BY_KEY).stage_sum_matches, false);
console.log("stage-stats tests passed");
