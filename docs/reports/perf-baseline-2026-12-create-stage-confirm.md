# 性能の再ベースライン（2026-12）: create_op の段分解を 3 セッションで確定させる（§60）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) の分割先で、§60 を収める。他の節の所在は同ファイルの索引で引く。§53（[`perf-baseline-2026-12-create-stage-layout.md`](perf-baseline-2026-12-create-stage-layout.md)）は有効なセッションが 1 つ（n=5）で「未完・未検証」だった。本節は同じ道具（`bench/create-stage-timing/`）を、今の main で 3 セッション回して確定させる。§1〜§59 の数値と判定は書き換えない。

## 60. create_op の段分解（§53）を今の main で 3 セッション測って確定させる（#4572）

### 60.1 判定規則（計測値を見る前に固定する）

§53.1 を引き継ぎ、次を変える・足す。ここに書いた規則は、最初の計測の開始より前のコミットで固定し、計測後に変えない。

- **BASE**: `a0e174ce75f28e77f83f51f2190abda030edbd7f`（main。#4564 の `apply_slot` の重複除去と #4565 の容量の見積もりを含む）。`call-x8`・`write-x8` は #4564 で文脈行がずれたため作り直した（計測の意味は変えない）。他のパッチは当たることを `spike.sh check` で確かめ、`create-marks` はマーク 7・8 が行ループを、8・9 が `insert_before` を挟むことを差分で確かめた。計測の途中で main が進んでも追わず、差だけを記録する
- **構成**: 1 ラウンドは 14 ラン。§53 の 13 ランに、plain の `fandhe-callnoargx8`（束縛ごとに引数なしの `noop()` を 2 回 × 7 回余分に呼ぶ）を足す。順はラウンド k で k−1 回転させる。各ランは `--reps 100`・1 ラン 1 プロセス
- **セッション**: 5 ラウンドを 1 セッションとし、3 セッションを採る。間隔は 20 分以上、試行は通算 5 回まで。2 セッションなら n=10 で判定し、2 未満なら時間の結論を書かず「未完・未検証」とする。手元機へは切り替えない
- **待ちの上限**: 1 回の起動で 4 時間。上限に達した時点で有効なセッションが 2 未満なら、同じビルド・同じ出力先で 1 回だけ起動し直してよい（新しい 4 時間、試行番号は続き）。起動し直すかは静かさとセッション数だけで決め、計測値では決めない
- **データの扱い**: §53 の n=5 は BASE も wasm も違うので合算しない
- **引き継ぐもの**: 静かさは `bench/quiet/` の規則。無効ラン・(G)・(V)・(L)・(C)・安全面は §53.1 のまま
- **(S) 段の差の判定**: marks の 4 段（状態の生成・行の実体化・挿入・固定費）ごとに、fandhe − vanilla の対の差へ両側の正確な符号検定をかける。p < 0.05 かつ中央値の絶対値が 0.014 ms 以上を「差あり」とする
- **(S) create_op の 6 段**: full の時間はラッパー込みなので、大きさの順序だけを読む。段の費用は増幅の傾き（上限の目安）で書く
- **(S) 参考値**: `rows_build − (clonex8 + resolvex8 + writex8 の傾き)` を「残り（fragment への追加と Rust の管理）」として出す。`alloc-x8` は resolve と重なるので引かない
- **(B) 境界の呼び出しの費用**: ラウンドごとに計算し、中央値と範囲を出す

| 記号 | 定義 |
|---|---|
| c0（引数なし 1 回） | `callnoargx8` の傾き ÷ 4,000 |
| cs（文字列 1 回） | `callx8` の傾き ÷ 2,000 − c0 |
| N0・Ns | full の `cn_sum` から読む。N0 は clone・resolve・insert の合計、Ns は write |
| 下限の目安 | `(N0 × c0 + Ns × cs)` ÷ op 差（`fandhe-base − vanilla-base`） |
| 上限の目安 | `(fandhe-base − vanilla-clone)` ÷ op 差 |

  - 下限の目安とする理由: no-op には、DOM ノードの戻り値をハンドルへ載せる費用と、例外を捕まえる包みの費用が入らない
  - 上限の目安とする理由: Rust の管理の費用も含む
  - 読み方は次の順で決める（`aggregate.mjs` の `boundaryShare`）
    1. n < 10、(G) で op 差が再現しない、どちらかの傾きが有意でない、または cs の中央値が 0 以下なら「未検証」
    2. 下限の範囲の下端が 50% 以上なら「過半を占める」
    3. 上限の範囲の上端が 50% 未満なら「半分に満たない」
    4. それ以外は「下限〜上限の範囲」とだけ書き、過半かどうかは未検証とする
