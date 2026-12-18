# 性能の再ベースライン（2026-12）: create_op の段ごとの時間と layout の差の原因（§53）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) の分割先で、§53 を収める。他の節の所在は同ファイルの索引で引く。§50（[`perf-baseline-2026-12-create-op-breakdown.md`](perf-baseline-2026-12-create-op-breakdown.md)）の道具・判定規則を引き継ぎ、そこで空欄だった §50.5（段ごとの時間）と §50.6（op の外の差）を、共有計測機（Mac mini）で埋めるための節である。§1〜§52 の数値と判定は書き換えない。

## 53. create_op の段ごとの時間と layout の差の原因を Mac mini で実測する（#4554）

### 53.1 判定規則（計測値を見る前に固定する）

§50.1 を引き継ぎ、次を変える・足す。ここに書いた規則は、最初の計測の開始より前のコミットで固定し、計測後に変えない。

- **BASE**: `41fc0aff3a990787ceb4464443a880ad119c93f4`（main。#4548 の `resolve_all` が `Vec<Slot>` を直接作る形、#4544・#4546 の `key_list.rs` を含む）。§50 の BASE `4cf722c34` に向けたパッチは `create-marks`・`resolve-x8`・`alloc-x8` が当たらなかったため、この BASE へ作り直した。`clone-x8`・`write-x8`・`call-x8`・`vanilla-marks`・`vanilla-clone` は当たることと、意図した関数に入ることを差分で確かめた
- **構成**: 1 ラウンドは 13 ラン（plain 10・marks 2・full 1）。§50.1 の 11 ラン（plain: fandhe-base・vanilla-base・vanilla-clone・増幅 5。marks: fandhe-timed・vanilla-timed。full: fandhe-timed）に、plain の `vanilla-shape`・`vanilla-page` を足す。順はラウンド k で k−1 回転させる。各ランは `--reps 100`・1 ラン 1 プロセス
  - `vanilla-shape`: vanilla-base の `#bench-table` を fandhe と同じ外枠にする（`tbody` に `id="bench-body"`、`table` 直下に改行と字下げの空白テキスト 2 個）。行の組み立ては vanilla-base のまま
  - `vanilla-page`: 外枠に加え、ページの骨格を fandhe の `bench/csr/fandhe/index.html` にそろえる（`lang="ja"`、字下げした要素構造、ボタンの文言と `type`、`div#status` なし）。script の種類（module と classic）・preload は layout に関係しないものとしてそろえない
- **セッションと静かさ**: 5 ラウンドを 1 セッション（65 ラン）とし、3 セッションを採る。セッション間は 20 分以上、試行は最大 5 回。2 セッションなら n=10 で判定し、2 未満なら時間の結論を書かず「未完・未検証」とする。静かさは `bench/quiet/`（CPU 使用率のしきい値を含む規則。README が正）で判定し、待ちの上限は 4 時間。超えても手元機へ切り替えない
- **無効ラン**: §50.1 を継承し、版数の印に新構成（`+spike-vanilla-shape`・`+spike-vanilla-page`）を加える
- **(G)(S)(V)(C)**: §50.1 の式としきい値を継承する
- **(S) 6 段**: create_op を六つに分ける。時間は full の区間 × 分類の表（ラッパー込みなので上限）から、Rust のみは推定で出す。行内はマークで測れない（1 行約 1.4 µs）
  - テンプレートの複製: `rows_build` 区間の `clone` 分類
  - 束縛点の解決: `rows_build` 区間の `resolve` 分類
  - 値の書き込み: `rows_build` 区間の `write` 分類
  - fragment への追加: `rows_build` 区間の `insert` 分類（`appendChild`）
  - コンテナへの挿入: `insert` 区間の全体
  - Rust のみ: `rows_build` 区間の時間から、同区間の全 import の時間を引いた推定
  - 補助: `clone-x8`・`resolve-x8`・`write-x8`（文字列の受け渡し込み）・`call-x8`・`alloc-x8` の傾き（上限の目安）
- **(L) layout の差の原因**: (G) で layout の差が再現した場合に限り、`layout_ms` の対の差（符号検定、有意かつ中央値 0.050 ms 以上を「差あり」）を次の順で見て、最初に当たったものを結論にする
  1. `fandhe-base − vanilla-shape` が差なしで、`vanilla-shape − vanilla-base` が差あり: 表の外枠の差に帰属
  2. `fandhe-base − vanilla-page` が差なしで、`vanilla-page − vanilla-shape` が差あり: ページの骨格（`lang`・ボタン等）の差に帰属
  3. `vanilla-clone − vanilla-base` が差あり: 組み立て方（複製と走査）に帰属
  4. それ以外: 外枠・ページ骨格・組み立て方では説明できない（原因は未検証）とし、仮説を書く

  (G) で layout の差が再現しなければ、そう書く。`layout-probe.mjs` の RecalcStyle / Layout の回数と時間は補助で、判定に使わない。dom-shape の形の比較は決定的なデータとして並べる
- **安全面（数値より優先）**: §50.1 を継承する。既定エスケープ・`BoundValue`・URL スキーム検証・属性 sink の再検証・型確認・前回値の保持・キー検証・fail-closed のどれかを弱める案は「不採用」。Phase 17 までに採らなかった案（確保の集約・fastpath・解放のプール化等）は候補に載せない
