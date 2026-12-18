#!/usr/bin/env node
// 生データを assets へ写すとき、ランの notes から chromium の絶対パスを除く（#4553）。
//
//   node bench/update-jitter/sanitize.mjs <入力ディレクトリ> <出力ディレクトリ>
//
// *.jsonl だけを対象にし、notes 以外のフィールドが変わっていないことを書き出し前に確かめる（変わっていれば失敗）。
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";

/** "chromium <path> version <v>" の path を <redacted> にする。形が違えばそのまま返さず失敗させる。 */
export function sanitizeNotes(notes) {
  const m = /^chromium (.+) version (\S.*)$/.exec(String(notes));
  if (!m) throw new Error(`unexpected notes format: ${String(notes).slice(0, 40)}`);
  return `chromium <redacted> version ${m[2]}`;
}

export function sanitizeRun(run) {
  const out = { ...run, notes: sanitizeNotes(run.notes) };
  const { notes: _a, ...restIn } = run;
  const { notes: _b, ...restOut } = out;
  assert.deepEqual(restOut, restIn);
  return out;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    const [src, dst] = process.argv.slice(2);
    mkdirSync(dst, { recursive: true });
    for (const f of readdirSync(src).filter((x) => x.endsWith(".jsonl")).sort()) {
      const lines = readFileSync(join(src, f), "utf8").split("\n").filter((l) => l.trim() !== "");
      writeFileSync(join(dst, f), lines.map((l) => `${JSON.stringify(sanitizeRun(JSON.parse(l)))}\n`).join(""));
    }
  } catch (e) {
    console.error(`[update-jitter-sanitize] ${e.message}`);
    process.exitCode = 1;
  }
}