- **layout-probe は採らない**: layout の差の切り分けは別イシュー（#4573）の範囲
- **安全面（数値より優先）**: §53.1 を継承する。既定エスケープ・`BoundValue`・URL スキーム検証・属性 sink の再検証・型確認・前回値の保持・キー検証・fail-closed のどれかを弱める案は「不採用」。Phase 17 までに採らなかった案は候補に載せない

### 60.2 実施状況（先に結論）

- **有効なセッションを 3 つ採り（各 5 ラウンド、n=15）、create_op の段ごとの時間を判定できた**。無効ランは 0 件。セッション 2 のラウンド 1 だけ静かさに当たって捨て、同じセッションの中で採り直した（`ROUND_DISCARD`・`ROUND_RETRY`）。待ちの上限（4 時間）には達していない
- create_op の差 0.726 ms の約 92%（0.670 ms）は「行の実体化」にある。挿入（0.003 ms）と状態の生成（0.012 ms）に差はなく、固定費の 0.063 ms（約 9%）は fandhe にしかない区間（`validate` 0.036 ほか）である
- 境界の呼び出しの費用が op 差に占める割合は、**下限の目安 29.0% [28.1%, 34.1%]、上限の目安 87.9% [87.0%, 90.1%]**。判定は「範囲」で、**過半かどうかは未検証**
- §53 の「1 回約 47 ns × 約 11,000 回」という計算は支持されない。引数なしの no-op は 1 回約 3.4 ns（c0）、文字列を 1 つ渡す no-op は 1 回約 89 ns（cs）で、47 ns はこの 2 つの平均に当たる値だった。引数なしの no-op で見た呼び出しそのものの費用は小さい。node のハンドル化と例外の包みを含む、node の受け渡しの実費は **未検証**
- layout の差（0.215 ms）は再現し、(L) は「外枠・ページ骨格・組み立て方では説明できない（原因は未検証）」。切り分けは #4573 へ渡す
- 製品コード・配布物は変えていない

### 60.3 計測条件

- BASE は `a0e174ce75f28e77f83f51f2190abda030edbd7f`（wasm-client 0.14.3 / wasm-full 0.61.3）。環境は `assets/create-stage-confirm-4572/env.txt`（Apple M4・macOS 27.0.1・Chrome 155・wasm-bindgen-cli 0.2.127・wasm-opt 116・node 24.21.0）で、§53 の環境と同じ。`BENCH_SKIP_WASM_OPT`・`BENCH_ALLOC_COUNTER` は時間の計測では立てていない
- ビルドは 1 回（`build-sha.txt`）で、3 セッションとも前後の sha256 が一致した（`SHA_OK`）。試行は 3 回（`SESSION_OK` 3 回）で、起動し直しは使っていない
- 経過は 2026-12-19 18:08〜22:09（JST）。セッション間は 21 分（`GAP`）。共有機は他の利用者の負荷で静かさに当たることがあり（`quiet.log` の `busy` 214 行）、セッション 2 の前で待ちが長くなった。静かさは `bench/quiet/` の規則で判定し、`quiet.log` には規則・当たり・CPU% だけを残した
- 全 210 ラン（14 ラン × 5 ラウンド × 3 セッション）で `rows_ok`・`escape_ok` は真、fandhe-timed の full で `unclassified` は 0 件、marks の恒等式は 1% 以内（`validate-run.mjs`）。`vanilla-shape`・`vanilla-page` は `index.html` だけが `vanilla-base` と違い bundle の sha256 は同じなので、構成は版数の印と dom-shape で確かめた
- 計測の間、手元からは約 10 分おきに `events.log` の末尾だけを読み、`raw/` の計測値は開いていない

