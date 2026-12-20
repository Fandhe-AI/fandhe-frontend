# 性能の再ベースライン（2026-12）: 行の一括生成の後の create_op の差を段に分ける（§67）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) の分割先で、§67 を収める。他の節の所在は同ファイルの索引で引く。§1〜§66 の数値と判定は書き換えない。

## 67. 一括生成の経路の create_op の差（§66）を段に分ける（#4591）

§66（[`perf-baseline-2026-12-phase19-rejudge.md`](perf-baseline-2026-12-phase19-rejudge.md)）は、行の一括生成（ADR-4、[`csr-row-batch.md`](../design/csr-row-batch.md)）を入れた main で、create が vanilla に対して op +0.301 ms、layout +0.187 ms 遅いと判定した。本節は、このうち op の差が一括の経路のどの段にあるかを、`bench/create-stage-timing/` の道具で確定させる。§60（[`perf-baseline-2026-12-create-stage-confirm.md`](perf-baseline-2026-12-create-stage-confirm.md)）は 1 行ずつの経路の段分解で、一括の経路は通らない。

### 67.1 判定規則（計測値を見る前に固定する）

§60.1 を引き継ぎ、次を変える・足す。ここに書いた規則・閾値は、最初の計測の開始より前のコミットで固定し、計測後に変えない。計測の途中で main が進んでも追わず、差だけを記録する。

#### 引き継ぐものと変えた点

| 項目 | §60 | §67 |
|---|---|---|
| BASE | `a0e174ce7`（1 行ずつの経路） | `ab1e135bdca3424bab639ecc7e92a49b43f8e1f2`（一括の経路。wasm-client 0.15.0・wasm-full 0.62.0） |
| 区間 | 12（マーク 11 個） | 19（マーク 18 個。2 つは `fw_build_rows` の JS の中。**行ループの内側にはマークを置かない**） |
| 1 ラウンドのラン | 14 | 8（`SESSION_SET=batch-stage`） |
| import 分類（full） | あり | なし。`fw_build_rows` は分類表に無く `unclassified` になって無効ランになる。中の DOM 呼び出しは import でもない。境界は JS の中のマークで直接測る |
| 増幅（x8） | 複製・解決・書き込み・呼び出し・確保 | JS 本体の複製・fragment への再追加・走査と型確認・書き込み（本計測）。引数・戻り値の変換（任意の突き合わせ） |
| (S) 段の判定 | 4 段の差 | 11 の寄与（vanilla と対にする 4 段を含む）と、4 群の「過半」規則 |
| (B) 境界の費用の割合 | あり（no-op の傾き） | なし。境界は区間 `call_args`・`call_ret` として直接測る |
| (M) マークの費用 | なし | 新設（下） |
| (L) layout の差の原因 | あり | 判定しない（参考値だけ。切り分けは §64・#4573） |
| 構成の世代 | 1 つ | `spike.sh` の `SPIKE_SET=batch`（既定）と `legacy`（§53〜§64 の再現用） |

そのまま引き継ぐもの（§60.1・§53.1・§50.1）:

- 3 セッション・各 5 ラウンド（n=15）。間隔 20 分以上、試行は通算 5 回まで。2 セッションなら n=10 で判定し、2 未満なら時間の結論を書かず「未完・未検証」とする。手元機へは切り替えない
- 対はラウンド単位（同じ行番号どうし）で組み、正確な両側の符号検定（p < 0.05）で判定する。ランごとの値は 1 ラン 100 反復の平均
- 静かさは `bench/quiet/` の規則。待ちの上限は 1 回の起動で 4 時間で、有効なセッションが 2 未満なら同じビルド・同じ出力先で 1 回だけ起動し直してよい。起動し直すかは静かさとセッション数だけで決める
- 無効ラン（`validate-run.mjs`）: `rows_ok`・`escape_ok` が真でない、反復数が 100 でない、版数の印が構成と違う、マーク構成の区間の合計が op 平均から 1% を超えて外れる。無効なら同じラウンドで 1 回やり直し、2 回続けて無効なら試行を捨てる
- 静かさに当たったラウンドは捨て、同じ試行の末尾で 1 回だけ採り直す
- 前後のビルドの sha256 が違う試行は捨てる。本節の sha256 は wasm だけでなく配布物の全ファイルで取る（一括の JS は `snippets/` にあり、wasm が同じでも構成が違うため）
- 安全面（数値より優先）: §53.1・§60.1 を継承する。既定エスケープ・`BoundValue`・URL スキーム検証・属性 sink の再検証・型確認・前回値の保持・キー検証・fail-closed のどれかを弱める案は「不採用」。増幅・マークのパッチは計測用の一時コピーにだけ当て、製品には入れない

