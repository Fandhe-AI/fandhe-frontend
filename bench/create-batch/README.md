# bench/create-batch

create の行の生成を 1 回の境界呼び出しにまとめる案を、2 つの時点で測る道具。

- 旧スパイク（#4347、§21・§28）: `spike.sh`・`create-batch.patch`。対象は今の main に無い `keyed_dom.rs`。再現のために残す
- 今回（#4575、§63）: `rows-*`。判定規則と結果は `docs/reports/perf-baseline-2026-12-create-rows-batch.md` が正。製品コードは変えない

| ファイル | 役割 |
|---|---|
| `rows.patch` | `crates/wasm-client/src`・`crates/wasm-full/src` だけの差分（版・lock は含めない）。固定 BASE に当たる |
| `rows-spike.sh` | `check`（当たりと印の確認）、`build`（3 構成をビルド。batch だけ `snippets/` が出て、glue と同じ esbuild で minify）、`counters` |
| `rows-session.sh` | 静かさの確認・ビルド・セッション（3 構成 × 5 ラウンド、回転）・無効判定・判定まで |
| `rows-precheck.sh` | ビルド直後の決定的な確認（DOM の形の一致・短いランの `rows_ok`・`escape_ok`） |
| `rows-validate-run.mjs` | 無効ランの判定 |
| `rows-judge.mjs` | 判定規則の純関数実装 |
| `rows-sizes.mjs` | `.js`・`.wasm` を再帰で数える（`snippets/` を含む） |

## 手順

```bash
(cd bench/csr && npm ci --ignore-scripts)
bash bench/create-batch/rows-spike.sh check
bash bench/create-batch/rows-session.sh <出力ディレクトリ>   # 共有計測機。環境: BENCH_CHROMIUM、pin の wasm-bindgen / wasm-opt
node bench/create-batch/rows-sizes.mjs bench/.tmp/create-rows
```

自己テスト: `for t in bench/create-batch/rows-*.test.mjs; do node "$t"; done`。
