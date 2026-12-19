// rows-split-judge.mjs の読み替え・参考表と、4 構成の回転を確かめる（素の node 実行）。採否の分岐は rows-judge.test.mjs が受け持つ。
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { CONFIGS, decide, readUpdate, reference, render } from "./rows-split-judge.mjs";

const wob = (k) => ((k * 37) % 11) * 0.0004 - 0.002;
/** 構成ごとの加算（op の ms）。正は遅くなる。 */
function make({ create = {}, update = {} } = {}) {
  const runs = {};
  for (const c of CONFIGS) {
    runs[c] = Array.from({ length: 15 }, (_, k) => {
      const op = (add) => ({ op_ms: [1 + wob(k) + (add[c] ?? 0)], layout_ms: [0.5] });
      return { ops: { create: op(create), update: op(update), clear: op({}) } };
    });
  }
  return runs;
}
const ok = { payload: { batch: 39401, leptos: 41572 }, safety: "ok" };
const create = { main: 0.4, "main-aa": 0.4, inert: 0.4 };

assert.equal(decide(make({ create }), ok).decision, "adopt");
assert.equal(decide(make({ create, update: { split: 0.01 } }), ok).decision, "reject");
assert.deepEqual(
  decide(make({ create, update: { inert: 5 } }), ok),
  decide(make({ create }), ok),
  "inert の値で採否が変わらない",
);

const reading = (update) => readUpdate(reference(make({ create, update })));
assert.equal(reading({}), "split・inert とも悪化なし");
assert.match(reading({ split: 0.01, inert: 0.01 }), /^コードの追加（/);
assert.match(reading({ split: 0.02, inert: 0.01 }), /重なる/);
assert.match(reading({ split: 0.01 }), /^一括で作った行の状態/);
assert.match(reading({ split: 0.006, inert: 0.003 }), /切り分け不能/);
assert.match(reading({ inert: 0.01 }), /inert だけ/);

const text = render(make({ create }), ok);
assert.match(text, /判定: adopt/);
assert.doesNotMatch(text, /batch/);

const session = fileURLToPath(new URL("./rows-session.sh", import.meta.url));
/** 構成 → 位置ごとの回数。 */
function positions(set) {
  const out = execFileSync("bash", [session, "unused"], { encoding: "utf8", env: { ...process.env, ROWS_SET: set, ROWS_PRINT_ORDER: "1" } });
  const rows = out.trim().split("\n").map((l) => l.split(" "));
  assert.equal(rows.length, 15);
  const count = {};
  for (const row of rows) {
    assert.equal(new Set(row).size, row.length, "1 ラウンドに各構成が 1 回ずつ");
    for (const [i, c] of row.entries()) (count[c] ??= new Array(row.length).fill(0))[i] += 1;
  }
  return count;
}
assert.deepEqual(positions("batch"), { main: [5, 5, 5], "main-aa": [5, 5, 5], batch: [5, 5, 5] });
assert.deepEqual(positions("split"), { main: [4, 3, 4, 4], "main-aa": [4, 4, 3, 4], split: [4, 4, 4, 3], inert: [3, 4, 4, 4] });
console.log("rows-split-judge.test: ok");
