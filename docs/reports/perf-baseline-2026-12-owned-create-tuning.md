# 性能の再ベースライン（2026-12）: 新 CSR ランタイムの create の工程別計測と削減（§36〜§37）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) から分けた節を原文のまま収めている。節番号は元の通し番号のままで、他の節の所在は同ファイルの索引で引く。

## 36. 新しい CSR ランタイムの create を工程別に計って遅さの原因を切り分ける（#4397）

§35 は新 API（`OwnedRuntime`）の create_op だけが基準 (C) を満たさなかった。§35.8 は原因を「1,000 行ぶんの `Binding::checked`」と「更新ごとの `strip_dangerous_attrs`」と見立てたが、検証していなかった。本節は create を工程別に計り、安全機構を外した構成との差で 2 つの寄与を数字にする。製品コード（`crates/*`）・`templates/` は変えていない。計測専用のパッチは `bench/owned-stage-timing/` にあり、一時展開したコピーにだけ当てた。§1〜§35 の数値は書き換えていない。

### 36.1 計測条件

- BASE は `207b79f7`（`207b79f7b4298238137f138dc2625ed473848a18`、main）。計測日は 2026-12-14 19:10〜20:16（+0900）
- 計測機は Mac mini（§2 の条件）。M4・10 コア・16 GB、macOS 27.0.1、AC 電源、低電力モード無効、rustc 1.100.0、node v24.21.0、wasm-bindgen 0.2.127、wasm-opt 116、Chrome 155.0.8059.80
- 構成は 7 つのビルドと 2 つの `run_csr` 計測。7 つとも BASE を同じ展開パスでビルドした
  - `owned-base`（パッチなし）、`owned-timed`（`stage-marks.patch`）、`owned-nochecked`（`no-checked.patch`: core の `bound::check` の検証を外す）、`owned-checkedx8`（`checked-x8.patch`: `checked` を 1 回あたり 7 回多く呼ぶ）、`owned-nostrip`（`no-strip.patch`: `refresh` の `strip_dangerous_attrs` を外す）、`owned-nochecked-nostrip`（2 つ）、`legacy-base`（旧 API）
  - `run_csr.mjs` は `fandhe`（= owned-base）と `fandhe-legacy`（= legacy-base）を測った（§35 との突き合わせ用）
- 除去・増幅の 4 構成は安全機構を外す。計測だけに使い、dist へ置いていない。全ランで `rows_ok`・`escape_ok` は真だった（ベンチのラベルはテキスト束縛だけで、`raw_html()` は使わない）
- sha256（短縮）は wasm が owned-base `23e169f0…`・owned-timed `01346da0…`・owned-nochecked `0dec3bee…`・owned-checkedx8 `969388b5…`・owned-nostrip `d3e9de5a…`・両方除去 `c52e3d77…`・legacy-base `658ec399…`（`wasm-sha256.txt`）。owned-base と owned-nochecked・owned-checkedx8 の glue は同一（`cbd1da17…`）で、`__fwStage` を持つのは owned-timed だけ
- 5 ラウンド。ラウンド k の構成順は (plain, marks, full, nochecked, checkedx8, nostrip, both, legacy, csr-owned, csr-legacy) を k−1 回転した並び。1 ランは `run.mjs` が 100 反復（ウォームアップは create→clear の 5 往復）、`run_csr.mjs` が 25 反復
- 全 50 ランで version（`+spike-<構成>`）・`rows_ok`・`escape_ok` が期待どおりで、marks と full は `crossOriginIsolated` も真だった。無効ランは 0 件、やり直しは 0 件（`events.log`）
- 最初の 2 回の起動（計 2 時間弱）は、静かさの確認が OS の常駐プロセス（`fseventsd`・`launchd`・`sshd-session`）の瞬間的な CPU 使用率に反応して 3 分待ちを繰り返したため、数値を取らずに破棄した。3 回目の起動ではこの 3 種と `kernel_task` を判定から除いた。それ以外の基準は §35.3 と同じ

