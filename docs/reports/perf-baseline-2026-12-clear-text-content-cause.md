# §61 clear の `textContent` の差の原因を調べる（#4576）

CSR の clear は、fandhe が vanilla より約 0.06 ms 遅く、差は `clear_op` の中だけにある（§59）。差の約半分は `tbody` の `textContent` を空にする 1 回の set の時間差で、原因は分かっていない。
仮説は「WASM 側が行の DOM ノードへの参照を持ち続けていることが、ノードの切り離しを遅くしている」。vanilla に参照を足す実験と、fandhe から参照を外す実験の両側で調べる計測の道具と判定規則を、計測の前に固定する。製品コード（`crates/*`）・配布物（`templates/`・`examples/`）は変えない。

## 実施状況（結論を先に）

- **時間の計測は未実施（未検証）**。共有計測機（Mac mini）には ssh で接続できることを確かめた。規則を固定した時点では、同じツリーの別 issue の計測が走っていたので、終わるのを待っている。判定規則（§61.1）により手元機へは切り替えていない。
- **原因は判定していない。** 仮説（参照の保持が原因）は支持も棄却もされていない。この報告の数値の欄はすべて「未測定」で、手元のスモークの値は載せない。
- **削減候補は無い。** 原因が決まっていないため、候補表（§61.6）は空とし、理由を書く。
- 今回できたのは、規則どおりに判定できる道具の整備と、その規則の固定（§61.1・§61.2）。残りは計測機でのビルドの確認と計測。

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

## 61.3 決定的データ・(G)(S)・原因

未測定。

## 61.4 手元で確かめたこと（時間の数値は載せない）

- 全パッチが BASE に当たり効きの印が付く（`spike.sh check`）。
- 追加した vanilla 側の 4 構成（map・weakref・extable・page）が esbuild でビルドできる。fandhe 側の norefs・sharedref は `cargo check --target wasm32-unknown-unknown` が通る（pin の `wasm-bindgen` が手元に無いため wasm までのビルドは未確認）。
- `aggregate.test.mjs` が結論の表の全行・逆向き・undecided・G 不成立・Holm・説明できた割合・境界の判定を合成データで確かめ、`validate-run.test.mjs`・`profile.test.mjs` と合わせて通る。

## 61.5 限界

- 時間は未測定。参照を外す構成が行の生成後に仕事を足すため、create・GC への副作用は判定に使わず（判定は `text_content` 区間のみ）、計測時に限界として書く。
- GC の補助計測（set の窓と重なる GC の時間と回数を trace で数える）の道具は作っていない。計測時に必要なら別途追加する。
- 表の使用枠数（参照を外した構成が意図どおりかの確認）と dom-shape は計測時に採る。

## 61.6 削減候補

候補は無い。原因が決まっていないため、安全機構への影響を評価できる案が立たない。参照の保持が原因と判定された場合の例は「保持する参照を減らし、更新時に束縛点を引き直す」案（型確認を毎回やり直す条件つき。create・update への悪影響は未検証）で、実装はせず、起票が要るものはユーザーの承認待ちとして記録する。

## 61.7 再現手順

```bash
(cd bench/csr && npm ci --ignore-scripts)
bash bench/clear-stage-timing/spike.sh check
for t in bench/clear-stage-timing/*.test.mjs; do node "$t" || exit 1; done
# 計測機で
bash bench/clear-stage-timing/session.sh <出力ディレクトリ>
```

## 経過

- 2026-12-19 23:13 に共有計測機へ ssh で接続できた。別 issue の計測が走っていたので、このスパイクの計測は始めていない。規則により手元機へは切り替えていない。
- 計測の前（1 ランも採っていない時点）に §61.1 を直した。差の向きの扱い（「逆向き」）と、境界の式を足した。
- 未マージの clear の再測定を main へ入れるかは対象外で、ユーザーの判断に委ねる。