#### 構成

`spike.sh`（`SPIKE_SET=batch`）の構成と、1 ラウンドに入れるラン。

| 構成 | パッチ | モード | `batch-stage` | `batch-stage-xcheck` |
|---|---|---|---|---|
| `fandhe-base` | なし | plain | ○ | ○ |
| `fandhe-batch-timed` | `batch-marks` | marks（`--profile create-batch`） | ○ | ○ |
| `vanilla-base` | なし | plain | ○ | – |
| `vanilla-timed` | `vanilla-marks` | marks（`--profile vanilla-create`） | ○ | – |
| `fandhe-batch-clonex8` | `batch-clone-x8` | plain | ○ | – |
| `fandhe-batch-appendx8` | `batch-append-x8` | plain | ○ | – |
| `fandhe-batch-walkx8` | `batch-walk-x8` | plain | ○ | – |
| `fandhe-batch-writex8` | `batch-write-x8` | plain | ○ | – |
| `fandhe-batch-argsx64` | `batch-args-x64` | plain | – | ○ |
| `fandhe-batch-handlex8` | `batch-handle-x8` | plain | – | ○ |

- 1 ランは `--reps 100`・1 ラン 1 プロセス。順はラウンド k で k−1 回転させる
- `batch-stage` が本計測で、結論はこの集合だけで書く。`batch-stage-xcheck` は任意で、直接のマークと増幅の食い違いを確かめる（X）。走らせなくても結論は書けるが、走らせて食い違えば下の規則で境界の群は未検証になる
- `vanilla-clone`（§60）は含めない。JS 本体の比較相手は vanilla の `build` 区間とする

#### 区間と群

マーク n は区間 n の開始。区間は次のとおり（`bench/create-stage-timing/batch-profile.mjs`）。

| 区間 | 内容 | 依頼の段 | vanilla の対 |
|---|---|---|---|
| `entry`・`lookup`・`apply_pre`・`keys`・`validate`・`reconcile` | 計測の開始から、入口の準備・キー列の収集・検証・差分計算を経て新規行の挿入の入口まで | (a) | 固定費（`entry`・`query`・`text_content`・`exit`） |
| `action` | 状態の生成 | – | `gen` |
| `frag_plan` | アンカー・fragment の作成・走査手順の平坦化 | (a) | 固定費 |
| `record` | 行ごとの値の記録（Rust） | (b) | なし |
| `encode` | 連結文字列と終端の作成 | (c) | なし |
| `call_args` | `fw_build_rows` の呼び出しの境界（引数の変換）から JS の先頭まで | (d1) | なし |
| `js_body` | JS 本体（先頭のマークから `return` の直前のマークまで） | (d2) | `build` |
| `call_ret` | 戻り値の変換（配列 → `Vec<Node>`） | (d3) | なし |
| `instances` | `batch_instances`（行の実体の組み立て） | (e) | なし |
| `store` | 個数の確認と一覧への格納 | (f) | なし |
| `insert` | コンテナへの挿入 | (f) | `append` |
| `post`・`tail`・`exit` | 挿入の後の一覧の組み直し・反映の後処理・計測の終了 | (f) | 固定費 |

