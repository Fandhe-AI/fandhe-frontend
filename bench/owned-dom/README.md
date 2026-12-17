# bench/owned-dom

Phase 10（#4365）の判定材料となる、DOM 所有権モデルの手書きスパイク（#4367）。マクロが将来出力するはずのコードを手で書き、現行の `bench/csr/fandhe` と同じ JFB 互換ワークロード（keyed 1,000 行）で動かす。計測・採否は #4368 が行い、本ディレクトリは「計測できる状態」までを担う。

製品コード（`crates/*`）は変えない。独立 workspace・`publish = false`・`--locked` で、依存は wasm-bindgen・web-sys（js-sys は推移依存）のみ。版は `bench/csr/fandhe/Cargo.lock` と揃える。

## 構成

- 行の雛形はコンパイル時定数の HTML（`src/template.rs` の `ROW_TEMPLATE`）。`<template>` へ 1 回だけパースし、行は `cloneNode(true)` で複製する。
- 束縛点（テキストノード・class 属性）は雛形上のパスで、複製ごとに 1 回だけ解決する。
- 実行時に Node 木は作らない。wasm 側が持つのはキー・DOM ハンドル・前回書いた値の表だけ。
- 更新は束縛点ごとに前回値と比べ、変わった所だけ `nodeValue` / `setAttribute` で書く。DOM を読み戻さず、MutationObserver も使わない。
- keyed 差分（`src/diff.rs`）は前回キー列だけで行う。全消去・一括作成・先頭追加・末尾追加・同順・swap・remove は高速経路、それ以外は LIS で移動する。
- 既定エスケープ: `innerHTML` に入れるのは定数 `ROW_TEMPLATE` だけ。動的な値は Text ノードの `nodeValue` でのみ書く。

## 操作の定義

6 操作とも引数なしで、ID は 0 始まり。

| 操作 | 定義 | 対象外のとき |
|---|---|---|
| create | id 0..999 の 1,000 行（label は `bench/csr/fandhe` と同一規則）。選択を解除する | - |
| update | `id % 10 == 0` の 100 行の label 末尾へ ` !!!` を足す | - |
| clear | 全行を消す。選択を解除する | - |
| swap | index 1 と index 998 を入れ替える | 999 行未満なら何もしない |
| remove | index 1 の行を消す | 2 行未満なら何もしない |
| select | index 1 の行だけ `class="danger"` にする（前回選択は外す） | 2 行未満なら何もしない |

## 前提ツール

- rustup ターゲット `wasm32-unknown-unknown`
- wasm-bindgen-cli（`Cargo.lock` の wasm-bindgen と同一版）
- wasm-opt（`bench/wasm-opt-pin.sh` の pin。未導入・版不一致は停止。`BENCH_SKIP_WASM_OPT=1` の明示オプトアウトのみ未最適化で継続し、`meta.json` へ `skipped` を記録する）
- esbuild: `(cd bench/csr && npm ci --ignore-scripts)`
- `RUSTFLAGS`・`CARGO_ENCODED_RUSTFLAGS` は未設定にする（設定されていると停止する）。最終 wasm にビルド機の絶対パスが残った場合も停止する（`bench/wasm-path-remap.sh`）
- 検証: Chrome / Chromium（macOS は `BENCH_CHROMIUM` で実行ファイルを指定）

## 手順

```bash
# native 単体テスト（diff・label・template）と lint
cargo test --locked --manifest-path bench/owned-dom/Cargo.toml
cargo clippy --locked --manifest-path bench/owned-dom/Cargo.toml --all-targets -- -D warnings

# wasm ビルド → bench/csr/dist/owned-dom/
bash bench/owned-dom/build.sh

# 6 操作の検証（rows_ok / escape_ok）と swap・remove・select の計測
node bench/csr/run_csr.mjs --framework owned-dom --extra-ops

# payload
node bench/payload/measure.mjs --framework owned-dom
```

`--extra-ops` なしでも、`window.__bench` が swap・remove・select を持つため追加検証は走る。既定実行（`--framework` 未指定）・payload の既定全種には入らない（`bench/PROTOCOL.md` §2.3）。