### 36.2 方法

- 区間マークは create で 1 op あたり約 13 個（`entry`・`lookup`・`action`・`keys`・`validate`・`reconcile`・`rows_build`・`insert`・`assemble`・`commit_keys`・`strip`・`tail`・`exit`）。行ごとにマークを打つと wasm→JS 呼び出しが数千回増え、差を求める 0.1 ms 前後の量と同程度になるため、マークは行ループの外にだけ置いた。反復ごとに区間の合計が `op_ms` に一致する
- 行ごとに交互に起きる工程（複製・束縛点の解決・書き込み・fragment への追加）は `full` モードの import 分類で `rows_build` 区間から分けた。Rust のみの時間は「区間時間 − 補正済みの DOM 時間」の推定で、`checked`・`find_slot`・前回値の `String` コピー・割り当てを含む
- 計測ページは COOP/COEP を付けて cross-origin isolated にし、`performance.now()` は 5 µs 刻み（較正）。`full` はラッパーの負荷で create が 3.8 ms になる。per-call 計時の偏り（createTextNode の per-call 合計 / 一括）は 2.00 で、`full` の DOM 時間は参考値である。区間時間そのものは `marks`（マークだけ）の値を使う
- 寄与の判定は除去構成の plain 計測（マークなし）と同じラウンドの plain の差で行う。`run_csr.mjs` の p50 は 0.1 ms 刻みで、数十 µs の差を分解できないため、判定に使わない
- 本ベンチの束縛はテキストだけで URL 検証は走らない。`checked` の寄与は URL 属性を持たない行での下限である

### 36.3 静かさ

- 本計測 3 回目の起動では、静かさの確認（1 分 load average < 3、CPU 20% 以上のプロセスなし、30 秒おき 3 回連続）の待ちが 2 回（macOS の画像解析 `mediaanalysisd` と別アプリの Docker の一時的な使用）あり、どちらも 3 分待って通った。他の利用者の作業と重なったランは無い（`quiet.log`）

### 36.4 create の工程別の時間

`marks` の op 平均 1.434 ms に対する。値は 5 ラウンドの中央値（範囲）。

| 工程 | ms | 範囲 | 割合 | 呼び出し回数 |
|---|---|---|---|---|
| 状態更新（`Component::update`） | 0.021 | 0.020〜0.021 | 1.4% | — |
| キー列の収集 | 0.001 | 0.001〜0.001 | 0.1% | — |
| キー検証（`validate_keys`） | 0.035 | 0.034〜0.036 | 2.5% | — |
| 照合・行の組み立て | 0.009 | 0.009〜0.010 | 0.6% | 1 |
| 行の実体化: 束縛点への書き込み | 0.369 | 0.364〜0.378 | 25.7% | 2,000 |
| 行の実体化: 束縛点の解決（走査・型確認） | 0.315 | 0.306〜0.337 | 22.0% | 10,000 |
| 行の実体化: 複製（`cloneNode`） | 0.209 | 0.206〜0.215 | 14.6% | 1,000 |
| 行の実体化: Rust のみ・推定 | 0.155 | 0.092〜0.163 | 10.8% | — |
| 行の実体化: fragment への追加 | 0.112 | 0.110〜0.113 | 7.8% | 1,000 |
| DOM への挿入（`insertBefore`） | 0.132 | 0.131〜0.133 | 9.2% | — |
| `strip_dangerous_attrs` | 0.073 | 0.072〜0.074 | 5.1% | 2,005 |
| キー列の確定（`to_owned`） | 0.005 | 0.005〜0.006 | 0.4% | — |
| その他（入口・lookup・tail・出口） | 0.004 | 0.003〜0.004 | 0.3% | — |
| 合計 | 1.434 | 1.405〜1.447 | 100.0% | — |