(d) は `call_args` + `js_body` + `call_ret` の和で、`fw_build_rows` の呼び出し全体。

#### 読み取りの前提（R）

どれかが成り立たなければ、段の結論は書かず「未検証」とする（数値は参考値として出す）。

| 記号 | 前提 |
|---|---|
| (R0) | 対の数 n ≥ 10 |
| (R1) | op 差（`fandhe-base − vanilla-base`、plain）が再現する（符号検定 p < 0.05 かつ中央値 ≥ 0.1 ms）。§60 の (G) と同じ |
| (R2) | マークが op 差を変えない: `(fandhe-batch-timed − vanilla-timed) − (fandhe-base − vanilla-base)` の中央値の絶対値が 0.03 ms 以下（約 10%。マークは 1 回あたり 1 µs 未満で、18 個でも数 µs の見込み） |
| (R3) | 寄与の合計が op 差を説明する: マーク構成どうしの op 差と寄与の合計の残差の中央値の絶対値が 0.04 ms 以下 |

- 1 チャンクの前提（`CHUNK_BYTES` を超えず JS が 1 回だけ呼ばれる）は、計測前に `amp-counts.mjs` で `import_buildrows = 1` を確かめる（§67.4）。計測の途中で変わりうる条件ではない

#### (M) マークの費用

`fandhe-batch-timed`（marks）− `fandhe-base`（plain）、`vanilla-timed − vanilla-base` の op をラウンド対で出す。timed は plain では走らない（`__fwStage` が無ければ例外になる）ので、費用は marks モードの op と plain の op の差で見積もる。判定に使うのは (R2) だけで、(M) の値自体は報告する。

#### (S) 段の寄与

ラウンドごとに、fandhe の区間を群へ合計し、vanilla の 4 段（`gen`・`build`・`append`・固定費）を対にして、次の 11 の寄与を出す。合計は op 差（マーク構成どうし）に一致する。

| 寄与 | 式 |
|---|---|
| 状態の生成 | `action − gen` |
| 固定費 | `(entry … reconcile) + (post + tail + exit) − vanilla の固定費` |
| fragment・平坦化 | `frag_plan` |
| 値の記録 (b) | `record` |
| encode (c) | `encode` |
| 引数の変換 (d1) | `call_args` |
| JS 本体 (d2) | `js_body − build` |
| 戻り値の変換 (d3) | `call_ret` |
| 実体の組み立て (e) | `instances` |
| 格納 (f) | `store` |
| 挿入 (f) | `insert − append` |

- 寄与ごとの「差あり」は §60 と同じ（符号検定 p < 0.05 かつ中央値の絶対値が 0.014 ms 以上）。それ以外は「差なし」。n < 10 は「未検証」
- JS 本体の寄与は、fandhe の JS 本体を vanilla の `build` 区間と比べる。仕事が違う（vanilla は `createElement` 3,000 回・`textContent` 2,000 回・`appendChild` 3,000 回、fandhe は `cloneNode` 1,000 回・走査・`nodeValue` 書き込み 2,000 回・`appendChild` 1,000 回）ので、「JS 本体が vanilla の素の組み立てより何 ms 大きいか」を読むための寄与で、同じ仕事の比較ではない
- 各寄与の「op 差への割合」はラウンドごとに寄与 ÷ op 差（マーク構成）で出し、中央値と範囲を書く。op 差が 0 以下のラウンドは割合から除く

#### 結論の語（先に決める）

結論に使う 4 群を、寄与の合計で作る。

| 群 | 寄与 |
|---|---|
| Rust 側の仕事 | fragment・平坦化、値の記録、encode、実体の組み立て、格納 |
| 境界 | 引数の変換、戻り値の変換 |
| JS 本体の vanilla の build との差 | JS 本体 |
| 状態の生成・固定費・挿入 | 状態の生成、固定費、挿入 |

群ごとに、ラウンドごとの割合の [最小, 最大] で §60 の (B) と同じ規則を使う。

