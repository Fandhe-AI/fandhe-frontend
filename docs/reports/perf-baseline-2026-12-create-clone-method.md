# 性能の再ベースライン（2026-12）: create の行の複製方法（cloneNode と createElement ほか）の比較（§56）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) の分割先で、§56 を収める。§53（[`perf-baseline-2026-12-create-stage-layout.md`](perf-baseline-2026-12-create-stage-layout.md)）の道具と無効ラン規則を引き継ぎ、§53.7 が #4557 へ割り当てた「複製の方法」を、共有計測機（Mac mini）で比べる。§1〜§53 の数値と判定は書き換えない。

## 55. 行の複製方法を比べ、速い方に替えるかを判定する（#4557）

### 55.1 判定規則（計測値を見る前に固定する）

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

### 55.2 計測環境と手順

- 共有計測機 Mac mini（M4・16 GiB）。`SESSION_SET=clone-method` の `session.sh`（4 構成の plain × 5 ラウンド、ラウンドごとに回転）。環境は [`assets/create-clone-method-4557/env.txt`](assets/create-clone-method-4557/env.txt)。
- 静かさの待ちは 4 時間（14,490 秒）を使い切った。試行 1・2 は他の利用者の高 CPU プロセス（`quiet.log` の `other-uid`）でラウンド 2 のやり直しが静かさに当たり、セッションごと破棄した。試行 3・4 が有効で、試行 5 は静かさの待ちの上限（`GATE_ABORT`）で始められなかった。このためセッションは 2 つ（n=10）で、規則（§56.1）の n=10 で判定する。ドライバーは上限で集計前に終了したため、`START_ATTEMPT=6` で再開して集計だけを実行した（計測は追加していない）。
- 試行 3 の終了は 00:05、試行 4 の開始は 00:51 で、間隔は 21 分以上（`GAP wait`）。各セッションの前後で wasm の sha256 が一致した（`SHA_OK`）。
- 生データ: [`assets/create-clone-method-4557/`](assets/create-clone-method-4557/)（`raw/events.log`・`raw/quiet.log`・`raw/valid.list`・`build-sha.txt`・`agg/` の構成別 JSONL と `clone-method.md`・構成別の dom-shape）。ホスト名・利用者名・絶対パスは含まない。

### 55.3 決定的な前提

- dom-shape（`dom-shape.mjs --diff`）は 3 構成とも `fandhe-base` と同一だった（`same`）。全構成で `rows_ok`・`escape_ok` は真。
- DOM 呼び出しの回数（`BENCH_ALLOC_COUNTER` は `spike.sh` が拒むため採らず、コードからの数え上げ。1 行あたり、行の雛形は `tr > td{text} + td{text}`）:

| 構成 | 複製 | createElement | createTextNode | appendChild | firstChild / nextSibling（束縛の解決） |
|---|---|---|---|---|---|
| fandhe-base | cloneNode 1 | 0 | 0 | 0 | あり |
| fandhe-createel | 0 | 3 | 2 | 4 | あり |
| fandhe-createel-direct | 0 | 3 | 2 | 4 | なし |
| fandhe-importnode | importNode 1 | 0 | 0 | 0 | あり |

（appendChild は行を fragment へ入れる 1 回を含まない。これは全構成で共通。）

### 55.4 結果

create_op の 1 ラン平均（ms）の中央値 [範囲]。対は 10（2 セッション × 5 ラウンド）。

| 構成 | create_op | base − X の中央値 [範囲] | 正/負 | p | create 全体 X − base | layout X − base | 判定 |
|---|---|---|---|---|---|---|---|
| fandhe-base | 1.331 [1.319, 1.346] | - | - | - | - | - | 基準 |
| fandhe-createel | 2.212 [2.168, 2.277] | −0.889 [−0.931, −0.839] | 0/10 | 0.0020 | +0.845（p=0.0020） | −0.017（p=0.1094） | 遅い |
| fandhe-createel-direct | 2.121 [2.059, 2.157] | −0.787 [−0.833, −0.736] | 0/10 | 0.0020 | +0.741（p=0.0020） | −0.063（p=0.0215） | 遅い |
| fandhe-importnode | 1.462 [1.454, 1.469] | −0.134 [−0.146, −0.113] | 0/10 | 0.0020 | −0.079（p=0.1094） | −0.196（p=0.0020） | 遅い |

