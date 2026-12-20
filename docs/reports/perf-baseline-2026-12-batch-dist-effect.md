# 性能の再ベースライン（2026-12）: 行の一括生成の効果を、配布物に近い wasm で確かめる（§69）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) の分割先で、§69 を収める。他の節の所在は同ファイルの索引で引く。

**状態: 計測済み（2026-12-20、3 セッション、n=15）。判定は `confirmed`（69.5）。** 判定規則（69.4）は計測の前に固定したもので、固定したコミット（`25305603`）より後に変えていない。

## 69. 行の一括生成の効果を、配布物に近い wasm で確かめる（#4593）

### 69.1 目的と背景

- §65 の行の一括生成（ADR-4、製品化は #4587）は、create の op を 0.416 ms、op + layout を 0.438 ms 縮め、update・clear に悪化は無かった。ただしこの値は、一覧の更新が 1 か所だけで、wasm-full の配線もハイドレーションの入口も持たない計測用アプリ（`bench/csr/fandhe`）のものである（§65.7）
- 一括の経路は、`Binding::checked`・`find_slot_at` を `#[inline(always)]` にして呼び出し元を 1 か所に保つ前提で作られている。更新箇所が複数ある wasm では、単相化・インライン化の結果が変わりうる
- 利用者の配布物に近い wasm で、**create が速くなるか**と、**update・clear が遅くならないか**を確かめる。製品は変えない（計測用アプリと、一括を実行しない対照だけを足す）
- 引き継いだ行（ハイドレーション）の更新は、一括の経路を通らない。一括の有無で変わらないことを確かめる

### 69.2 計測アプリと構成

アプリは `bench/batch-dist-effect/app/`（独立 workspace・`--locked`）。詳細は [`bench/batch-dist-effect/README.md`](../../bench/batch-dist-effect/README.md)。

| 項目 | 内容 |
|---|---|
| 依存 | `bench/csr/fandhe` と同じ 4 件（core・interactive・wasm-full・wasm-bindgen）。`Cargo.lock` は `bench/csr/fandhe/Cargo.lock` を種にし、wasm-bindgen は 0.2.127 |
| release 設定・wasm-opt | `templates/app/wasm`・`examples/interactive-view-transitions/wasm` と同じ（opt-level s・LTO・codegen-units 1・panic abort・strip debuginfo）。wasm-opt 116 |
| wasm-full の feature | dist-server が配布する集合（`WASM_DIST_FEATURES`、`wasm-bindgen-exports` を含む）。公開名は `bench_` / `side_` で始め、wasm-full の参照用の `mount`・`hydrate` とぶつけない |
| 計測する一覧 | `#bench-table`（`Bench`）。`bench/csr/fandhe` と同じ 1,000 行・同じ DOM の形・同じ操作（create・update・clear）。束縛はテキストだけで、一括の対象 |
| 更新箇所 | 別の型 `Side`（テキストだけの一覧・属性束縛つきの一覧・単一領域）を足す。`OwnedRuntime` は型ごとに単相化されるため、反映と新規行の挿入の経路が計測アプリの 2 型で 2 組入る（wasm-full の参照用エントリの `AppState` がもう 1 組持つ）。関数名つきの wasm で、`Bench`・`Side`（と `AppState`）それぞれの `apply_with`・`insert_new_run` が別の関数であることを確かめる（`wasm-funcs.mjs`） |
| 配線・ハイドレーション | 両方の型で `wire`（イベントのルート委譲）が実際に呼ばれる。`#side` は起動のたびに `hydrate` する。`hydrated.html` は `Bench` も SSR 済みの 1,000 行を `hydrate` で引き継ぐ。配布する wasm に公開名・`addEventListener` の import・一括の JS の import が残ることを確かめる（`wasm-surface.mjs`） |
| 計測する操作 | `window.__bench` の create・update・clear（`bench/stage-timing/run.mjs` がそのまま呼ぶ）。引き継いだ行は `reset` → `update`（`run-hydrated.mjs`） |

| 構成 | 中身 |
|---|---|
| `batch` | 固定 BASE（`ab1e135bdca3424bab639ecc7e92a49b43f8e1f2`、origin/main）のまま |
| `batch-aa` | `batch` の成果物の複製（版数の印だけ違う A/A の対照） |
| `rowwise` | `rowwise.patch`。一括のコードを wasm に残したまま、一括の入口（`Batched::build`）で `black_box(false)` を見て必ず 1 行ずつの経路へ戻す。§65 の inert と同じ考え方で、一時コピーにだけ当てる |

