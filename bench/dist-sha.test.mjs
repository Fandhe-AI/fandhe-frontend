// dist-sha.sh の自己テスト（素の node 実行）。session.sh の照合は、各フォルダの session.test.mjs が確かめる。
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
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
  // 複数の構成: 1 つでも採れない・構成が無いときは失敗する。
  fill(d);
  const all = (...names) => spawnSync("bash", ["-c", '. "$1"; shift; dist_sha_all "$@"', "_", join(here, "dist-sha.sh"), root, ...names], { encoding: "utf8" });
  assert.deepEqual([all("app").status, all("app").stdout], [0, `app ${base}`]);
  for (const names of [["app", "none"], ["none", "app"], []]) assert.equal(all(...names).status, 1);
  const bin = join(root, "bin");
  mkdirSync(bin);
  const exe = (name, body) => writeFileSync(join(bin, name), `#!/bin/sh\n${body}\n`, { mode: 0o755 });
  exe("shasum", "exit 1");
  fails(() => {}, { PATH: `${bin}:${process.env.PATH}` });
} finally {
  rmSync(root, { recursive: true, force: true });
}
console.log("ok: dist-sha");
