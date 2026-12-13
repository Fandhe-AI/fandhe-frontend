#!/usr/bin/env node
// wasm-sections.mjs の自己テスト（`node bench/wasm-sections.test.mjs`、全件通過で exit 0）。
import assert from "node:assert/strict";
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
console.log("wasm-sections tests passed");
