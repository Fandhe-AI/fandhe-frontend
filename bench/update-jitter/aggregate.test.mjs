// aggregate.mjs・order.mjs・validate-run.mjs の純関数テスト（素の node 実行）。
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { additivityViolations, adrTie, checkComplete, loadRuns, locate, passFail, pairs, pickX, rank, render, round1, standing, testPairs, perSession } from "./aggregate.mjs";
import { before, FRAMEWORKS, order, ROUNDS } from "./order.mjs";
import { sanitizeNotes, sanitizeRun } from "./sanitize.mjs";
import { invalidReason } from "./validate-run.mjs";

const stats = (mean_ms, p50_ms = mean_ms, p95_ms = mean_ms + 0.2) => ({ iters: 100, mean_ms, p50_ms, p95_ms, min_ms: 0 });
const mkRun = (total, op, p50 = total) => ({ update_ms: stats(total, p50), update_op_ms: stats(op), update_layout_ms: stats(total - op) });
const mk = (session, round, fw, total, op, p50) => ({ session, round, fw, run: mkRun(total, op, p50) });

// 順序表: 各ラウンドが全 FW を 1 回ずつ含み、各位置に各 FW が 1 回ずつ現れ、fandhe が lit より前に来るラウンドは 3 セッションで 8 対 7。
for (const s of [1, 2, 3]) {
  const perPos = FRAMEWORKS.map(() => new Set());
  for (let k = 1; k <= ROUNDS; k += 1) {
    const o = order(s, k);
    assert.deepEqual([...o].sort(), [...FRAMEWORKS].sort());
    o.forEach((fw, i) => perPos[i].add(fw));
  }
  perPos.forEach((set) => assert.equal(set.size, FRAMEWORKS.length));
}
let front = 0;
for (const s of [1, 2, 3]) for (let k = 1; k <= ROUNDS; k += 1) if (before(s, k, "fandhe", "lit")) front += 1;
assert.equal(front, 8);
assert.deepEqual(order(1, 1), ["fandhe", "preact", "lit", "react", "vanilla"]);
assert.deepEqual(order(2, 1), ["vanilla", "react", "lit", "preact", "fandhe"]);
assert.throws(() => order(1, 6));
assert.throws(() => order(0, 1));

// 0.1 丸めと下側中央値
assert.equal(round1(1.64), 1.6);
assert.equal(round1(1.65 + 1e-9), 1.7);
const tied = [mk(1, 1, "fandhe", 1.7, 0.1, 1.7), mk(1, 1, "lit", 1.6, 0.1, 1.6), mk(1, 1, "preact", 1.8, 0.1, 1.8)];
assert.deepEqual(rank(tied).map((r) => r.fw), ["lit", "fandhe", "preact"]);
assert.equal(pickX(rank(tied)), "lit");
// fandhe が単独 1 位なら X は 2 番目
const sole = [mk(1, 1, "fandhe", 1.5, 0.1, 1.5), mk(1, 1, "lit", 1.6, 0.1, 1.6), mk(1, 1, "preact", 1.8, 0.1, 1.8)];
assert.equal(standing(rank(sole)), "sole");
assert.equal(pickX(rank(sole)), "lit");
// 代表値が同値なら mean の中央値が小さい方が上位
const same = [mk(1, 1, "fandhe", 1.70, 0.1, 1.7), mk(1, 1, "lit", 1.69, 0.1, 1.7)];
assert.deepEqual(rank(same).map((r) => r.fw), ["lit", "fandhe"]);
assert.equal(standing(rank(same)), "tie");
assert.equal(standing(rank(tied)), "worse");
assert.equal(perSession(tied)[0].pass, false);

// 符号検定の境界: n=15 は正 12 で有意、11 で有意でない。
const sess = (pos, neg) => Array.from({ length: pos + neg }, (_, i) => ({ session: (i % 3) + 1, round: Math.floor(i / 3) + 1, d: i < pos ? 0.01 : -0.01 }));
assert.equal(testPairs(sess(12, 3)).sig, true);
assert.equal(testPairs(sess(11, 4)).sig, false);
// ちょうど 0 は除く
const withZero = [...sess(12, 3), { session: 1, round: 9, d: 0 }];
assert.equal(testPairs(withZero).n, 15);
// 各セッションの中央値の向きが揃わなければ揺れ
const mixed = [];
for (let s = 1; s <= 3; s += 1) for (let r = 1; r <= 5; r += 1) mixed.push({ session: s, round: r, d: s === 3 ? (r <= 3 ? -0.001 : 0.5) : 0.02 + r * 1e-3 });
const tm = testPairs(mixed);
assert.equal(tm.sig, true);
assert.equal(tm.bySession[2].median < 0, true);
assert.equal(tm.verdict, "jitter");
assert.equal(testPairs(sess(15, 0)).verdict, "slower");
assert.equal(testPairs(sess(0, 15)).verdict, "faster");

