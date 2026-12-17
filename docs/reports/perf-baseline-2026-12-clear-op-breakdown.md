# 性能の再ベースライン（2026-12）: clear_op の内訳（§48）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) の分割先で、§48 だけを収める。他の節の所在は同ファイルの索引で引く。

## 48. CSR の clear_op の fandhe と vanilla の差（+0.07 ms）の内訳（#4531）

§45 は、CSR の clear の差を揺れではなく実差と確定した（mean で +0.072 ms、15 対すべてで fandhe が遅い）。差のほぼすべて（+0.070 ms）は clear_op にあり、layout の差は有意でない。本節は、その差が clear_op のどの段にあるかを測る道具・判定規則・決定的なカウンタを揃え、削減候補を #4532 が選べる形に整理する。製品コード（`crates/*`）・配布物・計測基準アプリは変えない。§1〜§47 の数値は書き換えない。

### 48.0 実施状況（先に結論）

- **時間の結論は書かない（未検証）**。§48.1 の規則が求める計測（静かな共有計測機での 3 セッション × 5 ラウンド × 11 ラン、セッション間 20 分以上）は、本変更の実装では行っていない。実施した場合の読み方は §48.1 と `bench/clear-stage-timing/README.md` にある
- 実施したのは、(1) 計測用スパイクとパッチ 8 本（BASE に当たることを `spike.sh check` で確認し、`BENCH_SKIP_WASM_OPT=1` で全 9 構成のビルドと各構成 5 反復のスモークが動くことを確認。負荷が高い手元機のため数値は使わない）、(2) 集計の自己テスト、(3) 決定的なカウンタの採取である
- 時間の候補表（§48.4）の「見込み」は未検証で、決定的な数と構造から読める範囲だけを書く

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

### 48.2 計測の道具

`bench/clear-stage-timing/`（README に手順）。`spike.sh` が BASE を一時ディレクトリへ展開し、構成ごとにパッチを当てて同じパスでビルドする。`bench/stage-timing/run.mjs` の `PROFILES` に `clear`・`vanilla-clear` を足した（既存プロファイルの挙動は不変）。

| 構成 | 内容 | 測るもの |
|---|---|---|
| fandhe-timed / vanilla-timed | 区間マーク | 段ごとの時間（形の確認。寄与の判定は plain の対で行う） |
| vanilla-retain | 行ごとに `tr`・`td` 2 個の参照を保持 | 保持された参照が `textContent` を遅くするか |
| fandhe-fastpath | 空列は `TemplateList::clear` と同じ処理で戻る | `apply`・`host`・`old_slots`・`rows` の確保を通らない効果 |
| fandhe-dropfirst | 空列は状態を解放してから `textContent` | 解放の順序（fastpath との差） |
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

- DOM 境界は fandhe のほうが少ない（1 対 3）。差は境界の回数ではなく、wasm 内の同期解放に向く
- 解放 6,003 件は 1 行あたり 6 件と固定の 3 件にあたる（状態の `String`・キー・行の内部の確保が該当する見込みだが、行ごとの内訳は未検証）。行ごとのハンドル（`Element`・テキスト `Node` 2）の解放は含まない。生成した glue に `__wbindgen_object_drop_ref` は無く、ハンドルの解放は JS の import を経由しない（§42 の clear の import が `set_textContent` の 1 回だけという観測と一致する）
- vanilla は行のノードへの参照を持たず、`textContent` の後に JS の GC が非同期に回収する。fandhe は同期で解放する。この非対称が差の候補の本命で、時間の裏付けは未検証

### 48.4 削減候補（見込みは未検証）

| 候補 | 見込み時間 | 判定 | 安全機構への影響 | 備考 |
|---|---|---|---|---|
| 行の破棄の費用（`row_drop`） | 未検証 | 上限のみ（未検証） | なし | `old_slots` の解放。`fandhe-timed` の `row_drop` 区間が上限の目安 |
| 解放の順序（dropfirst） | 未検証 | 未検証 | なし | `fandhe-fastpath` との差で順序だけの効果を見る |
| N→0 の近道（fastpath） | 未検証 | 未検証 | 空列の検証は残す。終状態は `clear` と同じ。fail-closed は弱めない | `apply`・`host`・Vec の確保を通らない。確保は元から 0 件なので、省けるのは分岐と準備の時間 |
| キー列の一括格納（`keys_drop` の上限） | 未検証 | 上限のみ（未検証） | キー検証は弱めない | キーの `String` 1,000 個を 1 つの領域へ。状態の重複保持に関わるため設計が要る |
| slot・前回値の集約（`row_drop` の内訳の上限） | 未検証 | 上限のみ（未検証） | 前回値（`prev`）の保持はやめない形に限る | 行あたりの `Vec<Slot>` と前回値 `String` 2 個の解放を減らす |
| 状態の解放（アプリ側） | 未検証 | 対象外 | なし | bench アプリの `Act::Clear`。JS の GC による遅延解放と Rust の同期解放の非対称として記録する |
| `textContent` 自体（ハンドル保持の影響） | 未検証 | 未検証（(R) で判定） | なし | vanilla-retain で保持された参照の影響を測る |
| 固定費（`entry`・`lookup`・`tail`・`exit`） | 未検証 | 上限のみ（未検証） | なし | 区間の中央値が上限の目安 |
| 解放を窓の外へ移す（deferdrop・statedefer） | 未検証 | 削減に数えない | なし | 総仕事量は減らない。測定窓の外へ移すだけ |

実装対象の選定（#4532）は、§48.1 の計測を行ったうえで、(C) の「見込みあり」だけから選ぶ。

### 48.5 限界

- 時間は未計測（§48.0）。本節の数値は §48.3 の決定的なカウンタだけである
- カウンタは `BENCH_SKIP_WASM_OPT=1` のビルドで採った。確保・解放の数は wasm-opt に依らないが、最適化後の wasm での時間とは別である
- `run_counters.mjs` の clear の確認（確保 0 件を失敗とする）は、確保が 0 件になった現在の clear で誤って落ちる。リポジトリの該当スクリプトは変えず、手元で clear だけ確認を外した一時コピーで採った
- paint と P/E コアの配置は測っていない（PROTOCOL §2.2）。時計は約 5 µs 刻みで、差 0.07 ms は反復平均 × 複数ラウンドの対の差で見る必要がある

### 48.6 再現手順

`bench/clear-stage-timing/README.md` の「手順」に従う。

### 48.7 生データ

`docs/reports/assets/clear-op-breakdown-4531/`: `counters-fandhe.json`・`counters-vanilla.json`・`README.txt`。
