# 性能の再ベースライン（2026-12）: clear_op の内訳（§48）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) の分割先で、§48・§49 を収める。他の節の所在は同ファイルの索引で引く。

## 48. CSR の clear_op の fandhe と vanilla の差（+0.07 ms）の内訳（#4531）

§45 は、CSR の clear の差を揺れではなく実差と確定した（mean で +0.072 ms、15 対すべてで fandhe が遅い）。差のほぼすべて（+0.070 ms）は clear_op にあり、layout の差は有意でない。本節は、その差が clear_op のどの段にあるかを測る道具・判定規則・決定的なカウンタを揃え、削減候補を #4532 が選べる形に整理する。製品コード（`crates/*`）・配布物・計測基準アプリは変えない。§1〜§47 の数値は書き換えない。

### 48.0 実施状況（先に結論）

- **差は同じランナーで再現し（G）、段の帰属は説明済み（S）**。共有計測機（Mac mini）で 2 セッション（n=10）を採った。fandhe-base − vanilla-base は中央値 0.066 ms（範囲 0.059〜0.075）で 10 対すべて正（p = 0.0020）
- 差の内訳（マーク構成、ラウンドごとの差の中央値）は、`textContent` の set 自体の差が 0.028 ms、fandhe の `textContent` 以外の段の和から vanilla の同じ和を引いた値が 0.043 ms で、残差は 0.000 ms。fandhe の `textContent` 以外の段は、ほぼすべてが解放（行の破棄 `row_drop` 0.025・アプリの状態の解放 `state_drop` 0.013・キー列の解放 `keys_drop` 0.006 ms、和 0.044 ms）
- ハンドル保持（R）は有意でない。vanilla に行のハンドルを持たせても、clear 全体で有意な遅延を検出しなかった（中央値 0.001 ms、p = 0.34）。(R) は clear 全体の比較で、`textContent` の段への影響は未検証。`textContent` の差 0.028 ms の原因も未検証
- 候補（C）でフレームワーク側の「見込みあり」は無い。近道（fastpath）と解放を先にする構成（dropfirst）は見込みなしで、dropfirst はむしろ遅い。dropfirst は fastpath と順序だけでなく Vec の容量の扱い（dropfirst は解放、fastpath の `clear` は保持）も違うため、両者の差を順序だけに帰属できない。deferdrop（0.030 ms）は解放を窓の外へ移すだけで削減に数えず、statedefer はアプリ側で対象外。マークだけで見積もる `row_drop`（上限 0.025）と `keys_drop`（上限 0.006）は「上限のみ（未検証）」である（§48.4）
- 受け入れ条件 2（候補が見込める時間つきで並ぶ）は §48.4 で満たす。ただし時間は 2 セッション（規則の下限）で、3 セッションは採れていない。理由は共有計測機が断続的に使われていたためで、経過は §48.8 にある

**計測条件**

- 計測機は Mac mini（Apple M4・10 コア・16 GiB、macOS 27.0.1、AC 電源、低電力モード無効）。rustc / cargo 1.100.0、node v24.21.0・npm 11.11.1、wasm-bindgen 0.2.127、wasm-opt 116（pin）、Chrome 155.0.8059.80。`BENCH_SKIP_WASM_OPT` は使っていない
- ビルドは BASE `9b12ae44c` に各パッチを当てた 9 構成。採ったセッションはすべて 01:47 のビルド（`build-sha.txt`）を使った。wasm・bundle の sha256 は各試行の開始時と、成立した試行 4・5 の終了時に照合し、すべて一致した（`events.log` の `SHA_OK`）。最初の試行の 00:19 のビルドは別の一時パスで作ったため fandhe の wasm の sha256 が違う（vanilla は同じ）。そのビルドでの時間の値は採っていない。fandhe は wasm-client 0.13.0 / wasm-full 0.60.1
- ドライバーは `bench/clear-stage-timing/session.sh`（計測で使ったものとの差は、コメント、`quiet.log` に他の利用者のプロセス名を出さないこと、集計で使わない `--fandhe-full` を渡さないこと、集計が失敗したら終了コード 5 で終えることだけ。計測時の `quiet.log` は他の利用者のプロセス名を後から除いた）。各ラン 100 反復で、無効ランは 0 件（全 100 ランで終了コード 0、`rows_ok`・`escape_ok` 真、反復 100、版数の印一致、マークの恒等式 1% 以内、full の clear に `unclassified` 0 件）。full の clear の import 呼び出しは `text_content` 区間の `clear` 分類 1 回 × 100 反復だけだった
- 手元機の負荷が高かったため、手元では数値を採っていない。決定的なカウンタ（§48.3）は手元で `BENCH_SKIP_WASM_OPT=1` で採った

