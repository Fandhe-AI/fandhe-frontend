# bench/csr-rejudge

削減後の main で、CSR の create・update・clear と payload を同一ビルドで測り、#4181 の受入基準を再判定する計測ドライバーと集計。
製品コード（`crates/*`）・`templates/` は変えない。

| 回 | 判定規則と結果 | payload の基準（`--payload-baseline`） | 当時のコミット |
|----|----------------|----------------------------------------|----------------|
| Phase 18 の後（#4560） | `docs/reports/perf-baseline-2026-12-phase18-rejudge.md`（§59） | `s52`（§52 の 35,925 B） | `2af6fbc41`（組 F の layout 行の表示の修正は §59.1 別記 1 のとおり後から入れた） |
| Phase 19 の後（#4577） | `docs/reports/perf-baseline-2026-12-phase19-rejudge.md`（§66。規則のみ、計測は未実施） | `s59`（§59.5 の 36,240 B） | 計測コミット（§66.2 に記す） |

合否の規則は同じで、違いは payload の基準・含まれる PR・期待する版・比較相手の範囲（`SCOPE=leaders` は fandhe・vanilla・lit と payload だけ）・組 S の lit の clear の反復数（100 → 5。`run_csr.mjs --clear-reps`）だけである（差分は §66.1 末尾の表）。版は計測コミットの `Cargo.toml` から読み、固定値を持たない。新しい回で基準を足すときは `aggregate.mjs` の `BASELINES` に追記し、既存の値は変えない（§59 の出力を再現できなくなるため）。

## 構成

| ファイル | 役割 |
|---|---|
| `session.sh` | 共有計測機で静かさの確認・1 回のビルド・組 F（全 7 種 × 5 ラン + payload + fandhe-thin）・組 S（7 種 × 5 ラウンド × 3 セッション）・無効ランの判定・集計までを回す。他の利用者のプロセスは止めない（kill・pkill・killall を使わない）。静かさの判定は `bench/quiet/` |
| `order.mjs` | 組 S の試行・ラウンドごとの FW の順序表。`session.sh` と `aggregate.mjs` が同じ表を使う |
| `validate-run.mjs` | 1 ランの JSONL が無効ランの条件（`rows_ok`・`escape_ok`・各系列の `iters`・fandhe の版・`api`・`wasm_opt`）に当たらないかを確かめる。lit の clear は条件に使わない |
| `aggregate.mjs` | 組 S の (A)(B)(C)・op と layout の切り分け・参考の対・順序の感度を create・update・clear に当て、組 F の代表値と payload の判定も出す markdown。total = op + layout の加法性が崩れていれば失敗する。`--payload-baseline <s52\|s59>` で payload の非退行の基準を選ぶ（既定 `s52`。未知の名前は失敗） |
| `aggregate.test.mjs`・`validate-run.test.mjs` | 上の純関数の単体テスト（合成データ） |

匿名化は `bench/update-jitter/sanitize.mjs`、統計の共通部品は `bench/stage-timing/aggregate.mjs`・`bench/clear-stage-timing/aggregate.mjs` を使う。

## 手順

```bash
node bench/csr-rejudge/aggregate.test.mjs && node bench/csr-rejudge/validate-run.test.mjs
export BENCH_CHROMIUM=<chrome の実行ファイル>   # PATH に pin の wasm-bindgen 0.2.127 / wasm-opt 116 / node
SCOPE=leaders PAYLOAD_BASELINE=s59 MEASURE_COMMIT=<計測コミット> bash bench/csr-rejudge/session.sh <出力ディレクトリ>   # agg/aggregate.md に集計が出る（§66 は s59 と leaders。PAYLOAD_BASELINE は必須で、未指定・未知は 2 で終える）
node bench/update-jitter/sanitize.mjs <出力ディレクトリ>/agg <assets のディレクトリ>   # 公開用に notes の絶対パスを除く
```

- ビルドは `bench/csr` で `npm ci --ignore-scripts`（REQ-12）→ `fandhe/build.sh` → `node bench/csr/build.mjs` → `leptos/build.sh` → `fandhe-thin/build.sh`
- 終了コード: 0 = 完了、2 = `PAYLOAD_BASELINE` が未指定・未知か `SCOPE` が未知、3 = 静かさの待ちの上限、4 = ビルド失敗、5 = 回収・集計失敗、6 = 有効なセッションが必要数に届かない（判定なし）。再開は同じ出力ディレクトリを渡す（ビルドを使い回す）。状態の引き継ぎ用の環境変数は `session.sh` の冒頭を参照
- 順序だけを確かめるには `node bench/csr-rejudge/order.mjs <試行 1〜> <ラウンド 1〜5>`（計測はしない）。§59 の再現は `node bench/csr-rejudge/aggregate.mjs docs/reports/assets/phase18-rejudge-4560`（`aggregate.md` とバイト一致）
- 試験用の短縮（`F_RUNS`・`ROUNDS_N`・`SESSIONS_WANTED`・`GAP_S`・`GATE_PASSES`・`GATE_SLEEP_S`・`SETTLE_S`・`QUIET_ARGS`）の既定値が規則の値である。短縮した出力は報告に使わない
- 匿名化の照合: 写した後は、出力ディレクトリに絶対パス（`/Users/`・`/home/`・`/private/`）が残っていないことを `grep -rn` で確かめる

## 読み方と限界

- 時計は約 0.1 ms 刻みで、op の系列は 0.1 ms 台である。対の差の平均では丸めが薄まるが、op の差の検出力は低い
- paint・P/E コアの配置は測っていない（PROTOCOL §2.2）。1 回の再計測で分かるのは、前回の判定以後の変化を合わせた量だけである