- 行の実体化（4 つの DOM 工程 + Rust のみ）で 1.16 ms、create の約 81%。残りの大半は `insertBefore` と `strip` である
- Rust のみの推定（0.155 ms、範囲が広い）は `checked`・`find_slot`・前回値コピー・割り当ての合計で、`checked` 単独は 36.5 のとおりごく小さい
- update（0.161 ms）は `validate_keys` 17%・残る行の照合と fill 50%・`strip` 23%。clear（0.562 ms）は `textContent` の消去を含む照合が 95% で、`strip` は 0.7%。詳細は `aggregate.txt`

### 36.5 除去構成による寄与

同じラウンドの plain との差（5 ラウンドの中央値と範囲）。plain の create は 1.424 ms。

| 構成 | create 差 | 割合 | update 差 | clear 差 |
|---|---|---|---|---|
| `owned-nochecked` | −0.020 ms（−0.033〜−0.013） | −1.4% | −0.007 | +0.012 |
| `owned-nostrip` | −0.069 ms（−0.082〜−0.063） | −4.8% | −0.040 | −0.022 |
| `owned-nochecked-nostrip` | −0.081 ms（−0.106〜−0.064） | −5.7% | −0.046 | −0.026 |
| `owned-checkedx8` | +0.021 ms（+0.010〜+0.031） | +1.5% | +0.020 | −0.003 |
| `legacy-base`（旧 API） | −0.045 ms（−0.090〜−0.037） | −3.1% | +0.368 | +0.121 |

- `strip_dangerous_attrs` は create で約 0.07 ms（4.8%）。除去の差（0.069 ms）と区間マークの値（0.073 ms）が一致する。update でも 0.040 ms で、update の 25% に当たる
- `Binding::checked` は 1 回あたり 1.5 ns（範囲 0.7〜2.2 ns、傾き (x8 − plain) / 7 / 2,000 回）で、create 全体では 0.003 ms（0.2%）。検証を外した差（0.020 ms）はこれより大きいが、外すと `check` の match が消えてコード配置も変わる。傾きが下限の見積りで、除去の差は上限の見積りとして読む。どちらでも寄与は 2% 以下
- 2 つを外した差（0.081 ms）は個別の差の和（0.089 ms）より小さく、重なりは小さい
- 旧 API との create の差は本セッションで 0.045 ms（plain 1.424 ms、legacy 1.377 ms、+3.3%）。2 つを外した差（0.081 ms）はこの差を上回る。つまり 2 つを外せば、新 API の create は旧 API を下回る。update は新 API が 0.37 ms 速く、clear は 0.12 ms 速い

### 36.6 `run_csr` の値と §35 との突き合わせ

`run_csr.mjs`（25 反復 × 5 ラン）の create_op は、fandhe（新）が mean 1.432 ms・p50 1.4 ms、fandhe-legacy が mean 1.376 ms・p50 1.4 ms で、mean の差は 0.056 ms（+4.1%）、p50 では差が出なかった（mean・p50 とも新旧で同じく 5 ランの中央値）。update_op は新が mean 0.180 ms・p50 0.2 ms、旧が 0.584 ms・0.6 ms。§35 の「create_op +15.4%（1.3 → 1.5 ms）」は p50 の刻み 0.1 ms で 2 段動いた値で、本セッションの mean の差（0.045〜0.056 ms）は刻みより小さい。create の差は 1 回の計測では p50 で見分けられない大きさで、§35 の判定の根拠にした差の多くは量子化に由来する可能性がある（§35 の判定自体は変えない）。

### 36.7 削る候補（寄与の順）

安全機構を弱める案は候補から外す。

