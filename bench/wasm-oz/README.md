# bench/wasm-oz

fandhe CSR ベンチ wasm の wasm-opt レベル（現行 `-Os` と `-Oz`）を比べる計測専用スパイク（#4356）。製品コード・`templates/`・rustc 側の opt-level は変えない。

- `spike.sh build`: 固定 BASE を一時ディレクトリへ展開し、`os`（無改変）と `oz`（`oz.patch`）を同一パスでビルドする。2 構成の wasm の sha256 が異なり glue・bootstrap が一致することを確かめる（不一致は停止）
- `spike.sh use <os|oz>`: `bench/csr/dist/fandhe` を指定構成へ差し替える。計測後は `bash bench/csr/fandhe/build.sh` で通常版へ戻す
- `oz.patch`: `bench/csr/fandhe/build.sh` の `wasm-opt -Os` を `-Oz` にする 1 行パッチ
- 拒否する環境変数: `BENCH_SKIP_WASM_OPT=1`、`BENCH_ALLOC_COUNTER`（0 以外）

## 再現手順

```sh
(cd bench/csr && npm ci --ignore-scripts)
export SPIKE_TMPDIR=<専用ディレクトリ>
bash bench/wasm-oz/spike.sh build
bash bench/wasm-oz/spike.sh use <os|oz>
node bench/csr/run_csr.mjs --framework fandhe
node bench/payload/measure.mjs --framework fandhe
```

前提は `wasm-opt` が `bench/wasm-opt-pin.sh` の版であること。判定ルールと結果は `docs/reports/perf-baseline-2026-12-hashbrown-wasm-oz.md` §31 を正とする。
