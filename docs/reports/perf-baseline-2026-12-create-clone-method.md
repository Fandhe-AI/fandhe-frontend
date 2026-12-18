# 性能の再ベースライン（2026-12）: create の行の複製方法（cloneNode と createElement ほか）の比較（§54）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) の分割先で、§54 を収める。§53（[`perf-baseline-2026-12-create-stage-layout.md`](perf-baseline-2026-12-create-stage-layout.md)）の道具と無効ラン規則を引き継ぎ、§53.7 が #4557 へ割り当てた「複製の方法」を、共有計測機（Mac mini）で比べる。§1〜§53 の数値と判定は書き換えない。

## 54. 行の複製方法を比べ、速い方に替えるかを判定する（#4557）

### 54.1 判定規則（計測値を見る前に固定する）

この節の規則は、最初の計測の開始より前のコミットで固定し、計測後に変えない。

- 構成（`bench/create-stage-timing/`、固定 BASE `41fc0aff3` から作る計測専用のパッチ。製品コードは変えない）:
  - `fandhe-base`: 現行の `cloneNode`（基準）
  - `fandhe-createel`: パース時に雛形の DOM から組み立て手順を 1 回だけ読み、`createElement`・`setAttribute`・`createTextNode`・`appendChild` で再生する。解決（走査と型確認）は現行のまま
  - `fandhe-createel-direct`: 上に加え、組み立て中に束縛点のノードを控えて走査を省く。各ノードは `typed()` を通す
  - `fandhe-importnode`: 生きた文書へ `importNode(deep)` で複製する
- 単位は 1 ラン（`--reps 100`、1 ラン 1 プロセス）の `create_op_ms` の平均。同じラウンドの対で `d = fandhe-base − X`（正なら X が速い）。
- セッションは 5 ラウンドで 1 つ。最大 5 回の試行から有効な 3 セッションを採り、セッション間は 21 分以上空ける。2 セッション（n=10）なら n=10 で判定し、2 セッション未満は「未完・未検証」で替えない。
- 静かさは `bench/quiet/README.md` の規則で判定し、待ちの上限は 4 時間。超えても手元機へ切り替えない。他の利用者のプロセスは止めない。
- 無効ランは §50.1・§53.1 を継承する（終了コード、`rows_ok`・`escape_ok`、反復数、版数の印、sha256 の不一致）。
- 決定的な前提: 各構成の dom-shape（`dom-shape.mjs --diff`）が `fandhe-base` と同一であること。同一でない構成は除外する。
- 「速い」: `d` の両側の正確な符号検定が p < 0.05（n=15 は正 12 以上、n=10 は正 9 以上）かつ中央値が 0.014 ms（`create_op` の 1%）以上。加えて、create 全体（op + layout）と layout について `X − base` が「有意かつ中央値 0.050 ms 以上」でないこと。
- 採否: 満たす構成が複数なら中央値の `d` が最大のものを候補にする。ただし次が数値に優先する。
  - 型確認・`BoundValue`・属性 sink の再検証・fail-closed を弱める形は採らない。
  - `fandhe-createel-direct` は走査を省くため、採る前に security-auditor の「解決の fail-closed を弱めない」の確認を要する。
  - 静的部分（タグ名・静的属性）を DOM から読み戻した文字列で書く形は製品に入れない。製品へ入れるなら core の `&'static` の木から取る。
  - 満たす構成がなければ「見込みなし」とし、`cloneNode` のまま替えない。
