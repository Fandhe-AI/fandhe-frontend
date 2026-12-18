// check.mjs の再現テスト。busy ループの兄弟プロセスを検出できることを確かめる。
// 実行: node bench/quiet/check.test.mjs（約 20 秒。マシンが忙しいと失敗しうるため CI には置かない）
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const check = path.join(path.dirname(fileURLToPath(import.meta.url)), "check.mjs");
const dir = fs.mkdtempSync(path.join(os.tmpdir(), "quiet-check-"));
const log = path.join(dir, "quiet.log");
const busy = spawn(process.execPath, ["-e", "for(;;){}"], { stdio: "ignore" });
try {
  await new Promise((r) => setTimeout(r, 2000)); // ps の %CPU が立ち上がるのを待つ
  const r = spawnSync(process.execPath, [check, "--label", "repro r1", "--log", log, "--samples", "3", "--interval", "2"], { encoding: "utf8" });
  assert.equal(r.status, 1, `exit=${r.status} out=${r.stdout} err=${r.stderr}`);
  const line = fs.readFileSync(log, "utf8");
  const m = /sustained \S+ (\d+\.\d)@s1-/.exec(line);
  assert.ok(m && Number(m[1]) >= 10, line);
  for (const bad of ["node", "/", os.userInfo().username, os.hostname()]) assert.ok(!line.includes(bad), `leak: ${bad}`);
  // 時刻は events.log と同じローカル時刻
  const d = new Date();
  const ymd = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  assert.ok(line.startsWith(ymd), line);
  // カンマ小数のロケールでも解析できる（exit 2 にならない）
  const de = spawnSync(process.execPath, [check, "--label", "locale", "--log", log, "--samples", "3", "--interval", "2"], {
    encoding: "utf8",
    env: { ...process.env, LC_ALL: "de_DE.UTF-8", LANG: "de_DE.UTF-8" },
  });
  assert.equal(de.status, 1, `exit=${de.status} out=${de.stdout} err=${de.stderr}`);
  // 不正な引数は exit 2
  for (const args of [["--samples", "0"], ["--cpu-pct", "abc"], ["--samples", "2.5"], ["--sustain", "1.5"], ["--sustain", "4"], ["--samples", "1"]]) {
    const e = spawnSync(process.execPath, [check, "--label", "x", "--log", log, ...args], { encoding: "utf8" });
    assert.equal(e.status, 2);
  }
  console.log("check.test.mjs: ok");
} finally {
  busy.kill();
  fs.rmSync(dir, { recursive: true, force: true });
}
