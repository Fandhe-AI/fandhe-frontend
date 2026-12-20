# bench/create-stage-timing

CSR の create の fandhe と vanilla の差を、create_op の段と op の外（layout）に分けて測る計測専用スパイク（#4530）。
製品コード（`crates/*`）・`templates/`・`bench/csr/fandhe`・`bench/csr/apps/*` は変えない。パッチは BASE を一時ディレクトリへ展開したコピーにだけ当てる。結果と判定規則は、`docs/reports/perf-baseline-2026-12-create-op-breakdown.md`（§50）、`docs/reports/perf-baseline-2026-12-create-stage-layout.md`（§53。BASE を `41fc0aff3` へ上げ、vanilla-shape・vanilla-page を足した）、`docs/reports/perf-baseline-2026-12-create-stage-confirm.md`（§60。BASE を `a0e174ce7` へ上げ、`fandhe-callnoargx8` と段ごとの検定・境界の費用の割合 (B) を足した）、`docs/reports/perf-baseline-2026-12-create-layout-cause.md`（§64。layout の差を style・layout・GC・その他に分ける）、`docs/reports/perf-baseline-2026-12-create-stage-batch.md`（§67。行の一括生成の後の create_op の差を段に分ける）に置く。

**世代（`SPIKE_SET`）**: `spike.sh` は既定で `batch`（BASE `ab1e135bd`。行の一括生成を入れた main）を使う。§53・§56・§60・§64 の再現は `SPIKE_SET=legacy`（BASE `a0e174ce7`）で行う。`session.sh` は `SESSION_SET` が `batch-stage`・`batch-stage-xcheck` のとき `batch`、それ以外のとき `legacy` にする。一括の経路は `instantiate` を通らないので、1 行ずつの経路を増幅する構成（`clone-x8`・`resolve-x8`・`write-x8`・`call-x8`・`call-noarg-x8`・`alloc-x8`・`create-element*`・`import-node`）と `create-marks`・`vanilla-clone` などは `legacy` にだけ置く（`batch` の BASE には当たらない、または create を通らない）。

## 構成

| ファイル | 役割 |
|---|---|
| `spike.sh` | 固定 BASE を展開して構成ごとにパッチを当て、同じパスでビルドし `bench/.tmp/create-stage-timing/<構成>/` へ置く。`check` はビルドせず全パッチが当たるかを確かめる。dist へ置く経路は作らない |
| `vanilla-build.mjs` | spike.sh 専用。パッチ済みの vanilla を `bench/csr/build.mjs` と同じ esbuild 設定でバンドルする |
| `create-marks.patch` | `fandhe-timed`。create の経路に 11 個の区間マーク（`__fwStage.mark`）。行ループの内側にはマークを置かない |
| `vanilla-marks.patch` | `vanilla-timed`。vanilla の `create`・`render` に区間マーク |
| `vanilla-shape.patch`・`vanilla-page.patch` | `vanilla-shape` は vanilla の `#bench-table` を fandhe と同じ外枠（`tbody#bench-body`・`table` 直下の空白テキスト 2 個）にする。`vanilla-page` はさらにページ骨格（`lang="ja"`・ボタンの文言と `type`・`div#status` なし）をそろえる。layout の差の原因（§53 の (L)）の切り分け用 |
| `vanilla-clone.patch` | `vanilla-clone`。fandhe と同じ組み立て方（`<tr>` 雛形の `cloneNode` + `firstChild`/`nextSibling` の走査 + `nodeType` 確認 + `nodeValue` 書き込み）を JS で行う。`innerHTML` は使わない |
| `call-noarg-x8.patch` | `fandhe-callnoargx8`（§60）。束縛ごとに引数なしの `noop()` を 2 回 × 7 回余分に呼ぶ。`call-x8`（引数なし + `&str`）との差から文字列 1 回の費用を分ける |
| `clone-x8.patch` ほか `*-x8.patch` | 増幅。1 行（書き込みは 1 束縛）あたり当該の仕事を 7 回余分に行い捨てる。`(x8 − base) / 7` が 1 op あたりの当該段の費用。安全判定とライブ DOM は変えない |
| `batch-marks.patch`・`batch-profile.mjs` | `fandhe-batch-timed`（§67）。一括の経路に 18 個のマーク（うち 2 つは `fw_build_rows` の JS の先頭と `return` の直前）。行ループの内側にはマークを置かない。区間表と群は `batch-profile.mjs`（`--profile create-batch`） |
| `batch-{clone,append,walk,write}-x8.patch` | JS 本体の増幅（§67）。1 行（書き込みは 1 値）あたり当該の仕事を 7 回余分に行う。複製・2 つの切り離した fragment の間での移動・走査と `nodeType` の確認・`substring` と切り離した Text への `nodeValue` 書き込み。ライブ DOM は変えない |
| `batch-args-x64.patch`・`batch-handle-x8.patch` | 境界の増幅（§67。任意の突き合わせ）。引数の変換（同じ引数の JS 関数を 63 回余分に呼ぶ。1 op に 1 回の呼び出しで区間が小さいため回数を増やした）、戻り値の変換（直前の配列を返す JS 関数を 7 回余分に受けて捨てる） |
| `batch-stage.mjs` | JSONL → §67.1 の判定（G・M・S・C・X）。`--dir <agg>` |
| `amp-counts.mjs` | create 1 回あたりの DOM 呼び出しと JS import の回数を数える（増幅が対象だけを 8 倍にしていることの決定的な確認。時間の計測ではない） |
| `profile.mjs` | 区間表（fandhe 12・vanilla 7）。`bench/stage-timing/run.mjs` の `--profile create` / `vanilla-create` が読む |
| `validate-run.mjs` | 1 ランの JSONL が無効ランの条件に当たらないかを確かめる |
| `aggregate.mjs` | JSONL → 差の再現（G）・段の帰属（S。段ごとの検定、full からの 6 段の表、残りの参考値を含む）・境界の呼び出しの費用の割合（B）・組み立て方と境界の分離（V）・layout の差の原因（L）・増幅の傾き（C）の markdown |
| `dom-shape.mjs` | create 後の `#bench-table` の形（ノード数・コメント・属性・テキストの分け方）を JSON で出し、`--diff` で比較する |
| `layout-probe.mjs` | 既定（`--mode metrics`）は create の前後の CDP `Performance.getMetrics` の差分で、時間の判定には使わない補助。`--mode trace` は mark で窓を切った trace を style・layout・GC・その他へ縮約し（`trace-attr.mjs`）、fandhe では wasm メモリの伸長も数える。`--mode relayout` は同じ DOM の 2 回目の flush を測る。`--names` は trace のイベント名だけを出す（#4573、§64） |
| `trace-attr.mjs`・`layout-cause.mjs` | trace の縮約（純関数）と、(G1)(G2)(A)(N)(M)(R) の判定・無効ランの検証（§64.1）。自己テストは `*.test.mjs` |
| `layout-overlap.mjs` | trace の縮約を、layout の窓に GC が重なった反復とそうでない反復に分ける探索用の集計（§64.6。判定には使わない） |
| `create-element.patch`・`create-element-direct.patch`・`import-node.patch` | 複製方法の比較（#4557）。`fandhe-createel` は雛形の DOM から組み立て手順を 1 回読み、`createElement`・`setAttribute`・`createTextNode`・`appendChild` で再生して走査・型確認は現行どおり。`fandhe-createel-direct` はさらに束縛点を組み立て中に控えて走査を省く（`typed()` は通す）。`fandhe-importnode` は生きた文書へ `importNode(deep)` で複製する。計測専用で、製品には入れない |
| `clone-method.mjs` | 上の 3 構成と `fandhe-base` の plain ランを判定規則（§56.1）で判定する。`--shape-same`（dom-shape が same の構成）に無い構成は除外する。自己テストは `clone-method.test.mjs` |
| `session.sh` | 共有計測機で静かさの確認・ビルド・セッション（14 ラン × 5 ラウンド、ラウンドごとに回転）・無効ランの判定・集計までを回す。他の利用者のプロセスは止めない。静かさの判定は `bench/quiet/`（規則は同 README）。§48・§50 の値は旧規則（単発 20%）で採取 |

