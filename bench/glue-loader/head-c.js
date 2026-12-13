import {
  __wbg_get_imports,
  __wbg_finalize_init,
  bench_create,
  bench_update,
  bench_clear,
} from "./__WASM_GLUE__";

const { instance, module } = await WebAssembly.instantiateStreaming(
  fetch(new URL("fandhe_bench_bg.wasm", import.meta.url)),
  __wbg_get_imports(),
);
__wbg_finalize_init(instance, module);
