// patch-record.sh の自己テスト（素の node 実行）。
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const dir = mkdtempSync(join(tmpdir(), "patch-record-"));
try {
  const patch = join(dir, "a.patch"), list = join(dir, "LIST");
  writeFileSync(patch, "x\n");
  const h = createHash("sha256").update("x\n").digest("hex");
  const run = (name, pre = "") => spawnSync("bash", ["-c", `. "$1"; ${pre} patch_recorded "$2" "$3" "$4"`, "_", join(here, "patch-record.sh"), patch, name, list]).status;

  writeFileSync(list, `${h}  a\n${"0".repeat(64)}  b-long\n`);
  assert.equal(run("a"), 0);
  // 名前・sha が違う、行の一部だけが合う
  assert.equal(run("b"), 1);
  assert.equal(run("b-long"), 1);
  writeFileSync(list, `${h}  a-long\n`);
  assert.equal(run("a"), 1);
  // sha を計算できない・壊れた出力は、記録に同じ名前があっても一致しない
  writeFileSync(list, `${"0".repeat(64)}  a\n  a\nabc  a\n`);
  assert.equal(run("a", "shasum() { return 1; };"), 1);
  assert.equal(run("a", "shasum() { echo 'abc  f'; };"), 1);
  // 記録・パッチが無い
  rmSync(list);
  assert.equal(run("a"), 1);
  writeFileSync(list, `${h}  a\n`);
  rmSync(patch);
  assert.equal(run("a"), 1);
  // 直接の部分一致へ戻さない
  for (const f of ["precheck.sh", "variants.sh"]) assert.doesNotMatch(readFileSync(join(here, f), "utf8"), /grep -q\S* "\$\(sha/, f);
} finally {
  rmSync(dir, { recursive: true, force: true });
}
console.log("patch-record: ok");
