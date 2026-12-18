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

### 53.2 実施状況（先に結論）

- **時間の結論は書けない（未完・未検証）**。共有計測機で採れた有効なセッションは 1 つ（5 ラウンド、n=5）で、§53.1 の下限（2 セッション、n=10）に届かない。試行 1 は他の利用者の負荷で全ラウンドが静かさに当たって捨てられ（`ROUND_DISCARD` 5 回、`SESSION_DISCARD`）、試行 2 が採れ（`SESSION_OK`）、試行 3 の前で待ちの上限 4 時間を超えて `GATE_ABORT`（`UNVERIFIED`）になった。規則どおり手元機へは切り替えていない
- n=5 の符号検定は全対が同符号でも p = 0.0625 で、p < 0.05 に届かない。このため下の数値は **参考値（中央値と範囲）** として示し、(G)「再現した／しない」・(L) の帰属は判定しない（`aggregate.mjs` も n < 10 では `undecided` を返す）
- 受け入れ条件 1（段ごとの時間）は、参考値の形でのみ埋まった（規則上の確定ではない）。条件 2（layout の差の原因）は、外枠・ページ骨格の差で説明する根拠は参考値でも得られなかったが、原因の特定には至らず「未検証」。条件 3（製品コード・配布物を変えない）は満たした
- 決定的なデータ（カウンタ・DOM の形）は新 BASE で採り直し、確定した。`layout-probe` は静かな状態を得られず未実施（補助であり、判定に使わない）

### 53.3 計測条件

- BASE は `41fc0aff3a990787ceb4464443a880ad119c93f4`。環境は `assets/create-stage-layout-4554/env.txt`（Apple M4・macOS 27.0.1・Chrome 155・wasm-bindgen-cli 0.2.127・wasm-opt 116・node 24.21.0）。ビルドは 1 回（`build-sha.txt`）で、試行 2 の前後の sha256 は一致した（`SHA_OK`）
- 共有機は同じ時間帯に他の利用者と兄弟イシューの計測も走り、静かさの待ちが合計 3 時間を超えた。静かさは `bench/quiet/` の規則で判定した（`quiet.log` に規則・当たり・CPU% だけを残し、名前は含めない）
- 無効ランは 0 件。全 65 ランで `rows_ok`・`escape_ok` は真、fandhe-timed の full で `unclassified` は 0 件、marks の恒等式は 1% 以内（`validate-run.mjs`）
- `vanilla-shape`・`vanilla-page` は `index.html` だけが `vanilla-base` と違うため、bundle の sha256 は同じになる。構成の取り違えは、版数の印と dom-shape（下）で確かめた

### 53.4 決定的なカウンタと DOM の形（BASE `41fc0aff3`）

1 create あたり（1,000 行、`counters-*.json`）。

| 項目 | fandhe | vanilla |
|---|---|---|
| DOM 呼び出し合計 | 10,002 | 8,003 |
| cloneNode / createElement | 1,000 / 0 | 0 / 3,000 |
| appendChild | 1,000 | 3,001 |
| firstChild / nextSibling / nodeType（読み取り） | 3,000 / 1,000 / 2,000 | 0 |
| nodeValue / textContent の書き込み | 2,000 | 2,001 |
| Rust の確保 / 解放 / 再確保 | 5,008 / 1,004 / 1,008 | – |

- §50.7 の時点は行あたり確保 8・再確保 2 だった。#4548 などで確保は 5、再確保は 1 に減り、これが実測で初めて確かめられた。`alloc-x8` は 1 行あたり `Vec<Slot>` と `String` の確保・解放を 7 回余分に行う近似で、再確保は含まない（上限の目安）
- dom-shape（`#bench-table` の形）: `vanilla-shape`・`vanilla-page` は fandhe-base と同じ（`--diff` が同一）。`vanilla-base`・`vanilla-clone` は fandhe-base と、`table` 直下の空白テキスト 2 個（テキスト数 2,000 対 2,002）と `tbody` の `id` だけが違う。行（`tr`・`td`・テキスト）の形は 3 者で同じ

