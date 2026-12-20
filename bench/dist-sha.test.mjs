// dist-sha.sh と、それを使う batch-dist-effect/session.sh の照合の自己テスト（素の node 実行。ビルドとブラウザは代役）。
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const here = fileURLToPath(new URL(".", import.meta.url));
const root = mkdtempSync(join(tmpdir(), "dist-sha-"));
const FILES = { "fandhe_bench_bg.wasm": "w", "fandhe_bench.js": "g", "bootstrap.js": "b", "index.html": "h", "meta.json": "{}", "snippets/a b/inline0.js": "s" };
const fill = (d) => {
  rmSync(d, { recursive: true, force: true });
  mkdirSync(join(d, "snippets/a b"), { recursive: true });
  for (const [f, t] of Object.entries(FILES)) writeFileSync(join(d, f), t);
};
const sha = (d, over = {}) => spawnSync("bash", ["-c", '. "$1"; dist_sha "$2"', "_", join(here, "dist-sha.sh"), d], { encoding: "utf8", env: { ...process.env, ...over } });

try {
  const d = join(root, "app");
  const ok = () => { fill(d); const r = sha(d); assert.equal(r.status, 0); assert.match(r.stdout, /^[0-9a-f]{64}\n$/); return r.stdout; };
  const base = ok();
  assert.equal(ok(), base, "同じ中身なら同じ値");
  // (a) どのファイルが変わっても、増えても、消えても、名前が変わっても違う値になる。
  for (const f of Object.keys(FILES)) { fill(d); writeFileSync(join(d, f), "changed"); assert.notEqual(sha(d).stdout, base, f); }
  fill(d); writeFileSync(join(d, "extra.css"), "x"); assert.notEqual(sha(d).stdout, base);
  fill(d); rmSync(join(d, "index.html")); assert.notEqual(sha(d).stdout, base);
  // (b) 採れないときは、値を出さずに失敗する。
  const fails = (change, over) => { fill(d); change(); const r = sha(d, over); assert.equal(r.status, 1); assert.equal(r.stdout, ""); };
  fails(() => rmSync(d, { recursive: true }));
  fails(() => writeFileSync(join(d, "fandhe_bench_bg.wasm"), ""));
  fails(() => symlinkSync("index.html", join(d, "link.html")));
  if (process.getuid?.() !== 0) fails(() => chmodSync(join(d, "bootstrap.js"), 0o000));
  const bin = join(root, "bin");
  mkdirSync(bin);
  const exe = (name, body) => writeFileSync(join(bin, name), `#!/bin/sh\n${body}\n`, { mode: 0o755 });
  exe("shasum", "exit 1");
  fails(() => {}, { PATH: `${bin}:${process.env.PATH}` });
  rmSync(join(bin, "shasum"));

  // batch-dist-effect の session.sh: ビルドと再開の照合。セッションへは進ませない。
  const repo = join(root, "repo");
  const b = join(repo, "bench");
  cpSync(join(here, "batch-dist-effect"), join(b, "batch-dist-effect"), { recursive: true, filter: (p) => !/\/(target|dist|node_modules)$/.test(p) });
  for (const f of ["dist-sha.sh", "wasm-opt-pin.sh"]) cpSync(join(here, f), join(b, f));
  for (const x of ["csr", "quiet"]) mkdirSync(join(b, x));
  writeFileSync(join(b, "quiet/check.mjs"), "");
  spawnSync("git", ["init", "-q", repo]);
  for (const x of ["npm", "sleep"]) exe(x, "exit 0");
  const D = join(b, ".tmp/batch-dist-effect");
  writeFileSync(join(b, "batch-dist-effect/variants.sh"), `set -e\nmkdir -p "${D}-raw"; echo r > "${D}-raw/x.wasm"\nfor n in batch batch-aa rowwise; do [ "$n" = "\${STUB_MISSING:-}" ] && continue; mkdir -p "${D}/$n"; echo "$n" > "${D}/$n/fandhe_bench_bg.wasm"; echo g > "${D}/$n/fandhe_bench.js"; echo '{"wasm_opt":"116"}' > "${D}/$n/meta.json"; done\n`);
  writeFileSync(join(b, "batch-dist-effect/precheck.sh"), "exit 0\n");
  const session = (out, over = {}) => {
    const r = spawnSync("bash", [join(b, "batch-dist-effect/session.sh"), join(root, out)], { encoding: "utf8", env: { ...process.env, PATH: `${bin}:${process.env.PATH}`, START_ATTEMPT: "6", ...over } });
    return [r.status, readFileSync(join(root, out, "raw/events.log"), "utf8")];
  };
  let [rc, ev] = session("o1", { STUB_MISSING: "rowwise" });
  assert.equal(rc, 7);
  assert.match(ev, /SHA_FAIL build/);
  [rc, ev] = session("o2");
  assert.equal(rc, 0, ev);
  assert.equal(readFileSync(join(root, "o2/build-sha.txt"), "utf8").trim().split("\n").length, 3);
  [rc, ev] = session("o2");
  assert.match(ev, /BUILD_REUSE\n.*SHA_OK reuse/);
  writeFileSync(join(D, "batch/fandhe_bench.js"), "other");
  [rc, ev] = session("o2");
  assert.equal(rc, 7);
  assert.match(ev, /SHA_MISMATCH reuse/);
  for (const c of ["batch", "batch-aa", "rowwise"]) rmSync(join(D, c), { recursive: true });
  [rc, ev] = session("o2");
  assert.equal(rc, 7);
  assert.match(ev, /SHA_FAIL reuse/);
} finally {
  rmSync(root, { recursive: true, force: true });
}
console.log("ok: dist-sha");
