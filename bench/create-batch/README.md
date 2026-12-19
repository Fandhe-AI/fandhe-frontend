# bench/create-batch

create の行の生成を 1 回の境界呼び出しにまとめる案を、3 つの時点で測る道具。

- 旧スパイク（#4347、§21・§28）: `spike.sh`・`create-batch.patch`。対象は今の main に無い `keyed_dom.rs`。再現のために残す
- #4575（§63）: `rows-*` を `ROWS_SET=batch`（既定）で使う。判定規則と結果は `docs/reports/perf-baseline-2026-12-create-rows-batch.md` が正
- #4582（§65）: 同じ `rows-*` を `ROWS_SET=split` で使う。判定規則は `docs/reports/perf-baseline-2026-12-create-rows-split.md` が正

どちらも製品コードは変えない。`ROWS_SET` は固定 BASE・構成・出力先をまとめて切り替える。

| ファイル | 役割 |
|---|---|
| `rows.patch` | `crates/wasm-client/src`・`crates/wasm-full/src` だけの差分（版・lock は含めない）。固定 BASE に当たる |
| `rows-split.patch` | 既存行の書き込みを変えず、連続する新規行だけを一括にする差分（`crates/core`・`crates/wasm-client`・`crates/wasm-full`） |
| `rows-inert.patch` | `rows-split.patch` に重ね、一括のコードを残したまま実行しない対照にする |
| `rows-spike.sh` | `check`（当たりと印の確認）、`build`（構成をビルド。パッチを当てた構成だけ `snippets/` が出て、glue と同じ esbuild で minify）、`counters`、`test`（パッチ後の `cargo test` と wasm32 の clippy）、`safety`（確認用アプリのビルド） |
| `rows-session.sh` | 静かさの確認・ビルド・セッション（構成 × 5 ラウンド、回転）・無効判定・判定まで。計測したビルドの関数名つきの wasm を `<出力>/raw-wasm/` へ残す |
| `rows-precheck.sh` | ビルド直後の決定的な確認（DOM の形の一致・短いランの `rows_ok`・`escape_ok`。split では `rows-safety.mjs` も） |
| `rows-safety.mjs`・`safety/` | 非 ASCII・XSS ペイロード・型違いを実際の Chrome で確かめる。`safety/lib.rs` が確認用アプリ、`safety/cases.mjs` が手順 |
| `rows-wasm-diff.mjs` | 2 構成の wasm を関数ごとに比べる（wabt の `wasm-objdump` が要る） |
| `rows-split-judge.mjs` | `rows-judge.mjs` の規則を split に読み替え、inert・A/A・create の layout の参考表を足す |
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

split は各コマンドの前に `export ROWS_SET=split` を置き、`rows-sizes.mjs` には `bench/.tmp/create-rows-split --configs main,split,inert` を渡す。

自己テスト: `for t in bench/create-batch/rows-*.test.mjs; do node "$t"; done`。
