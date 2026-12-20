// session-resume.sh の自己テスト（素の node 実行）。
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const lib = fileURLToPath(new URL("session-resume.sh", import.meta.url));
const root = mkdtempSync(join(tmpdir(), "session-resume-"));
const log = join(root, "events.log");
const last = (start, env = {}, file = log) => {
  const { LAST_END, ...clean } = process.env;
  const r = spawnSync("bash", ["-c", 'set -uo pipefail; . "$1"; resume_last_end "$2" "$3"', "_", lib, file, String(start)], { encoding: "utf8", env: { ...clean, ...env } });
  return r.status === 0 ? Number(r.stdout) : [r.status, r.stdout];
};
const at = (t) => Date.parse(t) / 1000;
const FAIL = [1, ""];

try {
  writeFileSync(log, "2026-12-21 01:00:00 BUILD_DONE\n");
  assert.equal(last(1), 0, "最初の試行");
  assert.deepEqual(last(2), FAIL, "再開なのに終わったセッションが無い");
  assert.deepEqual(last(1, {}, join(root, "none")), FAIL);

  const done = "2026-12-21 01:28:25 SESSION_START attempt=1\n2026-12-21 01:39:44 SESSION_OK attempt=1 session=1\n2026-12-21 01:59:43 SESSION_START attempt=2\n2026-12-21 02:09:46 SESSION_DISCARD attempt=2\n2026-12-21 02:09:50 GATE_ABORT\n";
  writeFileSync(log, done);
  for (const start of [1, 3]) assert.equal(last(start), at("2026-12-21T02:09:46"));
  for (const v of ["", "0"]) assert.equal(last(3, { LAST_END: v }), at("2026-12-21T02:09:46"));
  assert.equal(last(3, { LAST_END: "1797788396" }), 1797788396, "LAST_END が優先");
  for (const v of ["x", "-5", "1.5"]) assert.deepEqual(last(3, { LAST_END: v }), FAIL, v);

  // 途中で切れたセッションの終わりは分からない。もっと前のセッションの時刻で代えない。
  writeFileSync(log, `${done}2026-12-21 02:30:08 SESSION_START attempt=3\n`);
  for (const start of [1, 4]) assert.deepEqual(last(start), FAIL);
  for (const bad of ["xx yy", "2026-13-41 01:00:00"]) {
    writeFileSync(log, `${bad} SESSION_OK attempt=1\n`);
    assert.deepEqual(last(2), FAIL, bad);
  }

  // resume_good: 始める試行より前の SESSION_OK だけを、重複なく番号順に出す。
  writeFileSync(log, "d t SESSION_OK attempt=3 session=2\nd t SESSION_OK attempt=1 session=1\nd t SESSION_OK attempt=1 session=1\nd t SESSION_DISCARD attempt=2\nd t SESSION_OK attempt=4 session=3\n");
  assert.equal(spawnSync("bash", ["-c", '. "$1"; resume_good "$2" 4', "_", lib, log], { encoding: "utf8" }).stdout, "1\n3\n");
} finally {
  rmSync(root, { recursive: true, force: true });
}
console.log("ok: session-resume");
