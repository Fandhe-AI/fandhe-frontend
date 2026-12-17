#!/usr/bin/env node
// alloc-probe.mjs の自己テスト（`node bench/csr/lib/alloc-probe.test.mjs`、全件通過で exit 0）。
import assert from "node:assert/strict";
import { allocProbeError } from "./alloc-probe.mjs";

const reps = (allocs, n = 5) => Array.from({ length: n }, () => ({ dom: {}, alloc: { allocs } }));

// clear の確保 0 件は正当。
assert.equal(allocProbeError("fandhe", { create: reps(9007), update: reps(4), clear: reps(0) }), null);
assert.equal(allocProbeError("fandhe", { create: reps(9007), update: reps(0), clear: reps(0) }), null);

// create が全反復 0 件なら取り違えとして失敗する。
const e1 = allocProbeError("fandhe", { create: reps(0), update: reps(0), clear: reps(0) });
assert.ok(e1 && e1.includes("fandhe") && e1.includes("create"));
assert.ok(allocProbeError("fandhe", { create: reps(0), update: reps(4), clear: reps(5) }));

// 一部の反復だけ 0 件なら通る。
const mixed = [...reps(0, 2), ...reps(9007, 3)];
assert.equal(allocProbeError("fandhe", { create: mixed }), null);

// fail-closed: alloc が null、probe 操作が無い・空。
assert.ok(allocProbeError("fandhe", { create: [{ dom: {}, alloc: null }] }));
assert.ok(allocProbeError("fandhe", { update: reps(4) }));
assert.ok(allocProbeError("fandhe", { create: [] }));
assert.ok(allocProbeError("fandhe", undefined));
console.log("alloc-probe tests passed");
