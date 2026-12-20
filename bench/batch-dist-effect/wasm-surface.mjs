#!/usr/bin/env node
// 配布する wasm の公開面を数える（LTO で入口が消えていないことの確認、#4593）。
//
//   node bench/batch-dist-effect/wasm-surface.mjs [--check] <wasm>
//
// 出力は 1 行の JSON。`--check` は必要な公開名・import が欠ければ理由を stderr へ出して終了コード 1。
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

/** 計測アプリが公開する関数。どれが欠けても、ページ（index.html・hydrated.html）か計測の操作が動かない。 */
export const REQUIRED_EXPORTS = ["bench_mount", "bench_hydrate", "bench_create", "bench_update", "bench_clear", "bench_reset", "side_hydrate"];
/** イベントの配線（ルート委譲）と一括生成の JS が wasm から参照されていること。 */
export const REQUIRED_IMPORTS = [/addEventListener/, /fw_build_rows/];

export function surface(bytes) {
  const mod = new WebAssembly.Module(bytes);
  const exports = WebAssembly.Module.exports(mod).map((e) => e.name);
  const imports = WebAssembly.Module.imports(mod).map((i) => i.name);
  return {
    exports: exports.length,
    imports: imports.length,
    bench_exports: exports.filter((n) => /^(bench|side)_/.test(n)).sort(),
    add_event_listener: imports.filter((n) => /addEventListener/.test(n)).length,
    fw_build_rows: imports.filter((n) => /fw_build_rows/.test(n)).length,
    // 参考: wasm-full の参照用エントリ（wasm-bindgen-exports）。
    reference_exports: exports.filter((n) => /^(mount|hydrate|start_router|wire_hydrate)$/.test(n)).sort(),
  };
}

/** 欠けているものの理由（無ければ空）。 */
export function missing(s) {
  const out = REQUIRED_EXPORTS.filter((n) => !s.bench_exports.includes(n)).map((n) => `export ${n}`);
  if (s.add_event_listener < 1) out.push("import addEventListener");
  if (s.fw_build_rows !== 1) out.push(`import fw_build_rows (got ${s.fw_build_rows})`);
  return out;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  const check = args[0] === "--check";
  const file = check ? args[1] : args[0];
  if (!file) {
    console.error("usage: wasm-surface.mjs [--check] <wasm>");
    process.exitCode = 2;
  } else {
    const s = surface(readFileSync(file));
    console.log(JSON.stringify(s));
    const m = missing(s);
    if (check && m.length > 0) {
      console.error(`[wasm-surface] missing: ${m.join(", ")}`);
      process.exitCode = 1;
    }
  }
}