### 53.5 結果（参考値。1 セッション・n=5、判定に使わない）

表の値は 1 op あたりの ms で、中央値 [範囲]。

**差の再現（G）の参考**: create_op は fandhe-base − vanilla-base = 0.734 [0.719, 0.749]、5 ラウンドとも正。create の layout_ms は 0.217 [0.169, 0.257]、5 ラウンドとも正（§44 の約 0.3 ms、§52.3 の 0.2 ms と同じ向き）。

**段の帰属（S）**（マーク。fandhe は 12 区間、vanilla は 7 区間）:

| 段 | fandhe | vanilla | 差 |
|---|---|---|---|
| 状態の生成 | 0.023 | 0.012 | 0.011 |
| 行の実体化（`rows_build` / `build`） | 1.106 [1.097, 1.117] | 0.458 [0.448, 0.464] | 0.648 [0.640, 0.667] |
| コンテナへの挿入（`insert` / `append`） | 0.132 | 0.127 | 0.003 |
| 固定費（その他の区間） | 0.066 | 0.004 | 0.062 |

マーク構成どうしの op 差との残差は 0.000 ms で、差の説明は済んでいる。op 差の約 88%（0.648 / 0.734）は「行の実体化」にあり、挿入には差がない（§50 の見立てと合う）。固定費の 0.062 ms は `validate`（キー検証 0.036）・`reconcile_pre`・`post` などで、fandhe 側にしかない。

**create_op の 6 段（full。時間はラッパー込みの上限、Rust のみは推定）**:

| 段 | ms | 補助（増幅の傾き `(x8 − base) / 7`） |
|---|---|---|
| テンプレートの複製（`cloneNode` 1,000 回） | 0.288 [0.281, 0.293] | clone-x8: 0.208 [0.200, 0.216] |
| 束縛点の解決（走査 + 型確認 7,000 回） | 0.776 [0.772, 0.784] | resolve-x8: 0.187 [0.184, 0.193] |
| 値の書き込み（2,000 回） | 0.515 [0.499, 0.537] | write-x8: 0.208 [0.202, 0.241]（文字列の受け渡し込み） |
| fragment への追加（`appendChild` 1,000 回） | 0.182 [0.181, 0.183] | – |
| コンテナへの挿入（1 回） | 0.131 [0.129, 0.132] | – |
| Rust のみ（推定） | 1.036 [1.030, 1.075] | alloc-x8: 0.015 [0.012, 0.019] |

- full の import 時間（複製・解決・書き込み・追加の合計 1.761 ms）は、plain の `rows_build` 全体（1.106 ms）を超える。ラッパーの時間が各呼び出しに乗るためで、full の時間は絶対値ではなく **段の大きさの順序** としてだけ読む。「Rust のみ」は同じ理由で信頼できず、確定した値としては使わない
- 増幅の傾きは、段が 1 op に占める費用の上限の目安である。`call-x8`（境界の固定費。引数なしと `&str` を渡す no-op を束縛ごとに 1 組）は 0.188 [0.184, 0.201]、`write-x8` は 0.208 で、文字列の受け渡しの上乗せは約 0.02 ms にとどまる。境界を 1 回越える費用は、`call-x8` から約 47 ns（0.188 ms ÷ 4,000 呼び出し）
- 傾きの合計（複製 0.208 + 解決 0.187 + 書き込み 0.208 = 0.603 ms）と追加・Rust 側の管理で、`rows_build` の 1.106 ms の大半が占められる。fandhe − vanilla の差 0.648 ms のうち、vanilla の `createElement` 3,000 回 + `textContent` 2,000 回の 0.458 ms と比べると、fandhe の境界越え（約 11,000 回）と型確認が増分の主因という見立てになる（参考）

**組み立て方と境界の分離（V）の参考**: `vanilla-clone − vanilla-base` は op 0.081 [0.069, 0.094]（複製と走査そのものの費用は小さい）。`fandhe-base − vanilla-clone` は op 0.648 [0.636, 0.668]。差の大半は DOM の組み立て方ではなく、wasm の境界・Rust の管理に属する。

### 53.6 layout の差の原因（L）