- 全構成で 10 対すべてが負で、`create_op` は規則の「速い」を満たさない。
- importNode は layout が小さくなる（−0.196 ms）が、create_op の悪化（+0.134 ms）とほぼ相殺し、create 全体は有意でない。create 全体で速くなる構成はなかった。ただし採否の規則は `create_op` の差（§56.1）で、importNode は満たさない。
- createElement 系が遅いのは、境界越えが 1 行あたり約 9 回（createElement 3・createTextNode 2・appendChild 4）に増え、1 回約 47 ns（§53 の `call-x8`）の固定費が、`cloneNode` 1 回の節約（§53 の `clone-x8` で 0.208 ms／1,000 行）を上回るためと読める。ただし固定費は 1,000 行で約 0.42 ms で、実測の悪化（約 +0.889 ms）の半分程度にとどまる（`cloneNode` の節約 0.208 ms を差し引けばさらに小さい）。残りは各 DOM 呼び出しの本体の費用（ノード生成・`appendChild`）によると読め、内訳が定量的に一致しているわけではない。direct が約 0.1 ms 縮むのは走査の省略分で、傾きと整合する。この説明は呼び出し回数と §53 の傾きからの推定で、直接は測っていない。

### 55.5 判定と採否

- 規則（§56.1）を満たす構成はない。**`cloneNode` のまま替えない**。製品コード・`Cargo.toml` の版・templates・examples は変えない（security-auditor の承認を要する core の公開面の追加も不要）。
- #4557 の候補（複製方法の置き換え）は「見込みなし」で閉じる。`importNode` は layout を減らすが、`create_op` の悪化で相殺される。再評価のトリガーは、`cloneNode` が支配的になる別の計測結果が出たときとする。

### 55.6 限界

- セッションは 2 つ（n=10）で、規則の最小。試行 1・2 は共有機の他の利用者の負荷で破棄した。
- 構成は計測専用のパッチで、静的部分を雛形の DOM から読み戻して組み立てる。製品へ入れる形（core の `&'static` の木から取る）とは入力の取り方が違うが、DOM 呼び出しの回数と順は同じで、比較の結論は変わらない見込み。この点は未検証。
- 呼び出し回数はコードからの数え上げで、実行時カウンタは採っていない。

### 55.7 再現手順

```bash
(cd bench/csr && npm ci --ignore-scripts)
bash bench/create-stage-timing/spike.sh check
SESSION_SET=clone-method bash bench/create-stage-timing/session.sh <出力ディレクトリ>   # 共有計測機。集計時に下の dom-shape の取得・比較も行う
# dom-shape の取得と比較（§56.3）。BENCH_CHROMIUM が要る。--diff が same（終了コード 0）を返した構成だけを --shape-same に並べる
for v in fandhe-base fandhe-createel fandhe-createel-direct fandhe-importnode; do
  node bench/create-stage-timing/dom-shape.mjs bench/.tmp/create-stage-timing/${v} --out shape-${v}.json
done
for v in fandhe-createel fandhe-createel-direct fandhe-importnode; do
  node bench/create-stage-timing/dom-shape.mjs --diff shape-fandhe-base.json shape-${v}.json
done
node bench/create-stage-timing/clone-method.mjs --base agg/fandhe-base-plain.jsonl --createel agg/fandhe-createel-plain.jsonl --direct agg/fandhe-createel-direct-plain.jsonl --importnode agg/fandhe-importnode-plain.jsonl --shape-same createel,direct,importnode
```