### 60.4 決定的なカウンタと DOM の形（BASE `a0e174ce7`）

1 create あたり（1,000 行、`counters-*.json`）。

| 項目 | fandhe | vanilla |
|---|---|---|
| DOM 呼び出し合計 | 10,002 | 8,003 |
| cloneNode / createElement | 1,000 / 0 | 0 / 3,000 |
| appendChild | 1,000 | 3,001 |
| firstChild / nextSibling / nodeType（読み取り） | 3,000 / 1,000 / 2,000 | 0 |
| nodeValue / textContent の書き込み | 2,000 | 2,001 |
| Rust の確保 / 解放 / 再確保 | 5,008 / 1,004 / 11 | – |

- DOM 呼び出しと確保・解放の数は §53.4 と同じ。**再確保は 1,008 から 11 に減った**（#4565 の容量の見積もり。決定的な値）。時間への効果の判定は #4574 の範囲で、本節では判定しない
- dom-shape: `vanilla-shape`・`vanilla-page` は fandhe-base と同じ（`--diff` が `same`）。`vanilla-base`・`vanilla-clone` は `table` 直下の空白テキスト 2 個と `tbody` の `id` だけが違い、行の形は同じ

### 60.5 結果（3 セッション・n=15。判定に使う）

表の値は 1 op あたりの ms で、中央値 [範囲]。符号は fandhe 側が大きいラウンドの数。出典は `assets/create-stage-confirm-4572/agg/aggregate.md`。

**差の再現（G）**: create_op は fandhe-base − vanilla-base = 0.726 [0.716, 0.748]、正 15 / 負 0、p = 0.0001。**再現した**。create の layout_ms は 0.215 [0.145, 0.288]、正 15 / 負 0、p = 0.0001。op の外の差も再現した。

**段の帰属（S）**:

| 段 | fandhe | vanilla | 差 | 正/負 | 判定 |
|---|---|---|---|---|---|
| 状態の生成 | 0.023 | 0.012 | 0.012 [0.010, 0.012] | 15/0 | 差なし（0.014 ms 未満） |
| 行の実体化（`rows_build` / `build`） | 1.119 [1.093, 1.147] | 0.450 [0.444, 0.473] | 0.670 [0.620, 0.702] | 15/0 | **差あり** |
| コンテナへの挿入（`insert` / `append`） | 0.131 | 0.128 | 0.003 [0.002, 0.005] | 15/0 | 差なし |
| 固定費（その他の区間） | 0.068 | 0.004 | 0.063 [0.062, 0.067] | 15/0 | **差あり** |

マーク構成どうしの op 差との残差は 0.000 ms で、差の説明は済んでいる。固定費は `validate` 0.036・`post` 0.020・`reconcile_pre` 0.007 などで fandhe 側にしかない。

**create_op の 6 段（full。時間はラッパー込みの上限、Rust のみは推定）**:

| 段 | ms | 補助（増幅の傾き `(x8 − base) / 7`。上限の目安） |
|---|---|---|
| テンプレートの複製（`cloneNode` 1,000 回） | 0.284 [0.277, 0.296] | clone-x8: 0.207 [0.199, 0.261] |
| 束縛点の解決（走査 + 型確認 7,000 回） | 0.779 [0.760, 0.799] | resolve-x8: 0.186 [0.179, 0.190] |
| 値の書き込み（2,000 回） | 0.514 [0.494, 0.537] | write-x8: 0.205 [0.196, 0.219]（文字列の受け渡し込み） |
| fragment への追加（`appendChild` 1,000 回） | 0.182 [0.178, 0.187] | – |
| コンテナへの挿入（1 回） | 0.131 [0.130, 0.133] | – |
| Rust のみ（推定） | 1.035 [1.013, 1.069] | alloc-x8: 0.014 [0.011, 0.016] |

- full の import 時間の合計（複製・解決・書き込み・追加で 1.759 ms）は、plain の `rows_build`（1.119 ms）を超える。ラッパーの時間が各呼び出しに乗るためで、full の時間は **段の大きさの順序** としてだけ読む（解決 > 書き込み > 複製 > 追加）。「Rust のみ」も同じ理由で確定値として使わない
- 段の費用は傾きで書く。複製 0.207・解決 0.186・書き込み 0.205 の合計は 0.598 ms で、`rows_build` の 1.119 ms との残り（fragment への追加と Rust の管理）は **0.524 [0.438, 0.552] ms**。傾きは上限の目安なので、残りは下限寄りの値である