// 合否: 揺れを理由に (B) が大きい場合を合格へ上げない
assert.equal(passFail("sole", "slower").pass, true);
assert.equal(passFail("tie", "jitter").pass, true);
assert.equal(passFail("tie", "slower").pass, false);
assert.equal(passFail("worse", "jitter").pass, false);

// 加法性
const additive = [mk(1, 1, "fandhe", 1.7, 0.1), mk(1, 1, "lit", 1.6, 0.1)];
assert.equal(additivityViolations(additive, "lit").length, 0);
const broken = [mk(1, 1, "fandhe", 1.7, 0.1), mk(1, 1, "lit", 1.6, 0.1)];
broken[1].run.update_layout_ms.mean_ms += 0.01;
assert.equal(additivityViolations(broken, "lit").length, 1);

// 差の所在
const T = (mean, sig) => ({ mean, sig });
assert.equal(locate(T(0.02, true), T(0.001, false), T(0.02, true)).where, "layout");
assert.equal(locate(T(0.02, true), T(0.01, true), T(0.01, true)).where, "both");
assert.equal(locate(T(0.02, false), T(0.001, false), T(0.02, false)).where, "none");
assert.equal(locate(T(0.02, true), T(-0.01, true), T(0.03, true)).where, "layout", "逆向きの有意は所在にしない");

// ADR-1 §3.5
assert.equal(adrTie({ rep: 1.7, p95: 1.9 }, { rep: 1.6, p95: 1.8 }).tie, true);
assert.equal(adrTie({ rep: 1.7, p95: 1.75 }, { rep: 1.5, p95: 1.55 }).tie, false);

// 無効ラン
const valid = (over = {}) => ({ framework: "lit", version: "x", rows_ok: true, escape_ok: true, create_ms: stats(1), update_ms: stats(1), clear_ms: stats(1), update_op_ms: stats(1), update_layout_ms: stats(1), ...over });
assert.equal(invalidReason([valid()], "lit"), null);
assert.notEqual(invalidReason([], "lit"), null);
assert.notEqual(invalidReason([valid({ rows_ok: false })], "lit"), null);
assert.notEqual(invalidReason([valid({ escape_ok: false })], "lit"), null);
for (const k of ["create_ms", "update_ms", "clear_ms", "update_op_ms", "update_layout_ms"]) assert.notEqual(invalidReason([valid({ [k]: { ...stats(1), iters: 25 } })], "lit"), null, k);
assert.equal(invalidReason([valid({ clear_ms: { ...stats(816), p50_ms: 816 } })], "lit"), null, "lit の clear の異常値は無効にしない");
const meta = (over = {}) => ({ client: "0.14.1", full: "0.61.1", json: { version: "0.14.1", wasm_full_version: "0.61.1", api: "owned", wasm_opt: "116", ...over } });
const fv = (over = {}) => valid({ framework: "fandhe", version: "0.14.1", ...over });
assert.equal(invalidReason([fv()], "fandhe", meta()), null);
assert.notEqual(invalidReason([fv({ version: "0.14.0" })], "fandhe", meta()), null);
assert.notEqual(invalidReason([fv()], "fandhe", meta({ wasm_full_version: "0.61.0" })), null);
assert.notEqual(invalidReason([fv()], "fandhe", meta({ api: "legacy" })), null);
assert.notEqual(invalidReason([fv()], "fandhe", meta({ wasm_opt: "skip" })), null);
assert.equal(invalidReason([fv()], "fandhe", meta({ wasm_opt: 116 })), null);