1. **束縛点の書き込み（0.369 ms、25.7%）と解決（0.315 ms、22.0%）**: 合わせて create の約 48%。書き込みは 2,000 回の `nodeValue` 設定で、DOM の費用が主。解決は 1 行あたり 10 回の呼び出し（`firstChild`・`nextSibling`・`nodeType` と型確認）で、複製直後の未接続ノードを辿る。型確認は fail-closed の前提なので外せないが、「複製した木の経路は雛形から決まる」ため、経路を行ごとに辿らず雛形から 1 回だけ求めて使い回す案は、型確認を残したまま呼び出しを減らせる（解決 10 → 2 回前後の見立て。未検証）
2. **複製（`cloneNode`、0.209 ms）・fragment への追加（0.112 ms）・`insertBefore`（0.132 ms）**: 行数に比例する DOM の費用で、行ごとの複製を 1 回にまとめる案（§21 の create の 1 回呼び出し化と同系）以外に安全機構と無関係な削減余地は小さい
3. **Rust のみの残差（0.155 ms、範囲 0.092〜0.163 ms）**: `find_slot` の線形探索・前回値の `String` コピー・割り当て。安全機構に関わらない純粋な費用で、`checked` は 0.003 ms なのでほぼ全部が別の費用である。前回値コピーは初回の書き込み（前回値が空）では省けるが、1,000 行ぶんの割り当てで効果は 0.1 ms 以下と見る（未検証）
4. **`strip_dangerous_attrs`（0.073 ms、5.1%）**: この `refresh` で作った行は、コンパイル時の雛形を複製し `BoundValue` 経由（属性 sink の直前で再検証）でだけ書き、同じ同期処理の中で挿入するため、その間に外部のスクリプトは走らない。この性質から、新規に作った行は除外しても「外部から付いた危険属性を残さない」保証が弱まらない見立てで、除外すれば create で約 0.07 ms（4.8%）減る。ただし除外の可否は、本ベンチの外（SSR からの採用行・同期的な外部変更を許す経路）を含めて別途設計判断が要る。残る行（update）は外部変更を正す目的があるため外せない。1 行あたりを `hasAttributes()` 1 回へ減らす案も同様に別途検討する（未検証）
5. **`Binding::checked`（0.003 ms、0.2%）**: 書き込みの唯一の入口で外せず、費用も小さい。候補から外す

寄与の合計は、create で 2 つの安全機構ぶんが 0.08 ms（5.7%）、これを外しても残る費用の大半は DOM 呼び出し（複製・解決・書き込み・追加・挿入の約 1.1 ms）である。§35.8 の見立てのうち `strip` は裏づけられ（0.07 ms）、`checked` は裏づけられなかった。

### 36.8 未検証・制約

- 本ベンチの束縛はテキストだけで、URL 検証は走らない。URL 属性を持つ行では `checked` の費用が増える
- 区間 `reconcile`・`assemble` の update は、残る行への `fill` が `assemble` に入る。Rust のみの残差は推定で、`full` の偏り比（2.00）により DOM 時間は上側に偏る。残差の範囲（0.092〜0.163 ms）が広い
- `length`・`item` は配列・NodeList・NamedNodeMap で区別できないため、`strip` の工程内訳は分類でなく区間時間で取った
- 除去構成は検証コードの有無で最適化の結果（コード配置）が変わる。除去の差は、傾き（1 回の費用）と合わせて読む
- 新 API の工程別カウンタ（`run_counters.mjs --stages`）・paint（PROTOCOL §2.2）・P/E コアの配置は測っていない。1 セッションの計測で、§35 と別日のビルド（BASE が違う）である
- 候補のうち「解決の経路を 1 回だけ求める」「新規行の strip 除外」は設計の実装・判断が別途要る（本節は実装しない）

### 36.9 再現手順・生データ

- 生データは [`docs/reports/assets/owned-stage-timing-4397/`](assets/owned-stage-timing-4397/)（`plain`・`marks`・`full`・`nochecked`・`checkedx8`・`nostrip`・`both`・`legacy`・`csrowned`・`csrlegacy` の各 `.jsonl`、`quiet.log`・`events.log`・`wasm-sha256.txt`・`aggregate.txt`）。`csr*.jsonl` は `notes` から Chrome 実行ファイルのパスを除いた
- 手順は `bench/owned-stage-timing/README.md`（`spike.sh build`、`run.mjs --profile owned`、`aggregate.mjs`）。計測ドライバー（5 ラウンド・静かさの確認）はリポジトリへ入れていない（§33・§35 と同じ）

