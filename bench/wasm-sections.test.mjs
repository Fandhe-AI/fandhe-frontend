#!/usr/bin/env node
// wasm-sections.mjs の自己テスト（`node bench/wasm-sections.test.mjs`、全件通過で exit 0）。
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { customSections } from "./wasm-sections.mjs";

const HEAD = [0, 0x61, 0x73, 0x6d, 1, 0, 0, 0];
const enc = (s) => [...Buffer.from(s)];
const custom = (name, payload = []) => {
  const body = [name.length, ...enc(name), ...payload];
  return [0, body.length, ...body];
};
const wasm = (...secs) => Uint8Array.from([...HEAD, ...secs.flat()]);

assert.deepEqual(customSections(wasm()), []);
// type section（id 1）を挟んでも custom だけ拾う。
const mixed = wasm([1, 1, 0], custom("name", [1, 2]), custom("producers"), custom("target_features", [0]));
assert.deepEqual(customSections(mixed), ["name", "producers", "target_features"]);
assert.deepEqual(customSections(wasm(custom("target_features"))), ["target_features"]);

assert.throws(() => customSections(Uint8Array.from([1, 2, 3, 4, 1, 0, 0, 0])), /magic/);
assert.throws(() => customSections(Uint8Array.from([0, 0x61, 0x73, 0x6d, 2, 0, 0, 0])), /version/);
assert.throws(() => customSections(wasm([0, 50, 4, ...enc("name")])), /exceeds file/);
assert.throws(() => customSections(wasm([0, 0x80])), /truncated/);
assert.throws(() => customSections(wasm([0, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01])), /LEB128/);
assert.throws(() => customSections(wasm([0, 2, 9, 0x61])), /name exceeds/);
assert.throws(() => customSections(wasm([0, 3, 2, 0xff, 0xfe])), /encoded|invalid/i);

// CLI の終了コード。シンボリックリンク経由でも禁止 section を検出する（fail-open 防止）。
const tmp = mkdtempSync(join(tmpdir(), "wasm-sections-"));
try {
  const here = dirname(fileURLToPath(import.meta.url));
  const link = join(tmp, "link");
  symlinkSync(here, link);
  const bad = join(tmp, "bad.wasm");
  const good = join(tmp, "good.wasm");
  writeFileSync(bad, wasm(custom("name")));
  writeFileSync(good, wasm(custom("target_features")));
  const run = (script, ...args) => spawnSync(process.execPath, [script, ...args], { encoding: "utf8" }).status;
  for (const script of [join(here, "wasm-sections.mjs"), join(link, "wasm-sections.mjs")]) {
    assert.equal(run(script, "--forbid", "name,producers", bad), 1);
    assert.equal(run(script, "--forbid", "name,producers", good), 0);
    assert.equal(run(script, "--forbid", "name", join(tmp, "garbage-missing.wasm")), 2);
    assert.equal(run(script, "--forbid", bad), 2);
    assert.equal(run(script, "--forbid", "", bad), 2);
    assert.equal(run(script, "--forbid", ",", bad), 2);
  }
} finally {
  rmSync(tmp, { recursive: true, force: true });
}
console.log("wasm-sections tests passed");