3 構成は 1 回の起動で、同じパス・同じ手順で順にビルドし、そのビルドだけを測る。

### 69.3 計測前の確認（`precheck.sh`。時間は測らない）

ビルド直後に次を確かめ、1 つでも不合格なら計測へ進まない（`session.sh` の終了コード 6）。

- 配布する wasm: `bench_*`・`side_hydrate` の公開名、`addEventListener` の import、`fw_build_rows` の import が 3 構成とも残る。`batch` と `batch-aa` は同じ wasm、`rowwise` だけ違う
- 関数名つきの wasm: `Bench`・`Side` それぞれに `apply_with`・`insert_new_run` がある
- 実際の Chrome（`check.mjs`）
  - 一括の関数の呼び出し: batch は create と `#side` の fill で 1 回以上、rowwise は 0 回。引き継いだ行の更新（`update`・`reset`）は両方 0 回
  - DOM: create 後の `#bench-table`、fill 後の `#side`、引き継ぎページの `#bench-table`（引き継いだ直後と、clear → create の後）が 2 構成で同じ（値・属性・テキストノードの分け方を含む全木の sha256）
  - 配線: `#bench-table` と `#side` の中の `data-action` 要素への実クリックで状態が変わる
  - ハイドレーション: `hydrated.html` の `#bench-table` と `#side` のノードが作り直されない（ノードの同一性）
  - 既定エスケープ: ラベルは文字として入り、script・img・svg が増えず、ダイアログ・ページエラーが出ない
- 短いラン（reps 3）で `rows_ok`・`escape_ok` が真

手元の開発機（計測機ではない）で、上の確認がすべて通ることを確かめた。確認の道具が不具合を見つけることは、純関数の自己テスト（`bench/batch-dist-effect/*.test.mjs`）で確かめた。手元の数値は結論に使わない。

### 69.4 判定規則（計測値を見る前に固定する）

§65.4 と同じ規則で、対象を「batch が rowwise より速いか・遅くないか」に読み替える。変えた点は表にまとめる。

**計測の単位**

- 1 ランは、同じ構成の 2 回の計測を続けたもの。
  - mount の系列: `node bench/stage-timing/run.mjs --profile create --mode plain --reps 300`。`create` は反復ごとの `op_ms + layout_ms` の平均、`create_op` は `op_ms` の平均。update・clear も同じランから採る
  - 引き継いだ行の系列: `node bench/batch-dist-effect/run-hydrated.mjs --reps 300`。反復ごとに `reset`（状態を初期値へ戻す。行は作り直さず、変わった label だけを書き戻す）→ 測る `update`。測る間は create・clear を呼ばない
- 1 ラウンドは 3 構成を 1 回ずつ、1 セッションは 5 ラウンド。最大 5 回の試行から有効な 3 セッション（n=15）を採る。セッション間隔は 20 分以上（`GAP_S=1200`。直前のセッションの終わりから数える）、静かさは `bench/quiet/`、待ちの上限は 4 時間
- 回転は「採れたセッション数 × 5 + ラウンド − 1」を 3 で割った余り。15 ラウンドで、各構成が各位置に 5 回ずつ来る
- 有効なセッションが 2 つなら n=10 で判定し、2 つ未満なら「判定なし（未検証）」とする。n=10 では、各構成が各位置に来る回数は 3〜4 回になる
- 無効ラン（無効ならそのランを 1 回だけやり直し、続けて無効ならセッションを捨てる）: どちらかの系列の終了コードが非 0、`rows_ok`・`escape_ok` が真でない、反復数の不一致、版数の印の不一致、引き継ぎの系列で `adopted` が真でない（測定の前後とも）、ビルドの sha256 の不一致（`snippets/` の JS と html を含む。不一致は残りの試行をせずに終わる。終了コード 7）

**判定**

差は同じラウンドの対で取り、両側の正確な符号検定をかける（実装は `judge.mjs`。符号検定・しきい値・集計は `create-batch/rows-judge.mjs` のものを使う）。

- create の d = rowwise − batch（正なら batch が速い）。非退行の d = batch − rowwise（正なら batch が遅い）。A/A は batch-aa − batch
- 「差あり」= p < 0.05 かつ、op は 0.005 ms 以上（`update`・`clear` の op）、total（op + layout）は 0.05 ms 以上。向きは中央値の符号で読む