// 端から端まで: 合成ディレクトリを読んで render が通り、加法性が崩れると失敗する。
const dir = mkdtempSync(join(tmpdir(), "uj-test-"));
try {
  for (let s = 1; s <= 3; s += 1) {
    for (let k = 1; k <= 5; k += 1) {
      const j = (k * 7 + s) % 5 * 0.002;
      const put = (fw, total, op) => writeFileSync(join(dir, `s${s}-r${k}-${fw}.jsonl`), `${JSON.stringify({ framework: fw, ...mkRun(total, op, round1(total)) })}\n`);
      put("fandhe", 1.716 + j, 0.1);
      put("lit", 1.700 + j, 0.1);
      put("preact", 1.8 + j, 0.12);
      put("react", 1.85 + j, 0.12);
      put("vanilla", 6.8 + j, 0.5);
    }
  }
  const runs = loadRuns(dir);
  assert.equal(runs.length, 75);
  assert.equal(pairs(runs, "lit", "total").length, 15);
  const md = render(runs);
  assert.match(md, /比較相手 X = lit/);
  assert.match(md, /実差（fandhe が遅い）/);
  runs.find((r) => r.fw === "lit").run.update_layout_ms.mean_ms += 0.1;
  assert.throws(() => render(runs), /total != op \+ layout/);
  assert.throws(() => render(runs.filter((r) => r.session < 3)), /need 3 sessions/);
  // 集計前の完全性: ラウンド・FW の欠け、重複、範囲外のラウンド・未知の FW は失敗する。
  const ok = loadRuns(dir);
  checkComplete(ok);
  assert.throws(() => checkComplete(ok.filter((r) => r.round === 1)), /need 75 runs/);
  assert.throws(() => checkComplete(ok.filter((r) => !(r.session === 2 && r.fw === "lit"))), /need 75 runs/);
  assert.throws(() => checkComplete([...ok.slice(1), ok[2]]), /duplicate run/);
  assert.throws(() => checkComplete([...ok.slice(1), { ...ok[0], round: 6 }]), /bad round 6/);
  assert.throws(() => checkComplete([...ok.slice(1), { ...ok[0], fw: "vue" }]), /unknown framework vue/);
  assert.throws(() => checkComplete([...ok, { ...ok[0], session: 4 }]), /need 3 sessions/);
} finally {
  rmSync(dir, { recursive: true });
}
// notes の匿名化: パスだけを除き、他のフィールドは変えない。
assert.equal(sanitizeNotes("chromium /Applications/X Y/Chrome version Chrome/155.0"), "chromium <redacted> version Chrome/155.0");
assert.throws(() => sanitizeNotes("something else"));
const sr = sanitizeRun({ framework: "lit", notes: "chromium /a/b version v1", update_ms: stats(1) });
assert.equal(sr.notes.includes("/a/b"), false);
assert.deepEqual(sr.update_ms, stats(1));

// session.sh の assemble: retry・redo を経たランも正規キー s<a>-r<k>-<fw> で一意に引け、同じキーは最後の行を採る。
{
  const out = mkdtempSync(join(tmpdir(), "update-jitter-assemble-"));
  try {
    const raw = join(out, "raw");
    mkdirSync(raw, { recursive: true });
    const lines = [];
    for (let k = 1; k <= ROUNDS; k += 1) {
      for (const fw of FRAMEWORKS) {
        let sfx = "";
        if (k === 2) sfx = "-retry";
        if (k === 3 && fw === "lit") {
          writeFileSync(join(raw, "s1-r3-lit.jsonl"), "first\n");
          lines.push("s1-r3-lit s1-r3-lit.jsonl");
          sfx = "-redo";
        }
        if (k === 4 && fw === "react") sfx = "-retry-redo";
        const name = `s1-r${k}-${fw}${sfx}.jsonl`;
        writeFileSync(join(raw, name), `${name}\n`);
        lines.push(`s1-r${k}-${fw} ${name}`);
      }
    }
    writeFileSync(join(raw, "valid.list"), `${lines.join("\n")}\n`);
    const script = join(dirname(fileURLToPath(import.meta.url)), "session.sh");
    const run = (args) => spawnSync("bash", ["-c", 'source "$1" "$2" && assemble 1', "_", script, out, ...args], { encoding: "utf8" });
    const res = run([]);
    assert.equal(res.status, 0, res.stderr);
    assert.equal(readFileSync(join(out, "agg", "s1-r2-fandhe.jsonl"), "utf8"), "s1-r2-fandhe-retry.jsonl\n");
    assert.equal(readFileSync(join(out, "agg", "s1-r3-lit.jsonl"), "utf8"), "s1-r3-lit-redo.jsonl\n");
    assert.equal(readFileSync(join(out, "agg", "s1-r4-react.jsonl"), "utf8"), "s1-r4-react-retry-redo.jsonl\n");
    assert.equal(existsSync(join(out, "agg", "s1-r5-vanilla.jsonl")), true);
    // 欠けたキーは 5 で終わり、欠けたキーと記録済みのキーを run-events.log へ残す。
    writeFileSync(join(raw, "valid.list"), `${lines.filter((l) => !l.startsWith("s1-r5-vanilla ")).join("\n")}\n`);
    const miss = run([]);
    assert.equal(miss.status, 5);
    assert.match(readFileSync(join(raw, "run-events.log"), "utf8"), /ASSEMBLE_FAIL s1-r5-vanilla file=none keys=\[.*s1-r5-react /);
  } finally {
    rmSync(out, { recursive: true });
  }
}

console.log("update-jitter tests ok");
