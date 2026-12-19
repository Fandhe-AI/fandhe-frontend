# §61 clear の `textContent` の差の原因を調べる（#4576）

CSR の clear は、fandhe が vanilla より約 0.06 ms 遅く、差は `clear_op` の中だけにある（§59）。差の約半分は `tbody` の `textContent` を空にする 1 回の set の時間差で、原因は分かっていない。
仮説は「WASM 側が行の DOM ノードへの参照を持ち続けていることが、ノードの切り離しを遅くしている」。vanilla に参照を足す実験と、fandhe から参照を外す実験の両側で調べた。道具と判定規則は計測の前に固定した。製品コード（`crates/*`）・配布物（`templates/`・`examples/`）は変えない。

## 実施状況（結論を先に）

- **3 セッション（n=15）を採り、規則どおりに判定した。** 結論は「fandhe 側の参照が効くが、vanilla の模擬では再現しない。機構は未検証」（P1 差あり・P2 差なし）。
- clear の差 0.062 ms は再現し、`textContent` の set の差は 0.029 ms [0.012, 0.041] だった。
- fandhe から行ノードの参照を外すと、set は 0.013 ms [−0.015, 0.035] 速くなる。差に占める割合は中央値 0.49 だが、範囲は −1.27〜2.00 と広く、「約半分」とは言い切れない。参照の枠数を保ったまま行ノードだけ外しても 0.014 ms 速くなるので、規則上の内訳は枠の量ではなく「行ノードを持つこと」になる。ただし、参照を差し替える仕事の副作用（ヒープや GC の状態）とは分けられていない（§61.5）。
- vanilla に同じ数の参照を足しても（配列・Map・WeakRef・externref テーブル）、差は出なかった。参照の保持だけでは説明できず、残りの原因と機構は **未検証**。
- 削減候補は 1 件を表に書いた（§61.6）。実装はしていない。

## 着手前に分かった食い違い

- issue が挙げる 0.033・0.029・0.034 ms と「§57」の出所は、未 push のローカルブランチ（`perf/4555-clear-stage-recheck`）の clear の再測定の報告で、main には無い。main の §57 は update の内訳、clear の節は §58（時間は未測定）。
- そのため (G)（差の再現）と (S)（段の帰属）の基準も、この報告のセッションの中で測り直して単独で成り立たせる設計にした。未マージの値を判定にも合算にも使わない。
- 規則を書く前に、未マージの値（n=15。外枠・組み立て方・JS 配列での参照保持を fandhe にそろえても約 0.029 ms の差が残る。配列保持の上乗せは約 0.005 ms）を読んでいる。しきい値は §58.1 のまま動かしていない。

## 61.1 判定規則（計測前に固定）

§58.1 を継承し、次を足す。

- **セッション**: 1 セッション 5 ラウンド、3 セッションを目標、試行は最大 5 回、間隔 20 分以上、静かさは `bench/quiet/`、待ちは 4 時間まで。2 セッション（n=10）でも判定する。2 未満なら時間の結論を書かず「未完・未検証」とし、手元機へは切り替えない。
- **差の判定**: `text_content` 区間のラウンドごとの対の差に、両側の正確な符号検定。p < 0.05 かつ中央値 +0.005 ms 以上を「差あり」、p < 0.05 かつ中央値 −0.005 ms 以下を「逆向き」、有意でないか中央値の絶対値が 0.005 ms 未満を「差なし」、0 の対を除いて n < 10 は undecided。「差あり」は正の向きだけを指す。(T) の階段は §58.1 のまま、正の向きの差だけを見る。
- **前提**: (G) が再現し、fandhe-timed − vanilla-timed が「差あり」のときだけ原因の結論を書く（「逆向き」では前提は成り立たない）。
- **主判定**（Holm 補正）: P1 = fandhe-timed − fandhe-norefs、P2 = vanilla-extable − vanilla-clone。

| P1 | P2 | 結論 |
|---|---|---|
| 差あり | 差あり | 参照の保持が原因の一部か全部。残り（fandhe-norefs − vanilla-clone）が差なしなら全部、差ありなら一部として残差を書く。逆向き・undecided なら、全部か一部かは未検証とする |
| 差あり | 差なし | fandhe 側の参照が効くが、vanilla の模擬では再現しない。機構は未検証 |
| 差なし | 差あり | 保持は vanilla では効くが、fandhe の差の原因とは言えない |
| 差なし | 差なし | 仮説は支持されない |
| どちらかが undecided | - | 未検証（逆向きより優先する） |
| どちらかが逆向き | - | 仮説と逆向きの差があると書き、原因の結論は書かない。機構は未検証 |

