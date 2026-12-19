# 性能の再ベースライン（2026-12）: Phase 18 後の再判定の残る差・限界・再現手順（§59.7〜§59.9）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) の索引にある §59 の後半で、節番号は通し番号のままである。導入〜§59.6（判定規則・計測条件・結果・#4181 の再判定）は [`perf-baseline-2026-12-phase18-rejudge.md`](perf-baseline-2026-12-phase18-rejudge.md) にある。

### 59.7 残る差の所在と未検証の範囲

- **create（対 vanilla +0.97 ms）**: `create_op` が +0.73 ms（76%）、`create_layout` が +0.23 ms（24%）で、両方に差がある。op の差の内訳は §53（参考値・n=5。時間の結論は未完）で、layout の差は「外枠・ページ骨格・組み立て方では説明できない可能性が高いが、n=5 のため判定せず、原因は未検証」だった。§56 は行の複製方法（`cloneNode` と `createElement` ほか）を比べ、規則を満たす構成が無く「`cloneNode` のまま替えない」と判定した。本節の再計測は、この結論を変えない。段ごとの時間と layout の原因は、本節でも測っていない（未検証）
- **update**: 差は `update_layout` にあり、fandhe が速い向きである。`update_op` の差は揺れで、検出力が低い。§57（update の Rust のみの部分の内訳）は時間が未測定のため、`update_op` の内訳は未検証である。判定は合格（同率）で、改善の必要は規則上ない
- **clear（対 vanilla +0.06 ms）**: 差は `clear_op` にある（layout は揺れ）。§58（#4544 の後の段ごとの再測定）は解放件数だけを測り、時間は未測定のため、`clear_op` の内訳と `textContent` との差の原因は未検証である。§48・§49 の段の分解（旧 BASE）は、今の main の段の時間を示さない
- 上のうち、時間を測れていない範囲は、create の段ごとの時間（§53 は n=5 の参考値）、update の Rust 側の内訳（§57）、clear の段ごとの時間（§58）である。本節は合否の再判定で、これらを埋める計測は含まない
- **提案（起票はしない。ユーザーの承認待ち）**: (1) §58 の道具（`bench/clear-stage-timing/session.sh`）を Mac mini で回し、clear の段ごとの時間と `textContent` との差の原因を確定する。(2) §57 の道具で update の Rust 側の内訳を測る。(3) create の 0.97 ms は #4181 の 4 項目のうち最も大きい差で、`create_op` の 0.73 ms の段別の時間（§53 の再実行を複数セッションで）が、次の削減の候補を決める

### 59.8 環境と再現手順

- 環境は §59.2 と `env-and-sha.txt`。計測機で使う領域は `~/work/` の下だけで、他の利用者のプロセスは止めていない
- 再現: `bench/csr-rejudge/README.md` の手順。`node bench/csr-rejudge/aggregate.test.mjs && node bench/csr-rejudge/validate-run.test.mjs` が通ること、`node bench/csr-rejudge/aggregate.mjs docs/reports/assets/phase18-rejudge-4560` が `aggregate.md` と一致することで、集計を再現できる
- 生データ（`docs/reports/assets/phase18-rejudge-4560/`）: 組 F の `csr-F1-run1〜5.jsonl`・`csr-thin-F1-run1〜5.jsonl`・`payload-F1.jsonl`・`leptos-sha.txt`、組 S の `s<試行>-r<ラウンド>-<fw>.jsonl`（105 ラン）、`env-and-sha.txt`・`meta.txt`・`build-sha.txt`・`quiet.log`・`run-events.log`・`run-status.log`・`poll.log`・`aggregate.md`・`README.txt`。`notes` の chromium の絶対パスは `bench/update-jitter/sanitize.mjs` で除いた。ホスト名・利用者名・絶対パス・プロセス名を含む値が無いことを `grep` で確かめた

### 59.9 限界

- 計測中の ssh は状態ファイル・プロセス表・組 F の生データの読み取りだけで、時刻は `poll.log`（約 10 分おき、45 回）と、起動時（09:04）、静かさの確認（09:32）、プロセス表（10:21）、組 F の回収（約 10:40）である。ssh のセッションがランと重なった時刻は、組 S のセッション 1〜3 のラン中にも含まれる。ssh の読み取りが計測に与えた影響は測っていない（未検証）
- 静かさの判定は CPU 使用率と load による。他の利用者の 20〜30% の単発のスパイクは、ラン直前に当たれば待ち、ラン中の負荷は検出できない。ランの間の負荷（特に約 19 分の lit のラン中）は `quiet.log` に出ない
- 1 回の再計測で分かるのは §52 以後の変化の合計だけで、#4564・#4565 の個別の寄与は分けられない。fandhe の create の変化量（0.0 ms 前後）が時計の刻み（約 0.1 ms）未満の可能性は排除できない
- 組 S は 1 日（同一ビルド）の 3 セッションで、日をまたぐ揺れ・P/E コアの配置・paint は測っていない（PROTOCOL §2.2）。lit のラン（約 19 分）の長さにより、ラウンド内の FW 間の時間差は最大約 19 分になる。順序の回転で偏りを減らしているが、除けていない
- 組 F の 5 ランは 1 セッションで、判定には使っていない。create・update・clear の判定は組 S による