1. (R0)〜(R3) のどれかが成り立たない: 「未検証」
2. 最小が 50% 以上: 「過半を占める」
3. 最大が 50% 未満: 「半分に満たない」
4. それ以外: 「範囲」とだけ書き、過半かどうかは未検証とする

全体の結論は次の順で決める（`batch-stage.mjs` の `analyze`）。

| 条件 | 書く結論 |
|---|---|
| (R0)〜(R3) のどれかが不成立 | 判定しない（未検証）。理由を書く |
| ある群が「過半を占める」 | 「op 差の過半は <群> にある」。その群の寄与のうち「差あり」を大きい順に挙げる |
| すべての群が「半分に満たない」 | 「どの群も op 差の半分に満たず、単一の段には集中しない」。「差あり」の寄与を大きい順に挙げる |
| それ以外 | 「過半を占める群は確定しない（過半かどうかは未検証）」。範囲にかかる群を挙げる |

- `batch-stage-xcheck` を走らせて (X) が食い違った場合、境界の群は「未検証」に置き換えてから上の表を適用する
- 結論の語は「op 側」の差だけを指す。layout（§66 の +0.187 ms）は本節で判定せず、`fandhe-base − vanilla-base` の layout_ms を参考値として出すだけにする
- 「過半を占める」群が出ても、そこから導く削減案は本節では起票しない。安全機構を弱める案（型確認・前回値の保持・`checked`・属性 sink の再検証・キー検証を外す案、JS へ検証を移す案）は候補に載せない

#### (C) JS 本体の内訳（増幅）

(S) で JS 本体の寄与が「差あり」（fandhe が大きい）のとき、または JS 本体の区間が大きいとき、増幅の傾きで内訳を読む。

- 傾き = `(x8 − fandhe-base) / 7`（1 op あたりの ms）。増幅は「余分に 7 回行って捨てる」方式で、ライブ DOM と安全判定は変えない。上限の目安として読む
- 「見込みあり」は中央値 ≥ 0.014 ms かつ範囲の下端 > 0（§60 の `amplified` と同じ）
- 4 つの傾きの和が JS 本体の区間（`js_body`）を 0.03 ms を超えて上回る場合、増幅は上限として読み、内訳は大きさの順序だけを使う。そうでなければ `js_body − 傾きの和` を「残り（ループ・配列・走査状態の管理ほか）」として出す
- 内訳の段は、対象の回数だけが 8 倍になり他は base と同じことを `amp-counts.mjs` で確かめてから使う（§67.4）

| 構成 | 余分に行う仕事（7 回） | 備考 |
|---|---|---|
| `fandhe-batch-clonex8` | `proto.cloneNode(true)`（1 行につき） | 捨てた複製の GC も含む |
| `fandhe-batch-appendx8` | 作成済みの行を、切り離した 2 つの fragment の間で交互に移動（`appendChild` が毎回、取り外し + 追加になる） | 複製は含まない。本物の追加（親の無い行を足す）より移動のぶん重く、さらに本物の追加も fragment から外す分が加わるので上限寄り。同じ fragment へ続けて足すと近道される可能性があるため、交互にした |
| `fandhe-batch-walkx8` | 道順の走査（`firstChild`・`nextSibling`）と `nodeType` の確認を、行の根から 1 回ぶん | `nodeType` の読み取り 2,000 回だけの増幅は作らない。1 回数 ns なので 1 op あたり数 µs に収まる見込みで、0.014 ms の下限に届かず検出できない。走査に含める |
| `fandhe-batch-writex8` | `substring` と、切り離した Text 7 個への `nodeValue` 書き込み | 値の書き込みは `substring` と `nodeValue` を分けず合わせて測る。7 個に書き分けるのは、同じ値の再書き込みの近道を避けるため |

`root instanceof Element`（1 行につき 1 回）も `nodeType` と同じ理由で単独の増幅は作らない。

#### (X) 直接のマークとの突き合わせ（任意）

