# 性能の再ベースライン（2026-12）: Phase 19 後の再判定の残る差・限界・再現手順（§66.7〜§66.9）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) の索引にある §66 の後半で、節番号は通し番号のままである。導入〜§66.6（判定規則・計測条件・結果・#4181 の再判定）は [`perf-baseline-2026-12-phase19-rejudge.md`](perf-baseline-2026-12-phase19-rejudge.md) にある。

### 66.7 残る差の所在と未検証の範囲

数値は乙（判定に使う計測。§66.4）である。

- **create（対 vanilla +0.488 ms）**: `create_op` が +0.301 ms（62%）、`create_layout` が +0.187 ms（38%）で、両方に差が残る
  - op の残りの段ごとの内訳は、製品化後の版では測っていない（未検証）
  - layout は §64 が、製品化前の版で layout 57%・GC 44% の 2 分類に帰属した（trace 下の値）。製品化後の版で同じ帰属が成り立つかは未検証である
- **clear（対 vanilla +0.059 ms）**: 差はほぼ `clear_op`（97%）で、`clear_layout` の +0.002 ms は刻み（約 0.1 ms）よりはるかに小さい。§62 は fandhe 側の行ノードの参照が効くと判定したが、機構は未検証である
- **update**: 合格（同率）で、差は `update_layout`（−0.056 ms）にある。`update_op` は +0.013 ms と fandhe が遅い向きで有意だが、`update_layout` が上回る
- **候補（起票していない。ユーザーの判断待ち）**: fandhe で余分な増分マーキングを起こす割り当てを特定する計測（§64.7 の候補）
- **未測定**: 配線とハイドレーションを含む配布用 wasm での #4582 の効果は測っていない（未検証）。本節の乙は、ベンチ用ビルドでの値である

### 66.8 環境と再現手順

- 環境は §66.2 と `env-and-sha.txt`。他の利用者のプロセスは止めていない
- 再現: `bench/csr-rejudge/README.md` の手順。次のコマンドの出力が、それぞれの `aggregate.md` とバイト一致することを確かめた

  ```
  node bench/csr-rejudge/aggregate.mjs docs/reports/assets/phase19-rejudge-4577/after  --payload-baseline s59 --scope leaders
  node bench/csr-rejudge/aggregate.mjs docs/reports/assets/phase19-rejudge-4577/before --payload-baseline s59 --scope leaders
  ```

- 生データ（`docs/reports/assets/phase19-rejudge-4577/`）: `before/`（甲）と `after/`（乙）に各 54 ファイル（組 S の 45 ラン `s<試行>-r<ラウンド>-<fw>.jsonl`、`payload.jsonl`、`leptos-sha.txt`、`env-and-sha.txt`、`meta.txt`、`build-sha.txt`、`quiet.log`、`run-events.log`、`run-status.log`、`aggregate.md`）と、直下の `README.txt`。`notes` の chromium の絶対パスは `bench/update-jitter/sanitize.mjs` で除いた。ホスト名・利用者名・絶対パスを含む値が無いことを `grep` で確かめた

### 66.9 限界

- 計測中、別の機械から約 2 分おきに ssh で状態ファイルとプロセスの有無を読んでおり、ランとも重なった。影響は測っていない（未検証）
- 静かさの判定は CPU 使用率と load による。ラン直前に当たれば待つが、ラン中の負荷は検出できない
- 組 S は 1 日（同一ビルド）の 3 セッションで、日をまたぐ揺れは不明である。甲と乙は日時もビルドも別で、対になっていない
- lit の clear を 5 回に減らしたため、§59 とはラン間の負荷と 3 セッションの時間の幅が違う（§59 は約 1 時間 47 分、本節は約 17〜19 分）
- lit の clear の遅さ（3,064.1 ms）は、計測機の Chrome での値で、他の環境に一般化しない
- `session.sh` が照合するのは fandhe の wasm の sha256 だけで、snippet（`inline0.js`）と glue は sha256 の記録に無い
- 時計の刻みは約 0.1 ms で、0.01 ms 台の差の検出力は低い。paint と P/E コアの配置は測っていない
