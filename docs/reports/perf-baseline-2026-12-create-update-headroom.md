# create_op・update_op の余地（§42、#4485）

## 状態

- 本ファイルは #4485 の途中成果で、Mac mini での判定計測は未実施（未検証）。受入基準（p50 が 0.1 ms 刻みで 1 段下がる）を満たしたとは主張しない。
- #4495 で `bench/owned-stage-timing/` の BASE を `3107b820d` へ更新し、全 patch が当たる（`spike.sh check`）。`no-strip.patch` は、main から `strip_dangerous_attrs` が消えた（#4437）ため廃止した。
- #4495 で create・update の工程別の時間を取り直した（下の「工程別の時間と候補の判定」）。計測は手元機の参考値で、Mac mini の判定ルールを満たしたとは主張しない。
- この計測は pin の wasm-opt（116）を適用していない。`bench/owned-stage-timing/README.md` の手順ではスキップ時の数値は報告に使わないため、表は工程の内訳を示す参考値に留め、候補の採否は pin の wasm-opt を適用した再計測まで未判定とする。

## 判定ルール（計測前に固定）

| 系列 | 上限 | 合格 |
|---|---|---|
| create_op_ms | 1.400 | 5 ランの p50 の下側中央値が 1.300 以下 |
| update_op_ms | 0.200 | 同 0.100 以下 |

- 他の系列は #4443 の値の +5% 以内（create_ms 7.100 / update_ms 1.600 / clear_ms 0.600 / clear_op_ms 0.500）。
- 全ランで `rows_ok`・`escape_ok` が真。
- 量子化から逆算した mean の目標は update_op が 0.140 以下、create_op が 1.330 以下。

## 実装した削減

- `TemplateList::update` が、新しいキー列を検証済みの現在のキー列と要素ごとに完全比較し、一致するときだけ `validate_keys` とキー列の再確保を省く。
  - 一致しなければ従来どおり検証する。fail-closed 後は `keys` が空なので非空の列とは一致せず、検証と再構築が走る。
  - 書き込みの入口（`BoundValue`）・型確認・属性 sink の再検証には触れていない。
- 寄与の大きさ: 取り直した update（wasm-opt なしの参考値）では、キー列の検証は 0.002 ms（update 平均 0.112 ms の 1.9%）で、#4397 の約 17% より小さい。製品相当の値は pin の wasm-opt での再計測で確かめる。

## 工程別の時間と候補の判定（#4495）

### 判定ルール（計測前に固定）

- 採る: 候補の推定寄与のラウンド間中央値が、その op の plain 平均の 5% 以上で、かつ 5 ラウンドの範囲の下端が 0 より大きい。満たさなければ採らず、数値を記録する。
- 安全面の条件:
  - C2 は、渡された添字の束縛と値が一致するかを確かめ続ける案に限る。別テンプレートの束縛を拒む性質を弱めない。
  - C3・C4 は、`checked`・型確認・`BoundValue`・属性 sink の再検証・前回値の保持に触れない案に限る。
  - これを満たさない形しか無い候補は、数字にかかわらず採らない。
- 「採る」は後続で実装する候補という意味で、本イシューでは実装しない。
- このルールは pin の wasm-opt を適用した成果物の値にだけ当てる。今回の値（wasm-opt なし）には当てず、候補はすべて未判定とする。

### 計測条件

- BASE `3107b820d287799f4eb997aeca5ff3d4ae214412`、2026-12-17、手元機（Apple M4 Max、macOS 27.2.1）の参考値。Mac mini ではない。
- 負荷: 計測中の 1 分 load average は 4.2〜7.6（19 ユーザーが同居、静かさの基準 3 未満を満たさない）。`load.log` に記録。
- ツール: wasm-bindgen 0.2.127（pin）、Chrome 159（Playwright の実行ファイル指定）、node 24、rustc 1.100.1。wasm-opt は pin の 116 が無く `BENCH_SKIP_WASM_OPT=1` でスキップ（成果物は製品相当ではない）。
- 5 ラウンド × 7 構成（plain・marks・full・nochecked・checkedx8・findslotx8・allocx8）、各 100 反復。ラウンド k は構成順を k−1 回転。無効ランなし（全ランで `rows_ok`・`escape_ok` が真、marks の区間合計は op 平均に一致）。
- wasm の sha256（短縮）: base `6f3e86a6`、timed `066948c9`、nochecked `ace910da`、checkedx8 `70add9b7`、findslotx8 `59325e55`、allocx8 `f2134788`。全文は `wasm-sha256.txt`。

### 方法

- 区間: `entry` `lookup` `action` `keys` `validate` `reconcile` `rows_build` `insert` `assemble_prep` `assemble` `commit_keys` `tail` `exit`。マークは行ループの外にだけ置く。
- 行ごとに起きる DOM 呼び出しは `full` の import 分類で分け、Rust のみの時間は区間から DOM を引いた推定。
- 増幅構成で 1 回あたりの費用を傾きで出す: `findslotx8` は `TemplateInstance::set` の `find_slot` を 1 回あたり 7 回多く、`allocx8` は `instantiate` で束縛点数ぶんの Vec 3 本と前回値用の String（束縛ごと）を 7 回多く確保して捨てる。回数は create・update とも find_slot 2,000（行 1,000 × 束縛 2）、instantiate は create の 1,000 のみ。

### create_op・update_op の工程別（wasm-opt なしの参考値。ms、marks の op 平均に対する割合、列ごとの中央値なので合計は一致しない）

