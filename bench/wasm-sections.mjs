#!/usr/bin/env node
// wasm の custom section（id 0）名を列挙し、禁止 section の有無を検査する。
// 使い方: node bench/wasm-sections.mjs [--forbid name,producers] <file.wasm>...
// exit 0: 検査通過 / 1: 禁止 section あり / 2: 検査不能（不正な wasm・引数）。
// 不正入力は黙って通さず例外にする（ゲートの素通りを防ぐ fail-closed）。
import { readFileSync, realpathSync } from "node:fs";
import { fileURLToPath } from "node:url";

function readUleb(buf, pos) {
  let result = 0;
  let shift = 0;
  for (let i = 0; i < 5; i++) {
    if (pos + i >= buf.length) throw new Error("truncated LEB128");
    const b = buf[pos + i];
    result += (b & 0x7f) * 2 ** shift;
    if ((b & 0x80) === 0) return [result, pos + i + 1];
    shift += 7;
  }
  throw new Error("LEB128 longer than 5 bytes");
}

/** custom section 名を出現順で返す。不正な wasm は Error。 */
export function customSections(buf) {
  if (buf.length < 8 || buf[0] !== 0 || buf[1] !== 0x61 || buf[2] !== 0x73 || buf[3] !== 0x6d) {
    throw new Error("not a wasm binary (bad magic)");
  }
  if (buf[4] !== 1 || buf[5] !== 0 || buf[6] !== 0 || buf[7] !== 0) {
    throw new Error("unsupported wasm version");
  }
  const names = [];
  const decoder = new TextDecoder("utf-8", { fatal: true });
  let pos = 8;
  while (pos < buf.length) {
    const id = buf[pos];
    const [size, bodyStart] = readUleb(buf, pos + 1);
    const end = bodyStart + size;
    if (end > buf.length) throw new Error("section size exceeds file length");
    if (id === 0) {
      const [nameLen, nameStart] = readUleb(buf, bodyStart);
      if (nameStart + nameLen > end) throw new Error("custom section name exceeds section");
      names.push(decoder.decode(buf.subarray(nameStart, nameStart + nameLen)));
    }
    pos = end;
  }
  return names;
}

function main(argv) {
  const forbid = [];
  const files = [];
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--forbid") {
      const v = argv[++i];
      if (v === undefined || v.endsWith(".wasm")) throw new Error("--forbid needs a section list");
      const names = v.split(",").filter(Boolean);
      if (names.length === 0) throw new Error("--forbid list is empty");
      forbid.push(...names);
    } else {
      files.push(argv[i]);
    }
  }
  if (files.length === 0) throw new Error("no input files");
  let violated = false;
  for (const f of files) {
    const names = customSections(readFileSync(f));
    console.log(`${f}: ${names.length === 0 ? "(none)" : names.join(",")}`);
    const hit = names.filter((n) => forbid.includes(n));
    if (hit.length > 0) {
      console.error(`error: ${f} has forbidden custom section(s): ${hit.join(",")}`);
      violated = true;
    }
  }
  return violated ? 1 : 0;
}

// シンボリックリンク経由の起動でも CLI を動かす（import.meta.url は実パス、argv[1] は論理パスのため双方を解決して比較する）。
function isMain() {
  if (!process.argv[1]) return false;
  try {
    return realpathSync(fileURLToPath(import.meta.url)) === realpathSync(process.argv[1]);
  } catch {
    return false;
  }
}

if (isMain()) {
  try {
    process.exit(main(process.argv.slice(2)));
  } catch (e) {
    console.error(`error: cannot inspect wasm: ${e.message}`);
    process.exit(2);
  }
}
