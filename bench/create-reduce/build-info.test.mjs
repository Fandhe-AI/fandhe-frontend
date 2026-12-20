// build-info.mjs が、監査に合格したパッチから作ったビルドだけを受け付けることを確かめる（素の node 実行。ビルドはしない）。
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const here = fileURLToPath(new URL(".", import.meta.url));
const dir = mkdtempSync(join(tmpdir(), "cr-build-info-"));
const sha = (t) => createHash("sha256").update(t).digest("hex");
const PATCH = "audited patch\n";
const good = sha(PATCH);
const put = (d, c, patch) => {
  mkdirSync(join(dir, d, c), { recursive: true });
  for (const f of ["fandhe_bench_bg.wasm", "fandhe_bench.js", "bootstrap.js"]) writeFileSync(join(dir, d, c, f), c === "all" ? "y" : "x");
  writeFileSync(join(dir, d, c, "meta.json"), JSON.stringify(patch === undefined ? {} : { patch }));
};
const reset = () => {
  for (const d of ["b", "b-hyd"]) for (const [c, p] of [["base", "none"], ["base-aa", "none"], ["all", good]]) put(d, c, p);
  writeFileSync(join(dir, "all.patch"), PATCH);
  writeFileSync(join(dir, "AUDITED"), `${good}  all\n`);
};
const run = () => spawnSync("node", [join(here, "build-info.mjs"), join(dir, "b"), dir, "base", "base-aa", "all", "vanilla-base"], { encoding: "utf8" });
const fails = (re, change) => {
  reset();
  change();
  const r = run();
  assert.notEqual(r.status, 0);
  assert.equal(r.stdout, "");
  assert.match(r.stderr, re);
};
try {
  reset();
  const r = run();
  assert.equal(r.status, 0, r.stderr);
  assert.deepEqual(JSON.parse(r.stdout).patches, { all: good });
  const other = sha("other");
  fails(/b\/all was built with patch/, () => put("b", "all", other));
  fails(/b-hyd\/all was built with patch/, () => put("b-hyd", "all", other));
  fails(/\(not recorded\)/, () => put("b", "all"));
  fails(/b\/base was built with patch/, () => put("b", "base", good));
  fails(/was built with patch/, () => writeFileSync(join(dir, "all.patch"), "changed after the build\n"));
  fails(/not in patches\/AUDITED/, () => writeFileSync(join(dir, "AUDITED"), `${other}  all\n`));
  fails(/AUDITED/, () => rmSync(join(dir, "AUDITED")));
  // 置いてあるパッチ・監査・テストの記録が、同じ版を指すこと。
  const real = `${sha(readFileSync(join(here, "patches/all.patch")))}  all`;
  for (const f of ["AUDITED", "TESTED"]) assert.ok(readFileSync(join(here, "patches", f), "utf8").split("\n").includes(real), f);
} finally {
  rmSync(dir, { recursive: true, force: true });
}
console.log("ok: build-info");