### 48.1 判定規則（計測前に固定）

本項の規則は、計測値を見る前に固定した。計測値を見た後には変えない。変える必要が出た場合は、変えたことと理由を本項の末尾に別記する。

**構成と区間**

- 1 ラウンド = 次の 11 ラン（各 `--reps 100`、1 ラン 1 プロセス）。fandhe-base・fandhe-timed の marks・fandhe-timed の full・vanilla-base・vanilla-timed の marks・vanilla-retain・fandhe-deferdrop・fandhe-dropfirst・fandhe-fastpath・fandhe-statedefer のうち、fandhe-base と vanilla-base を含む plain の 8 ラン、marks の 2 ラン、full の 1 ラン。構成の順はラウンド k で k−1 回転させる
- fandhe の区間は `entry` `lookup` `state_drop` `apply_entry` `keys` `validate` `take` `reconcile_pre` `text_content` `reconcile_post` `slots_prep` `row_drop` `commit_keys` `keys_drop` `tail` `exit`（16）。vanilla は `entry` `state` `query` `frag` `text_content` `append` `exit`（7）。行ループの内側にはマークを置かない。`state_drop` は action の decode と状態 Vec の解放を含む
- 区間の合計は op 平均に一致する（恒等式）。BASE は `9b12ae44c`

**セッションと静かさ**

- 静かさの確認を通った後の 5 ラウンドを 1 セッションとし、3 セッションを採る。セッション間は 20 分以上空ける。試行は最大 5 回。採れたセッションが 2 未満なら時間の結論を書かず「未完・未検証」とする。2 のときは n=10 の符号検定（正 9 以上）で判定する
- 各ランの前に、1 分 load average が 3 未満で、CPU 20% 以上のプロセスが無い状態が 3 回続くことを確かめ、直前の記録を残す。当たったラウンドは捨て、セッションの末尾で 1 回だけやり直す
- 共有計測機が使用中なら空くまで待つ。他人のプロセスは止めない（止めてよいのは自分が起動した PID だけ）。上限の 4 時間待っても空かなければ、手元機へ切り替えず「未検証」とする

**無効ラン**（同じラウンドで 1 回だけやり直す。2 回続いたらセッションを中止する）

- 終了コードが 0 でない、`rows_ok`・`escape_ok` が偽、反復数が 100 でない、meta の version の接尾辞が構成と合わない
- marks の区間合計が op 平均から 1% を超えてずれる
- full で clear の op に `unclassified` の呼び出しが 1 以上ある
- wasm の sha256 が 1 回目のビルドと違う（そのセッションは中止。照合結果はログに残す）

**集計と判定**