- **P1 が差ありのときの内訳**: fandhe-timed − fandhe-sharedref が差ありなら「行ノードを持つこと」、差なしなら「表の枠・ハンドルの量」。逆向き・undecided なら内訳は未検証とする。
- **補助判定**（補正なし。単独では原因と断定しない）: 持ち方（Map・WeakRef・externref テーブル − vanilla-clone）、ページ骨格（vanilla-page − vanilla-extable）、呼ぶ側と直前の仕事（fandhe-timed − fandhe-jsset）。「逆向き」は符号つきの値とともにそのまま書き、原因の結論は変えない。
- **境界**: ラウンドごとに「（fandhe-timed full の set の内側 − vanilla-timed marks の `text_content` 区間）÷（fandhe-timed marks の同区間 − vanilla-timed marks の同区間）」を出す。set の内側は、full の `text_content` 区間の分類 `clear`（`set_textContent` だけ）の時間の合計 ÷ 反復数とし、呼び出しが 1 反復 1 回でなければ集計を失敗させる。中央値が 0.8 以上なら、境界・glue は原因から外す。0.8 未満なら外せず、寄与は未検証とする。分母が 0 以下のラウンドは除き、残りが 10 未満なら undecided。前提が不成立なら割合だけを書いて判定しない。
- **部分的な説明**: 各要因について「説明できた量 ÷（fandhe-timed − vanilla-timed）」をラウンドごとに出し、中央値と範囲、残差を書く。要因どうしが重なりうるので割合は足し合わせない。
- **無効ラン**: §58.1 の条件を継承する。
- **安全面（数値より優先）**: 既定エスケープ・`BoundValue`・URL スキーム検証・属性 sink の再検証・型確認・前回値の保持・キー検証・fail-closed を弱める案は不採用。仕事を計測窓の外へ移す案と、Phase 17 までに採らなかった案（fastpath・dropfirst・deferdrop・解放のプール化・確保の集約・`Vec<Slot>` のインライン化）は候補に載せない。

## 61.2 構成（1 ラウンド 16 ラン、各 `--reps 100`、1 ラン 1 プロセス、ラウンド k で k−1 回転）

BASE は `b3a0d4b72`（固定）。パッチと手順は `bench/clear-stage-timing/`（README）。

| 構成 | モード | 内容と狙い |
|---|---|---|
| `fandhe-base` / `vanilla-base` | plain | (G) 差の再現 |
| `fandhe-timed` | marks・full | (S) 段の帰属。full で import の内側の時間を見る |
| `fandhe-norefs-timed` | marks | 行の生成後に `TemplateInstance` の `root` とスロットの参照を、ノードでも表の枠でもない値（`undefined`）に替える（診断専用） |
| `fandhe-sharedref-timed` | marks | 同じ参照をコンテナのハンドルの複製に替える。表の枠の数と解放の仕事は保ち、行ノードだけ持たない（診断専用） |
| `fandhe-jsset-timed` | marks | clear で、先に JS から `tbody` の `textContent` を空にし、続けて `bench_clear()` を呼ぶ（診断専用） |
| `vanilla-timed` | marks | 基準 |
| `vanilla-shape-timed` | marks | 外枠だけを fandhe にそろえる（(T) の階段で使う） |
| `vanilla-clone-timed` | marks | 外枠 + 組み立て方。参照なし（保持の比較の基準） |
| `vanilla-like-timed` | marks | + JS 配列で `tr` とテキスト 2 個を保持 |
| `vanilla-map-timed` / `vanilla-weakref-timed` / `vanilla-extable-timed` | marks | 保持の持ち方を Map・WeakRef・`WebAssembly.Table`（externref）に替える |
| `vanilla-page-timed` | marks | extable と同じ保持 + ページ骨格（`lang="ja"`・ボタン等）を fandhe にそろえる |
| `vanilla-like` | plain | 上のマークなし |

診断専用の構成は dist へ置く経路を作らず、削減候補には数えない（採らなかった dropfirst の再提案ではない）。norefs・sharedref は参照を捨てるので、更新では既存の行を一度 `clear` してから作り直す（clear の経路は変えない）。

