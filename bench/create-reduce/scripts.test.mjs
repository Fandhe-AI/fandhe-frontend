// variants.sh・session.sh が、足りないもの・許さないものを黙って飛ばさずに止まることを確かめる（素の node 実行。ビルドもブラウザも使わない）。
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { ADOPT, CANDIDATES, PLAN } from "./config.mjs";

const here = fileURLToPath(new URL(".", import.meta.url));
// macOS の一時ディレクトリは symlink なので、実体のパスにする。
const dir = realpathSync(mkdtempSync(join(tmpdir(), "cr-scripts-")));
const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !k.startsWith("CR_")));
const run = (script, args, over = {}) => spawnSync("bash", [join(here, script), ...args], { env: { ...env, ...over }, encoding: "utf8" });
const patchOf = (path) => `--- /dev/null\n+++ b/${path}\n@@ -0,0 +1 @@\n+x\n`;

try {
  // パッチが 1 つも無ければ、無いものを全部挙げて止まる。
  let r = run("variants.sh", ["check", "parts"], { CR_PATCH_DIR: dir });
  assert.equal(r.status, 1);
  for (const c of CANDIDATES) assert.match(r.stderr, new RegExp(`${c}: 無し`));
  assert.doesNotMatch(r.stdout, /ok:/);

  // 1 つだけ無くても止まる。
  for (const c of CANDIDATES.slice(1)) writeFileSync(join(dir, `${c}.patch`), patchOf("crates/wasm-client/src/zz_probe.rs"));
  r = run("variants.sh", ["check", "parts"], { CR_PATCH_DIR: dir });
  assert.equal(r.status, 1);
  assert.deepEqual(r.stderr.match(/\S+(?=: 無し)/g), [CANDIDATES[0]]);

  // crates/ の外・依存・build.rs を触るパッチは使わせない。
  for (const path of ["bench/csr/fandhe/src/lib.rs", "Cargo.lock", "crates/wasm-client/Cargo.toml", "crates/wasm-client/build.rs"]) {
    writeFileSync(join(dir, "F-keys.patch"), patchOf(path));
    r = run("variants.sh", ["check", "parts"], { CR_PATCH_DIR: dir, CR_ONLY: "F-keys" });
    assert.equal(r.status, 1, path);
    assert.match(r.stderr, /only crates\/ sources are allowed/);
  }

  // all.list が規則に合わなければ計測を始めない。使い方の誤り・構成の絞り込みも受け付けない。
  writeFileSync(join(dir, "all.list"), "F-keys\n");
  assert.equal(run("session.sh", [join(dir, "out")], { CR_PATCH_DIR: dir }).status, 8);
  assert.equal(run("session.sh", ["adopt", join(dir, "out")]).status, 2);
  assert.equal(run("session.sh", [join(dir, "out")], { CR_ONLY: "base" }).status, 2);

  // all は、監査に合格した版（AUDITED）でなければビルドの前に止まる。
  for (const audited of [null, `${"0".repeat(64)}  all\n`]) {
    writeFileSync(join(dir, "all.patch"), patchOf("crates/wasm-client/src/zz_probe.rs"));
    if (audited) writeFileSync(join(dir, "AUDITED"), audited);
    r = run("variants.sh", ["check", "adopt"], { CR_PATCH_DIR: dir });
    assert.equal(r.status, 1);
    assert.match(r.stderr, /is not the audited version in patches\/AUDITED/);
    assert.doesNotMatch(r.stdout, /ok: all/);
  }

  // #4593 の道具が無いツリーでは、理由を出して止まる（道具だけを写した空の repo で確かめる）。
  const repo = join(dir, "repo");
  cpSync(here, join(repo, "bench/create-reduce"), { recursive: true });
  for (const f of ["dist-sha.sh", "session-resume.sh"]) cpSync(join(here, "..", f), join(repo, "bench", f));
  spawnSync("git", ["init", "-q", repo]);
  writeFileSync(join(repo, "bench/create-reduce/patches/all.patch"), patchOf("crates/wasm-client/src/zz_probe.rs"));
  r = spawnSync("bash", [join(repo, "bench/create-reduce/session.sh"), join(dir, "out2")], { env, encoding: "utf8" });
  assert.equal(r.status, 4);
  assert.match(r.stderr, /bench\/batch-dist-effect\/ \(#4593\) is not in this tree/);
  assert.match(readFileSync(join(dir, "out2/raw/events.log"), "utf8"), /CHECK_FAIL error: .*#4593/);
  assert.doesNotMatch(readFileSync(join(dir, "out2/raw/events.log"), "utf8"), /BUILD_START|RUN /);

  // 環境の控え: 作業ツリーに変更があれば止まり、無ければ全項目が出る（道具は偽物を PATH に置く）。
  const bin = join(dir, "bin");
  mkdirSync(bin);
  for (const tool of ["rustc", "wasm-bindgen", "wasm-opt", "chrome"]) writeFileSync(join(bin, tool), `#!/bin/sh\necho "${tool} 1.2.3"\n`, { mode: 0o755 });
  mkdirSync(join(repo, "bench/csr/lib"), { recursive: true });
  cpSync(join(here, "../csr/lib/harness.mjs"), join(repo, "bench/csr/lib/harness.mjs"));
  const git = (...a) => spawnSync("git", ["-C", repo, "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", ...a]);
  const envInfo = (over = {}) => spawnSync(process.execPath, [join(repo, "bench/create-reduce/env-info.mjs")], { env: { ...env, PATH: `${bin}:${env.PATH}`, BENCH_CHROMIUM: join(bin, "chrome"), ...over }, encoding: "utf8" });
  git("add", "-A");
  git("commit", "-q", "-m", "t");
  r = envInfo();
  assert.equal(r.status, 0, r.stderr);
  assert.deepEqual(r.stdout.trim().split("\n").map((l) => l.split(": ")[0]), ["os", "cpu", "node", "rustc", "wasm-bindgen", "wasm-opt", "chrome", "commit", "working tree"]);
  assert.ok(!r.stdout.includes(dir));
  r = envInfo({ BENCH_CHROMIUM: join(bin, "none") });
  assert.equal(r.status, 1);
  assert.match(r.stderr, /env: chrome: could not be read/);
  assert.ok(!r.stderr.includes(dir));
  writeFileSync(join(repo, "extra.txt"), "x");
  r = envInfo();
  assert.equal(r.status, 1);
  assert.equal(r.stdout, "");
  assert.match(r.stderr, /working tree: not clean/);

  // テスト・安全面の記録は、当てたパッチの sha256 で残す。テストの間に元のパッチが変わったら記録しない（cargo などは代役）。
  const pd = join(dir, "pd");
  mkdirSync(pd);
  const sha = (f) => createHash("sha256").update(readFileSync(f)).digest("hex");
  for (const tool of ["wasm-bindgen-test-runner", "chromedriver"]) writeFileSync(join(bin, tool), "#!/bin/sh\necho x 155.0.1.2\n", { mode: 0o755 });
  writeFileSync(join(bin, "cargo"), '#!/bin/sh\n[ -z "${STUB_EDIT:-}" ] || echo "# edited" >> "${STUB_EDIT}"\n', { mode: 0o755 });
  for (const [cmd, stage, name, out] of [["test", "parts", "F-keys", "TESTED"], ["record", "adopt", "all", "all.safety.json"]]) {
    const p = join(pd, `${name}.patch`);
    writeFileSync(p, patchOf("crates/wasm-client/src/zz_probe.rs"));
    const go = (over) => run("variants.sh", [cmd, stage], { PATH: `${bin}:${env.PATH}`, CHROMEDRIVER: join(bin, "chromedriver"), CR_PATCH_DIR: pd, CR_ONLY: name, ...over });
    r = go({ STUB_EDIT: p });
    assert.equal(r.status, 1, r.stderr);
    assert.match(r.stderr, /changed while it was being tested; nothing was recorded/);
    assert.ok(!existsSync(join(pd, out)), `${cmd}: 記録しない`);
    writeFileSync(p, patchOf("crates/wasm-client/src/zz_probe.rs"));
    r = go();
    const text = readFileSync(join(pd, out), "utf8");
    if (cmd === "test") assert.equal(text, `${sha(p)}  F-keys\n`, r.stderr);
    else assert.equal(JSON.parse(text).patch, sha(p));
  }

  // 回転: 1 ラウンドに全構成が 1 回ずつ、15 ラウンドで各構成が各位置に 3〜4 回来る。
  const order = run("session.sh", [join(dir, "out")], { CR_PRINT_ORDER: "1" }).stdout.trim().split("\n").map((l) => l.split(" "));
  assert.equal(order.length, PLAN.sessions * PLAN.rounds);
  const at = {};
  for (const line of order) {
    assert.deepEqual([...line].sort(), [...ADOPT].sort());
    line.forEach((c, i) => (at[`${c}@${i}`] = (at[`${c}@${i}`] ?? 0) + 1));
  }
  assert.ok(Object.values(at).every((n) => n === 3 || n === 4));
} finally {
  rmSync(dir, { recursive: true });
}
console.log("ok: scripts");