- 各ランの `op_ms` の反復平均をそのランの値とする。対はラウンド単位。表の値は全ラウンドの中央値（偶数個は小さい方）と範囲で示す
- (G) 差の再現: fandhe-base − vanilla-base に両側の正確な符号検定（p < 0.05。n=15 で正 12 以上、n=10 で正 9 以上）を当てる。有意でない、または中央値が 0.030 ms 未満なら「同じランナーでは差が再現しない」と書き、帰属の結論は書かない
- (S) 段の帰属: text_content の差（fandhe − vanilla）と、fandhe だけにある段（text_content 以外の和）から vanilla の text_content 以外の和を引いた値に分ける。マーク構成どうしの op 差との残差が 0.010 ms 以下なら「説明済み」、超えれば「未検証の残差」として大きさを書く
- (R) ハンドル保持: vanilla-retain − vanilla-base（clear の op）を符号検定にかける。有意に正なら「保持された参照が clear を遅くする」と判定する（vanilla-retain は plain だけで測る。marks と保持のパッチは同じ行を触るため併用しない）
- (C) 候補の見込み: d = fandhe-base − 構成 に符号検定をかける。有意に正で中央値が 0.005 ms 以上なら「見込みあり」、そうでなければ「見込みなし（数値を記録）」。区間マークだけで見積もる候補は該当段の中央値を「上限の目安」とし、判定は「上限のみ（未検証）」とする
- 安全面（数値より優先）: 既定エスケープ・`BoundValue`・URL スキーム検証・属性 sink の再検証・`checked`・型確認・前回値（`prev`）の保持・キー検証・fail-closed（検証後の失敗でコンテナを空にする）を弱める案は「不採用」とする。解放を窓の外へ移すだけの案は「総仕事量は減らない」と明記し、削減に数えない。`fandhe-statedefer` は bench アプリの状態の解放で、フレームワークの候補ではない

**別記（計測中に規則の読み方を決めた点。どれも時間の値を見る前に決めた）**

- 1 ラウンドのラン数: 上の列挙は 10 構成（plain 7・marks 2・full 1）で、「11 ラン・plain 8」は数え違いだった。列挙どおり 10 ランで回した
- ラン直前の静かさの確認（規則の緩和）: 自分の直前のランの後始末で `fseventsd` が 20% を超えることがあり、1 回目の確認で即座にラウンドを捨てると、どのラウンドも成立しなかった。そこで、3 回続けて静かになるまで最大 120 秒待ち、それでも当たればラウンドを捨てるように変えた。基準値（load average 3 未満・20% 以上のプロセスなし）は変えていない
- セッション前の確認: 他の利用者の負荷が断続的に出入りしていたため、3 回続けての確認を 30 秒おきに 10 回続けて通ることを求めた（厳しい側への変更）
- 待ちの上限 4 時間の数え方: 数えるのは静かさの確認で待った時間だけで、セッション間の 20 分・ビルド・セッション中の時間・ラン直前の待ちは含めない。ドライバーには最初からこの数え方で入れた。壁時計では最初の確認（00:13:54）から採用した試行 4 の開始（04:19）まで約 4 時間 5 分、待ちの合計は約 11,359 秒（3.2 時間）である
- 計測中も状態の確認のために ssh で接続した。ssh のプロセスは静かさの確認の対象に残っている（厳しい側）

### 48.2 計測の道具

`bench/clear-stage-timing/`（README に手順）。`spike.sh` が BASE を一時ディレクトリへ展開し、構成ごとにパッチを当てて同じパスでビルドする。`bench/stage-timing/run.mjs` の `PROFILES` に `clear`・`vanilla-clear` を足した（既存プロファイルの挙動は不変）。計測機では `session.sh` が §48.1 の静かさの確認・ビルド・セッション・無効ランの判定（`validate-run.mjs`）・集計までを回す。

| 構成 | 内容 | 測るもの |
|---|---|---|
| fandhe-timed / vanilla-timed | 区間マーク | 段ごとの時間（形の確認。寄与の判定は plain の対で行う） |
| vanilla-retain | 行ごとに `tr`・`td` 2 個の参照を保持 | 保持された参照が `textContent` を遅くするか |
| fandhe-fastpath | 空列は `TemplateList::clear` と同じ処理で戻る | `apply`・`host`・`old_slots`・`rows` の確保を通らない効果 |
| fandhe-dropfirst | 空列は状態を解放してから `textContent` | 解放の順序と Vec の容量の解放（fastpath との差。両者は分離していない） |
| fandhe-deferdrop | 行・キーの解放を次の反映へ回す | 解放の費用（窓の外へ移すだけ） |
| fandhe-statedefer | アプリの状態 Vec の解放を次の create へ回す | アプリ側の解放の費用（フレームワークの候補ではない） |