## 61.3 結果

計測条件:

- 判定規則と計測・集計の道具は計測コミット `968f0e454` で固定し、計測の後に規則と処理を変えていない。構成確認用の `table-refs.mjs` だけは後から足した（時間の判定には使わない）。環境は `assets/clear-text-content-cause-4576/env.txt`。
- 2026-12-20 00:20〜03:19（JST）。試行 3 回がすべて有効で、捨てたラウンド・無効ランは 0 件（240 ラン）。成果物の sha256 は各セッションの前後で一致した。
- 計測の間は `events.log` の末尾だけを読み、計測値は開いていない。

### 決定的データ

create の後に externref テーブルが持つノードの数（`table-refs.txt`）。参照を外す構成は意図どおりだった。

| 構成 | 行の内側のノード | それ以外のノード |
|---|---|---|
| `fandhe-timed`・`fandhe-jsset-timed` | 3,000 | 10 |
| `fandhe-norefs-timed` | 0 | 10 |
| `fandhe-sharedref-timed` | 0 | 3,010 |
| `vanilla-extable-timed`・`vanilla-page-timed` | 3,000 | 0 |
| 他の vanilla（配列・Map・WeakRef はテーブルを使わない） | 0 | 0 |

create 後の DOM の形は、`vanilla-like` と `fandhe-base` が同じで、`vanilla-base` は外枠の空白テキスト 2 個と `tbody` の `id` だけが違う。

### 差の再現（G）と段の帰属（S）

- (G) fandhe-base − vanilla-base は 0.062 ms [0.046, 0.070]、正 15 / 負 0、p = 0.0001。再現した。
- (S) `text_content` の差は 0.029 ms [0.012, 0.041]、それ以外の段の差は 0.034 ms [0.032, 0.036]（`state_drop` 0.013、`row_drop` 0.021 など）。マーク構成どうしの op 差との残差は 0.000 ms。
- (T) 外枠・組み立て方・JS 配列での保持の 3 段はどれも差なし。fandhe-timed − vanilla-like の 0.027 ms [0.007, 0.035] が残る。

### 原因の判定

前提は成立した。値は `text_content` 区間の差（ms、中央値 [範囲]）。

| 検定 | 差 | 正/負 | p | 判定 |
|---|---|---|---|---|
| P1: fandhe-timed − fandhe-norefs | 0.013 [−0.015, 0.035] | 14/1 | 0.0020（Holm 後） | 差あり |
| P2: vanilla-extable − vanilla-clone | 0.001 [−0.004, 0.005] | 10/5 | 0.3018（Holm 後） | 差なし |
| 残り: fandhe-norefs − vanilla-clone | 0.017 [−0.008, 0.027] | 10/5 | 0.3018 | 差なし |
| 内訳: fandhe-timed − fandhe-sharedref | 0.014 [−0.000, 0.051] | 14/1 | 0.0010 | 差あり |
| 持ち方: vanilla-map − vanilla-clone | 0.002 [−0.003, 0.014] | 12/3 | 0.0352 | 差なし（0.005 ms 未満） |
| 持ち方: vanilla-weakref − vanilla-clone | 0.004 [−0.006, 0.008] | 11/4 | 0.1185 | 差なし |
| ページ骨格: vanilla-page − vanilla-extable | −0.000 [−0.013, 0.014] | 7/8 | 1.0000 | 差なし |
| 呼ぶ側: fandhe-timed − fandhe-jsset | −0.003 [−0.014, 0.009] | 4/11 | 0.1185 | 差なし |

- **結論（§61.1 の表）**: fandhe 側の参照が効くが、vanilla の模擬では再現しない。機構は未検証。
- **内訳**: 規則上は、行ノードを持つこと（表の枠・ハンドルの量ではない）。差し替えの副作用とは分けられていない（§61.5）。
- **説明できた割合**: 参照を外す 0.49 [−1.27, 2.00]、vanilla に同じ持ち方 0.05 [−0.21, 0.29]。
- **残り**: fandhe-norefs − vanilla-clone は有意でないので規則では「差なし」だが、中央値は 0.017 ms ある。差が無いことの証明ではなく、P2 が差なしなので「全部」とも結論しない。
- **境界**: 割合は 0.38 [−1.09, 2.15]、n 15。0.8 に届かず、境界・glue は原因から外せない（寄与は未検証）。