| 工程 | create | 割合 | update | 割合 |
|---|---|---|---|---|
| 状態更新（action） | 0.020 | 1.3% | 0.001 | 1.1% |
| キー列の収集 | 0.001 | 0.0% | 0.001 | 0.7% |
| キー列の検証（同一列の比較 + validate_keys） | 0.038 | 2.4% | 0.002 | 1.9% |
| 照合（reconcile） | 0.007 | 0.5% | 0.005 | 4.3% |
| テンプレート複製（cloneNode） | 0.254 | 16.3% | 0 | 0% |
| 束縛点の解決（走査・型確認） | 0.294 | 18.9% | 0 | 0% |
| 束縛点の書き込み（DOM、行の実体化内） | 0.454 | 29.2% | 0 | 0% |
| fragment への追加 | 0.123 | 7.9% | 0 | 0% |
| 実体化の Rust のみ（推定。find_slot・checked・確保を含む） | 0.192 | 12.3% | 0 | 0% |
| DOM への挿入 | 0.151 | 9.7% | 0 | 0% |
| apply の Vec 準備（old_slots・rows。fresh の確保は照合に入る） | 0.000 | 0.0% | 0.003 | 2.6% |
| 残る行の書き込み（DOM、100 回） | 0 | 0% | 0.048 | 42.5% |
| 残る行の Rust のみ（fill・find_slot・needs_write・前回値の比較。推定） | 0.016 | 1.1% | 0.056 | 49.7% |
| キー列の確定・入口・出口 | 0.012 | 0.8% | 0.004 | 3.4% |
| marks の op 平均 | 1.553 | 100% | 0.112 | 100% |

- plain の op 平均: create 1.563 ms [1.510〜1.602]、update 0.121 ms [0.108〜0.140]。
- update は 1,000 行のうち 100 行だけ DOM を書く。時間の約 92% は書き込み（DOM 42.5% + その判定の Rust 49.7%）で、キー列の検証・照合・Vec 準備は合わせて約 9%。

### 候補別の寄与（wasm-opt なしの参考値。plain 平均に対する割合）と判定

| 候補 | op | 推定 ms（中央値 [範囲]） | 割合 | 判定 |
|---|---|---|---|---|
| C2 find_slot の添字渡し | create | 0.007 [0.006〜0.011] | 0.5% | 未判定 |
| C2 find_slot の添字渡し | update | 0.011 [0.009〜0.012] | 8.8% | 未判定 |
| C3 instantiate の確保集約（上限の目安） | create | 0.035 [0.022〜0.037] | 2.2% | 未判定 |
| C4 のうち old_slots・rows の準備（assemble_prep 区間） | create | 0.000 [0.000〜0.001] | 0.0% | 未判定 |
| C4 のうち old_slots・rows の準備（assemble_prep 区間） | update | 0.003 [0.003〜0.003] | 2.4% | 未判定 |

- 1 回あたりの費用は find_slot が create 3.7 ns・update 5.3 ns、instantiate の確保が 34.6 ns（束縛 2 の行）。`checked` は create −1.2 ns・update 1.9 ns で測定誤差の範囲。
- 判定はすべて未判定とする。値は wasm-opt なしの成果物のもので、README の手順上、採否の根拠に使わない。pin の wasm-opt を適用して再計測し、上の判定ルールを当て直す。
- C2 の推定値は `find_slot` 全体の費用で、添字渡しでも束縛の一致確認（安全面の条件）を残すため、削れる分はその一部（本ベンチは束縛 2 で、走査 1〜2 回が確認 1 回になる程度）。
- C3 の値は確保そのものの上限の目安で、確保をまとめても消せない分を含む。
- C4 の値は `assemble_prep` 区間（`old_slots`・`rows` の準備）だけで、`host.fresh` の確保は `reconcile` 区間に入り含まない。C4 全体（fresh を含む Vec 削減）の寄与は測っていない。
- 判定は op 平均に対する割合で行い、0.1 ms 刻みの p50 では判定しない。

### 限界

- 手元機の高負荷下・wasm-opt なしの値で、ラウンド間の範囲が広い（create の plain は 1.510〜1.602 ms）。候補の採否には使わない。
- `full` の DOM 時間は per-call 計時の偏り（約 3 倍）を持つ参考値。Rust のみの値はそこからの推定。
- 本ベンチの束縛はテキストだけで URL 検証は走らない。`checked` の寄与は下限。
- `querySelectorAll` は mount で 1 ランに 2 回呼ばれ、この計測では未分類のまま集計した（`profile.mjs` では以後 `dom_read_other` に分類）。2 回なので工程別の値への影響は無視できる。

### 再現

```bash
bash bench/owned-stage-timing/spike.sh check
bash bench/owned-stage-timing/spike.sh build
```

以降の手順は `bench/owned-stage-timing/README.md`。生データと集計は `docs/reports/assets/owned-stage-timing-4495/`（`aggregate.txt`・各 `jsonl`・`wasm-sha256.txt`・`load.log`）。

## 採らなかった候補

- 安全機構（`checked`・型確認・前回値の保持・`unchecked_into` への置換）を弱める案は採らない。

## 未検証・後続

- Mac mini での 5 ラン交互計測（判定ルールの p50）は未実施。
- pin の wasm-opt（116）を適用した工程別の再計測と、C2・C3・C4 の採否の判定は未実施（未起票）。C4 は `host.fresh` の確保を別区間で測る必要がある。起票は承認を得てから行う。
- update の残りは「残る行の書き込み判定（Rust）」と DOM 書き込みが大半で、この 2 つの内訳は未分解。