引数の変換と戻り値の変換は、`call_args`・`call_ret` の区間で直接測る。直接のマークは performance.now() の刻み（約 5 µs）に量子化されるので、増幅で突き合わせる。

| 構成 | 余分に行う仕事 | 突き合わせる区間 |
|---|---|---|
| `fandhe-batch-argsx64` | 同じ引数（文字列・配列 2 つ・要素 2 つ）を受け取って何もしない JS 関数の呼び出しを **63 回** | `call_args` |
| `fandhe-batch-handlex8` | 直前の戻り値の配列をもう一度返す JS 関数の呼び出し（配列 → `Vec<Node>` の参照の登録と破棄）を 7 回 | `call_ret` |

- 傾き = `(x − fandhe-base) / 余分な回数`。`argsx64` だけ 63 回にしたのは、`fw_build_rows` が 1 op に 1 回しか呼ばれず、7 回では増分が約 0.1 ms 未満（`call_args` が 0.01 ms 台の見込み）で、§60 の傾きの雑音に埋もれて検出力が無いため
- 判定は 3 値で、傾きごとに決める
  - 突き合わせ不能: 傾きが有意に正でない（符号検定 p ≥ 0.05、または 15 ラウンドの範囲の下端 ≤ 0）。一致とは書かない
  - 食い違い: 傾きが有意に正で、傾きと区間の中央値の差が `max(0.014 ms, 区間の中央値の 50%)` を超える
  - 一致: それ以外の、傾きが有意に正で差が許容内
- 境界の群を「未検証」にするのは「食い違い」だけ。「突き合わせ不能」は群の判定に使わず、境界は直接のマークだけで読み、報告に「増幅では確かめられなかった」と書く
- `handlex8` は返した直後に捨てるので、本物の流れ（行が持ち続ける）よりも解放が早く、上限寄りでも下限寄りでもありうる。`argsx64` は境界の固定費（1 回）を含む
- `batch-stage-xcheck` は本計測と別の出力先・別のビルドで走る。その JSONL を本計測の `agg/` に混ぜない（対が崩れる）。結果の読み替え（食い違いなら境界の群を未検証にする）は、本計測の `batch-stage.md` を出した後に手作業で行い、そのことを §67.5 に書く

- 閾値（0.014・0.1・0.03・0.04 ms、50%）は `bench/create-stage-timing/batch-stage.mjs` の定数と一致している。この節を固定したコミットより後は、定数も判定の式も変えない

### 67.2 実施状況（先に結論）

計測した（2026-12-20、3 セッション、n=15）。BASE は `ab1e135bdca3424bab639ecc7e92a49b43f8e1f2`。**結論は §67.1 の表の語で、「どの群も op 差の半分に満たず、単一の段には集中しない」**。数値の全体は [`perf-baseline-2026-12-create-stage-batch-result.md`](perf-baseline-2026-12-create-stage-batch-result.md)（§67.5）に置く。

読み取りの前提は、すべて成立した。

| 前提 | 値 |
|---|---|
| (R0) n ≥ 10 | n = 15 |
| (R1) op 差が再現する | 0.325 [0.305, 0.333] ms、正 15 / 負 0、p = 0.0001 |
| (R2) マークが op 差を変えない（±0.03 ms） | -0.019 [-0.028, 0.011] ms |
| (R3) 寄与の合計が op 差を説明する（±0.04 ms） | 残差 0.000 [-0.000, 0.000] ms（区間が op を分割するので恒等的に成立し、独立した証拠ではない） |

群ごとの割合（ラウンドごとの 寄与 ÷ op 差の [最小, 最大]）は、Rust 側の仕事 [29.4%, 32.1%]、境界 [28.0%, 31.0%]、JS 本体の vanilla の build との差 [13.9%, 20.7%]、状態の生成・固定費・挿入 [21.5%, 24.0%] で、どれも最大が 50% 未満（半分に満たない）。表は結果の節にある。

「差あり」の寄与を大きい順に挙げる（割合は中央値）。

