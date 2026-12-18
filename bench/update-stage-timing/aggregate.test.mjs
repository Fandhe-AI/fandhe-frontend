// aggregate.mjs の純関数テスト（素の node 実行）。
import assert from "node:assert/strict";
import { SECTIONS } from "./profile.mjs";
import { CATEGORIES } from "../owned-stage-timing/profile.mjs";
import { MIN_N, identityOk, importMs, render, rustOnly, slope, verdict } from "./aggregate.mjs";

const mk = (op, set = {}) => {
  const t = new Array(SECTIONS.length).fill(0);
  for (const [k, v] of Object.entries(set)) t[SECTIONS.indexOf(k)] = v;
  return { sections: SECTIONS, categories: CATEGORIES, reps: 2, ops: { update: { op_ms: [op, op], layout_ms: [0, 0], t: [t, t] } } };
};

assert.ok(identityOk(mk(0.1, { assemble: 0.1 })));
assert.ok(!identityOk(mk(0.12, { assemble: 0.1 })));

// 傾き: (x8 − base) / 7
const base = Array.from({ length: 10 }, () => mk(0.1));
const x8 = Array.from({ length: 10 }, () => mk(0.17));
const s = slope(x8, base);
assert.ok(Math.abs(s.median - 0.01) < 1e-9);
assert.equal(s.n, 10);
assert.equal(verdict(s, 0.1), "candidate");
assert.equal(verdict(s, 0.3), "small");
assert.equal(verdict(slope(x8.slice(0, 4), base.slice(0, 4)), 0.1), "undecided");
assert.equal(MIN_N, 10);
// 差ゼロの対を含んでも、対の総数が 10 なら判定する（符号検定の n は 9）。
const z = slope([mk(0.1), ...x8.slice(1)], base);
assert.equal(z.n, 9);
assert.equal(z.d.length, 10);
assert.equal(verdict(z, 0.3), "small");

// full: assemble の import 時間を引いた Rust のみ
const full = mk(0.1, { assemble: 0.1 });
const nc = CATEGORIES.length;
full.ops.update.ct_sum = new Array(SECTIONS.length * nc).fill(0);
full.ops.update.cn_sum = new Array(SECTIONS.length * nc).fill(0);
const a = SECTIONS.indexOf("assemble");
full.ops.update.ct_sum[a * nc + CATEGORIES.indexOf("write")] = 0.04 * 2;
assert.ok(Math.abs(importMs(full, "assemble").total - 0.04) < 1e-9);
assert.ok(Math.abs(rustOnly(full) - 0.06) < 1e-9);

const out = render({ base, marks: base.map(() => mk(0.1, { assemble: 0.1 })), full: [full], value: x8 });
assert.ok(out.includes("candidate"));
assert.ok(out.includes("Rust のみ"));
console.log("aggregate.test ok");