**組み立て方と境界の分離（V）**: `vanilla-clone − vanilla-base` は op 0.087 [0.073, 0.096]（複製と走査そのものの費用は小さい）。`fandhe-base − vanilla-clone` は op 0.639 [0.633, 0.665]。差の大半は DOM の組み立て方ではなく、wasm の境界・Rust の管理に属する。

**境界の呼び出しの費用（B）**:

| 項目 | 値 |
|---|---|
| c0（引数なし 1 回） | 3.4 [2.2, 4.1] ns |
| cs（文字列 1 回） | 89.3 [84.2, 105.3] ns |
| N0（clone・resolve・insert の呼び出し数）/ Ns（write） | 9,002 / 2,000 |
| 傾きの検定 | 引数なし・文字列とも p = 0.0001（正 15 / 負 0） |
| 下限の目安（op 差に占める割合） | 29.0% [28.1%, 34.1%] |
| 上限の目安（op 差に占める割合） | 87.9% [87.0%, 90.1%] |
| 判定（§60.1 の順 4） | 範囲。**過半かどうかは未検証** |

- 読み方: 下限の下端は 50% に届かず、上限の上端は 50% を超えるので、規則どおり範囲だけを書く。下限は戻り値のハンドル化と例外の包みの費用を含まない no-op に基づくので、実際の境界の費用はこれより大きい。上限は Rust の管理の費用を含む
- 下限の目安の中の内訳（実際の境界の費用の内訳ではない）は、文字列の書き込み 2,000 回（`Ns × cs` ≈ 0.179 ms、op 差の約 25%）が大半で、node を受け渡す 9,002 回（`N0 × c0` ≈ 0.031 ms、約 4%）は小さい。c0 は node のハンドル化と例外の包みを含まないので、node の受け渡しの実費が小さいとは言えない（未検証）
- **§53 の見立ての検証**: §53 は `call-x8` の傾きを 4,000 回で割った約 47 ns を 1 回の費用とし、約 11,000 回へ掛けて境界の費用が増分の主因と見立てた（参考）。`call-x8` は引数なしと文字列付きの no-op を 1 回ずつ呼ぶので、傾きを 2,000 回で割った約 93 ns は 2 つの呼び出しの合計（c0 + cs）で、47 ns は約 3.4 ns（c0）と約 89 ns（cs）の平均に当たる。1 回の費用は呼び出しの種類で大きく違うので、47 ns を約 11,000 回へ一律に掛ける計算は **支持されない**。引数なしの no-op の値だけなら 11,000 回で約 0.04 ms（op 差の約 5%）だが、no-op はハンドルの生成・例外の包みを含まず、V8 が空の呼び出しを軽く扱う可能性もあるので、c0 は下限寄りの値である。境界の呼び出しの回数が増分の主因かどうかは **未検証**

### 60.6 layout の差の原因（L）

| 対（layout_ms） | 中央値 [範囲] | 符号 | p |
|---|---|---|---|
| `vanilla-shape − vanilla-base`（表の外枠） | −0.018 [−0.098, 0.129] | 正 6・負 9 | 0.6072 |
| `fandhe-base − vanilla-shape` | 0.218 [0.140, 0.289] | 正 15 | 0.0001 |
| `vanilla-page − vanilla-shape`（ページ骨格） | 0.001 [−0.100, 0.131] | 正 8・負 7 | 1.0000 |
| `fandhe-base − vanilla-page` | 0.188 [0.054, 0.289] | 正 15 | 0.0001 |
| `vanilla-clone − vanilla-base`（組み立て方） | 0.036 [−0.008, 0.098] | – | 0.0010 |
| `fandhe-base − vanilla-clone` | 0.167 [0.078, 0.255] | 正 15 | 0.0001 |