| # | 条件 |
|---|---|
| 0 | n < 10、または create の A/A（batch-aa − batch）が有意かつ中央値の絶対値が閾値以上（create_op 0.014 ms、create 0.05 ms）なら「判定なし（未検証）」 |
| 1 | create_op: p < 0.05 かつ中央値 ≥ 0.014 ms（d = rowwise − batch） |
| 2 | create（op + layout）: p < 0.05、中央値 ≥ 0.05 ms、かつ各セッションの中央値がすべて正 |
| 3 | 非退行（mount の update・clear）: op が有意かつ +0.005 ms 以上、または total が有意かつ +0.05 ms 以上、のどちらにも当たらない（batch − rowwise） |
| 4 | 非退行（引き継いだ行の update）: 規則 3 と同じ基準。遅い向きに当たれば退行。速い向きに（同じ基準で）当たれば退行ではないが、予期しない差として注記する（引き継いだ行は一括の経路を通らないため）。どちらにも当たらなければ「変わらない」 |
| 5 | payload: 3 構成の合計 gzip（`snippets/` を含む）を記録する。合否に使わない |
| 6 | 安全面: 69.3 の確認が合格していること。数値より優先する |

規則 3・4 の各操作（update・clear・引き継ぎ update）は、その操作の A/A（batch-aa − batch）が同じ基準（有意かつ op 0.005 ms 以上、または total 0.05 ms 以上、向きは問わない）に当たるときは、その操作の非退行を「判定なし」とする。A/A が当たる環境では、非退行の閾値（0.005 ms）より小さい差を読めないためである。

**判定名と読み方**（優先順位は表の上から。上の行に当たれば下は見ない。ただし規則 3・4 の A/A で判定なしになった操作が残り、他に遅い向きの操作が無いときも `undecided` とする。退行の有無を判定できないためで、遅い向きの操作が別にあれば `regression` が先になる。A/A に当たった操作は、静かさの確認の記録（`quiet.log`）と合わせて原因を探す）

| 判定 | 条件 | 読み方（計測の前に固定する） |
|---|---|---|
| `undecided` | 規則 0、または入力不足（payload・安全面） | 結論を出さない。環境を確かめて計測し直す |
| `unsafe` | 規則 6 を満たさない | 数値を見ずに製品側の不具合として issue 化する |
| `regression` | 規則 3 または 4 で、いずれかが遅い向きに当たる | create の効果の有無にかかわらず、この判定を優先する。batch と rowwise は同じコードを持つので、差は「一括で作った行の状態」（メモリ上の並び・JS の参照番号）によるものと読む。引き継いだ行だけが遅い場合は、引き継ぎは一括を通らないので、コードの配置の影響か環境の影響で、A/A の再確認と再ビルドで確かめるまで原因を断定しない。ADR-4 の「update・clear が遅くならない」前提を崩すので、オーナー判断のために issue を起票する（製品を戻すかは本計測では決めない） |
| `confirmed` | 規則 1・2 を満たし、規則 3・4 に当たらない | ADR-4 の効果は配布物に近い wasm でも保たれる。§65.7 の「配布用の wasm は未検証」を解消する。create_op の中央値を §65.6 の 0.416 ms で割った保持率を記録する（0.5 未満でも `confirmed` で、効果は薄まったが有意と書く。判定には使わない） |
| `op-only` | 規則 1 を満たし、規則 2 を満たさない。規則 3・4 に当たらない | create の op は縮むが、op + layout には届かない。op の外（layout・GC）へ移っただけの可能性を排除できない。ADR-4 の効果の記述を「op の中だけ」に限り、製品は戻さない（退行ではない） |
| `absent` | 規則 1 を満たさない。規則 3・4 に当たらない | §65 の効果は、更新箇所が 1 か所のアプリに限る値で、配布物に近い形では再現しなかった。ADR-4 の効果の記述を「計測用アプリでの値」に限り、原因（単相化・インライン化・配線のコード量など）の調査を別の issue にする。退行は無いので、一括のコード（payload は約 3.6 KB 増）を残すかは、効果が無いことを前提にオーナーが判断する |

**参考値**（記録だけで、判定に使わない）

