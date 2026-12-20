import assert from "node:assert/strict";
import { overlap, rateShare } from "./layout-overlap.mjs";

const row = (gc_n, len, layout, gc) => ({ lay: { gc_n, len_us: len, layout_us: layout, gc_us: gc } });
const v = overlap([{ rows: [row(0, 5000, 4000, 0), row(0, 5000, 4000, 0), row(0, 5000, 4000, 0), row(2, 6000, 4500, 500)] }]);
assert.equal(v.n, 4);
assert.equal(v.hits, 1);
assert.equal(v.missLen, 5);
assert.equal(v.hitLen, 6);
assert.equal(v.hitGc, 0.5);

// 重なりの割合だけが違うなら、窓の差は rateShare と一致する
const f = overlap([{ rows: [row(0, 5000, 4000, 0), row(0, 5000, 4000, 0), row(1, 6000, 4500, 500), row(3, 6000, 4500, 500)] }]);
assert.ok(Math.abs(f.len - v.len - rateShare(f, v)) < 1e-9);
assert.equal(f.missLen - v.missLen, 0);
console.log("layout-overlap.test: ok");