1. 戻り値の変換（配列 → `Vec<Node>`）0.082 ms（26.6%）
2. 固定費 0.060 ms（19.4%）
3. JS 本体 − vanilla の build 0.049 ms（16.1%）
4. 値の記録 0.037 ms（11.9%）
5. encode 0.023 ms（7.6%）
6. 行の実体の組み立て 0.021 ms（6.8%）

- 残りの 5 つ（個数の確認と格納 0.011、引数の変換 0.010、状態の生成 0.009、fragment・平坦化 0.003、挿入 0.002 ms）は、中央値が 0.014 ms 未満（しきい値未満）で「差なし」。p は 0.0001（挿入だけ 0.0074）と小さいので、「差が無い」ではなく「小さい」と読む
- JS 本体の内訳（C）の増幅の傾きは、複製 0.172、追加 0.122、走査と型確認 0.097、書き込み 0.078 ms で、和 0.470 ms は `js_body`（0.513 ms）を上回らず、残りは 0.043 ms（中央値どうしの引き算。ラウンド対では 0.047 [0.036, 0.060]。上限の目安の傾きを引くので、下限寄りの見積もり）。**傾きは上限の目安**で、`js_body` の内訳であり、vanilla の build との差（0.049 ms）の内訳ではない
- **(X) の突き合わせ（`batch-stage-xcheck`）は走らせていない**。境界（引数の変換・戻り値の変換）は直接のマークだけで読み、増幅では確かめていない（結果の節の §67.5.7）
- layout の差（参考値）は 0.181 [0.091, 0.262] ms（15/0、p = 0.0001）。本節は判定しない
- §66 の op +0.301 ms とは別の日・別の計測で、数値の差の理由は調べていない
- 割合の分母（マーク構成どうしの op 差）は 0.307 [0.296, 0.325] ms（`batch-stage.md` に無く、再計算）。マークの費用は vanilla 側だけ +0.018 ms で有意だが、差の全部をどの群に足しても過半にならず、結論は変わらない（結果の節 §67.5.1）
- 減らせる候補は §67.10（結果の節）にある。効く段の費用の目安だけを載せる。縮む時間の見込みは未計測で、採否は #4594 で決める

### 67.3 計測条件（実績）

- BASE は `ab1e135bdca3424bab639ecc7e92a49b43f8e1f2`。環境は §60.3 と同じ計測機を使う。`env.txt` は取れていない（§67.8）。各ランの記録の `notes` は Chrome 155.0.8059.80。`BENCH_SKIP_WASM_OPT`・`BENCH_ALLOC_COUNTER` は立てていない
- 起動は §67.7 の手順どおり（計測機の clone 上。`BENCH_CHROMIUM` と、pin の wasm-bindgen 0.2.127・wasm-opt 116 を PATH の先頭に置く。`SESSION_SET=batch-stage`）
- 起動の確認（計測機の commit が計測コミットの完全な SHA と一致したときだけ出る `REMOTE_SHA_MATCH`、パッチの適用、各テストの ok）は `assets/create-stage-batch-4591/README.txt` に写した。計測の前後の `SHA_OK`（配布物の sha256 の一致）は 3 試行とも通った
- 経過（`events.log` の時刻。JST）: ビルド 18:24:45〜18:26:22、試行 1 は 18:33:45〜18:50:38、試行 2 は 19:52:49〜20:09:12、試行 3 は 20:36:24〜20:53:02。各試行の間に `GAP wait 1260s`（21 分）。直前の静かさ待ちのログの値（`waited=`）は、ビルド前 780 s、試行 1〜3 が 1210 s・3660 s・4020 s。終了は 20:53:02 の `DRIVE_DONE good=3 attempts=[1 2 3]`・`AGGREGATE rc=0`・`ALL_DONE`
- 無効ラン・捨てたラウンドは 0 件（120 ラン、すべて `rc=0`）。`waited=` は 1 回の起動の累積で、試行ごとの待ちは差になる（430 s・2,450 s・360 s）。手元で `batch-stage.mjs --dir` を再実行し、計測機の `batch-stage.md` と差が無いことを確かめた。静かさの件数などの詳細は結果の節の §67.5.8
- 計測の間、手元からは `events.log` の末尾だけを読み、`raw/` の計測値は開かなかった