- create の layout（`layout_ms`）の反復平均の対の差（rowwise − batch）。中央値・範囲・正負・p
- create_op・create の保持率（§65.6 の値に対する比）
- 引き継ぎ update と mount の update の op・total
- 3 構成の合計 gzip と差（規則 5）

**§65.4 からの変更点**

| 項目 | §65.4 | 本節 | 理由 |
|---|---|---|---|
| 目的 | 試作の採否 | 採用済みの効果が、配布物に近い wasm でも出るかの確認 | 製品化済み（#4587）で、採否を決めない |
| 比べる構成 | main・main-aa・split・inert の 4 構成 | batch・batch-aa・rowwise の 3 構成 | rowwise が inert 相当で、比べる相手そのもの。pre-batch の main は含めない（69.6） |
| 差の向き | d = main − split | d = rowwise − batch | 同じ（正なら一括が速い） |
| 回転 | 4 構成（各位置 3〜4 回） | 3 構成（各位置 5 回） | 15 ラウンドが 3 で割り切れ、位置の偏りが無い |
| アプリ | `bench/csr/fandhe`（更新箇所 1 つ） | `bench/batch-dist-effect/app`（2 つ以上、配線・ハイドレーションあり） | 本節の目的 |
| 1 ランの計測 | mount の 1 系列 | mount の系列に、引き継いだ行の update を足す | 一括の有無で変わらないことの確認 |
| A/A の使い方 | create_op・create だけが規則 0。update・clear は参考 | 加えて update・clear・引き継ぎ update の非退行を、A/A が当たれば判定なしにする | 非退行の閾値（0.005 ms）が小さく、A/A が同程度に動く環境では読めない |
| 非退行 | update・clear（遅くならないこと） | 加えて引き継ぎ update。速い向きの差は注記 | 引き継ぎ update は一括を通らず、速くなるのも予期しない |
| payload | leptos の 41,572 B 未満を合否に使う | 記録だけ | 比べる 2 構成が同じ一括のコードを持ち、leptos との比較は §66 の領分 |
| 安全面の確認 | `rows-safety.mjs`（専用アプリで非 ASCII・型違い・故障を確認） | `check.mjs`（計測するそのアプリで、一括の経路・DOM の一致・配線・ハイドレーション・エスケープ） | 安全面は §65 で確認済み。本節は配布物に近い形でも経路が変わらないことを確かめる |
| inert の読み方表 | あり | なし | rowwise との比較が直接の読みになる |
| 結果の名前 | adopt・reject・undecided | confirmed・op-only・absent・regression・unsafe・undecided | 採否ではないため |
| 同じ | A/A（規則 0）、create_op の閾値 0.014 ms、create の閾値 0.05 ms とセッション中央値の符号、非退行の閾値（op 0.005 ms・total 0.05 ms）、n=15・n=10 の扱い、静かさ・待ちの上限・無効ラン・ビルドの sha256 の照合 | | |

### 69.5 結果

**判定は `confirmed`（規則 1・2 を満たし、規則 3・4 に当たらない）。** 3 セッション、n=15。出典は `assets/batch-dist-effect-4593/agg/judge.md`（手元で `judge.mjs` を回し直して一致を確かめた。69.8）。規則は 69.4 のまま変えていない。

| 項目 | 値 |
|---|---|
| 計測コミット・BASE の sha | 計測コミット `25305603`（道具と判定規則）。BASE `ab1e135bdca3424bab639ecc7e92a49b43f8e1f2`（wasm-client 0.15.0・wasm-full 0.62.0） |
| 環境 | Chrome 155.0.8059.80、wasm-bindgen 0.2.127、wasm-opt 116（規則で固定）。rustc はコミット `0ef1bc386`（wasm に残ったパスより。§68 の記録の `rustc 1.100.0 (0ef1bc386 …)` と同じ）。機種・OS・node の版は本計測の出力に残っていない（`assets/batch-dist-effect-4593/env.txt`。同日の §68 の記録は Apple M4・macOS 27.0.1・node v24.21.0） |
| セッション | 試行 1〜3 がすべて有効（2026-12-20 21:22〜21:30、21:56〜22:05、22:32〜22:40）。間隔は終わりから次の開始まで 25 分 44 秒と 26 分 44 秒 |
| 無効ラン | 0。45 ラン（3 セッション × 5 ラウンド × 3 構成）× 2 系列の 90 件がすべて有効で、やり直し・ラウンドの破棄も 0 |
| ビルドの sha256 | 各セッションの前後 6 回とも一致。batch と batch-aa は同じ値（`af7686fe2c43`…。版数の印は `meta.json` にあり、sha の対象外）、rowwise だけ違う（`a53094a819a6`…）。全値は `build-sha.txt` |

