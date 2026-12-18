# 性能の再ベースライン（2026-12）: 削減後の main の create・clear 再判定の残る差・限界・再現手順（§52.7〜§52.9）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) の索引にある §52 の後半を、原文のまま収めている。節番号は元の通し番号のままで、導入〜§52.6 は [`perf-baseline-2026-12-create-clear-rejudge.md`](perf-baseline-2026-12-create-clear-rejudge.md) にある。

### 52.7 残る差

- create（0.9 ms）: 差の大半は `create_op`（0.7 ms、fandhe 1.3 対 vanilla 0.6）で、`create_layout` は 0.2 ms である。layout は DOM の量で決まり、fandhe 側で縮める余地は小さい（推定）。`create_op` の内訳は [`perf-baseline-2026-12-create-op-breakdown.md`](perf-baseline-2026-12-create-op-breakdown.md)（§50・§51）にあり、安全機構（既定エスケープ・`BoundValue`・属性 sink の検証）の内側の確保・複製・束縛解決が残る。本節では新しい内訳を測っていない。後続案は、§51 の残りの段の削減と、`create_op` を vanilla に近づけるための DOM 書き込み回数の削減だが、実測が無く、効果は未検証である。起票はしない（ユーザーの承認待ち）
- clear（+0.06 ms）: 差は op に乗っている。[`perf-baseline-2026-12-clear-op-breakdown.md`](perf-baseline-2026-12-clear-op-breakdown.md) の §48・§49 と #4544 の節で解放の段を削った後も、15 対すべてで遅い。残る差は、キー列・前回値の解放と DOM の取り外しの回数の差と見ている（推定。段別の実測は本節で行っていない。未検証）
- update（0.1 ms）: 規則の上は不合格である。`update_op` は lit と同じ 0.1 ms で、差は `update_layout`（1.6 対 1.5、§52.3）に乗っている。範囲は重なっている。#4542 の寄与は未測定である
- payload の増加（+1,572 B）は合否に影響しない。寄与の分離は未測定である

### 52.8 限界

- 組 F は 1 セッション・1 組、反復 25 である。create・update の判定は組 F だけで、組 S のような複数セッションの検定は create の対（参考）にだけ当てた。update の複数セッションでの判定は行っていない
- clear の組 S は、同じ日の 1 回のビルド・3 セッション（25 分間隔）で、別日・再ビルドを含まない。lit を入れていない（組 F で異常値）ため、6 種の比較である
- 共有機（他の利用者・自分の別作業のプロセスがある）での測定で、ラン直前の確認で 4 回待った（§52.2）。計測中の ssh 接続は状態ファイルの読み取りだけにしたが、時刻は控えておらず、ラン内への影響は未検証である
- 静かさの基準は名前（cargo・rustc・node・chrome 系）と所有者で判定するため、名前が一覧に無い高負荷プロセスを検出できない。セッション 1 の開始前の確認とラウンド 1〜3・r4 の react・vue の直前では、計測ドライバーの子孫でないテスト実行ファイル（`fandhe_ai_backend_metal-…`）が上位に現れ、CPU は最大 100.0% だったが、名前基準の外のため数えられず、基準に掛からずにそのまま測られた（r2 の fandhe の 1 回目の確認の `same=1` は別のプロセスによる。§52.2）。基準を名前によらない CPU のしきい値にする案があるが、本節では扱わず、起票もしない（ユーザーの承認待ち）
- paint は計測境界の外である（PROTOCOL §2.2）。体感の描画完了時間とは違う
- 規則のコミット（`74456078e`・`6d14b6b1e`）は、ローカルで計測前にコミットした。時刻はローカルの時計の値で、結果のコミットとあわせて公開される
- 組 S の順序の回転（k−1 だけ左）は、§45 の 3 種の巡回と違うため、セッションの順序効果は §45 と厳密には比べられない

### 52.9 再現手順・生データ

- 生データは `assets/create-clear-rejudge-4534/` にある。ファイルは次のとおりである
  - `csr-F1-run1〜5.jsonl`（組 F の 7 種 × 5 ラン）、`csr-thin-F1-run1〜5.jsonl`（fandhe-thin、参考）、`payload-F1.jsonl`
  - `s<セッション>-r<ラウンド>-<fw>.jsonl`（組 S、90 ラン）
  - `meta.txt`、`env-and-sha.txt`、`quiet.log`、`quiet-gate.log`、`run-events.log`、`run-status.log`、`aggregate.txt`、`README.txt`
- 手順は PROTOCOL §3・§7 のとおりで、`bench/csr` で `npm ci --ignore-scripts`、`bash bench/csr/fandhe/build.sh`・`node bench/csr/build.mjs`・`bash bench/csr/leptos/build.sh`・`bash bench/csr/fandhe-thin/build.sh` の後に、組 F は `node bench/csr/run_csr.mjs` と `node bench/payload/measure.mjs`、組 S は `node bench/csr/run_csr.mjs --framework <fw> --reps 100` を §52.1 の順序で回す
- 計測ドライバー（静かさの確認・順序・セッションの間隔・sha256 の照合・書き出し）と集計スクリプトはリポジトリに入れていない（§44.9・§45.8 と同じ）。`aggregate.txt` は各ランの JSON から §52.1 の式で求めた値である
