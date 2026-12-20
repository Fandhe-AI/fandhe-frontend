// variants.sh・session.sh が、足りないもの・許さないものを黙って飛ばさずに止まることを確かめる（素の node 実行。ビルドもブラウザも使わない）。
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { CANDIDATES } from "./config.mjs";

const here = fileURLToPath(new URL(".", import.meta.url));
const dir = mkdtempSync(join(tmpdir(), "cr-scripts-"));
const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !k.startsWith("CR_")));
const run = (script, args, over = {}) => spawnSync("bash", [join(here, script), ...args], { env: { ...env, ...over }, encoding: "utf8" });
const patchOf = (path) => `--- /dev/null\n+++ b/${path}\n@@ -0,0 +1 @@\n+x\n`;

try {
  // パッチが 1 つも無ければ、無いものを全部挙げて止まる。
  let r = run("variants.sh", ["check", "screen"], { CR_PATCH_DIR: dir });
  assert.equal(r.status, 1);
  for (const c of CANDIDATES) assert.match(r.stderr, new RegExp(`${c}: 無し`));
  assert.doesNotMatch(r.stdout, /ok:/);

  // 1 つだけ無くても止まる。
  for (const c of CANDIDATES.slice(1)) writeFileSync(join(dir, `${c}.patch`), patchOf("crates/wasm-client/src/zz_probe.rs"));
  r = run("variants.sh", ["check", "screen"], { CR_PATCH_DIR: dir });
  assert.equal(r.status, 1);
  assert.deepEqual(r.stderr.match(/\S+(?=: 無し)/g), [CANDIDATES[0]]);

  // crates/ の外・依存・build.rs を触るパッチは使わせない。
  for (const path of ["bench/csr/fandhe/src/lib.rs", "Cargo.lock", "crates/wasm-client/Cargo.toml", "crates/wasm-client/build.rs"]) {
    writeFileSync(join(dir, "F-keys.patch"), patchOf(path));
    r = run("variants.sh", ["check", "screen"], { CR_PATCH_DIR: dir, CR_ONLY: "F-keys" });
    assert.equal(r.status, 1, path);
    assert.match(r.stderr, /only crates\/ sources are allowed/);
  }

  // 段階 2 は段階 1 の結果が要り、合わなければ計測を始めない。
  const kept = join(dir, "kept.json");
  writeFileSync(kept, JSON.stringify({ status: "invalid", kept: [] }));
  assert.notEqual(run("session.sh", ["adopt", join(dir, "out")]).status, 0);
  assert.equal(run("session.sh", ["adopt", join(dir, "out")], { CR_KEPT: kept }).status, 8);
  assert.equal(run("session.sh", ["other", join(dir, "out")]).status, 2);

  // 回転: 1 ラウンドに全構成が 1 回ずつ来る。
  const order = run("session.sh", ["screen", join(dir, "out")], { CR_PRINT_ORDER: "1" }).stdout.trim().split("\n").map((l) => l.split(" "));
  assert.equal(order.length, 15);
  for (const line of order) assert.equal(new Set(line).size, CANDIDATES.length + 2);
} finally {
  rmSync(dir, { recursive: true });
}
console.log("ok: scripts");