**判定に使う値（create、d = rowwise − batch。正なら batch が速い）**

| 比較 | 中央値 [範囲] ms | 正/負 | p | 閾値 | 規則 |
|---|---|---|---|---|---|
| create_op | 0.434 [0.411, 0.451] | 15/0 | 0.0001 | 0.014 | 1 を満たす |
| create（op + layout） | 0.427 [0.276, 0.528] | 15/0 | 0.0001 | 0.05 | 2 を満たす。セッションごとの中央値は 0.465・0.464・0.422 で、すべて正 |
| A/A create_op（batch-aa − batch） | -0.002 [-0.026, 0.008] | 5/10 | 0.3018 | 0.014 | 0: 有意でない |
| A/A create（batch-aa − batch） | 0.003 [-0.114, 0.067] | 8/7 | 1.0000 | 0.05 | 0: 有意でない |

**非退行（batch − rowwise。正なら batch が遅い）**

| 操作 | op 中央値 [範囲] ms | op p | total 中央値 [範囲] ms | total p | A/A（batch-aa − batch） | 規則 |
|---|---|---|---|---|---|---|
| update（mount） | 0.001 [-0.003, 0.003] | 0.1185 | 0.007 [-0.053, 0.035] | 0.3018 | 当たらない（op -0.000、total -0.013） | 3: 当たらない |
| clear（mount） | -0.002 [-0.013, 0.002] | 0.3018 | -0.003 [-0.014, 0.002] | 0.3018 | 当たらない（op 0.000、total 0.001） | 3: 当たらない |
| update（引き継いだ行） | 0.000 [-0.015, 0.002] | 1.0000 | 0.002 [-0.012, 0.021] | 1.0000 | 当たらない（op 0.000、total 0.003） | 4: 変わらない |

どの操作も、遅い向きにも速い向きにも、有意かつ閾値以上の差は無い。A/A も当たらないので、「判定なし」にした操作は無い。

| 規則 | 結果 |
|---|---|
| 5 payload（記録だけ。gzip B） | 3 構成の合計は batch 113,836・batch-aa 113,836・rowwise 113,874（差 -38）。wasm の gzip は 107,252 と 107,290。raw は 242,269 と 242,334 |
| 6 安全面 | 合格（69.3 の確認がすべて通った。下） |

**安全面（69.3。計測の前にビルド直後の確認を 1 回通した）**

- 配布する wasm: `bench_*`・`side_hydrate` の公開名が 7 件、`addEventListener` の import が 2 件、`fw_build_rows` の import が 1 件残る（公開 25・import 140）。3 構成とも同じ。関数名つきの wasm（`funcs-batch.json`・`funcs-rowwise.json` は同じ値）に、`apply_with` が計 19 関数（`Bench` 7・`Side` 4・wasm-full の参照用の `AppState` 8）、`insert_new_run` が計 3 関数（3 型に 1 つずつ）ある
- Chrome 155.0.8059.80 で `problems` が空。一括の呼び出しは batch が create 1 回・`#side` の fill 1 回・引き継ぎページの clear → create 1 回、rowwise は各 0 回（引き継いだ行の `update`・`reset` は両方 0 回）。create 後・fill 後・引き継ぎ後・clear → create 後の DOM の sha256 が 2 構成で同じ。配線の実クリック、ノードが作り直されないこと、ラベルが文字として入ることも通った。短いラン（reps 3）の `rows_ok`・`escape_ok` も真。計測の 90 ランも `rows_ok`・`escape_ok` が真で、引き継いだ行の `adopted`（測定の前後）も真だった

**参考値（判定に使わない）**

