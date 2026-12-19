# bench/create-revert-check

#4564（`find_slot_at`・`needs_write` の重複除去）と #4565（`prev_buf` の容量見積もり）の効果を、5 構成の plain ランの対で判定する道具（#4574）。判定規則と結果は `docs/reports/perf-baseline-2026-12-create-revert-check.md`（§61）が正。製品コードは変えない。

| ファイル | 役割 |
|---|---|
| `revert-4564.patch`・`revert-4565.patch` | `crates/wasm-client/src` だけの逆差分（固定 BASE に当たる） |
| `spike.sh` | `check`（当たりと印の確認）、`build`（5 構成をビルド）、`counters`（構成ごとの確保・DOM 呼び出しの件数） |
| `session.sh` | 静かさの確認・ビルド・セッション（5 構成 × 5 ラウンド、回転）・無効判定・判定まで。他の利用者のプロセスは止めない |
| `validate-run.mjs` | 無効ランの判定（版数の印・`rows_ok`・`escape_ok`・反復数 300） |
| `judge.mjs` | 判定規則の純関数実装。`node judge.mjs --main f --main-aa f --no4564 f --no4565 f --none f` |
| `sizes.mjs` | `spike.sh build` の成果物から、構成ごとの raw / gzip / Brotli の表を出す（§61.4 のサイズ表） |

## 手順

```bash
(cd bench/csr && npm ci --ignore-scripts)
bash bench/create-revert-check/spike.sh check
bash bench/create-revert-check/session.sh <出力ディレクトリ>   # 共有計測機。環境: BENCH_CHROMIUM、pin の wasm-bindgen / wasm-opt
bash bench/create-revert-check/spike.sh counters               # 計測と重ねない
node bench/create-revert-check/sizes.mjs bench/.tmp/create-revert-check   # session.sh または spike.sh build の後
```

自己テスト: `for t in bench/create-revert-check/*.test.mjs; do node "$t"; done`。