参考値（n=5、判定に使わない）:

| 対（layout_ms） | 中央値 [範囲] | 符号 |
|---|---|---|
| `vanilla-shape − vanilla-base`（表の外枠） | 0.043 [−0.059, 0.064] | 正 4・負 1 |
| `fandhe-base − vanilla-shape` | 0.186 [0.164, 0.228] | 正 5 |
| `vanilla-page − vanilla-shape`（ページ骨格） | −0.035 [−0.043, 0.081] | 正 2・負 3 |
| `fandhe-base − vanilla-page` | 0.200 [0.131, 0.236] | 正 5 |
| `vanilla-clone − vanilla-base`（組み立て方） | 0.076 [−0.087, 0.119] | 正 4・負 1 |
| `fandhe-base − vanilla-clone` | 0.142 [0.123, 0.257] | 正 5 |

- 外枠をそろえた `vanilla-shape` は fandhe との差を縮めず（0.186）、ページ骨格まで寄せた `vanilla-page` も同様（0.200）。ともに向きが揃っているのは fandhe 側の 5 ラウンドだけで、外枠・ページ骨格の差は符号が割れ、大きさも 0.05 ms 前後に収まる。**表の外枠・ページ骨格の差では、0.2 ms 前後の差を説明できない**（n=5 の参考であり、規則上の判定ではない）。DOM の形（§53.4）は、vanilla-shape と fandhe-base で同じなので、形そのものでも説明できない
- 組み立て方（複製と走査）は 0.076 で範囲が負にまたがり、同様に主因とは読めない。差は op の外で、fandhe の 5 ラウンドの正の符号が揃っているのは、op の内側の作業量、または op の後の処理（wasm 側の割り当てやメモリの伸長、JS 側の GC の時機、style の無効化の仕方）に由来する仮説に向く。いずれも未検証で、`layout-probe` による RecalcStyle / Layout の回数と時間の比較（静かな状態での再実行）が次の切り分けになる
- したがって (L) の結論は「**外枠・ページ骨格・組み立て方では説明できない可能性が高いが、n=5 のため判定せず、原因は未検証**」とする

### 53.7 削減候補

見込みは §53.5 の参考値（増幅の傾き・段の大きさ）に基づく。判定は「上限の目安」であり、2 セッション（n=10）の再実行まで確定しない。安全機構への影響は、実装（`crates/wasm-client/src/template_dom.rs`・`template_list.rs`・`template_slot.rs`・`key_list.rs`）を読んで判定した。

| 候補 | 対応 | 見込み時間（参考） | 判定 | 安全機構への影響 |
|---|---|---|---|---|
| 複製の方法（`cloneNode` 以外、`importNode`・`createElement` 組み立て等） | #4557 | clone-x8 0.208。ただし `cloneNode` は 1 行 1 回で、vanilla は `createElement` 3,000 回。置き換えで減る見込みは示せない | 見込み小（置き換え案は未検証） | なし（雛形は固定、書き込みは `BoundValue` 経由のまま） |
| `find_slot_at`・`needs_write` の重複の除去 | #4558 | 上限のみ（`bookkeep-x8` 未実装）。Rust 管理の費用は `rows_build` 1.106 から境界・DOM の費用を引いた残りに含まれ、値は推定できない | 上限のみ（未検証） | 前回値の保持と再検証を外す形は不採用。呼び出しの重複の除去だけなら影響なし |
| 残る再確保（Slot の Vec・prev_buf の伸長） | #4559 | alloc-x8 0.015（確保・解放の対。再確保は含まない）。確保 5・再確保 1 / 行 | 見込み小（create_op の約 1〜2%） | なし（前回値は保持したまま、容量の見積もりだけを変える） |
| 境界の呼び出し回数（解決の `firstChild` 3,000・`nextSibling` 1,000・`nodeType` 2,000・`instanceof` を含む型確認） | – | resolve-x8 0.187、call-x8 0.188（1 回約 47 ns） | 走査は最短で削減不可。`nodeType` の確認を省く案は不採用 | 型確認（`typed`）の省略は fail-closed を弱める |
| 文字列の受け渡し（UTF-8 から UTF-16 への変換） | – | write-x8 − call-x8 ≈ 0.02 | 見込み小 | `BoundValue` を迂回する直接書き込みは不採用 |
| fragment への追加と挿入 | – | 挿入の差は 0.003。追加 1,000 回は vanilla の 1/3 | 削減余地なし | なし |
| 固定費（`validate` 0.036 ほか、fandhe にしかない区間の合計 0.062） | – | 差 0.734 の約 8%（create は前回のキー列が空なので検証が走る） | 参考。キー検証を外す案は不採用 | キー検証・fail-closed を弱める案は不採用 |
| op の外の差（layout 0.2 ms 前後） | – | 差の大きさは 0.2 ms 前後（参考）で、原因は未検証 | 原因は未検証 | – |