| 項目 | 値 |
|---|---|
| create の layout（`layout_ms`）の rowwise − batch | -0.002 [-0.135, 0.077] ms、p=1.0000。有意な差は無い（範囲 -0.135〜0.077 ms） |
| 保持率（§65.6 の値 0.416・0.438 ms に対する比） | create_op 1.04、create 0.98。別の日・別のアプリ・別の対の値と並べただけで、効果の増減は読まない |
| 15 ラン × 構成の中央値（create の op / op + layout） | batch 0.940 / 6.394 ms、batch-aa 0.939 / 6.388 ms、rowwise 1.371 / 6.841 ms |
| update の op / total | mount: batch 0.120 / 1.625 ms、rowwise 0.119 / 1.625 ms。引き継いだ行: batch 0.112 / 1.614 ms、rowwise 0.112 / 1.613 ms |

**読み方**

- 規則の読みどおり、ADR-4 の効果は配布物に近い wasm（配線・ハイドレーションの入口・計測アプリの更新箇所 2 型・配布する feature 集合）でも、この計測用アプリでは保たれた。§65.7 の「配布用の wasm は未検証」は、この範囲で解消する。§65 の節は書き換えない。比較相手は一括のコードを残した rowwise で、一括を持たない main との比較は含まない（69.6）
- create の差は op の中にあり、op + layout でも同じ大きさだった。layout の窓の差は有意でなかった（参考値）。op と layout の窓の中では、差が layout へ移った形は見えない。窓の外（GC など）は測っていない
- 効果が出ない・退行する場合の原因の見立てと対応案（受け入れ条件）は、`confirmed` なので該当しない
- **payload の gzip 113,836 B は、本計測用アプリの大きさである。§66 の fandhe の 39,544 B（`bench/csr/fandhe`）とは別のもので、比べない。** 内訳は次のとおり。

| gzip B | bootstrap | glue | wasm | snippet | 合計 |
|---|---|---|---|---|---|
| 本アプリ（batch。`agg/sizes.md`） | 405 | 5,640 | 107,252 | 539 | 113,836 |
| §66 の fandhe | 204 | 3,663 | 35,138 | 539 | 39,544 |

  release 設定（opt-level s・LTO・codegen-units 1・panic abort・strip debuginfo）と、wasm-opt（pin の 116、`-Os --strip-debug --strip-producers`）は、両アプリの `Cargo.toml`・`build.sh` を読んで同じことを確かめた。違いは次の 3 点である。(1) `bench/csr/fandhe` は wasm-full を `default-features = false` で feature なしに使う。本アプリは dist-server が配布する `WASM_DIST_FEATURES` の 8 件（`wasm-bindgen-exports`・`headless-wiring`・`collapsible`・`dialog`・`popover`・`tooltip`・`position`・`action-keydown`）を有効にする。(2) 一覧の型を `Bench`・`Side` の 2 つ持つ。(3) `wire`・`hydrate` を実際に呼ぶ。配布する wasm の公開面は 25 の export と 140 の import である。**どの違いが何バイト増やしたかは測っていない。** 本計測の payload は batch と rowwise の差（-38 B）を見るためだけの記録である

### 69.6 限界