### 48.3 決定的なカウンタ（BASE `9b12ae44c`、`BENCH_SKIP_WASM_OPT=1`）

`counters-fandhe.json`・`counters-vanilla.json`（生データは `docs/reports/assets/clear-op-breakdown-4531/`）。数は決定的で、計測機を選ばない。

| 項目 | fandhe | vanilla |
|---|---|---|
| clear の DOM 呼び出し | 1（`textContent` の set） | 3（`createDocumentFragment`・`textContent` の set・`appendChild`） |
| clear の確保 | 0 | 該当なし |
| clear の解放 | 6003 | 該当なし |

読み取れること

- DOM 境界は fandhe のほうが少ない（1 対 3）。差は境界の回数ではない。§48.0 の計測では、差は wasm 内の同期解放（約 0.044 ms）と `textContent` の set 自体（0.028 ms）に分かれた
- 解放 6,003 件は 1 行あたり 6 件と固定の 3 件にあたる（状態の `String`・キー・行の内部の確保が該当する見込みだが、行ごとの内訳は未検証）。行ごとのハンドル（`Element`・テキスト `Node` 2）の解放は含まない。生成した glue に `__wbindgen_object_drop_ref` は無く、ハンドルの解放は JS の import を経由しない（§42 の clear の import が `set_textContent` の 1 回だけという観測と一致する）
- vanilla は行のノードへの参照を持たず、`textContent` の後に JS の GC が非同期に回収する。fandhe は同期で解放する。§48.0 の計測では、fandhe の解放の段の和は 0.044 ms だった

### 48.4 削減候補

時間は §48.0 の計測（2 セッション、n=10）。「d」は fandhe-base − 構成の op 平均（正なら構成が速い）のラウンドごとの差の中央値と範囲、「上限」はマーク構成の区間の中央値。判定は §48.1 の (C) と安全面の規則に従う。

| 候補 | 見込み時間 | 判定 | 安全機構への影響 | 備考 |
|---|---|---|---|---|
| 行の破棄の費用（`row_drop`） | 上限 0.025 ms（範囲 0.024〜0.026） | 上限のみ（未検証） | なし | `old_slots` の解放。deferdrop の d（0.030）は `row_drop`＋`keys_drop` の上限の和（0.031）と合う |
| slot・前回値の集約（`row_drop` の内訳） | 上限 0.025 ms の一部（内訳は未検証） | 上限のみ（未検証） | 前回値（`prev`）の保持はやめない形に限る | 行あたりの `Vec<Slot>` と前回値 `String` 2 個の解放を減らす |
| キー列の一括格納（`keys_drop`） | 上限 0.006 ms（範囲 0.006〜0.007） | 上限のみ（未検証） | キー検証は弱めない | キーの `String` 1,000 個を 1 つの領域へ。状態の重複保持に関わるため設計が要る |
| N→0 の近道（fastpath） | d = −0.003 ms（−0.017〜0.004）、正 2 / 負 8、p = 0.11 | 見込みなし（数値を記録） | 空列の検証は残す。終状態は `clear` と同じ。fail-closed は弱めない | 分岐と準備を省いても速くならない |
| 解放の順序と容量の解放（dropfirst） | d = −0.007 ms（−0.034〜0.001）、正 1 / 負 9、p = 0.021 | 見込みなし（数値を記録） | なし | 有意に遅い。fastpath − dropfirst は −0.005 ms（p = 0.11）で有意でない。dropfirst は `Vec::new()` で容量も解放し、fastpath の `clear` は容量を保持するため、この差は順序だけの差ではない（順序だけの影響は未検証） |
| `textContent` 自体 | 差 0.028 ms（0.022〜0.044） | 未検証（候補なし） | なし | (R) は clear 全体で有意な遅延を検出しなかった（0.001 ms、p = 0.34）。(R) は clear 全体の比較で、保持された参照の `textContent` への影響は未検証。原因も未検証 |
| 固定費（`entry`・`lookup`・`tail`・`exit`） | 上限 約 0.003 ms | 上限のみ（未検証） | なし | 区間の中央値の和 |
| 解放を窓の外へ移す（deferdrop） | d = 0.030 ms（0.016〜0.057）、正 10 / 負 0、p = 0.0020 | 削減に数えない | なし | 集計の表示は「見込みあり」だが、総仕事量は減らず測定窓の外へ移すだけ |
| 状態の解放（アプリ側、statedefer） | d = 0.010 ms（−0.009〜0.019）、正 9 / 負 1、p = 0.021。区間 `state_drop` は 0.013 ms | 対象外 | なし | bench アプリの `Act::Clear`。フレームワークの候補ではない。JS の GC による遅延解放と Rust の同期解放の非対称として記録する |