## 37. create の費用を安全機構を弱めずに削る実装と手元計測（#4398）

### 37.1 変更

- **束縛点の解決（wasm-client `template_dom`・`template_slot`）**: 束縛ごとにルートから辿り直す方式をやめ、直前の束縛の経路と共有する接頭辞のノードを使い回す走査にした。走査手順は `Template` の束縛の経路だけから `ParsedTemplate::new` で 1 回作り、文書順でない並びや重複経路では祖先から辿り直す側へ倒す（native 単体テストで素朴な解決と全束縛で一致を確認）。ルートの複製は束縛ごとから 0 回になり、`ROW`（`tr` に 2 つの `td`、各テキスト）の木の移動は 5 回から 4 回になる
- **型確認は束縛ごとに残した**: テキストは `nodeType == TEXT_NODE` の 1 回だけにした（Text インターフェースに限られ、重複していた `instanceof` を外した）。属性は従来どおり `Element` へ確かめる。誤形状の DOM が `Err` になることを wasm テストで固定した
- **`strip_dangerous_attrs`（wasm-full）**: `hasAttributes()` が偽なら走査せず戻る。属性が無ければ除去対象も無いので厳密に等価で、属性を持つ要素では呼び出しが 1 回増えるだけである
- 書き込みの sink（`nodeValue`・`setAttribute`・`removeAttribute`）と入力境界（`BoundValue`・`Template`）は変えていない

### 37.2 採らなかった案

- **新規行の `strip_dangerous_attrs` を省く（§36.7-4）**: `template!` はハイフンを含むタグ名と `is` 属性の束縛を受け付け、カスタム要素の反応は `insertBefore`・`setAttribute` の中で同期的に走る。Mutation Events を残すブラウザでは `DOMNodeInserted` のリスナーも挿入中に走る。「複製から strip までに外部スクリプトは走らない」前提が成り立たず、危険属性の除去を弱めるため採らない
- **`Binding::checked` の集約**: 寄与 0.2% で、書き込みの唯一の入口
- **前回値 `String` のコピー省略**: update の同値スキップが前回値に依存する
- **`cloneNode` の 1 回化**: 本節の範囲外

### 37.3 手元計測（参考値。採否の判定は #4399）

`bench/csr/run_csr.mjs --framework fandhe`（25 反復）を、変更前後のビルドで 3 ラウンド交互に実行した。条件は判定用でない: ホストの負荷が高く（load average 約 12）、wasm-opt は pin の 116 でなく別版のため `BENCH_SKIP_WASM_OPT=1` で両方を最適化なしにし、Chrome は 159 の Chrome for Testing を使った。相対比だけを読む。

| ラウンド | create_op 前 (ms) | create_op 後 (ms) | update_op 前 | update_op 後 |
|---|---|---|---|---|
| 1 | 1.596 | 1.592 | 0.200 | 0.160 |
| 2 | 1.624 | 1.588 | 0.184 | 0.164 |
| 3 | 1.556 | 1.536 | 0.192 | 0.172 |
| 中央値 | 1.596 | 1.588 | 0.192 | 0.164 |

create_op の中央値の差は 0.008 ms（約 0.5%）で、タイマーの刻み（0.1 ms）とラウンド間のばらつき（約 0.07 ms）より小さく、効果は確認できなかった。3 ラウンドとも後が前以下だが、向きだけで有意とは言えない。§36 の見立て（解決の呼び出し減と `strip` の前置判定で約 0.1 ms）は、この条件では裏づけられていない。静かなホスト・pin の wasm-opt・工程別計測（`bench/owned-stage-timing`）での再確認は #4399 に委ねる。

### 37.4 未検証

- 工程別の再計測（解決・strip の寄与の変化）は行っていない
- 属性を持つ行（`strip` の前置判定が 1 回の呼び出し増になる経路）の費用は測っていない