### 67.4 計測前の決定的な確認（BASE `ab1e135bd`、手元）

`amp-counts.mjs` で数えた 1 create あたりの回数（1,000 行）。時間ではなく回数で、構成が意図した仕事だけを増やしていることの確認に使う。

| 構成 | `cloneNode` | `appendChild` | `firstChild` | `nextSibling` | `nodeType` | `nodeValue` 書き込み | `fw_build_rows` | その他の import |
|---|---|---|---|---|---|---|---|---|
| `fandhe-base`・`fandhe-batch-timed` | 1,000 | 1,000 | 3,000 | 1,000 | 2,000 | 2,000 | 1 | – |
| `fandhe-batch-clonex8` | **8,000** | 1,000 | 3,000 | 1,000 | 2,000 | 2,000 | 1 | – |
| `fandhe-batch-appendx8` | 1,000 | **8,000** | 3,000 | 1,000 | 2,000 | 2,000 | 1 | – |
| `fandhe-batch-walkx8` | 1,000 | 1,000 | **24,000** | **8,000** | **16,000** | 2,000 | 1 | – |
| `fandhe-batch-writex8` | 1,000 | 1,000 | 3,000 | 1,000 | 2,000 | **16,000** | 1 | – |
| `fandhe-batch-argsx64` | 1,000 | 1,000 | 3,000 | 1,000 | 2,000 | 2,000 | 1 | 引数の変換のみの関数 63 |
| `fandhe-batch-handlex8` | 1,000 | 1,000 | 3,000 | 1,000 | 2,000 | 2,000 | 1 | 戻り値を返すだけの関数 7 |

- どの構成でも、行数は 1,000、`insertBefore`（コンテナへの挿入）は 1、`fw_build_rows` は 1（1 チャンク）
- 全 8 構成で、create 後の DOM の形（ノード数・テキストの分け方・属性）が `fandhe-base` と同じ（`dom-shape.mjs --diff` が `same`）
- 既存の増幅は create に効かないことを回数で確かめた: `SPIKE_SET=legacy SPIKE_BASE=ab1e135bd…` で `clone-x8`・`resolve-x8`・`alloc-x8` を BASE `ab1e135bd` に当ててビルドし、`amp-counts.mjs` で数えると、`cloneNode` は 1,000 のまま、他の回数も `fandhe-base` と同じだった（`instantiate` を通らない）。`write-x8`・`call-x8`・`call-noarg-x8`・`create-element*`・`import-node` は 1 行ずつの経路の値の書き込み・複製を変えるが、同じ理由で一括の create に効かない見込みで、**ビルドして数えてはいない（コードの読みによる）**。`create-marks`・`call-x8`・`call-noarg-x8`・`write-x8` は BASE `ab1e135bd` に当たらない。どれも `batch` の世代には含めず、`legacy` の世代で §60 までの再現にだけ使う

### 67.5 結果

結果の表（差の再現・マークの費用・前提・区間・依頼の段・段の寄与・群ごとの割合・JS 本体の内訳・突き合わせ）は、30,000 バイトの上限のため [`perf-baseline-2026-12-create-stage-batch-result.md`](perf-baseline-2026-12-create-stage-batch-result.md) に置く。結論は §67.2 にある。(X) は走らせていない。

### 67.6 限界

