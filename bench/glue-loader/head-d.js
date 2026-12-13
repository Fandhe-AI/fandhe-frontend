import { initSync, bench_create, bench_update, bench_clear } from "./__WASM_GLUE__";

initSync({
  module: await WebAssembly.compileStreaming(fetch(new URL("fandhe_bench_bg.wasm", import.meta.url))),
});