- batch と rowwise は同じコードを持つ（rowwise は一括のコードを残して実行しないだけ）。差は「一括が実行されたか」に限り、一括のコードが入ったこと自体の影響（配置・インライン化）は、この比較では見えない。一括を持たない main との比較は §65 の inert − main（計測用アプリだけ）にとどまり、配布物に近い形では測らない
- 一括の対象はテキスト束縛だけの雛形に限る（§65.7）。属性・URL の束縛を含む雛形には効果が無く、`Side` の属性束縛つきの一覧は対象外のまま
- 計測するのは `Bench` の 1 つの一覧。`Side` は起動時に引き継ぎ、配線とクリックで確かめるが、計測の操作には含めない。更新箇所が 2 つ以上あることの効果は、wasm の中の単相化の有無（`wasm-funcs.mjs`）で担保し、計測アプリの 3 つ目の型や NestedList は含めない。関数名つきの wasm にある `AppState` の経路は、計測の操作から呼ばない
- `index.html` の mount は `Bench` を空の一覧から作る。配布物の実際の画面を再現したものではなく、wasm-full の `default` 全部の feature も含めない（dist-server の集合）
- 引き継ぎの系列は `hydrated.html` を 1 回開き、`reset` → `update` を繰り返す。ハイドレーション自体の時間、引き継いだ行の clear、引き継いだ行へ重ねる create は測らない（clear → create の後の DOM が同じことだけを 69.3 で確かめる）
- `#bench-table` の DOM の形が `bench/csr/fandhe` と同じことは、`bench/create-stage-timing/dom-shape.mjs`（形の要約）で手元で 1 回確かめただけで、`precheck.sh` には入れていない。値を含む全木の比較は batch と rowwise の間だけ
- 計測用アプリの合計 gzip は wasm-full の配布用の feature を含むため、§59・§66 の payload（`bench/csr/fandhe`）と比べない。記録は batch と rowwise の差を見るためのもの
- 生成コードはビルド先のパスでも変わる（§65.7）。判定は 1 回のビルドに対する結論で、ビルドし直したときに同じ差になるかは測らない
- 製品の BASE は固定の sha で、本計測の間に main が進んでも測り直さない。`BDE_BASE` で別の sha を指定すると `rowwise.patch` が当たらないことがあり、`variants.sh check` が検出する
- 計測機 1 台・Chrome 1 種類（155.0.8059.80）の結果で、他の環境へ一般化しない。機種は本計測の出力に残っていない（69.5）
- 「規則 3・4 に当たらない」は、有意かつ閾値（op 0.005 ms・total 0.05 ms）以上の差が無いという意味で、差が 0 という意味ではない。閾値より小さい差は、この計測では読めない（update の total は対の範囲が -0.053〜0.035 ms と広く、符号検定は有意でなかった）
- 計測したのは、この計測機・この Chrome・この計測用アプリ・1 回のビルドだけである。保持率 1.04・0.98 は別の日・別のアプリ・別の対との並べ書きで、効果が増えた・減ったとは読まない。利用者の実アプリへも一般化しない
- 静かさの確認はラン直前の標本（3 標本 × 5 秒）だけで、ラン中は見ていない。ラン中に他の負荷が入っても、この計測は検出できない
- 機種・OS・node の版は本計測の出力に残っていない（69.5）。同日の §68 の記録で補ったが、同じ計測機かどうかは出力からは確かめていない

### 69.7 再現手順

前提は [`bench/batch-dist-effect/README.md`](../../bench/batch-dist-effect/README.md)。`build` は `bench/csr/fandhe/Cargo.lock` と同じ版の wasm-bindgen（0.2.127）と wasm-opt 116 が要る。

```bash
(cd bench/csr && npm ci --ignore-scripts)
export PATH=<wasm-bindgen 0.2.127 と wasm-opt 116 のある bin>:$PATH BENCH_CHROMIUM=<Chrome の実行ファイル>
bash bench/batch-dist-effect/variants.sh check
bash bench/batch-dist-effect/session.sh <出力ディレクトリ>   # 共有計測機。ビルド・確認・3 セッション・判定まで（約 80 分。静かさの待ちで延びる）
```

3 セッションの構成の順は `BDE_PRINT_ORDER=1 bash bench/batch-dist-effect/session.sh <出力ディレクトリ>` で、計測せずに確かめられる。
生データから判定を再現する場合は、`agg/` の JSONL を `judge.mjs` へ渡す（`--batch`・`--batch-aa`・`--rowwise`・`--h-batch`・`--h-batch-aa`・`--h-rowwise`・`--payload <batch>:<rowwise>`・`--safety ok`）。

### 69.8 計測の経過

- 規則を固定したコミットは `25305603`（道具は `3b9fa6d0`）。計測の後に 69.4 を変えていない（`25305603` の 69.4 の節と現在の節を `cmp` で比べて一致）
- `session.sh` を 1 回起動し、終了コード 0 で終わった（`events.log` に `DRIVE_DONE good=3 attempts=[1 2 3]`）。ビルドの sha256 は各試行の前後で一致した
- 静かさの確認（`quiet.log`）は busy 51 行・quiet 116 行。ラン直前は 45 ラン中 40 ランで 1〜2 回 busy になり、静かになるまで待ってから走らせた。ラウンドの破棄・やり直し・無効ランは 0。当たりはすべて CPU のスパイクで、原因のプロセスは記録していない。内訳は `quiet.log` を見る
- 手元（計測機でない開発機）で、`agg/` の JSONL を `judge.mjs` へ渡して判定を作り直し（`--payload 113836:113874 --safety ok`）、計測機の `judge.md` と一致を確かめた。純関数の自己テスト 5 本は、計測機でも計測の前に通っている
- 生データは `assets/batch-dist-effect-4593/` に置く。ラン別の JSONL（`raw/`）・`valid.list`・ビルドログ・`stderr`・関数名つきの wasm は置かない