実装対象の選定（#4532）は、(C) の「見込みあり」だけから選ぶ規則である。今回、フレームワーク側の計測で「見込みあり」になった候補は無い。差の中で大きいのは同期の解放（`row_drop` 上限 0.025・`keys_drop` 上限 0.006）で、どちらも解放の量そのものを減らす設計の構成を作って (C) で確かめるまでは「上限のみ（未検証）」である。

### 48.5 限界

- 採れたのは 2 セッションで、規則の 3 セッションに届いていない。判定は n=10 の符号検定（§48.1）で行った
- 時間の値はすべて 1 台の計測機のものである。paint と P/E コアの配置は測っていない（PROTOCOL §2.2）。時計は約 5 µs 刻みで、反復平均 × 10 ラウンドの対の差で見ている
- 区間マークは JS 呼び出しの負荷を足す。マーク構成どうしの差（0.071 ms）は plain の差（0.066 ms）とほぼ同じで、内訳の形を見るのには使えるが、寄与の判定は plain の対で行った
- カウンタ（§48.3）は `BENCH_SKIP_WASM_OPT=1` のビルドで採った。確保・解放の数は wasm-opt に依らないが、最適化後の wasm での時間とは別である
- §48.3 の生データは、BASE `9b12ae44c` で `run_counters.mjs` の clear の確認（確保 0 件を失敗とする）だけを外した一時コピーで採った。確認は #4541 で create の確保による判定へ改め、現在は `node bench/csr/run_counters.mjs --framework fandhe` でそのまま採れる。main で採り直した値（`BENCH_SKIP_WASM_OPT=1` のビルド）も create の allocs 9007・clear の DOM 1・allocs 0・deallocs 6003 で一致した

### 48.6 再現手順

`bench/clear-stage-timing/README.md` の「手順」に従う。計測機では `bash bench/clear-stage-timing/session.sh <出力ディレクトリ>` で全体を回す。

### 48.7 生データ

`docs/reports/assets/clear-op-breakdown-4531/`

- 時間: 構成別の JSONL 10 本（`<構成>-<mode>.jsonl`、1 行 = 1 ラン、採った 2 セッションの (セッション, ラウンド) 順）と、その集計 `aggregate.md`
- 経過: `events.log`（ラン・ラウンドの破棄・セッションの成否・sha 照合）、`quiet.log`（各確認の load average と CPU 上位。他の利用者のプロセスは名前を除き CPU だけを残した）、最初の試行の `events-try1.log`・`quiet-try1.log`
- 環境: `env.txt`・`build-sha.txt`
- カウンタ: `counters-fandhe.json`・`counters-vanilla.json`

### 48.8 計測の経過（共有計測機の空き待ち）