### 読み方の注意（計測後に書いた。判定は変えない）

- 境界の式は full と marks の別のランを引き算する。full の set の内側は中央値 0.471 ms で、marks の区間の 0.491 ms より短かった。full の中だけで見ると、区間（0.471 ms）と内側の差は約 0.001 ms しかない。割合が低いのは、境界が重いからではなく、ランの種類で set 自体の時間が変わったためかもしれない（未検証）。
- P1 のラウンドごとの差は、15 のうち 7 が 0.001〜0.013 ms、6 が 0.027〜0.035 ms（残り 2 つは 0.018 と −0.015 ms）に分かれ、セッションの中央値も 0.008・0.004・0.031 ms と揃わない。原因は調べていない。

## 61.4 手元で確かめたこと（時間の数値は載せない）

- 全パッチが BASE に当たり効きの印が付く（`spike.sh check`）。
- 追加した vanilla 側の 4 構成（map・weakref・extable・page）が esbuild でビルドできる。fandhe 側は計測機で wasm までビルドでき、全 16 ランが本番前のスモークで有効だった（時間は見ていない）。
- `aggregate.test.mjs` が結論の表の全行・逆向き・undecided・G 不成立・Holm・説明できた割合・境界の判定を合成データで確かめ、`validate-run.test.mjs`・`profile.test.mjs` と合わせて通る。

## 61.5 限界

- 参照を外す構成は、行の生成後に参照を差し替える仕事を足す。create・GC への副作用は測っておらず、判定は `text_content` 区間だけで行った。norefs と sharedref の効果が、参照そのものによるのか、差し替えで変わったヒープや GC の状態によるのかは分けられない（未検証）。
- vanilla の externref テーブルは JS から作ったもので、wasm のインスタンスが持つテーブルと同じ扱いになるとは限らない。P2 が差なしの理由は未検証。
- GC の補助計測（set の窓と重なる GC の時間と回数を trace で数える）は行っていない。
- 共有機なので、他の利用者の負荷を完全には除けない（`quiet.log` の busy は 186 行）。計測中の ssh は `events.log` の読み取り（00:53・01:32・02:18・03:15）だけだが、00:53 と 03:15 はランの最中に当たる。

## 61.6 削減候補

| 候補 | 見込める量 | 安全機構への影響 | 判断 |
|---|---|---|---|
| 行ごとに持つノードの参照を減らし、更新のときに束縛点を引き直す | clear の set で中央値 0.013 ms [−0.015, 0.035]（参照を全部外した診断構成の値。一部だけ減らした場合は未検証） | 今は生成時に確かめた参照を使い回す。引き直すなら、更新のたびにノードの種類と位置の確認をやり直し、形が違えば fail-closed で止める必要がある。確認を省く形は不採用。既定エスケープ・`BoundValue`・属性 sink の検証・キー検証は変えない | 実装しない。更新に走査と型確認が足され、create・update への悪影響は未検証。clear の差 0.062 ms を埋めきれず、得る量も小さい |

- ほかの候補は無い。vanilla の持ち方の比較（Map・WeakRef・externref テーブル）に差がなく、持ち方を替える案には根拠が無い。JS 側から set を呼ぶ構成（`fandhe-jsset`）も速くならなかった。
- 次の調査としては、trace で set と重なる GC を数える案がある。起票はユーザーの承認待ちとする。

## 61.7 再現手順

```bash
(cd bench/csr && npm ci --ignore-scripts)
bash bench/clear-stage-timing/spike.sh check
for t in bench/clear-stage-timing/*.test.mjs; do node "$t" || exit 1; done
# 計測機で
bash bench/clear-stage-timing/session.sh <出力ディレクトリ>
```

集計の再現は、`assets/clear-text-content-cause-4576/agg/` の JSONL を `session.sh` の末尾と同じ引数で `aggregate.mjs` へ渡す。参照の数は `node bench/clear-stage-timing/table-refs.mjs <dist>` で数える。

## 経過

- 2026-12-19 23:13 に計測機へ接続した。別 issue の計測が走っていたので、終わるまで待った。
- 計測の前（1 ランも採っていない時点）に §61.1 を直した。差の向きの扱い（「逆向き」）と、境界の式を足した。
- 未マージの clear の再測定を main へ入れるかは対象外で、ユーザーの判断に委ねる。
