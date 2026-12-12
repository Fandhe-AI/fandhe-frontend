// wasm-thin 構成の起動コード。build.sh が __WASM_GLUE__ を wasm-bindgen 生成物の実ファイル名へ置換し、
// esbuild minify して bench/csr/dist/fandhe-thin/bootstrap.js へ配置する。payload 計測対象（.js）に含める。
//
// thin の契約: WASM の戻り値（HTML 文字列）を連結・加工せず、そのまま innerHTML へ代入する。
// 操作のたびに tbody 全体を置き換える（keyed 差分は持たない。thin の設計そのもの）。
import init, { bench_initial_html, bench_create, bench_update, bench_clear } from "./__WASM_GLUE__";

await init();

const table = document.getElementById("bench-table");
table.innerHTML = bench_initial_html();

// window.__bench の束縛が run_csr.mjs の準備完了の合図を兼ねる。
window.__bench = {
  create: () => {
    table.innerHTML = bench_create();
  },
  update: () => {
    table.innerHTML = bench_update();
  },
  clear: () => {
    table.innerHTML = bench_clear();
  },
};

document.getElementById("create").addEventListener("click", () => window.__bench.create());
document.getElementById("update").addEventListener("click", () => window.__bench.update());
document.getElementById("clear").addEventListener("click", () => window.__bench.clear());
