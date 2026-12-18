# bench/update-jitter

CSR の update の fandhe と lit の 0.1 ms の差が、揺れか実差かを複数セッションの対で検定する計測ドライバーと集計（#4553）。
製品コード（`crates/*`）・`templates/`・`bench/csr` は変えない。結果と判定規則は `docs/reports/perf-baseline-2026-12-update-jitter.md`（§54）。

## 構成

| ファイル | 役割 |
|---|---|
| `session.sh` | 共有計測機で静かさの確認・1 回のビルド・セッション（5 FW × 5 ラウンド）・無効ランの判定・集計までを回す。他の利用者のプロセスは止めない（kill・pkill・killall を使わない）。静かさの判定は `bench/quiet/` |
| `order.mjs` | セッション・ラウンドごとの FW の順序表。`session.sh` と `aggregate.mjs` が同じ表を使う |
| `validate-run.mjs` | 1 ランの JSONL が無効ランの条件（`rows_ok`・`escape_ok`・各系列の `iters`・fandhe の版・`api`・`wasm_opt`）に当たらないかを確かめる |
| `aggregate.mjs` | `s<試行>-r<ラウンド>-<fw>.jsonl` のディレクトリ → (A)(B)(C)・op と layout の切り分け・fandhe − lit・順序の感度の markdown。total = op + layout の加法性が崩れていれば失敗する |
| `sanitize.mjs` | 生データを assets へ写すとき、`notes` の chromium の絶対パスを除く（他のフィールドが変わると失敗） |
| `aggregate.test.mjs` | 上の純関数の単体テスト（合成データ） |

## 手順

```bash
node bench/update-jitter/aggregate.test.mjs
export BENCH_CHROMIUM=<chrome の実行ファイル>   # PATH に pin の wasm-bindgen 0.2.127 / wasm-opt 116 / node
bash bench/update-jitter/session.sh <出力ディレクトリ>   # agg/aggregate.md に集計が出る
node bench/update-jitter/sanitize.mjs <出力ディレクトリ>/agg <assets のディレクトリ>   # 公開用に notes の絶対パスを除く
```

- `session.sh` は fandhe 以外の Rust 勢をビルドしない。`bench/csr` で `npm ci --ignore-scripts`（REQ-12）、`fandhe/build.sh`、`node bench/csr/build.mjs` の順
- 1 ランは `node bench/csr/run_csr.mjs --framework <fw> --reps 100`。判定に使うのは update の系列（`update_ms`・`update_op_ms`・`update_layout_ms`）だけで、create・clear の値は判定にも無効ランの判定にも使わない
- 1 ラウンドは 5 種（fandhe・preact・lit・react・vanilla）を 1 ランずつ。順序は `order.mjs` の表。有効な 3 セッションが採れた時点で止める
- 匿名化の照合: `sanitize.mjs` は書き出し前に `notes` 以外が変わっていないことを確かめる。写した後は、出力ディレクトリに絶対パス（`/Users/`・`/home/`・`/private/`）が残っていないことを `grep -rn` で確かめる
- 手元のスモークは `BENCH_SKIP_WASM_OPT=1` でビルドする。pin の wasm-opt が無いので、数値は報告に使わない（`validate-run.mjs` は `--meta` を渡さなければ版・`wasm_opt` を見ない）

## 読み方と限界

- 時計は約 0.1 ms 刻みで、`update_op` は 0.1 ms 台である。丸めの影響は対の差の平均で薄まるが、op の差の検出力は低い
- 期待される d は約 0.016 ms で、15 対の符号検定の検出力は低い。「揺れ」は差が無いことを意味しない
- paint・P/E コアの配置は測っていない（PROTOCOL §2.2）。vue・svelte は §52 の範囲が重ならないため測らない