- 00:13:54 に計測機を確認した時点で、他の利用者のプロセスが CPU 30% 前後で動いていた（1 分 load average 1.04）。この時刻から待ちを数えた（上限 4 時間）
- 試行 1（00:21、`events-try1.log`）: ビルドの後、ラン直前の 1 回目の確認で他の負荷に当たり、全ラウンドを即座に捨てて不成立。ドライバーを止め、セッション前の確認を厳しくして再開した
- ビルド前の確認（30 秒おき 10 回連続）は、他の利用者のビルド・計測（load average 最大 24 前後）で 01:47 まで通らなかった。ビルドは 01:47〜01:48
- 試行 2（01:54、`events.log` では `attempt=1`）: 自分の直前のランの後の `fseventsd` に当たり不成立。§48.1 の別記のとおり、ラン直前に最大 120 秒待つ読み方にして再開した。試行の番号は数え直さず、次を試行 3 とした
- 試行 3（02:52）: ラウンド 5 で他の負荷に当たり、末尾のやり直しも当たって不成立
- 試行 4（04:19〜04:40）: ラウンド 1 を捨て、末尾でやり直して成立（セッション 1）
- 試行 5（05:08〜05:23）: 成立（セッション 2）。試行の上限 5 回に達したため、3 セッション目は採っていない
- 静かさの確認での待ちの合計は約 11,359 秒（3.2 時間）で、上限の 4 時間（数え方は §48.1 の別記）には達していない。ドライバーを止めたのは自分の PID だけで（2 回）、他の利用者のプロセスは止めていない

## 49. clear_op の解放を減らす実装（#4532）

§48.4 のうち、フレームワーク側で解放の量そのものを減らせる候補だけを実装した。§1〜§48 の数値は書き換えない。

### 49.1 採った候補と採らなかった候補

| 候補 | 扱い | 理由 |
|------|------|------|
| 行ごとの前回値を 1 本のバッファへ集約（`row_drop` の内訳） | 実装（wasm-client 0.13.1） | 非公開の内部構造のみの変更。k 個の束縛を持つ行で、前回値の確保が k 個から 1 個になる。bench の行（テキスト 2 個）は 1 行あたりの解放が 1 件減る（実測は §49.3） |
| `Vec<Slot>` の行内インライン化 | 採らない | 1 行あたり解放がさらに 1 件減る見込みだが、`TemplateInstance` が大きくなり create・update を悪化させる恐れがあり、測定の裏付けが無い |
| キー列の一括格納（`keys_drop` 上限 0.006 ms） | 採らない | `keys() -> &[String]` が変わる破壊的変更になり、寄与も最小。後続の候補として残す |
| 解放を窓の外へ移す・遅らせる・プールする案 | 採らない | 総仕事量が減らず削減に数えない（§48.1）。切り離し済みノードの再利用は安全上も避ける |
| `textContent` 自体・アプリ側 `state_drop` | 対象外 | フレームワーク側の候補が無い（§48.4） |

### 49.2 安全性

書き込み経路（`nodeValue`・`setAttribute`・`BoundValue` のみ）、`needs_write`・`needs_clear` の真理値表、URL 属性の毎回書き込み、`is_attr_write_rejected` による sink 直前の再検証と不合格時の属性除去は変えていない。バッファの範囲外・文字境界違反は `Err`（`template: prev state mismatch`）で止め、同値スキップの判定を黙って変えない。

### 49.3 検証と未検証

