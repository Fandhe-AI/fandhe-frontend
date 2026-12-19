// rows-split-judge.mjs の読み替え・参考表と、4 構成の回転を確かめる（素の node 実行）。採否の分岐は rows-judge.test.mjs が受け持つ。
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { CONFIGS, decide, layoutReference, readUpdate, reference, render } from "./rows-split-judge.mjs";

const wob = (k) => ((k * 37) % 11) * 0.0004 - 0.002;
/** 構成ごとの加算（op の ms）。正は遅くなる。 */
function make({ create = {}, update = {}, layout = {}, n = 15 } = {}) {
  const runs = {};
  for (const c of CONFIGS) {
    runs[c] = Array.from({ length: n }, (_, k) => {
      const op = (add, extra = {}) => ({ op_ms: [1 + wob(k) + (add[c] ?? 0)], layout_ms: [0.5 + (extra[c] ?? 0)] });
      return { ops: { create: op(create, layout), update: op(update), clear: op({}) } };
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

// セッションが 2 つ（n=10）なら判定し、1 つなら判定しない。
assert.equal(decide(make({ create, n: 10 }), ok).decision, "adopt");
assert.equal(decide(make({ create, n: 5 }), ok).decision, "undecided");

// update の A/A は参考表に出るだけで、採否も読み方も変えない。
{
  const runs = make({ create, update: { "main-aa": 5 } });
  assert.deepEqual(decide(runs, ok), decide(make({ create }), ok));
  assert.equal(readUpdate(reference(runs)), "split・inert とも悪化なし");
  assert.match(render(runs, ok), /\| update \| main-aa − main \| 5\.000 /);
}

// create の layout の参考表。inert の layout は採否を変えない。
{
  const runs = make({ create, layout: { main: 0.2, "main-aa": 0.2, inert: 0.15 } });
  const ref = layoutReference(runs);
  assert.deepEqual(ref.map((r) => r.pair), ["main − split", "main − inert", "inert − split"]);
  for (const [i, want] of [0.2, 0.05, 0.15].entries()) {
    assert.ok(Math.abs(ref[i].s.median - want) < 1e-9);
    assert.deepEqual([ref[i].s.pos, ref[i].s.neg], [15, 0]);
    assert.ok(ref[i].s.p < 0.001);
  }
  assert.match(render(runs, ok), /layout_ms`）だけの差（採否に使わない/);
  assert.deepEqual(decide(runs, ok), decide(make({ create, layout: { main: 0.2, "main-aa": 0.2, inert: 9 } }), ok));
}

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