- 3 セッションとも同じ日・同じビルド・同じ機での計測で、別日・再ビルドは含まない。共有機で、静かさの規則を満たした区間でも他の利用者の負荷が残りうる
- マークの時刻は performance.now()（cross-origin isolated で約 5 µs 刻み）。区間の値は 100 反復の平均で、刻みの影響は平均で薄まるが、数 µs の区間（`lookup`・`apply_pre`・`keys` など）は読まない
- 増幅は JIT・キャッシュ・GC の状態が本番と違い、傾きは上限の目安。捨てた複製・捨てた配列の GC を含む
- JS の中のマークは `globalThis.__fwStage.mark` の呼び出し 2 回（ループの外）で、JS 本体の最適化には影響しない見込みだが、(R2) の範囲でしか確かめていない
- 1 チャンクの前提（`CHUNK_BYTES` = 1 MiB）はベンチの行数・文字数に依存する。行数・文字列が増える別のベンチへは広げない
- 一括の経路は対象が `Text` 束縛だけの雛形で、属性・URL を含む雛形（既存の経路）の差は測らない
- layout（op の外）の差は判定しない

### 67.7 再現手順

```bash
(cd bench/csr && npm ci --ignore-scripts)
bash bench/create-stage-timing/spike.sh check                       # 新しい BASE（既定）
SPIKE_SET=legacy bash bench/create-stage-timing/spike.sh check      # §60 までの BASE
for t in bench/create-stage-timing/*.test.mjs; do node "$t"; done
SPIKE_ONLY="fandhe-base fandhe-batch-timed fandhe-batch-clonex8" bash bench/create-stage-timing/spike.sh build
node bench/create-stage-timing/amp-counts.mjs bench/.tmp/create-stage-timing/fandhe-batch-clonex8
node bench/create-stage-timing/dom-shape.mjs bench/.tmp/create-stage-timing/fandhe-batch-timed --out shape.json
node bench/stage-timing/run.mjs --profile create-batch --mode marks --dist bench/.tmp/create-stage-timing/fandhe-batch-timed --reps 100
SESSION_SET=batch-stage bash bench/create-stage-timing/session.sh <出力ディレクトリ>   # 共有計測機
node bench/create-stage-timing/batch-stage.mjs --dir <出力ディレクトリ>/agg           # 集計だけをやり直す
```

§53・§56・§60・§64 の再現は `SPIKE_SET=legacy`（BASE `a0e174ce7`）で行う。`session.sh` は `SESSION_SET` が未指定・`clone-method`・`layout-cause` のとき `legacy` にする。

### 67.8 生データ

`assets/create-stage-batch-4591/` に置いた。

- `build-sha.txt`・`events.log`・`quiet.log`・`README.txt`
- `agg/`（採った 3 セッションの構成別 JSONL 8 本と `batch-stage.md`）

ラン別の JSONL（`raw/`）は `agg/` と重複するので置かない。ホスト名・利用者名・絶対パス・メールが無いことを、置いた全ファイルで grep して確かめた。

**取れていない**: `env.txt`（計測機へ接続せず、起動の出力にも環境の記録が無い）と、`counters-*.json`・`dom-shape-*.json`（§67.4 の値は手元で回した出力で、ファイルは見つからなかった）。

### 67.9 規則の経過

- 規則（§67.1）は最初の計測より前のコミットで固定した。固定する前に、手元（共有の作業機。数値は結論に使わず、道具が動くことだけを見る）で全構成のビルド・各構成 1 ラン・3 セッションの自動走行を確かめた
- その試走の後、固定の前に次の 2 点を直した。計測値は見ていない
  - (X) の一致の定義: 最初は「中央値が近い、または範囲が重なる」としたが、範囲の重なりを許すと傾きの雑音が大きいほど一致になるため、3 値（突き合わせ不能・食い違い・一致）に変えた。あわせて `argsx8` を 63 回の `argsx64` にした
  - `appendx8`: 同じ fragment へ続けて足すと近道される可能性があるため、2 つの fragment の間の交互の移動にした

### 67.10 減らせる候補

候補の表（上限・安全機構への影響・update と clear への影響）と既出・不採用の案は、[`perf-baseline-2026-12-create-stage-batch-result.md`](perf-baseline-2026-12-create-stage-batch-result.md) の §67.10 にある。採否は #4594 で決める。