型確認（`typed`）・前回値の保持・`checked`・属性 sink の再検証・キー検証を外すことでしか得られない分は「不採用」。仕事を窓の外へ移すだけの案も採らない。新しい候補は本節では起票しない。

### 53.8 限界

- **有効なセッションが 1 つ（n=5）で、有意性を判定できない**。差の向きと大きさの目安としてだけ読む
- 共有機で、静かさの規則を満たした区間でも他の利用者の負荷が残る。試行 1 が全ラウンド静かさで捨てられたことは、この機の再実行に長い待ちが要ることを示す
- 増幅 x8 は JIT・キャッシュ・GC の状態が本番と違い、傾きは上限の目安。full の時間はラッパー込みで上限、Rust のみは推定。`bookkeep-x8` は未実装
- `vanilla-page` の script は classic で、fandhe は module のまま（preload も違う）。layout に関係しない前提でそろえていない
- 同じ日の 1 回のビルドでの計測で、別日・再ビルドは含まない。paint と P/E コアの配置は測らない
- `layout-probe.mjs` は未実施

### 53.9 再現手順

```bash
(cd bench/csr && npm ci --ignore-scripts)
bash bench/create-stage-timing/spike.sh check
for t in bench/create-stage-timing/*.test.mjs; do node "$t"; done
# 共有計測機（使用中でないことを uptime・ps で確かめてから）。BENCH_CHROMIUM と pin の wasm-bindgen / wasm-opt を設定済みであること
bash bench/create-stage-timing/session.sh <出力ディレクトリ>   # 13 ラン × 5 ラウンド × 3 セッション
BENCH_ALLOC_COUNTER=1 bash bench/csr/fandhe/build.sh && node bench/csr/run_counters.mjs --framework fandhe
node bench/csr/build.mjs --framework vanilla && node bench/csr/run_counters.mjs --framework vanilla
node bench/create-stage-timing/dom-shape.mjs bench/.tmp/create-stage-timing/vanilla-shape --out shape.json
node bench/create-stage-timing/dom-shape.mjs --diff shape-fandhe-base.json shape.json
node bench/create-stage-timing/layout-probe.mjs bench/.tmp/create-stage-timing/fandhe-base --reps 30   # セッションの後、静かな状態で別に
```

2 セッション以上を採れたら、`agg/aggregate.md` の (G)(S)(L) を判定として §53.5・§53.6 を確定し、§50.5・§50.6 の空欄を埋める。

### 53.10 生データ

`assets/create-stage-layout-4554/`: `counters-fandhe.json`・`counters-vanilla.json`・`dom-shape-*.json`（5 構成）・`env.txt`・`README.txt`・`raw/`（試行 2 の全 65 ランの JSONL・`events.log`・`quiet.log`・`build-sha.txt`）・`agg/`（構成別の連結 JSONL と `aggregate.md`）。

### 53.11 計測の経過

判定規則（§53.1）は最初の計測より前のコミットで固定し、変えていない。計測後に変えたのは `aggregate.mjs` の n < 10 での `undecided` 表示だけで、規則の式・しきい値は変えていない。共有機の使用中の時間が長く、試行 1 は全ラウンド静かさに当たって捨て、試行 2 の 1 セッションを採り、試行 3 は待ちの上限で打ち切った。
