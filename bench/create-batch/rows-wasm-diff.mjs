#!/usr/bin/env node
// 2 つの構成の wasm を関数ごとに比べ、違う関数と、その命令数・呼び出し先の差を出す（#4582）。時間は測らない。
//
//   node bench/create-batch/rows-wasm-diff.mjs <a.wasm> <b.wasm> [関数名の部分文字列...]
//
// - 入力: rows-spike.sh が残す関数名つきの wasm（<出力>-raw/<構成>.wasm）。配布物と同じ wasm-bindgen と wasm-opt -Os を名前を残して当ててから比べる
// - 前提: pin の wasm-bindgen / wasm-opt と、wabt の wasm-objdump が PATH にある
// - 関数名を渡すと、その関数の行だけを出す
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

/** クレートの hash・関数番号・データの番地（1 MiB 以上の定数）と、パッチで増えた型引数を落として比べられる形にする。 */
export function normalize(ins) {
  return ins
    .replace(/\[[0-9a-f]{8,16}\]/g, "")
    .replace(/_[0-9a-f]{16}\b/g, "")
    .replace(/, [\w:]+::template_list::(Batched<.*?\{closure#\d+\}>|OneByOne)/g, "")
    .replace(/^(call|return_call) \d+ /, "$1 ")
    .replace(/^(i32\.const|i32\.load \d|i32\.store \d) (\d{7,})$/, "$1 ADDR");
}

/** `wasm-objdump -d` の出力を 関数名 → 命令列 にする。同名は #2、#3… を付ける。 */
export function parseDisassembly(text) {
  const fns = new Map();
  let cur = null;
  for (const line of text.split("\n")) {
    const m = /^[0-9a-f]+ func\[\d+\] <(.*)>:/.exec(line);
    if (m) {
      const base = normalize(m[1]);
      let name = base;
      for (let n = 2; fns.has(name); n += 1) name = `${base}#${n}`;
      cur = [];
      fns.set(name, cur);
    } else if (cur && line.includes("|")) {
      const ins = line.slice(line.indexOf("|") + 1).trim();
      if (ins) cur.push(normalize(ins));
    }
  }
  return fns;
}

const tally = (list) => list.reduce((m, x) => m.set(x, (m.get(x) ?? 0) + 1), new Map());

/** 呼び出し先ごとの回数の差（b − a）。同じなら空。 */
export function callDiff(a, b) {
  const calls = (f) => tally(f.filter((i) => /^(return_)?call/.test(i)));
  const [x, y] = [calls(a), calls(b)];
  return [...new Set([...x.keys(), ...y.keys()])].map((k) => [k, (y.get(k) ?? 0) - (x.get(k) ?? 0)]).filter(([, d]) => d !== 0);
}

export function compare(a, b) {
  const shared = [...a.keys()].filter((k) => b.has(k));
  const differ = shared.filter((k) => a.get(k).join("\n") !== b.get(k).join("\n"));
  return {
    same: shared.length - differ.length,
    differ: differ.map((name) => ({ name, a: a.get(name).length, b: b.get(name).length, calls: callDiff(a.get(name), b.get(name)) })),
    onlyA: [...a.keys()].filter((k) => !b.has(k)),
    onlyB: [...b.keys()].filter((k) => !a.has(k)),
  };
}

function disassemble(wasm, dir, tag) {
  const run = (cmd, args) => execFileSync(cmd, args, { encoding: "utf8", maxBuffer: 1 << 28 });
  const out = join(dir, tag);
  run("wasm-bindgen", ["--target", "web", "--no-typescript", "--out-dir", out, "--out-name", "f", wasm]);
  run("wasm-opt", ["-Os", "-g", join(out, "f_bg.wasm"), "-o", join(out, "opt.wasm")]);
  return parseDisassembly(run("wasm-objdump", ["-d", join(out, "opt.wasm")]));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [fileA, fileB, ...filter] = process.argv.slice(2);
  if (!fileB) {
    console.error("usage: rows-wasm-diff.mjs <a.wasm> <b.wasm> [function substring...]");
    process.exit(2);
  }
  const dir = mkdtempSync(join(tmpdir(), "rows-wasm-"));
  try {
    const a = disassemble(fileA, dir, "a");
    const b = disassemble(fileB, dir, "b");
    const r = compare(a, b);
    const hit = (n) => filter.length === 0 || filter.some((f) => n.includes(f));
    console.log(`same=${r.same} differ=${r.differ.length} only_a=${r.onlyA.length} only_b=${r.onlyB.length}`);
    for (const d of r.differ.filter((x) => hit(x.name))) {
      const calls = d.calls.map(([k, n]) => `${n > 0 ? "+" : ""}${n} ${k.slice(0, 120)}`).join(" / ");
      console.log(`differ ${d.a} -> ${d.b} ${d.name}\n  calls: ${calls || "same"}`);
    }
    for (const n of r.onlyA.filter(hit)) console.log(`only_a ${a.get(n).length} ${n}`);
    for (const n of r.onlyB.filter(hit)) console.log(`only_b ${b.get(n).length} ${n}`);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
