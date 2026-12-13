// DOM 所有権モデルのスパイク（bench/owned-dom/README.md）の起動コード。build.sh が __WASM_GLUE__ を
// wasm-bindgen 生成物の実ファイル名へ置換し、esbuild で minify して配置する。
// payload 計測（bench/payload/measure.mjs）へ起動コードを含めるため index.html には置かない。
import init, {
  bench_create,
  bench_update,
  bench_clear,
  bench_swap,
  bench_remove,
  bench_select,
} from "./__WASM_GLUE__";

await init();

// ハーネスは window.__bench の関数が揃うまで待つため、wasm 初期化後の束縛が準備完了の合図を兼ねる。
// ボタンは手動確認用で、計測経路とは独立（同じ関数を呼ぶだけ）。
window.__bench = {
  create: () => bench_create(),
  update: () => bench_update(),
  clear: () => bench_clear(),
  swap: () => bench_swap(),
  remove: () => bench_remove(),
  select: () => bench_select(),
};

for (const op of ["create", "update", "clear", "swap", "remove", "select"]) {
  document.getElementById(op).addEventListener("click", () => window.__bench[op]());
}