- 検証済み: 純ロジックの単体テスト（`None` と空文字の区別、伸縮・同長、マルチバイト、往復、不整合の `Err`）、wasm32 向けの clippy、ワークスペースの clippy・fmt、テンプレート同梱の drift テスト
- 実ブラウザのテスト: 手元の headless Firefox（geckodriver・`wasm-bindgen-test-runner`）で `cargo test -p fandhe-frontend-wasm-client --target wasm32-unknown-unknown` を実行し、全テストファイルが通った（`template_runtime_browser` 17 件・`template_runtime_xss_browser` 8 件を含む）。手元に chromedriver が無いため Chrome では実行していない。CI の browser-test は Chrome で実行する
- 決定的カウンタ（手元、`BENCH_ALLOC_COUNTER=1 BENCH_SKIP_WASM_OPT=1`、Chrome 159、5 反復すべて同値）: clear の解放は main（`d89a2fb82`、wasm-client 0.13.0）の 6,003 件から本変更（0.13.1）の 5,003 件へ減った。clear の確保 0 件・DOM 呼び出し 1 回（`textContent` の set）は変わらない。create は確保 9,007→8,007 件、再確保 1,008→2,008 件（バッファの伸長）、update の確保・解放は 4 件で変わらず、確保バイトは 420,000→444,000 だった。採り方は §48.5 と同じく、`run_counters.mjs` の clear の確保 0 件の確認だけを外した一時コピーを使った
- 時間（手元、参考値）: 同じ機械で main と本変更を交互に 6 ラウンド（`run_csr.mjs --framework fandhe --reps 100`）。clear_op の平均の差（main − 本変更）の中央値は 0.007 ms（本変更が速いラウンド 4 / 6）、clear は 0.009 ms（5 / 6）。6 ラウンドの符号検定では有意でない。update_op は本変更が 0.009 ms 遅い側に出た（1 / 6）。手元に pin の wasm-opt（116）が無く（入っているのは 129）、`BENCH_SKIP_WASM_OPT=1` のビルドで測ったため、§48 と同じ条件の数値ではない。計測中の 1 分 load average は 5〜6 で、他の作業と同時だった。時間の効果の判定は #4534 が行う
- 削減の上限は、§48 の差 0.066 ms のうち `row_drop`・`keys_drop` の約 0.031 ms で、本実装はその一部にしか届かない。`textContent` の 0.028 ms と `state_drop` の 0.013 ms は残る

## 50. キー列の一括格納（#4544）

### 50.1 変更

`TemplateList` のキー列を `Vec<String>`（キー 1 個につき 1 回の確保）から、全キーを 1 本の連続バッファと終端オフセットの列で持つ `KeyList` へ変えた（wasm-client 0.14.0、`keys()` の戻り値が `&KeyList`。破壊的変更）。容量は総バイト数と件数にちょうど合わせ、再確保しない。取り出しは `str::get` / `slice::get` だけで `unsafe` は使わない。`reconcile` は一時の `Vec<&str>` を作らず `KeyList` の区間走査で旧列を読む。

### 50.2 安全性

キーは DOM へ書かれず照合にだけ使う。`validate_keys`（件数・総バイト数・空キー・重複）の順序と呼び出し位置、書き込み経路（`BoundValue` のみ）、URL 属性の検証は変えていない。`KeyList` は検証済みの列からだけ作る。

### 50.3 検証と未検証

- 検証済み: `KeyList` と `reconcile` の単体テスト、wasm-client・wasm-full の native テスト、wasm32 向け clippy（wasm-full は関係 feature 全部入りも）、ワークスペースの clippy・fmt、テンプレート同梱の drift テスト、`bench/csr`・`bench/jfb` の release ビルド
- 見込み（未検証）: clear の解放は 5,003 件から約 4,004 件（キー 1,000 件の String と Vec 1 件が、バッファとオフセットの 2 件になる）。clear の確保 0 件・update の確保 4 件は不変。create の確保は約 1,000 件減る
- 未検証: この環境では playwright-core と、`Cargo.lock` が指す版の wasm-bindgen-cli（0.2.127）が無く、決定的カウンタ（`run_counters.mjs`）を採れなかった。ブラウザテスト（`template_list_browser` ほか）も実行しておらず、CI の browser-test で確認する
- 時間: Mac mini の対の差は採っていない。clear_op の判定は #4534 で行う。受け入れ条件のうち時間の確認は未了