- 判定は **`unexplained`**。外枠とページ骨格の差は有意でなく、`fandhe-base` との差を縮めない。組み立て方（複製と走査）は有意だが 0.036 ms で、0.05 ms のしきい値に届かない。DOM の形（§60.4）は `vanilla-shape` と fandhe-base で同じなので、形でも説明できない
- 差は op の外で、fandhe 側の 15 ラウンドの符号が揃う。原因の仮説（wasm 側の割り当てやメモリの伸長、JS 側の GC の時機、style の無効化の仕方）は **未検証** で、`layout-probe` による RecalcStyle / Layout の比較を含む切り分けは #4573 へ渡す。本節では `layout-probe` を採っていない

### 60.7 削減候補（§53.7 の確定値版）

見込みは §60.5 の増幅の傾き（上限の目安）と段の大きさの順序に基づく。安全機構への影響は、実装（`crates/wasm-client/src/template_dom.rs`・`template_list.rs`・`template_slot.rs`・`key_list.rs`）を読んで判定した。新しい候補は本節では起票しない。

| 候補 | 対応 | 見込み時間 | 判定 | 安全機構への影響 |
|---|---|---|---|---|
| 値の書き込みの文字列の受け渡し（UTF-8 から UTF-16 への変換 2,000 回） | #4575 | cs 89.3 ns × 2,000 ≈ 0.179 ms（op 差の約 25%。下限寄りの値） | 見込みあり（まとめて渡す案は #4575 で試作） | `BoundValue` を迂回する直接書き込みは不採用。型確認・前回値の保持は外さない |
| node を受け渡す呼び出し（clone・resolve・insert の 9,002 回） | #4575 | c0 3.4 ns × 9,002 ≈ 0.031 ms（約 4%）。ハンドル化と例外の包みは含まない | 下限では小さい。実費は未検証（回数を減らす案も未検証） | `nodeType` の確認を省く案は不採用（型確認の省略は fail-closed を弱める） |
| 束縛点の解決（走査 + 型確認） | – | resolve-x8 0.186。走査は最短 | 削減不可（型確認は外せない） | 型確認（`typed`）の省略は不採用 |
| 複製の方法（`cloneNode` 以外） | #4557（§56） | clone-x8 0.207。vanilla の複製と走査は 0.087 | 置き換えない（§56 の判定のまま） | なし |
| `find_slot_at`・`needs_write` の重複の除去 | #4564（済） | 上限のみ（`bookkeep-x8` 未実装）。Rust の管理は「残り」0.524 に含まれる | 実装済み。効果の判定は #4574 | 前回値の保持と再検証は外していない |
| 残る再確保 | #4565（済） | 再確保 1,008 → 11（決定的）。alloc-x8 0.014（create_op の約 1〜2%） | 実装済み。効果の判定は #4574 | なし |
| fragment への追加と挿入 | – | 挿入の差は 0.003。追加 1,000 回は 0.182（vanilla の 3,001 回より少ない） | 削減余地なし | なし |
| 固定費（`validate` 0.036 ほか合計 0.063） | – | 差 0.726 の約 9% | キー検証を外す案は不採用 | キー検証・fail-closed を弱める案は不採用 |
| op の外の差（layout 0.215） | #4573 | 差 0.2 ms 前後 | 原因は未検証 | – |

仕事を窓の外へ移すだけの案、型確認・前回値の保持・`checked`・属性 sink の再検証・キー検証を外す案は採らない。

### 60.8 §53 の参考値との差

BASE（`41fc0aff3` と `a0e174ce7`）も wasm も違うので合算せず、並べるだけにする。

| 項目 | §53（n=5、参考） | §60（n=15） |
|---|---|---|
| create_op の差（fandhe − vanilla） | 0.734 | 0.726 |
| `rows_build`（fandhe） | 1.106 | 1.119 |
| 行の実体化の差 | 0.648 | 0.670 |
| clone-x8 / resolve-x8 / write-x8 | 0.208 / 0.187 / 0.208 | 0.207 / 0.186 / 0.205 |
| call-x8 | 0.188 | 0.185 |
| alloc-x8 | 0.015 | 0.014 |
| layout の差 | 0.217 | 0.215 |

段の大きさ・傾きは §53 の参考値とほぼ同じで、§53 の見立て（行の実体化に差の約 9 割、挿入に差なし、layout の差は 0.2 ms 前後）が n=15 でも成り立つ。#4564・#4565 の時間への効果は、この並びだけでは判定しない（#4574）。

