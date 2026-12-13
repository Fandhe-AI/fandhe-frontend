import init, { bench_create, bench_update, bench_clear } from "./__WASM_GLUE__";

await init({ module_or_path: new URL("fandhe_bench_bg.wasm", import.meta.url) });