増幅パッチの限界: `write-x8` は切り離した Text へ 2 値を交互に書く（同値書き込みの近道を避けるため）。`call-x8` は no-op の import 呼び出しで、JS 側の本体が空なので境界の固定費の下限に近い。`alloc-x8` は確保と解放の対で、再確保（realloc）の費用は含まない。`bookkeep-x8`（`find_slot_at`・`needs_write`・前回値の更新）は未実装。

## 手順

```bash
(cd bench/csr && npm ci --ignore-scripts)
bash bench/create-stage-timing/spike.sh check                       # 既定は SPIKE_SET=batch。§53〜§64 の再現は SPIKE_SET=legacy を付ける
bash bench/create-stage-timing/spike.sh build                       # SPIKE_ONLY=<構成> で 1 構成だけ（現在の世代に無い名前はエラー）
node bench/stage-timing/run.mjs --profile create-batch --mode marks --dist bench/.tmp/create-stage-timing/fandhe-batch-timed --reps 100   # legacy は --profile create・fandhe-timed
node bench/create-stage-timing/dom-shape.mjs bench/.tmp/create-stage-timing/fandhe-base --out shape.json
bash bench/create-stage-timing/session.sh <出力ディレクトリ>   # 共有計測機。環境: BENCH_CHROMIUM、pin の wasm-bindgen / wasm-opt
```

複製方法の比較（#4557）は `SESSION_SET=clone-method bash bench/create-stage-timing/session.sh <出力ディレクトリ>`（4 構成の plain 4 ラン × 5 ラウンド。ビルドも 4 構成だけ）。layout の差の帰属（#4573）は `SESSION_SET=layout-cause`（plain 4・trace 4・relayout 3 の計 11 ラン × 5 ラウンド。ビルドは 4 構成）。

一括生成の経路の段分解（#4591、§67）は `SESSION_SET=batch-stage bash bench/create-stage-timing/session.sh <出力ディレクトリ>`（8 ラン × 5 ラウンド。ビルドは 8 構成）。直接のマークと増幅の突き合わせ（任意）は `SESSION_SET=batch-stage-xcheck`（4 ラン × 5 ラウンド）。回数の確認は `node bench/create-stage-timing/amp-counts.mjs bench/.tmp/create-stage-timing/<構成>`。

DOM 呼び出しの回数は、`BENCH_ALLOC_COUNTER` を `spike.sh` が拒むため採らず、コードの数え上げ（レポート §56）で示す。

自己テスト: `for t in bench/create-stage-timing/*.test.mjs; do node "$t"; done`。
決定的なカウンタは `BENCH_ALLOC_COUNTER=1 bash bench/csr/fandhe/build.sh` の後に `node bench/csr/run_counters.mjs --framework fandhe`（`BENCH_ALLOC_COUNTER` を立てたままの `spike.sh build` は拒否する）。
