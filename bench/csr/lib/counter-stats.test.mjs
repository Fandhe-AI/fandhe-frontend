#!/usr/bin/env node
// counter-stats.mjs の自己テスト（`node bench/csr/lib/counter-stats.test.mjs`、全件通過で exit 0）。
import assert from "node:assert/strict";
import { statsOf, summarize } from "./counter-stats.mjs";
import { CATEGORY_BY_KEY, DOM_COUNTER_TARGETS, counterKey } from "./dom-counters.mjs";

assert.deepEqual(statsOf([5, 1, 3, 2, 4]), { median: 3, p95: 4, min: 1, max: 5 });
assert.deepEqual(statsOf([]), { median: 0, p95: 0, min: 0, max: 0 });

const cat = { "Node.appendChild": "write", "Node.firstChild:get": "read" };
const same = [
  { dom: { "Node.appendChild": 3, "Node.firstChild:get": 2 }, alloc: { allocs: 10 } },
  { dom: { "Node.appendChild": 3, "Node.firstChild:get": 2 }, alloc: { allocs: 10 } },
];
const r = summarize(same, cat);
assert.equal(r.deterministic, true);
assert.equal(r.dom_total.median, 5);
assert.equal(r.dom_by_category.write.median, 3);
assert.equal(r.dom_by_category.read.median, 2);
assert.equal(r.dom_by_category.create.median, 0);
assert.equal(r.alloc.allocs.median, 10);

const diff = [...same, { dom: { "Node.appendChild": 4 }, alloc: { allocs: 10 } }];
const d = summarize(diff, cat);
assert.equal(d.deterministic, false);
assert.equal(d.dom["Node.firstChild:get"].min, 0);

assert.equal(summarize([{ dom: {}, alloc: null }], cat).alloc, null);

// ターゲット表の整合: キーは一意で、category が付いている。
const keys = DOM_COUNTER_TARGETS.map(counterKey);
assert.equal(new Set(keys).size, keys.length);
for (const k of keys) assert.ok(["read", "write", "create"].includes(CATEGORY_BY_KEY[k]), k);
console.log("counter-stats tests passed");
