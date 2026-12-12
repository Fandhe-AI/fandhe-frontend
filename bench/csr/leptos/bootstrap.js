// payload 計測（bench/PROTOCOL.md §2.3）向け leptos のブート処理。build.sh が
// __WASM_GLUE__ を wasm-bindgen 生成物のファイル名へ置換して esbuild minify し、
// bench/csr/dist/leptos/bootstrap.js として配置する。独立 .js にするのは
// fandhe と同様、起動コードを payload 計測へ含めるため。
import init, { bench_init, bench_create, bench_update, bench_clear } from "./__WASM_GLUE__";

await init();
bench_init();

// 各関数は DOM 反映後に解決する Promise を返す（run_csr は戻り値を await する）。
window.__bench = {
  create: () => bench_create(),
  update: () => bench_update(),
  clear: () => bench_clear(),
};

document.getElementById("create").addEventListener("click", () => window.__bench.create());
document.getElementById("update").addEventListener("click", () => window.__bench.update());
document.getElementById("clear").addEventListener("click", () => window.__bench.clear());