### 60.9 限界

- 3 セッションとも同じ日・同じビルド・同じ機での計測で、別日・再ビルドは含まない。共有機で、静かさの規則を満たした区間でも他の利用者の負荷が残りうる（セッション 2 のラウンド 1 は捨てた）
- 増幅 x8 は JIT・キャッシュ・GC の状態が本番と違い、傾きは上限の目安。(B) の下限は、ハンドルの生成・例外の包みを含まない no-op に基づく。c0 の 3.4 ns は V8 が空の呼び出しを軽く扱う分を含みうる（未検証）
- full の時間はラッパー込みで上限、Rust のみは推定。`bookkeep-x8` は未実装
- (B) の N0・Ns は full の 1 回分の呼び出し数で、`BOUND_BINDINGS`（2,000）は束縛の数の前提（Ns = 2,000 で一致）
- `vanilla-page` の script は classic で、fandhe は module のまま。layout に関係しない前提でそろえていない
- paint と P/E コアの配置は測らない。`layout-probe` は採っていない（#4573）

### 60.10 再現手順

```bash
(cd bench/csr && npm ci --ignore-scripts)
bash bench/create-stage-timing/spike.sh check
for t in bench/create-stage-timing/*.test.mjs; do node "$t"; done
# 共有計測機（使用中でないことを uptime・ps で確かめてから）。BENCH_CHROMIUM と pin の wasm-bindgen / wasm-opt を設定済みであること
bash bench/create-stage-timing/session.sh <出力ディレクトリ>   # 14 ラン × 5 ラウンド × 3 セッション
BENCH_ALLOC_COUNTER=1 bash bench/csr/fandhe/build.sh && node bench/csr/run_counters.mjs --framework fandhe
node bench/csr/build.mjs --framework vanilla && node bench/csr/run_counters.mjs --framework vanilla
node bench/create-stage-timing/dom-shape.mjs bench/.tmp/create-stage-timing/vanilla-shape --out shape.json
node bench/create-stage-timing/dom-shape.mjs --diff shape-fandhe-base.json shape.json
# 集計だけを手元でやり直す（agg/ の JSONL から aggregate.md と一致する）
G=docs/reports/assets/create-stage-confirm-4572/agg
node bench/create-stage-timing/aggregate.mjs --fandhe-base $G/fandhe-base-plain.jsonl --fandhe-marks $G/fandhe-timed-marks.jsonl \
  --vanilla-base $G/vanilla-base-plain.jsonl --vanilla-marks $G/vanilla-timed-marks.jsonl --fandhe-full $G/fandhe-timed-full.jsonl \
  --vanilla-clone $G/vanilla-clone-plain.jsonl --vanilla-shape $G/vanilla-shape-plain.jsonl --vanilla-page $G/vanilla-page-plain.jsonl \
  --clonex8 $G/fandhe-clonex8-plain.jsonl --resolvex8 $G/fandhe-resolvex8-plain.jsonl --writex8 $G/fandhe-writex8-plain.jsonl \
  --callx8 $G/fandhe-callx8-plain.jsonl --callnoargx8 $G/fandhe-callnoargx8-plain.jsonl --allocx8 $G/fandhe-allocx8-plain.jsonl
```

§53・§56 を再現するには、当時のコミットの `spike.sh`（BASE が違う）を使う。

### 60.11 生データ

`assets/create-stage-confirm-4572/`: `counters-fandhe.json`・`counters-vanilla.json`・`dom-shape-*.json`（5 構成）・`env.txt`・`build-sha.txt`・`events.log`・`quiet.log`・`agg/`（採った 3 セッションの構成別 JSONL と `aggregate.md`）・`README.txt`。ラン別の JSONL（`raw/`）は `agg/` と重複するので置かない。

### 60.12 計測の経過

判定規則（§60.1）は最初の計測より前のコミットで固定した。計測後に変えたのは `aggregate.mjs` の表示だけで、(B) の c0・cs を ms ではなく ns で出すようにした（式・しきい値は変えていない）。試行は 3 回で、起動し直しは使っていない。計測機の接続は約 10 分おきの読み取りだけにした。
