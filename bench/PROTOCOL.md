# フレームワーク横断ベンチマーク プロトコル（v2）

`bench/` はフレームワーク横断のパフォーマンス比較ハーネスの正本である。
旧ハーネス `_/bench/`（2026-08-11 の SSR 11 種・CSR 7 種比較、issue #1313）は
git 管理外（`.gitignore` の `/_/`）だったため喪失し、比較対象リストも復元
できなかった。本ハーネスはその教訓から **git 管理下に再構築した v2** であり、
以下を満たす。

- 比較対象フレームワークのリストを本ファイルに正として記録する
- npm 依存は `--ignore-scripts` で導入し（REQ-12 サプライチェーン対策）、
  lockfile（`package-lock.json`）をコミットして再現性を保つ
- 生成物（`node_modules/` / `dist/` / `results/` / `target/`）は
  `bench/.gitignore` で除外し、ソース・手順のみを管理する

**旧記録値（issue #1313、2026-08-11）との順位互換はない。** 対象リスト・
フレームワークバージョン・環境が異なるため、v2 の計測結果は v2 系列内での
みで比較する。旧記録値と並べる場合は必ず両者の計測日と系列を明記する。

## 1. 比較対象フレームワーク（正）

バージョンの正は各 `package.json`（`--save-exact` 固定）と
`package-lock.json`。fandhe-frontend はローカル workspace の path 依存で
**現行コードを計測する**（crates.io 公開版ではない）。

| フレームワーク | SSR | CSR | payload | 備考 |
|---------------|-----|-----|---------|------|
| fandhe-frontend | ✔（xtask bench-ssr。HTTP 込みは §11） | ✔（wasm、`csr/fandhe/`） | ✔（wasm + glue） | workspace 現行コード |
| vanilla JS | ✔（最小ノード木 + 既定エスケープ経由シリアライズ） | ✔（素の DOM API） | ✔ | ベースライン。SSR も HTML 文字列直接組み立てはしない（リポジトリ規約準拠） |
| React | ✔ react-dom/server | ✔ | ✔ | |
| Preact | ✔ preact-render-to-string | ✔ | ✔ | |
| Vue | ✔ vue/server-renderer | ✔（render 関数、SFC 不使用） | ✔ | |
| Svelte | ✔ svelte/server | ✔（svelte/compiler → esbuild） | ✔ | |
| Lit | ✔ @lit-labs/ssr | ✔ lit-html + repeat | ✔ | |
| leptos | ✔（`ssr-rust/`、`to_html`） | —（実行時間は対象外。同一 UI の検証のみ `run_csr.mjs --framework leptos`） | ✔（`csr/leptos/`、wasm + glue） | Rust 製。SSR は `ssr-rust/`、payload は `csr/leptos/`（#4230）。いずれも隔離 workspace で root の依存グラフへ入れない。版は各 `Cargo.lock` |
| dioxus | ✔（`ssr-rust/`、`dioxus-ssr::render`） | —（対象外） | — | 同上。rsx に `html` 要素がなく `body` を根にする（§8.3） |
| Solid | ✔ solid-js/web renderToString | —（対象外） | — | CSR は JSX 変換（babel-preset-solid）必須のため対象外。idiomatic でない hyperscript 実装で比較するのは公平でないという判断。再評価トリガー: esbuild 系で Solid 変換が公式サポートされたとき |
| sailfish | ✔（`ssr-rust/`） | — | — | Rust テンプレートエンジン。版の正は `ssr-rust/Cargo.lock` |
| maud | ✔（`ssr-rust/`） | — | — | 同上 |
| askama | ✔（`ssr-rust/`） | — | — | 同上 |
| hypertext | ✔（`ssr-rust/`、maud 風構文） | — | — | 同上 |

SSR 14 種（うち Rust 製の leptos・dioxus・sailfish・maud・askama・hypertext は `ssr-rust/`）・CSR 7 種・payload 9 種（CSR 7 種 + leptos + fandhe-thin）。リストの増減は本表の更新 + 該当
ハーネスへの実装追加をワンセットで行う（表と実装の乖離を作らない）。

js-framework-benchmark（JFB）は上表とは別系統の比較である。

| 対象 | 計測 | 備考 |
|------|------|------|
| fandhe-frontend（JFB keyed、`jfb/fandhe/`） | CPU 01〜09、サイズ 41・42 | `OwnedRuntime::mount` と委譲リスナーだけを通る通常運用と同じ経路。workspace 現行コード（path 依存） |
| JFB 内の比較相手（既定 `vanillajs` `wasm-bindgen` `solid` `leptos`） | 同上 | 固定コミットの JFB から取得。`JFB_REFERENCES` で増減できる。`--skip-references` で fandhe 単独でも測れる |

手順と公平性注記は §9 を正とする。

## 2. ワークロード定義

### 2.1 SSR（`ssr/run_ssr.mjs`、xtask bench-ssr と同一ワークロード）

`crates/xtask/src/bench_ssr.rs` の定義を正とし、JS 側はそれを忠実に再現する。

- DOM 構造: `html > body > (header > h1 "Benchmark") + (table id="bench-table" > tbody > tr × rows) + (footer > p "generated {rows} rows")`
- 各 `tr` = `td`（連番 i、0 始まり） + `td`（ラベル）
- ラベル: `Row {i} & "quoted" 'single' <script>alert(1)</script>`
  （既定エスケープ対象 5 文字 `& < > " '` を含む。**必ず各フレームワークの
  既定エスケープ経路＝テキストノードとして出力**し、raw HTML 系 API は
  使わない）
- rows1k = 1,000（ウォームアップ 20 回、計測 100 回）、
  rows10k = 10,000（ウォームアップ 2 回、計測 10 回）
- 計測対象は `renderRows(rows)` の呼び出し全体である。Node 勢 7 種では
  ラベル生成・コンポーネント実行・木（vnode / テンプレート）の生成を
  タイマー内に含む。framework ごとの範囲は §8.1、指標上の位置付けは §6、
  公平性は §4 を参照
- fandhe（xtask）は 1 反復で 2 系列を出す。`rows1k` / `rows10k` は描画のみ、
  `with_tree_rows1k` / `with_tree_rows10k` は木構築込み（Node 勢と並べる系列）
- 統計（ラン内統計）: mean / min、p50・p95 は「ソート済み配列の
  `floor(p*(n-1))` 番目」（線形補間なし、xtask と同一アルゴリズム）。
  ラン間の集計は §7 に定義する
- 検証（fail-closed）: escape_ok・row_count_ok（`<tr` 出現回数 = 1,000）。
  escape_ok は「生出力のすべての `<` がワークロード構成タグの許可リスト
  （+ ハイドレーション用コメント）に一致すること」の走査と、「既知の実体
  参照をデコードした後の文字列に期待ラベル全文が行数分ちょうど 1 回ずつ
  出現すること」の 2 層で判定し、部分的なエスケープ漏れ（開始タグのみ生
  等）も検出する（実装・詳細契約は `ssr/lib/verify.mjs`、セルフテストは
  `node bench/ssr/lib/verify.test.mjs`）

- Rust テンプレートエンジン勢（sailfish / maud / askama / hypertext）は
  `ssr-rust/`（独立 workspace、`crates/*` への path 依存なし）で同じ
  ワークロードを再現する。ラベルは各エンジンの既定エスケープ経路（sailfish の
  `<%- %>`、maud の `PreEscaped`、askama の `|safe`、hypertext の `Raw` 系は
  使わない）で出力する。検証は `ssr-rust/common` の `verify`（上記 2 層判定に
  補助検査を加えた fail-closed 判定）を leptos / dioxus と共用し、1 つでも偽なら
  終了コード 1 になる。`common` のテストは期待 HTML を文字列組み立てではなく
  `fandhe-frontend-core` のノード木 API で生成し、不正出力は生成後の限定置換で作る。
  出力キーは `run_ssr.mjs` と互換（`rows1k` / `rows10k` 等）

### 2.2 CSR（`csr/run_csr.mjs`、v2 新規定義）

旧ハーネスの create/update/clear の操作分類を継承しつつ、操作内容は v2 で
再定義した（旧 update の正確な内容は復元不能だったため）。

- create: 1,000 行を生成（行 i = `{id: i, label: <SSR と同一ラベル>}`）。
  キー付きリスト描画を持つフレームワークは id をキーに使う
- update: `i % 10 === 0` の行の label 末尾へ ` !!!` を追記して再描画
  （100 行更新）
- clear: 全行削除
- 計測境界: 当初はページ内 `performance.now()` で「操作関数呼び出し →
  ダブル requestAnimationFrame（描画完了）」を 1 計測とする方式だったが、
  実測により**不採用**とした。この環境の chromium（snap 版）は headless
  でも rAF が約 60Hz（平均間隔 17.5ms）固定であり、
  `--disable-frame-rate-limit` / `--disable-gpu-vsync` を付けても解除
  できないことを確認済みである。ダブル rAF 境界は常に約 33ms の vsync
  床を伴うため、全フレームワークの create が 31〜33ms へ張り付き判別力を
  失っていた。代わりに「`__bench[op]()` の完了（各アプリは戻り値の
  await 完了時点で DOM 反映済みであることを保証する。具体的には
  React は `flushSync`、Preact は props 駆動のトップレベル `render()` の
  同期性（state を hooks に持たせず、操作ごとに `render()` を呼び直す。
  `preact/test-utils` の `act()` はテスト専用モジュールで production
  bundle 純度〔§4〕に反するため不採用）、Vue は
  `nextTick()` の待ち受け、Svelte は `flushSync()`。vanilla/lit/fandhe は
  元々同期反映のため変更不要） + `bench-table` 要素の `offsetHeight`
  読み出しによる強制 layout flush」を計測境界とする。**paint（実際の
  画面書き換え）は計測に含まない既知の限界**であり、rAF 待ちを
  廃したことで「体感相当の描画完了時間」の近似はできなくなった代わりに、
  vsync 量子化のない高分解能な JS 実行 + layout コストの計測になっている
- **分離計測（イシュー #1377）**: 上記の一体計測はさらに
  `performance.now()` 3 点（op 開始前 / `__bench[op]()` 完了直後 /
  `offsetHeight` 読み出し後）で取り、`op_ms`（DOM 反映まで）・
  `layout_ms`（強制 layout flush）・`total_ms`（従来境界と同一定義）へ
  分離して結果 JSON へ記録する。**フレームワーク間比較の KPI は
  `total_ms`**（既存 `create_ms`/`update_ms`/`clear_ms` キーと同一定義で
  系列連続、意味不変）とし、**fandhe 改善イシュー群（#1371 配下）の改善
  追跡 KPI は `op_ms`** とする（layout flush は全フレームワーク共通の床
  であり、ハーネス側の改善では縮まらないため）。この計測点はハーネス
  共通ヘルパー（`__benchMeasure`）にのみ存在し、fandhe 専用の計測点・
  分岐は作らない（公平性注記 §4 と整合）。結果 JSON のキー追加は後方
  互換（既存キー不変・`<op>_op_ms`/`<op>_layout_ms` の 6 キー追加、
  `workload_schema_version` は 1 のまま据え置き）。1 反復内では
  `op_ms + layout_ms === total_ms` が成り立つが、統計値（mean/p50/p95/
  min）は系列ごとに独立集計するため percentile の加法性はない。
  `performance.now()` の分解能（chromium 既定で約 100µs）に対し、clear の
  `layout_ms`（数十 µs 台）は分解能限界に近くノイズが大きい点に留意する
- 反復: ウォームアップとして計測前に create→clear を 5 往復（未計測）
  行った後、create / update / clear 各 25 回反復する。create・update・
  clear のいずれも**毎回、未計測の create（layout flush 付きの
  settleOp 経由）で未更新の 1,000 行へリセットしてから計測する**
  （create は毎回 clear 後にリセットしてから計測、update・clear は
  毎回 create 後にリセットしてから計測）。update に before リセットを
  付けず 25 回連続で適用する初期実装は、対象行の label へ ` !!!` が
  累積し（1 回目 +4 文字 → 25 回目で +100 文字）、本節が定義する
  「100 行へ ` !!!` を追記」という同一ワークロードを毎回計測できて
  いなかったため是正した（PR #1370 レビュー指摘）。いずれのリセット
  手順も同じ layout flush 付きで未計測実行し、リセット由来の pending な
  レイアウト再計算が後続の計測値へ混入しないようにする
- 反復数の変更: `--reps <1..1000>`（既定 25）で create / update / clear（`--extra-ops`
  の各操作を含む）の反復数を変えられる。ウォームアップの 5 往復は変えない。範囲外・
  非整数・値の欠落・重複はブラウザ起動前に終了コード 1 で拒否する。KPI の比較値は
  既定のまま測る。変えた計測はレポートに回数を書き、結果 JSON の `iters` で確かめる
- clear だけの反復数の変更: `--clear-reps <1..1000>`（既定は `--reps` と同じ値）。clear は
  create・update の後に測るため、同じランの create・update の手順は変わらない。7 種の条件を
  そろえるため、`--reps` と違う値は `--framework` を指定したときだけ受理する
- 実行系: playwright-core + システム chromium（ヘッドレス）。ブラウザ
  バイナリはダウンロードせず、`BENCH_CHROMIUM` 環境変数または既知パスから
  検出する。配信は 127.0.0.1 バインドのローカル http サーバ
- 検証（fail-closed）: create 後 1,000 行・td の textContent に生ラベルが
  保持（テキスト挿入＝エスケープ経路の証明）・update 後 ` !!!` 付き 100 行・
  clear 後 0 行。検証専用の `callBench`（ダブル rAF 待ち）は計測経路とは
  独立に残置している
- **既定実行（フレームワーク未指定）の fail-closed 契約**: `run_csr.mjs` /
  `payload/measure.mjs` はいずれも比較対象一覧の正本
  `csr/frameworks.mjs`（`ALL_FRAMEWORKS`、§1 の CSR 7 種と同一）を共有し、
  既定実行では 7 種すべての dist（+ payload 側は各 1 件以上の計測対象
  ファイル）が揃うことを必須とする。1 件でも欠落すれば欠けている名前を
  stderr へ列挙して終了コード 1 にする。`--framework <name>` を明示した
  ときだけ、その 1 件のみの部分実行・成功を許可する（PR #1370 codex
  再レビュー指摘 P1 x2 の是正）
  payload の対象は `PAYLOAD_FRAMEWORKS`（`ALL_FRAMEWORKS` + leptos + fandhe-thin の 9 種）で、既定実行では leptos・fandhe-thin の dist も必須とする。leptos は CSR 実行時間を報告しないため `ALL_FRAMEWORKS` には入れず、`run_csr.mjs` は `--framework leptos` の明示指定（同一 UI の `rows_ok`・`escape_ok` 検証用）でだけ受理する（#4230）。

**fandhe の実装（#4378）**: `csr/fandhe/` は既定で新 API（wasm-full の CSR ランタイム `OwnedRuntime`〔#4438 以降は常に有効。bench は配布構成にそろえ既定の配線群を外す〕、feature `owned-api`。
`template!` の行テンプレートと `dispatch_action` で create/update/clear を行う）をビルドする。
mount は最初の `bench_*` 呼び出しで遅延して行うため、`run_load.mjs` の初期化時間には含まれない。
旧 API（`apply_keyed_list` 経路）を測る比較構成は、旧 keyed 経路の削除（#4439・#4440）とともに撤去した。
`BENCH_FANDHE_API` は未設定・`owned` のみ受け付ける。

### 2.3 payload（`payload/measure.mjs`）

`csr/dist/<framework>/` の JS（fandhe・fandhe-thin・leptos は .wasm 含む）の raw / gzip
（zlib level 9）/ Brotli（Node 標準 zlib、quality 11・lgwin 22）バイト数。Brotli は
dist-server の事前圧縮と同じパラメータだが、実装が異なる（Node は libbrotli、dist-server は
Rust の brotli クレート）ためバイト数の一致は保証しない。**主指標は gzip のまま据え置き、
Brotli は併記する**（過去の payload 記録・REQ-11 の gzip 200KB 上限との連続性のため。
利用者に届くサイズの参考指標として使い、順位が gzip と Brotli で食い違うときは両方を報告する）。
JFB 42（brotli）は JFB 側の圧縮で、payload の Brotli とは別系列である。
index.html は全フレームワーク共通骨格（起動
コードを持たないマークアップのみ）のため対象外。fandhe の起動コード
（wasm 初期化 + `window.__bench` 束縛）は inline `<script>` ではなく独立
ファイル `bootstrap.js` として dist へ配置し **payload 計測対象に含める**
（他フレームワークは起動コード込みの bundle.js を計測しているため、
fandhe だけ起動コードを index.html へ逃すと非対称になる）。fandhe の
wasm-bindgen glue JS（`fandhe_bench.js`）と `bootstrap.js` は
`csr/fandhe/build.sh` が他 6 種と同じ esbuild で minify（`--minify
--format=esm`）してから配置する（JS 系の esbuild minify:true と同一条件）。
既定実行の fail-closed 契約は §2.2 末尾を参照。

**payload 専用の参考構成（`csr/fandhe-thin/`、#4231）**: wasm-thin 構成（文字列 in・文字列 out、
DOM 適用は JS グルー）の payload を測る参考アプリで、CSR 時間の比較対象ではない。
`CSR_PAYLOAD_ONLY_FRAMEWORKS`（`csr/frameworks.mjs`）に載せ、既定実行（`ALL_FRAMEWORKS`）には
入れない。`run_csr.mjs`（検証のみ）は `--framework fandhe-thin` の明示指定のときだけ受理する。
`payload/measure.mjs` は `PAYLOAD_FRAMEWORKS` に含まれ、既定実行の対象（dist 必須、§2.2）である。`build.sh` と wasm-opt 契約は fandhe と同じ（fail-closed）。
結果は `docs/reports/perf-baseline-2026-12-initial-results.md` §3.7.2。

**スパイク構成（`owned-dom`、#4367）**: Phase 10（#4365）の判定材料として、コンパイル時テンプレート +
DOM 所有権モデル + 前回キー列 keyed 差分を手書きした wasm アプリ（`bench/owned-dom/`、手順は同
README）。`SPIKE_FRAMEWORKS`（`csr/frameworks.mjs`）に載せ、既定実行（`ALL_FRAMEWORKS`）・payload の
既定全種（`PAYLOAD_FRAMEWORKS`）のどちらにも入れない（比較対象数は変えない）。`run_csr.mjs` と
`payload/measure.mjs` は `--framework owned-dom` の明示指定のときだけ受理し、dist は
`bench/owned-dom/build.sh` が `csr/dist/owned-dom/` へ出す。`build.sh` と wasm-opt 契約は fandhe と同じ
（fail-closed）。`window.__bench` は create・update・clear に加え、引数なしの swap（index 1 と 998 を入れ替え）・
remove（index 1 を消す）・select（index 1 を `class="danger"` にする）を持つ。3 つ揃うアプリだけ
`run_csr.mjs` が追加検証（`validateExtraOps`）を行い、`--extra-ops` 指定時は各操作（before=`create`）を
`swap_ms` 等として計測する（持たないアプリへの指定は fail-closed）。採否の計測・判定は #4368 が行う。

**fandhe・leptos の wasm-opt 契約（fail-closed。以下は fandhe の記述。leptos も `csr/leptos/build.sh` と `meta.json` の検証が同じ契約に従う）**: fandhe の .wasm は
`csr/fandhe/build.sh` が wasm-opt（binaryen、`-Os`）で最適化した
production 相当ビルドを正とする。他フレームワークの minify 済み bundle と
同一条件で比較するため、build.sh は wasm-opt を**必須**とし、バージョンを
`WASM_OPT_EXPECTED_VERSION`（`bench/wasm-opt-pin.sh` の定数、現在 116。CSR・JFB の両 build.sh が source する）へ pin する。
未導入・pin 不一致はエラー停止する（実行環境によって fandhe の配布物
サイズが変わる soft-skip は再現性契約違反のため廃止。PR #1370 codex
第 4 巡レビュー指摘）。例外は環境変数 `BENCH_SKIP_WASM_OPT=1` による
明示オプトアウトのみで、このとき build.sh は最適化なしでビルドを継続し
`meta.json` の `"wasm_opt"` へ `"skipped"` を記録する（通常ビルドでは
適用した wasm-opt のバージョン文字列を記録する）。`payload/measure.mjs`
は fandhe を計測対象に含む実行（既定・`--framework fandhe`）で必ず
`meta.json` の `"wasm_opt"` を検証し、meta.json 不在・フィールド不在は
fail-closed でエラー終了、`"skipped"` の場合は fandhe の結果 JSON 行へ
`wasm_opt: "skipped"` を付与し stderr へ警告を出す（未最適化条件での
計測であることを結果自体に明示し、最適化済みビルドとの直接比較への
誤用を防ぐ）。
**wasm の custom section（fandhe・fandhe-thin・leptos）**: 3 構成の `build.sh` は wasm-bindgen に
`--no-typescript --remove-name-section --remove-producers-section`、wasm-opt に
`-Os --strip-debug --strip-producers` を渡し、dist-server の配布条件（`WASM_BINDGEN_ARGS`）と
そろえる。最後に `bench/wasm-sections.mjs --forbid name,producers` で最終 `_bg.wasm` を検査し、
該当 section が残っていれば停止する（`BENCH_SKIP_WASM_OPT=1` の経路も同じ）。検査器の自己テストは
`node bench/wasm-sections.test.mjs`。app テンプレート（`templates/app/tools/wasm/build.sh`）も同じ
フラグだが、利用者環境に node を要求しないため検査は build.sh に持たず、
`node bench/wasm-sections.mjs --forbid name,producers <static/wasm/*_bg.wasm>` を手動で当てる。
**ビルド機の絶対パス（#4527・#4536）**: 5 構成の `build.sh`（csr の fandhe・fandhe-thin・leptos、jfb の fandhe、`owned-dom` スパイク）は
`bench/wasm-path-remap.sh` を source し、cargo へ `--config target.wasm32-unknown-unknown.rustflags=[--remap-path-prefix...]`
を渡して、ホーム・cargo home・rust-src・リポジトリの絶対パスを wasm へ残さない（payload が機械のパス長に依存しない）。
wasm-opt の後に最終 `_bg.wasm` を検査し、残っていれば停止する（値は出さずラベルだけ報告）。
`RUSTFLAGS`・`CARGO_ENCODED_RUSTFLAGS` が設定されていれば、config の rustflags が無視されるため停止する。

`dist/fandhe-counters/`（§10 の割り当てカウンタ入りビルド）は `ALL_FRAMEWORKS` に含まれず、
payload 計測の対象外である。`meta.json` に `alloc_counter` があるビルドは
`payload/measure.mjs` と `csr/run_csr.mjs` がエラー終了で拒否する。

### 2.4 初期化・取得計測（`csr/run_load.mjs`、#4322）

glue JS の `modulepreload` と wasm の `preload` が、wasm の取得開始を JS 評価から切り離せているかを測る。KPI 計測（§2.2）とは別ランナーで、`make bench`・CI には含めない（§5）。

- 実行: `node bench/csr/run_load.mjs [--framework <name>] [--reps <1..100>]`（既定 10 反復。既定実行は `ALL_FRAMEWORKS` 全種必須、`--framework` の明示指定のみ部分実行可）。
- 1 反復ごとに新しい browser context（空の HTTP キャッシュ）で読み込む。シナリオは `rtt0`（遅延なし）と `rtt100`（CDP `Network.emulateNetworkConditions` で latency 100 ms、§12 と同じ）。
- 指標: `init_ms`（`window.__bench` の最初の代入時刻、ナビゲーション開始基準）/ `wasm_fetch_start_ms` / `wasm_response_end_ms` / `wasm_start_minus_js_end_ms`（wasm の `fetchStart` から `.js` の最大 `responseEnd` を引いた値。負なら JS の受信完了前に wasm の取得が始まっている）/ `wasm_initiator_types`（preload が使われると `link`、使われないと `fetch`）/ `wasm_requests_max`（CDP で数えた要求数。二重取得の判定はこれが担う。Chrome の「preload が未使用」警告は load の数秒後に出て、初期化を検知した時点で context を閉じる本計測では捕まえられないため指標に含めない）/ `wasm_single_fetch_ok`（false なら終了コード 1）。wasm を持たないフレームワークの `wasm_*` は null。
- 公平性: 計測点はハーネス側だけで、fandhe 専用の分岐は持たない。fandhe の `index.html` は製品テンプレート（`templates/embed/embed.html`）と同じ preload を持つ。`index.html` は payload の計測対象外（§2.3）のため payload 比較は非対称にならない。loopback の `rtt0` は差がノイズに埋もれやすいので、順序の指標と `rtt100` の `init_ms` で読む。

## 3. 実行手順

前提: Node 24+ / npm、Rust stable + wasm32-unknown-unknown target、
wasm-bindgen-cli（バージョンは `csr/fandhe/` の Cargo.lock に自動整合、
不一致時は build.sh が是正コマンドを提示して停止）、wasm-opt
（binaryen。バージョンは `bench/wasm-opt-pin.sh` の `WASM_OPT_EXPECTED_VERSION` に pin、
未導入・不一致は停止。§2.3 参照）、システム chromium。
`bench/` のシェルスクリプトは macOS（標準の bash 3.2・BSD userland）と
Linux（GNU）の両方でラッパーなしに動く。GNU 専用オプション（`mktemp --suffix`・
`readlink -f`・`date -d` 等）と bash 4 以降の機能（連想配列等）は持ち込まない。
本書のシェル例は bash で実行する。

```bash
# 0) 依存導入（初回・lockfile 更新時のみ。--ignore-scripts 必須）
cd bench/ssr && npm ci --ignore-scripts
cd ../csr && npm ci --ignore-scripts

# 1) SSR（fandhe は xtask、他は Node ハーネス）
cargo run -p xtask --release --locked -- bench-ssr   # fandhe の JSON 1 行
node bench/ssr/run_ssr.mjs                            # 他 7 種の JSON 7 行
# fandhe の HTTP 込み（dist-server 経由、§11）。専用 target-dir で dist-server を release ビルドするため単独で実行する
cargo run -p xtask --release --locked -- bench-ssr-http   # `--runs N`（5..=51、既定 5）
# leptos / dioxus（隔離 workspace。メンバー単位で実行し JSON 1 行を出す。
# `--dump` で 1k 出力の先頭を stderr へ出す。検証失敗は終了コード 1）
cargo run --release --locked --manifest-path bench/ssr-rust/Cargo.toml -p bench-ssr-leptos
cargo run --release --locked --manifest-path bench/ssr-rust/Cargo.toml -p bench-ssr-dioxus
for e in sailfish maud askama hypertext; do   # Rust テンプレートエンジン 4 種（同じ形式）
  cargo run --release --locked --manifest-path bench/ssr-rust/Cargo.toml -p bench-ssr-$e
done

# 2) CSR（fandhe wasm のビルド → JS 各種のビルド → 計測）
bash bench/csr/fandhe/build.sh
node bench/csr/build.mjs
node bench/csr/run_csr.mjs                            # 7 種の JSON
node bench/csr/run_csr.mjs --framework vanilla --reps 100   # 反復を増やす（既定 25。事前宣言した計測だけ）

# 3) payload（既定は CSR 7 種 + leptos + fandhe-thin の 9 種。leptos・fandhe-thin は先に build.sh が要る）
bash bench/csr/leptos/build.sh
bash bench/csr/fandhe-thin/build.sh
node bench/payload/measure.mjs
node bench/payload/lib/sizes.test.mjs   # 計測関数の自己テスト
# Brotli 順位: node bench/payload/measure.mjs | jq -s 'sort_by(.total_brotli) | .[] | [.framework, .total_gzip, .total_brotli]'

# 4) 境界呼び出し数・割り当て数（診断用、§10）
BENCH_ALLOC_COUNTER=1 bash bench/csr/fandhe/build.sh   # dist/fandhe-counters/ へ出力
node bench/csr/run_counters.mjs                        # 7 種の JSON
```

各スクリプトの CLI 引数契約（`bench/csr/frameworks.mjs` の
`parseFrameworkCliArgs` が一元検証）: `--framework` は直後の値が必須で、
値は各スクリプトの許可リストとの完全一致のみ受理し、パス構築・計測開始より
前に不一致を拒否する（値欠落時に既定の全件実行へ倒れる fail-open や、
パス様の値による dist 外アクセスを遮断する）。`--framework` の重複指定・
許可リスト外の未知引数（`--rows-10k-skip` 等の各スクリプトが明示宣言した
フラグを除く）もエラー終了する（fail-closed）。

JFB（js-framework-benchmark）への fandhe 移植は §9 の手順で測る
（`bash bench/jfb/setup.sh` → `bash bench/jfb/run.sh` → `node bench/jfb/aggregate.mjs`）。

結果（stdout の JSON 行）は `docs/reports/` の該当レポートへ手動転記する
（計測日・環境・本プロトコルのコミットハッシュを添える）。中間生成物を
残す場合は `bench/results/`（git 管理外）に置く。

## 4. 方法論の限界・公平性注記

- 現行ハーネスでは React を含む Node 勢 7 種すべてが、ラベル生成・木構築
  をタイマー内に含む（§8.1）。一方 fandhe の `rows1k` / `rows10k` は
  構築済みの木を `render()` する時間だけである。したがって fandhe と
  Node 勢を並べられるのは木構築込み系列（`with_tree_rows1k` / `with_tree_rows10k`、§6）であり、
  旧記録（`docs/reports/perf-improvement-before-after-report.md` §14.2）
  の fandhe 対 Node 勢の倍率（rows1k で約 3.6 倍）は計測範囲が非対称な
  比較である。系列名を明示せずに両者を並べない
- SSR の出力バイト数（`html_bytes_1k`）は framework 間で最大約 2 倍
  （fandhe 118,931 B・solid 95,938 B・svelte 92,965 B・lit 223,037 B）
  異なる。これはテキストのエスケープ対象文字集合とマークアップ
  （コメントマーカー等）の差であり、性能の優劣ではない。分解は §8.2
- fandhe の SSR はネイティブ Rust（xtask、`--release`）、他は Node.js
  ランタイムであり、言語ランタイム差を含む比較である（旧ハーネスも同様）
- CSR の計測境界は「`__bench[op]()` の完了（DOM 反映まで） + 強制
  layout flush」であり、**paint（実際の画面書き換え）は含まない**。
  当初採用していたダブル rAF 境界（ペイント完了の近似）は、この環境の
  chromium が headless でも rAF 60Hz 固定であり回避策
  （`--disable-frame-rate-limit` / `--disable-gpu-vsync`）も効かないため
  不採用とした（§2.2 参照）。各フレームワークが「DOM 反映完了」を
  同期的に保証する手段（React の `flushSync`、Preact のトップレベル
  `render()` 呼び直し（同期 diff・コミット）、Vue の
  `nextTick()`、Svelte の `flushSync()`）を明示的に呼ぶ構成であり、
  フレームワークが本来持つ非同期バッチング自体のコストは（同期化の
  オーバーヘッドを除き）計測から隠蔽される。paint コストを含めた
  「体感相当時間」が必要な場合は、rAF 固定でない実機ブラウザでの
  再計測を別途行う必要がある（本ハーネスの既知の限界）
- 「production 相当」の同一条件は payload だけでなく**実行時間比較にも
  及ぶ**: SSR ハーネス（`ssr/run_ssr.mjs`）は renderer の import 前に
  `process.env.NODE_ENV = "production"` を明示代入する（react-dom/server
  と @vue/server-renderer は NODE_ENV 分岐で dev ビルド〔検証・警告コード
  入り〕へフォールバックし、SSR 実行時間が production ビルドと大きく
  変わるため。他 6 種は NODE_ENV 非依存）。設定値は各結果 JSON の notes へ
  `NODE_ENV=production` として記録され、未設定計測の再発を機械検知できる。
  CSR は build.mjs が `define` で `NODE_ENV=production` を焼き込み、fandhe
  の glue JS / bootstrap.js も minify 済み（§2.3）で、実行時間・payload の
  双方が production 相当ビルドで測られる
- payload 比較の公平性は「各フレームワークの production 相当ビルド同士」
  で成立する: JS 系は esbuild minify + `NODE_ENV=production`、fandhe は
  `--release` + wasm-opt `-Os`（バージョン pin、§2.3）+ glue/bootstrap JS
  の esbuild minify。fandhe だけ
  wasm-opt の有無が環境依存で揺れると比較が成立しないため build.sh は
  fail-closed であり、`BENCH_SKIP_WASM_OPT=1` で意図的に未最適化ビルドを
  計測した結果（`wasm_opt: "skipped"` 付き）は最適化済みビルドの結果と
  同じ表へ混ぜない
- leptos の payload（`csr/leptos/`、#4230）は fandhe と同条件の `--release`
  （`opt-level="s"`・`lto`・`codegen-units=1`・`panic="abort"`・`strip="debuginfo"`）+
  wasm-opt `-Os`（pin）+ glue/bootstrap JS の esbuild minify で作る。leptos が
  推奨する `opt-level="z"` は採らない（採ると leptos の値は小さくなり得る）。
  アプリは `csr` feature のみ（`default-features = false`）でハイドレーションを
  持たない CSR 専用構成であり、各 export は leptos のエフェクト反映
  （`leptos::task::tick()`）を待ってから解決する。値は payload のみ報告し、
  leptos の CSR 実行時間は報告しない
- 各アプリは「そのフレームワークで普通に書いた場合」の実装とし、
  フレームワーク固有の高度な最適化 API（手動 memo 化の作り込み等）は
  使わない。fandhe は keyed_list + `apply_keyed_list_with_previous`
  （wasm-full Runtime が keyed リスト適用に内部で使う主経路と同一の
  プリミティブ。Runtime 自体は JS から更新を駆動する公開 API を持たない
  ため直接呼ぶ。詳細は `csr/fandhe/src/lib.rs` のモジュールコメント）を使う
- fandhe のベンチアプリは `core::fmt` を wasm へリンクさせないため、行 id の
  10 進文字列化を手書き変換（`csr/fandhe/src/lib.rs` の `decimal_digits`）で
  行う（出力は `u32::to_string` とバイト一致）。JS 勢は `String()` などの標準の
  変換を使う。この差は payload を数百バイト動かす（`docs/reports/perf-baseline-2026-12-glue-loader-preload.md` §26）
- wasm 3 構成（fandhe・fandhe-thin・leptos）は custom section（name / producers）の扱いを
  そろえている（§2.3）。JS 系フレームワークは esbuild minify のため対象外。payload の主指標は gzip で、
  Brotli は併記する（§2.3）
- 数値はハードウェア・OS・ブラウザバージョンに依存する。**異なる計測日の
  結果を比較する場合は同一環境・同一コミットで全フレームワークを
  再計測する**（一部だけの再計測値を旧結果の表へ混ぜない）。環境の記録項目
  は §7 を参照

## 5. CI 非常設の理由と更新運用

- 本ハーネスの計測は CI へ常設しない。npm 依存導入経路が REQ-12 の allowlist
  方針と整合しないこと（`docs/ci/a11y-automation-evaluation.md` と同じ
  判断）、および相対比較は回帰検知でなくスナップショット用途であることに
  よる。fandhe 自身の回帰検知は常設 xtask ベンチ（`make bench`）と
  `crates/wasm-full/tests/perf_browser.rs` が担う
- フレームワークの「最新バージョンでの再計測」を行うときは、
  `npm install --ignore-scripts --save-exact <pkg>@latest` で更新し、
  package.json / package-lock.json の差分をコミットしてから全種を再計測する
- lockfile 更新時は `npm audit`（ネットワーク到達可能な環境で）を確認する
- `csr/fandhe/Cargo.lock` は workspace 内クレートを path 依存で参照する独立
  ワークスペースの lock で、root の `--locked` では検査されない。workspace
  内クレートの版を上げる PR では、
  `cargo metadata --manifest-path bench/csr/fandhe/Cargo.toml --format-version 1`
  を実行して lock を再生成し同じ PR に含める。版ずれは CI の `dep-version-check`
  ジョブ（`tools/ci/check-bench-locks.sh`。ハーネスの計測は走らせず lock の整合のみ見る）
  が検知する
- `csr/fandhe-thin/Cargo.lock` も同じ運用で、
  `cargo metadata --manifest-path bench/csr/fandhe-thin/Cargo.toml --format-version 1`
  で再生成する（wasm-bindgen は `csr/fandhe/Cargo.lock` と揃える）
- `owned-dom/Cargo.lock`（#4367）は path 依存を持たず、wasm-bindgen・web-sys・js-sys を
  `csr/fandhe/Cargo.lock` と同じ版へ揃える（外部依存は足さない）。再生成は
  `cargo metadata --manifest-path bench/owned-dom/Cargo.toml --format-version 1`
- `ssr-rust/common` は dev-dependencies でテスト用に `crates/core`
  （`fandhe-frontend-core`）を path 参照しており、`ssr-rust/Cargo.lock` にその版が
  記録される。core の版を上げる PR では
  `cargo update --manifest-path bench/ssr-rust/Cargo.toml -p fandhe-frontend-core`
  （または `cargo metadata --manifest-path bench/ssr-rust/Cargo.toml --format-version 1`）
  で lock を再生成し同じ PR に含める。怠ると `--locked` で拒否される。
  `tools/ci/check-bench-locks.sh` が `bench/` 配下の全 `Cargo.lock`（`ssr-rust` を含む）を
  `cargo metadata --locked` で検査するため、CI の `dep-version-check` ジョブが検知する。
  エンジンの版を上げるときは
  `cargo update --manifest-path bench/ssr-rust/Cargo.toml -p <engine> --precise <版>`
  で lock を更新し、同じ PR に含めて全種を再計測する（Cargo.toml は `=` で
  pin している）。`cargo run` には必ず `--locked` を付ける
- wasm-bindgen-cli / wasm-opt はバージョン一致検証のみで SHA256 検証は
  行わない（本ハーネスは CI 非常設のローカル専用ツールであり、
  `cargo install --locked` 経由で導入すれば crates.io のチェックサム検証を
  受けるため。cargo-deny 等の「SHA256 検証済みプリビルトバイナリ」パターン
  〔`.claude/rules/ci.md`〕との意図的な非対称）
- wasm-opt（binaryen）を更新するときは、`bench/wasm-opt-pin.sh` の
  `WASM_OPT_EXPECTED_VERSION` pin を新バージョンへ書き換えてコミットし、
  同一コミット・同一環境で**全フレームワークを再計測する**（wasm-opt の
  バージョン差は fandhe の配布物サイズを変えるため、pin 更新前後の
  payload 値を同じ表へ混ぜない）。pin と実環境の不一致は build.sh が
  エラー停止で検知する（§2.3）。CSR・JFB の両 build.sh は
  この 1 か所を source する
- JFB の固定コミット（`bench/jfb/lib.sh` の `JFB_COMMIT`）を更新するときは、
  新しい 40 桁 SHA を書いてコミットし、全 framework を再計測する（JFB 側の
  ハーネスの版が変わると結果が比べられなくなるため）
- `jfb/fandhe/Cargo.lock` も `csr/fandhe/Cargo.lock` と同じ運用で、
  `cargo metadata --manifest-path bench/jfb/fandhe/Cargo.toml --format-version 1`
  で再生成する（`check-bench-locks.sh` が自動で対象にする）。wasm-bindgen の版は
  `csr/fandhe/Cargo.lock` と揃える
- スパイクの `BASE` を #4527 以降へ進めるときは、`git archive` の対象に `bench/wasm-path-remap.sh` を加える（build.sh が source する）。古い `BASE` のリストへは足さない（存在しないパスで失敗する）

## 6. 指標定義（スコアボードとの対応）

性能スコアボード（`docs/design/perf-scoreboard.md`、ADR-1 §3.1・§3.3）の
指標と、本ハーネスの出力キーの対応を定める。計測手順の正は本ファイル
（ADR §3.5）である。

| 指標 | 定義（タイマー内の範囲） | 出力キー | 主・副 | 備考 |
|------|------------------------|----------|--------|------|
| SSR 木構築込み | 木（vnode / テンプレート / ノード木）の構築・HTML 文字列化を含む `renderRows(rows)` 全体。木の解放は計測境界に含めない（Node 勢は `await renderRows(rows)` 直後にタイマーを止め GC による解放完了を待たず、Rust 側の drop も計測区間の外に置く） | Node 勢と leptos / dioxus / Rust テンプレート 4 種（`ssr-rust/`）は既存の `rows1k` / `rows10k`（`notes` に `series=tree-inclusive`）。fandhe は `with_tree_rows1k` / `with_tree_rows10k` | 主（ADR §3.3 #2。後続施策の主指標） | fandhe は 1 反復で `t0`（木構築前）・`t1`（`render` 前）・`t2`（`render` 後）を取り、木構築込みは `t0..t2`、描画のみは `t1..t2` とする。キー追加で出力スキーマが変わるため `workload_schema_version` を 1 から 2 に上げた（v1 の baseline は `--baseline` が拒否する）。Rust のテンプレート勢（sailfish / maud / askama / hypertext）は木・vnode を持たず木構築にあたる独立工程がないため、範囲は「行データ（ラベル `format!` 込み）の生成 + 描画（`String` 化）」となり、比較が非対称になる点を併記する（`notes` の `mode` に `no-tree` を付ける）。**例外**: 描画 API がビューを値渡しで消費する framework（leptos の `to_html(self)`）は、ビュー本体の解放が計測区間に含まれる。その値は解放を含む上界であり、leptos に不利な方向へ偏る。偏りの大きさは診断系列で示す。fandhe と leptos の比較で勝ちを判定するときは、この偏りを差し引いても成り立つかを確認する。どの framework が該当するか、偏りの大きさの診断系列は §8 に記載する |
| SSR 描画のみ | 構築済みの木を HTML 文字列にする処理だけ（fandhe は `render(&node)` のみ） | fandhe の `rows1k` / `rows10k`（意味は不変） | 副（fandhe の自己比の改善追跡） | Node 勢では分離できないため N/A（Svelte / Solid には木が存在せず、Vue / React はコンポーネント実行が render 呼び出しの内側にある。§8.1） |
| SSR HTTP 込み | dist-server（hyper + tokio）へ loopback の keep-alive で `GET` し、要求の書き込み開始から本文末尾の読了まで（§11） | `bench-ssr-http` の `conn1` / `conn4`（`req_per_s`・`p50_ms`・`p95_ms`・`p99_ms`）。ラン間集計は `ssr-http-summary` 行 | 副（配信経路込みの現在値） | 描画占有率は `render_share_with_tree`（= 木構築込み p50 ÷ conn1 p50）と `render_share_render_only` |
| CSR total | 「`__bench[op]()` 完了 + 強制 layout flush」まで（§2.2） | `create_ms` / `update_ms` / `clear_ms` | 主（フレームワーク間の順位） | paint は含まない（§4） |
| CSR op | 「`__bench[op]()` 完了（DOM 反映まで）」のみ（§2.2） | `<op>_op_ms`（`<op>_layout_ms` は layout flush 分） | 副（fandhe の自己比の改善追跡 KPI） | §2.2 の「改善追跡 KPI は op」と整合する。順位は total、fandhe 自身の改善は op で追う |
| JFB CPU | JFB 01〜09 の `total`（click から paint まで。JFB の webdriver-ts が trace から算出）。サンプル 15 件/ラン（JFB 既定） | `aggregate.mjs` の `median_ms` / `p95_ms` | 主（公開ベンチの尺度での順位） | §9。JFB の公式重み付き集計とは別物 |
| JFB size | JFB 41（非圧縮）・42（brotli）。読み込んだ実装ファイルの合計（`/css` を除く） | `value_kb` | 主（WASM を送る構成と送らない構成を区別して読む） | 決定的なので 1 値 |
| payload | `csr/dist/<framework>/` の JS（fandhe は .wasm 含む）の gzip（zlib level 9）・Brotli（quality 11・lgwin 22）バイト数（§2.3） | `payload/measure.mjs` の raw / gzip / brotli（合計は `total_*`） | 主は gzip、Brotli は併記（副） | ADR §3.3 #8 に従い、WASM を送る構成と送らない構成を区別して読む |

- SSG 時間とナビゲーション遅延（ADR §3.3 #3・#4）は本ハーネスの範囲外で
  ある（それぞれ #4192 と dist-server の example の担当）
- §1 の比較対象表への Rust 勢（#4187）の追加は、§1 の規則に従い、実装を
  追加する PR で表の更新とワンセットで行う（leptos / dioxus は #4189、Rust
  テンプレート 4 種は #4188 で反映済み）。JFB（#4190）は §1 と §9 に反映済み

## 7. 複数回計測と環境記録の手順

1 回のハーネス実行内の 100 反復（§2.1）はラン内統計であり、スコアボードでは
単発として扱う（ADR §3.5）。比較値として報告するときは次を守る。

- **ラン**: ハーネスのプロセスを 1 回起動することを 1 ラン（run）と呼ぶ。
  ウォームアップと反復の回数はラン内の定義（§2）に従い変えない。例外は、揺れの確認など
  レポートで事前に宣言した計測に限り、`run_csr.mjs --reps <n>` で反復を増やすこと（§2.2）
- **ラン数**: 独立した 5 ラン以上（N ≥ 5、奇数を推奨）。「5 回」はラン内の
  反復回数ではない。全フレームワークを同じ日・同じ環境・同じコミットで、
  ラン単位に交互に計測する（ラン 1 で全種、ラン 2 で全種、…）。時間帯の
  偏りを特定の framework に寄せないため
- **集計規則**（現行の出力はラン内の要約統計のみのため、各ランの統計値から集計する）:
  - 報告する中央値は、N ラン分の `p50_ms` の中央値
  - 報告する p95 は、N ラン分の `p95_ms` の中央値（ラン内 p95 の代表値）
  - 中央値は既存統計と同じく「ソート済み配列の `floor(0.5*(N-1))` 番目」
    とする（N が偶数のときは下側中央値）
  - 併せて N ラン分の `p50_ms` の最小〜最大を記録する（ADR §3.5 の
    「同率」判定の材料）
  - 全ランの生 JSON 行をレポートへ残す
  - 生サンプルを全ランから集めた分位点の算出はハーネスの出力拡張が要る。
    本プロトコルの範囲外とし、必要になれば別 issue で扱う
- **payload**: ビルド成果物のバイト数で決定的なため複数回計測の対象外。
  ビルド 1 回の値と、ビルド条件（wasm-opt の版、§2.3）を記録する
- **手順例**（`scripts/bench-cross.sh` は 1 ラン分のみ。以下はリポジトリ
  ルートで実行する。出力は git 管理外の `bench/results/` に置く）:

```bash
mkdir -p bench/results
N=5
for k in $(seq 1 "$N"); do
  cargo run -p xtask --release --locked -- bench-ssr >> "bench/results/ssr-run${k}.jsonl"
  node bench/ssr/run_ssr.mjs >> "bench/results/ssr-run${k}.jsonl"
done

# CSR は fandhe wasm と JS 各種を 1 回ビルドしてから N ラン
bash bench/csr/fandhe/build.sh
node bench/csr/build.mjs
for k in $(seq 1 "$N"); do
  node bench/csr/run_csr.mjs >> "bench/results/csr-run${k}.jsonl"
done
```

  SSR と CSR それぞれ、各ランで全 framework を 1 周する構成である。
- **Rust 勢（`ssr-rust/`）**: メンバー単位の 1 プロセスが 1 ラン分の JSON 1 行を
  出す（集計は上記の規則を手順側で適用する）。ラン番号ごとにメンバー順を
  回転させて全種を 1 周する:

```bash
RUST_BENCH=(leptos dioxus sailfish maud askama hypertext)
for k in $(seq 1 "$N"); do
  for j in "${!RUST_BENCH[@]}"; do
    e="${RUST_BENCH[$(( (j + k) % ${#RUST_BENCH[@]} ))]}"
    cargo run --release --locked --manifest-path bench/ssr-rust/Cargo.toml -p "bench-ssr-$e" \
      >> "bench/results/ssr-run${k}.jsonl"
  done
done
```

  この例は添字配列だけを使い、bash 3.2 で動く。zsh（macOS の既定シェル）へ
  直接貼ると `${!RUST_BENCH[@]}` が bad substitution で失敗するため、
  スクリプトファイルにして `bash <file>` で実行する。

- **環境記録**: レポートへ次を記す。OS 種別と版（`uname -sr`）、CPU 種別
  （macOS は `sysctl -n machdep.cpu.brand_string`、Linux は `lscpu` の
  Model name）、`rustc -V`、`cargo -V`、`node -v`、chromium の
  `--version`、wasm-bindgen-cli と wasm-opt の版、計測したコミットハッシュ、
  計測日、電源・負荷の条件（AC 電源・他の重い処理なし）。xtask の `notes`
  は `profile=release` しか持たず rustc・Node を記録しないため、手で併記
  する。**ホスト名・ユーザー名・ローカルの絶対パスは書かない**（ADR §3.5）
- **転記先**: 結果は §3 のとおり `docs/reports/` の該当レポートへ転記する

## 8. SSR の計測範囲（framework ごと）と出力バイト差

数値の等級は【コード読解】（renderer の実装を読んだ内容）と【実測】
（ハーネスの出力を観察した内容）で区別する。

### 8.1 タイマー内の範囲

タイマーは `ssr/lib/runner.mjs` の `measureRows`（`renderRows` を
`await` した前後）と `crates/xtask/src/bench_ssr.rs` の `measure_rows` に
ある。以下は各 `ssr/renderers/*.mjs` の `renderRows` の読解【コード読解】
である。

| framework | タイマー内で実行されるもの |
|-----------|--------------------------|
| vanilla | ラベル生成、最小ノード木（`el` / `text`）の構築、`serialize` によるエスケープ付き文字列化 |
| react | `h(Page)` の生成、`renderToString` 内での `Page` 実行（ラベル生成と `createElement` 1,000 行分）、文字列化 |
| preact | 引数として評価される `Page(rows)`（ラベル生成・vnode 生成）、`render` による文字列化 |
| vue | `createSSRApp`（アプリインスタンス生成）、render 関数の実行（ラベル生成・`h()` による vnode 生成）、非同期の `renderToString`（Promise の解決待ちを含む） |
| solid | `renderToString` のコールバック内の `buildPage`（ラベル生成、`ssrElement` による文字列片の組み立て、`escape` 呼び出し）。vnode 木は存在しない |
| svelte | コンパイルはモジュール読み込み時の 1 回で計測外。`render()` 内での `items` 配列の生成（ラベル生成込み）とテンプレート出力 |
| lit | `page(rows)`（ラベル生成と `TemplateResult` の生成）、`@lit-labs/ssr` の `render`、チャンクの文字列連結 |
| sailfish / maud / askama / hypertext | 行データ生成（ラベル `format!` を含む `Vec` 構築）と、各エンジンの描画（`String` 化）全体。木・vnode は存在しない。出力 `String` と行データの drop は計測外 |
| leptos | `Owner` 生成、ラベル生成、`view!` による木構築、`to_html()`（分岐マーカーなし）。`to_html` はビューを値渡しで消費するため、ビューが所有する `String` を持たせず、ラベルとフッター文字列は呼び出し側が所有して `&str` で借用させる。`Owner`・ラベル・フッター文字列の drop は計測外（ビュー本体は `to_html` 内で消費されるためその解放は計測内に残る）。診断系列として出力へ `drop_only_rows1k` / `drop_only_rows10k`（`rows1k` / `rows10k` と同じ統計・反復数）を足す。行ビューを本計測と同じ手順で作り（計測外）、描画せず `drop(view)` だけを測る。描画後に内部で解放される量とは一致しない近似値で、leptos のみの任意キー（`workload_schema_version` は 1 のまま） |
| dioxus | `VirtualDom::new_with_props`、`rebuild_in_place`（コンポーネント実行・ラベル生成・仮想木構築）、`dioxus_ssr::render`（`pre_render` ではない）。`VirtualDom` の drop は計測外 |
| fandhe | `rows*` は `render(&node)` のみ。`with_tree_rows*` は `page(rows)`（ラベルの `format!` を含む木構築）と `render(&node)`。いずれも `node` の drop は計測外 |

`ssr-rust/` の 6 種の計測コードは `ssr-rust/common`（定数・統計・検証・JSON）と
メンバーごとの `main.rs` にある【コード読解】。

結論: Node 勢と leptos / dioxus / Rust テンプレート 4 種の数値は §6 の「木構築込み」に相当し、fandhe では
`with_tree_rows*` が対応し、`rows*` は「描画のみ」に相当する。
両者を同じ表で比べるときは系列名を明示する。
Rust テンプレート勢は木構築という独立工程を持たず、§6 の「木構築込み」に最も近い
範囲（ラベル生成 + 描画）を測る。ラベル生成と描画だけの範囲であり、木構築を含む
フレームワークとの比較は非対称（テンプレート勢に有利な方向）である点を併記する。

### 8.2 出力バイト差（公平性注記）

`html_bytes_1k` の差は性能比較の対象ではなく、エスケープ対象文字集合と
マークアップの差に由来する。fandhe は REQ-1 の既定エスケープとして、
テキスト中でも `& < > " '` の 5 文字をエスケープする（`"` は `&quot;`、
`'` は `&#x27;`）。この既定は ADR §3.4 D4 に従い維持する。エスケープ対象を
減らす最適化はオプトインの API 単位で扱う。

ラベル（§2.1）は 1 行に `&` 1 個、`"` 2 個、`'` 2 個、`<` 2 個、`>` 2 個を
含む。1,000 行分のバイト差を、2026-08-24 の記録値
（`docs/reports/perf-improvement-before-after-report.md` §14.2【実測】）と、
本節作成時に再実行した出力の先頭行の観察【実測】で分解すると次のとおり
である（再計測は #4193）。

| framework | `html_bytes_1k` | 差の内訳（1 行あたり） |
|-----------|-----------------|------------------------|
| fandhe | 118,931 | 基準。5 文字すべてをエスケープ（`'` は 6 B） |
| vanilla / vue | 116,931 | `'` を `&#39;`（5 B）で出力するため fandhe より 2 B 少ない（-2,000 B） |
| react | 118,944 | エスケープは fandhe と同一（`&#x27;`）。`<html>` の直後へ `<head></head>` が 13 B 加わる（+13 B） |
| preact | 102,931 | `'` と `>` をテキストではエスケープしない。vanilla より `'` 2 個で 8 B、`>` 2 個で 6 B 少ない（-14,000 B） |
| solid | 95,938 | `"` `'` `>` をテキストではエスケープしない（fandhe より 26 B 少ない）。一方、属性なしタグを `<tr >` のように出力し 1 行 3 B（`tr` と `td` 2 個）、固定部 7 B が加わる。差は 26 × 1,000 - 3,007 = 22,993 B で記録値と一致 |
| svelte | 92,965 | エスケープは solid と同じ。`<tr >` の余分な空白がなく（-3,007 B）、ハイドレーション用コメントと空白が固定部へ加わる（+34 B。先頭 `<!--[-->`・末尾 `<!--]-->` と要素間の空白を観察。34 B 全体の内訳は未確認） |
| lit | 223,037 | エスケープは vanilla と同じ。値の差し込みごとに `<!--lit-part-->` と `<!--/lit-part-->`（計 31 B）が入る。1 行に 2 か所で 62 B 相当。差の残り（約 44 B/行）の内訳は未確認 |
| sailfish 0.11.9 | 118,931 | エスケープは fandhe と同じ 5 文字だが `'` は `&#039;`（6 B）で、出力バイト数は fandhe と一致【実測】 |
| maud 0.27.0 | 108,931 | `'` をエスケープしない（`'` 2 個で 10 B 少ない -10,000 B）。他の 4 文字は `&amp;` `&lt;` `&gt;` `&quot;`【実測】 |
| askama 0.16.1 | 118,931 | 5 文字すべてを数値参照（`&#38;` `&#60;` `&#62;` `&#34;` `&#39;`）で出力。各 5 B で fandhe と総バイト数が一致【実測】 |
| hypertext 0.12.1 | 98,931 | `"` と `'` をエスケープしない。`&` `<` `>` は `&amp;` `&lt;` `&gt;`（-20,000 B）【実測】 |

- fandhe の出力が solid より約 24%（22,993 B）大きいのは、テキスト中の
  `" ' >` もエスケープする既定方針と、solid の `<tr >` 等の余分な空白の
  差し引きによる。`'` と `"` だけに帰属させない
- バイト数が多いことは既定エスケープの保守性の対価である。SSR 時間の
  比較では fandhe にとって不利な方向の差である（時間への寄与は
  `docs/reports/perf-baseline-2026-12-create-escape-lto.md` §3.10 で測った）
- 木構築の内訳（Node の属性・テキストを借用化した場合の時間・割り当て数）は
  `docs/reports/perf-baseline-2026-12-borrow-writer-escape.md` §3.12 を参照する
- 上記の分解は 2026-08-24 の版（solid 1.9.15・vue 3.5.41 等）の記録値と、
  再実行時の版（solid 1.9.16・vue 3.5.43、`html_bytes_1k` は同値）の
  出力観察に基づく。版を上げた再計測では、この節も更新する

### 8.3 leptos / dioxus の出力差

`ssr-rust/` の実出力（leptos 0.8.23・dioxus 0.7.10、2026-12-12、1k 出力の
先頭と末尾の観察と `html_bytes_1k`）【実測】。ラベルの 1 行あたりのエスケープ
による増分は、fandhe が 36 B（`&amp;` 4・`&quot;` 5×2・`&#x27;` 5×2・`&lt;` 3×2・
`&gt;` 3×2）である。

| framework | `html_bytes_1k` | 差の内訳 |
|-----------|-----------------|----------|
| leptos | 98,934 | テキストで `&` `<` `>` のみエスケープし `"` `'` は生のまま（増分 16 B/行、fandhe より -20,000 B）。`collect_view` が行リスト末尾へコメント `<!>`（3 B）を 1 件出す。`<html>` は出力される。ハイドレーション用の属性・コメントは `to_html` では出ない（`to_html_branching` は未使用） |
| dioxus | 118,918 | 5 文字すべてを数値文字参照（`&#38;` `&#34;` `&#39;` `&#60;` `&#62;`、各 +4 B）でエスケープし、増分は fandhe と同じ 36 B/行。rsx に `html` 要素がなく `body` を根にするため fandhe より 13 B 少ない。`render` はハイドレーション用マーカーを出さない（`pre_render` の `data-node-hydration` 等は未使用・未観察） |

- 検証（`ssr-rust/common`）は許可タグ集合を §2.1 と同じにし、許可コメントは
  フレームワーク別に完全一致形のみ列挙する（leptos は `<!>` だけ。dioxus はなし）
- leptos の数値と fandhe の `rows1k` / `rows10k`（描画のみ）は系列が
  異なる。並べる場合は §6 に従い系列名を明示する
- 同日・同環境（Apple M4 Max、AC 電源、`rustc 1.100.1`）の 7 ラン【実測】
  での `p50_ms` の中央値（fandhe は描画のみ、他は木構築込み）: leptos
  rows1k 0.19 ms・rows10k 1.89 ms、dioxus rows1k 0.42 ms・rows10k 4.26 ms
  （fandhe 描画のみ 0.11 ms・1.09 ms）。正式な表への掲載は #4193 で行う
- leptos の診断系列 `drop_only_rows1k` / `drop_only_rows10k`【実測】は 2026-12-12 の 1 ラン
  で `p50_ms` が 0.0001 ms 未満（ビューは `&str` 借用のため、解放は行ビューの Vec バッファ程度）。
  値渡し消費による偏りは本ワークロードでは無視できる大きさだが、近似値である点は §8.1 のとおり

## 9. js-framework-benchmark（JFB）keyed 移植

公開ベンチ（js-framework-benchmark）と同じ尺度で CSR とサイズを比べるため、
fandhe の keyed 実装（`bench/jfb/fandhe/`）をローカルの JFB 本体へ配置して
測る。ADR-1（`docs/design/perf-scoreboard.md`）の表 #5・#8 に対応する。
CI へは常設しない（§5）。

### 9.1 前提

- Node 24+ / npm、Rust stable + wasm32-unknown-unknown、wasm-bindgen-cli
  （`jfb/fandhe/Cargo.lock` の版と一致）、wasm-opt 116（§5）、システムの
  Chrome / Chromium（`BENCH_CHROMIUM` で指定。未指定なら既知パスを探す。
  ブラウザはダウンロードしない）
- `cd bench/csr && npm ci --ignore-scripts`（`jfb/fandhe/build.sh` が esbuild を
  ここから使う）
- 比較相手を測る場合は、JFB README の各 framework の前提（Rust 系の追加
  ツール等）。不足しているものは `setup.sh` がその framework だけを明示的な
  エラーにする。`--skip-references` なら不要

### 9.2 手順

```bash
# 1) JFB を固定コミットで取得し、fandhe をビルドして配置する
bash bench/jfb/setup.sh --skip-references     # 比較相手も測るなら --skip-references を外す

# 2) keyed 判定 → N ラン（既定 5、5 未満は拒否）。結果は bench/results/jfb/run<k>/
bash bench/jfb/run.sh --runs 5 --skip-references

# 3) 集計（JSON 行を標準出力へ）
node bench/jfb/aggregate.mjs
```

- JFB 本体は `JFB_DIR`（既定 `_/jfb/js-framework-benchmark`、git 管理外）へ、
  `bench/jfb/lib.sh` の `JFB_COMMIT`（40 桁 SHA）で取得し、`rev-parse` が
  一致しなければ停止する。`bench/` 配下には置かない
  （`check-bench-locks.sh` が JFB 側の Cargo.lock を拾わないため）
- npm は JFB の `server/` と `webdriver-ts/` で `npm ci --ignore-scripts`（REQ-12）。
  webdriver-ts のコンパイル（`npm run compile`）は lifecycle script ではなく
  明示実行である
- JFB server は既定で localhost のみで待ち受ける。ポートは `JFB_PORT`
  （既定 8080）。信頼できないネットワークで動かさない
- 計測対象は CPU 01〜09 とサイズ 41・42。メモリ系（21〜25）と first paint
  （43）は範囲外である。サイズは JFB の `40_sizes` が 41〜43 をまとめて出す
  ため 43 も出力されるが、集計は報告しない

### 9.3 集計規則と環境記録

- §7 に従う。ラン内は JFB が出すサンプル（CPU は `total`）の `floor(q*(n-1))`
  番目で p50・p95 を取り、ラン間は p50 の中央値と p95 の中央値、p50 の最小〜最大を出す
- `run.sh` は `bench/results/jfb/env.txt` に OS・CPU・rustc・Node・Chrome の版と
  `JFB_COMMIT` を書く。wasm-bindgen-cli と wasm-opt の版、計測日、電源条件は
  §7 の項目として手で併記する。ホスト名・ユーザー名・絶対パスは書かない
- 結果は `docs/reports/` へ転記する（再ベースラインは #4193）

### 9.4 公平性注記

- **公開 API だけを使う**: `Component` + `OwnedView` を実装して
  `OwnedRuntime::mount` に渡し、操作は JFB の実クリックが `data-action` の委譲
  リスナーを通って起きる。ベンチ専用の `__bench` 呼び出しや `dispatch_action` の
  外部起動は使わない。骨格（ボタン・table・`tbody#tbody`）は `index.html` の静的 HTML で、
  `OwnedRuntime` が所有するのは `tbody#tbody` の keyed 一覧だけである。採用 feature は
  `fandhe-frontend-wasm-full` の `default-features = false` のみ（`OwnedRuntime` は常に有効で、click 委譲は feature の対象外）
- **07（10,000 行）も `OwnedRuntime` の keyed 一覧で描画する**: 上限は `MAX_KEYED_LIST_ITEMS`
  （65,536）で、`runlots` は 10,000 行を作る。`add` は追加後に上限を超えるとき状態を変えない
  ため、状態が上限を超えて DOM と乖離することはない
- ラベルは自前の xorshift による擬似乱数で生成する（JFB の語彙表は同じ）。
  乱数クレートは使わない
- ラベルと id は `template!` の束縛点へ `Binding::checked` を通した値だけを書く（REQ-1）
- 本節の値は JFB の公式の重み付き集計や公開結果とは別物で、同じ環境の他
  framework との相対比較にだけ使う
- wasm-opt を使わない `BENCH_SKIP_WASM_OPT=1` のビルドは、サイズが本番相当にならない

## 10. 境界呼び出し数・割り当て数カウンタ（診断用、#4191）

CSR update が遅い原因の見立て（100 行の更新で 1,000 行分の木を作り直して全件を比較している、
深いコピーと DOM 読み出しが重なっている）を実測で確かめるための診断である。スコアボード指標では
なく、`docs/design/perf-gates.md`（ADR-2）の CI 層候補（境界呼び出し数・割り当て数）を判断する
材料として使う。時間は出力しない（カウンタ込みの時間は信頼できないため）。

### 10.1 実行

```bash
BENCH_ALLOC_COUNTER=1 bash bench/csr/fandhe/build.sh   # feature alloc-counter 付き、dist/fandhe-counters/
node bench/csr/build.mjs
node bench/csr/run_counters.mjs [--framework <name>]   # 1 フレームワーク 1 行の JSON
node bench/csr/lib/counter-stats.test.mjs              # 集計の自己テスト
node bench/csr/lib/alloc-probe.test.mjs                # 取り違え判定の自己テスト
```

fandhe では、確保カウンタの取り違え（アプリと別の wasm インスタンスを読むこと）を create の確保件数で
判定し、全反復で 0 件なら失敗にする（`csr/lib/alloc-probe.mjs`）。clear・update の確保 0 件は正当な
結果として扱う。

`--stages` の工程別カウンタ（§10.6）を持つビルドは現在ない。fandhe に対しては fail-closed で停止する。

`BENCH_ALLOC_COUNTER` は未設定・`0`・`1` のみ受け付ける。未設定のビルドは従来と同一（`.wasm` の
バイト列も不変）で、feature は既定 off、製品クレート（`crates/*`）には入らない。

### 10.2 数える対象と計測窓

- DOM 呼び出し数: ページ側で `Node` / `Element` / `CharacterData` / `Document` / `DocumentFragment` /
  `NodeList` / `HTMLCollection` / `NamedNodeMap` / `Attr` / `HTMLTemplateElement` の主要メソッドと
  accessor を包んで数える。キーは `<iface>.<name>`、accessor は `:get` / `:set` 付き。対象一覧の正は
  `csr/lib/dom-counters.mjs` の `DOM_COUNTER_TARGETS`。`page.addInitScript` で全フレームワーク共通に
  アプリより前へ注入する。包めなかった対象は `unwrapped` に出力する
  （`Element.hasAttributes` は属性列挙の省略を公正に比べるため対象に含める。対象キーの追加のみで schema version は据え置く）
- 割り当て数（fandhe のみ。他は `alloc: null`、JS の GC 割り当ては対象外）: 数える global allocator
  （`csr/fandhe/src/alloc_counter.rs`）が `allocs`（alloc + alloc_zeroed）/ `deallocs` / `reallocs` /
  `bytes`（alloc の size + realloc の new_size の合計）を数える
- 計測窓は `__bench[op]()` の実行中だけ。validate・状態リセット・`offsetHeight` 読み出しは数えない。
  リセットは時間計測（§2.2）と同じ手順（create は clear の後、update と clear は create の後）

### 10.3 出力と読み方

`{framework, version, mode:"csr-counters", counters_schema_version, reps, create, update, clear,
deterministic, unwrapped, rows_ok, escape_ok, notes}`。各操作は `dom_total`、`dom_by_category`
（`read` / `write` / `create`）、`dom`（キー別。回数 0 のキーは省略）、`alloc` を持ち、値は
`{median, p95, min, max}`（percentile は §2 と同じ `floor(p*(n-1))`、既定 5 反復）。

- update で `read` が `write` より桁違いに多ければ、「全件比較・DOM 読み出し」仮説の材料になる
- `deterministic` は全反復で全カウンタが一致したか。回数は決定的であることが期待されるため、
  false のときは報告にその旨を書く
- native の `CountingDom`（`crates/wasm-client/src/keyed_apply.rs`）との対応例:
  `first_element_child` は `Element.firstElementChild:get`、`next_element_sibling` は
  `Element.nextElementSibling:get`、`insert_before_batch` は `Node.insertBefore` / `Node.appendChild`、
  `remove_child` は `Node.removeChild`、`sync_attrs` は `Element.attributes:get` / `NamedNodeMap.*` /
  `Attr.*` / `Element.setAttribute`、`create_item` は `Node.cloneNode` と `Document.create*`

### 10.4 既知の限界

- DOM API の呼び出し数は wasm→JS 境界の全部ではない。wasm-bindgen 内部の import（文字列の受け渡し、
  ハンドルの drop、`instanceof` 判定等）は数えない。wasm の import を直接包む厳密計測は未実施
- `nodeList[i]` のような添字アクセスは捕捉できない
- 割り当て数は fandhe のみで、JS フレームワークとの割り当て数比較はできない

### 10.5 報告時の扱い

§7 に従い 5 ラン以上の中央値・p95 と環境（OS・CPU・rustc・chromium・wasm-bindgen・wasm-opt の版）を
併記する。ホスト名・ユーザー名・絶対パスは書かない。

### 10.6 工程別の内訳（#4229）

create・clear（update も同じ手順）の境界呼び出しと割り当てを、工程別に数える。診断用で、時間は出さない。
製品クレート（`crates/*`）は変えない。工程の分割は計測ビルド（feature `alloc-counter`）の工程別入口
（`bench_stage_name` / `bench_stage_run`）とハーネスだけで行う。工程別入口を持っていた旧 API 用の `stage_counter.rs` は
旧 keyed 経路とともに撤去したため、現在の fandhe ビルドでは `--stages` が fail-closed で停止する（JS フレームワークの
`bulk_classes` は出せる）。以下は工程別入口を持つビルドの契約として残す。

```bash
BENCH_ALLOC_COUNTER=1 bash bench/csr/fandhe/build.sh
node bench/csr/build.mjs
node bench/csr/run_counters.mjs --stages [--framework <name>]   # mode:"csr-counters-stages"、stages_schema_version:2
node bench/csr/lib/stage-stats.test.mjs                         # 工程の分類・集計の自己テスト
```

- 出力は 1 フレームワーク 1 行。`create` / `update` / `clear` が `bulk`（一括窓の `summarize`）と
  `bulk_classes`（DOM 呼び出しの工程分類、`{median, p95, min, max}`）を持つ。fandhe は加えて `stages`
  （工程名 → `summarize`）を持ち、トップレベルに `stage_sum_matches` を出す。トップレベルの `unwrapped` は §10.2 と同じく包めなかった対象の一覧で、
  工程合計の一致だけでは見えない計測漏れを確かめるために出す（version 2 で追加。version 1 の出力には無い）。既定（`--stages` なし）の出力は変わらない
- fandhe の工程は Rust 側が正で、既存入口（`bench_create` 等）と同じ操作・順序・drop 時点を 1 工程ずつ実行する。
  create は `rows`（行データ生成）→ `tree`（ノード木）→ `store_rows` → `lookup`（tbody 解決）→ `prev_take`
  （反映済み木を複製せず取り出す）→ `apply`（DOM 適用）→ `commit`（キャッシュ確定）→ `drop_temps`。update と clear は `store_rows` を持たない
- 不変条件: 全工程のカウンタの合計が、同じ反復の一括窓と DOM（キー別）・割り当て（4 項目）とも完全一致する。
  不一致なら `stage_sum_matches: false` で終了コード 1 になる。許容値は置かない。工程の引数は割り当てを起こさない整数で渡す
- `apply` の中の Rust 割り当て（キャッシュ照合・木の組み立て等）は、製品コードを変えずには分割できない
- DOM 呼び出しは受け手の区分で工程へ割り付ける。`--stages` のときだけ `dom-counters.mjs` が全フレームワーク共通に
  キーへ `@fragment` / `@connected` / `@detached` を付ける。区分の判定では、包まない `Node.prototype.isConnected` の
  元の getter だけを読む（包んだ対象ではないので再帰せず、計数にも入らない）。`Attr` は自身が常に非接続のため、
  `ownerElement` の接続状態で区分する。`textContent` / `innerHTML` の setter は空文字・null の設定だけ `#empty` を足し、
  `@connected#empty` のみ「一括削除」、`@connected` は通常のテキスト更新（「テキスト書き込み」/「子の組み立て」）にする。分類表の正は `csr/lib/stages.mjs`
  で、表に無いキーは「未分類」に入れる。受け手区分の無いキーのうち曖昧なもの（`appendChild` 等）も未分類になる
- 割り付けの対応例: `create_items_from_template` の `cloneNode(true)` は「複製」、`write_template_text_paths` の
  `firstChild` / `nextSibling`（`@detached`）は「束縛点の走査」、`CharacterData.data:set` は「テキスト書き込み」、
  `insert_before_batch` の `appendChild@fragment` は「子の組み立て」・`insertBefore@connected` は「挿入」、
  `clear_children` の `Node.textContent:set@connected#empty` は「一括削除」、`apply_keyed_list_with_previous` の
  `getAttribute` / `nextElementSibling` / `childNodes` 等（`@connected`）は「差分のための読み出し」
- 限界は §10.4 を引き継ぐ（wasm-bindgen 内部の import は数えない）。工程名は Rust の固定一覧で、`bench_stage_name` が
  計測窓の外で返す

### 10.7 工程別の時間（#4366、診断用）

create・update・clear の op 時間を、木の構築・照合・DOM 読み書き・旧木の drop に分けて測る。製品クレート（`crates/*`）は変えない。
計測専用ビルドに区間マーク（`__fwStage.mark`）を足し、ランナー `bench/stage-timing/run.mjs` が `performance.now()` で時間を取る。
計測対象は `bench/stage-timing/spike.sh` の固定 BASE（旧 keyed 経路）で、現在の `bench/csr/fandhe`（`OwnedRuntime`）ではない。新 API は §10.8。

```bash
bash bench/stage-timing/spike.sh build                                   # base と timed（stage-timing.patch 適用）をビルド
node bench/stage-timing/run.mjs --mode plain|marks|full --dist bench/.tmp/stage-timing/fandhe-<base|timed> --out <jsonl>
node bench/stage-timing/aggregate.mjs --plain <jsonl> --marks <jsonl> --full <jsonl>
node bench/stage-timing/classify.test.mjs && node bench/stage-timing/aggregate.test.mjs
```

- `run_csr.mjs` の `__benchMeasure` は変えない（§4）。区間マークはランナーが定義する別の計測点で、fandhe の計測用ビルドにだけある。
  未定義のページで開くと import が例外を投げて止まる
- 計測ページは COOP/COEP を付けて cross-origin isolated にし、`performance.now()` を約 5 µs 刻みにする。`run_csr.mjs` の値（約 100 µs 刻み）とは分解能が違う
- `full` は wasm の全 import を包んで区間 × 分類の時間と回数を取る。ラッパー自身の負荷と per-call 計時の偏りを較正で測り、補正前後を併記する。
  個々の呼び出しの値は使わず、反復の平均だけを使う
- 照合（Rust のみ）の時間は、区間の時間から DOM 境界の時間を引いた推定である。手順・限界・生データの扱いは `bench/stage-timing/README.md`

### 10.8 新 API の工程別の時間（#4397・#4495、診断用）

新しい CSR ランタイム（`OwnedRuntime`）の create・update・clear を工程別に測り、`Binding::checked`・`find_slot`・`instantiate` の確保・`apply` の Vec の寄与を切り分ける（`strip_dangerous_attrs` は #4437 で main から消え、除去構成は廃止）。§10.7 と同じランナー（`bench/stage-timing/run.mjs --profile owned`）を使い、区間・分類・パッチは `bench/owned-stage-timing/` にある。製品クレートは変えない。

```bash
bash bench/owned-stage-timing/spike.sh check   # ビルドせず、全 patch が BASE に当たるかを確かめる
bash bench/owned-stage-timing/spike.sh build   # owned-base / timed / nochecked / checkedx8 / findslotx8 / allocx8
node bench/stage-timing/run.mjs --profile owned --mode plain|marks|full --dist bench/.tmp/owned-stage-timing/<構成> --out <jsonl>
node bench/owned-stage-timing/aggregate.mjs --plain <jsonl> --marks <jsonl> --full <jsonl> [--nochecked <jsonl> --checkedx8 <jsonl> --findslotx8 <jsonl> --allocx8 <jsonl>]
node bench/owned-stage-timing/profile.test.mjs && node bench/owned-stage-timing/aggregate.test.mjs
```

- 寄与の判定は、安全機構を外した構成・呼び出しを増幅した構成の plain 計測と base の、同じラウンドの対の差で行う。これらは計測専用で、dist へ置かない（`spike.sh use base` は base だけを置く）。`run_csr.mjs` の p50（0.1 ms 刻み）はこの差を分解できないため判定に使わない
- 工程別の時間は区間マークの合計が op 時間に一致する。行ごとの工程は `full` の import 分類で分け、Rust のみの残差は推定である（§10.7 と同じ限界）
- 本ベンチの束縛はテキストだけで、URL 検証は走らない。手順・限界は `bench/owned-stage-timing/README.md`

## 11. HTTP 込み SSR（dist-server 経由、#4228）

`bench-ssr` は描画時間だけを測る。1 リクエストに占める描画の割合を知るため、実際の配信経路（hyper + tokio +
`route_request`）を loopback で測る。実行は §3 のとおり単独で行い、`make bench` には含めない
（dist-server の release ビルドを伴うため）。

### 11.1 構成

- サーバー: `fandhe-frontend-dist-server` を feature `bench-route`（既定 off、依存追加なし）付きで、専用の
  target-dir（`target/bench-ssr-http`）へ `FANDHE_FRONTEND_WASM_BUILD=0` で release ビルドする。通常の配布バイナリは上書きしない
- ルート: `GET /__bench/ssr-rows-1k`。本文は §2.1 と同一ワークロード（1,000 行）を毎リクエスト「木構築 + 描画」で生成する
- クライアント: std のみ。keep-alive・`TCP_NODELAY`・読み書き 10 秒。送るのは `Host` だけで、`Accept-Encoding`・
  `If-None-Match`・`Connection: close` は送らない（ETag・事前圧縮が入っても同じ条件で比べるため）
- 応答の解析は上限付き（ヘッダ 16 KiB・本文 1 MiB）。`Content-Length` 必須、chunked と `Connection: close` はエラー
- listening アドレスが loopback でなければ中止する。`PORT` は子プロセスの環境から外す

### 11.2 固定パラメータ

| シナリオ | 接続 | ウォームアップ | 計測 |
|----------|------|---------------|------|
| conn1（描画占有率の主） | 1 接続を逐次 | 500 | 5,000 |
| conn4（並行） | 4 スレッド、各自の接続 | 各 200 | 各 2,500（計 10,000） |

ラン数 N は dist-server のプロセス起動回数（§7 のラン）で、`--runs`（5..=51、既定 5）で指定する。
パラメータの変更は `workload_schema_version`（現行 1）を上げる。

### 11.3 指標

- `req_per_s`: 計測リクエスト総数 ÷ 計測区間の壁時計（本文比較の時間は除く。conn4 は最も長い接続の区間）
- `p50_ms` / `p95_ms` / `p99_ms`: 1 リクエストのレイテンシ（要求書き込み開始から本文末尾の読了まで）。
  分位点は `floor(p*(n-1))` 番目（`bench-ssr` と同じ。conn4 は全スレッドを合わせる）
- 描画占有率: 同じランで測った `bench-ssr` と同じ系列の p50 ÷ conn1 の `p50_ms`
  （`render_share_with_tree` = 木構築込み、`render_share_render_only` = 描画のみ）。サーバーを起動する前に測るため並走しない
- ラン間集計（`ssr-http-summary` 行）: 各ランの値の下側中央値（`floor(0.5*(N-1))` 番目）、`p50_ms` の min〜max、
  p95・p99 は各ランの値の下側中央値。報告は §7 に従い 5 ラン以上の中央値と p95

### 11.4 検証と撤退基準

- 検証（fail-closed、終了コード 1）: `body_ok`（応答本文が xtask 内の `render(page(1000))` とバイト一致。dist-server 側と
  xtask 側にワークロードが 2 つあるため、ずれはここで検知する）、`escape_ok`、`row_count_ok`。計測中の全応答も本文を比較する
- ばらつき（範囲 ÷ 中央値）が 30% を超えたら `spread_exceeds_30pct: true` を出し stderr に警告する。ラン数を増やすか条件を固定し、
  記録に留める。終了コードには反映しない
- conn1 の `p50_ms` が 20 ms 以上なら Nagle と遅延 ACK を疑う（stderr に警告）。サーバー側の `set_nodelay` は製品挙動のため本計測では変えない

### 11.5 既知の限界

- loopback なのでネットワーク遅延を含まない。クライアントとサーバーが同じ CPU を取り合う
- 並列ラン中の絶対値は参考にならない。比率（占有率・spread）だけを使い、絶対値は計測固定機で再計測する
- 圧縮・条件付きリクエスト（ETag）の経路は通らない
- 環境記録は §7 と同じ。ホスト名・ユーザー名・絶対パスは書かない

## 12. ナビゲーション（Speculation Rules / bfcache、#4210）

`bench/nav/run_nav.mjs` が、dist-server の `FANDHE_FRONTEND_SPECULATION_RULES`（`off` / `prefetch` / `prerender`）ごとに、
一覧ページ `/` から `/items/1` へのリンクのホバー → クリック遷移と、戻る遷移を測る。`make bench` と CI には含めない（§5）。

### 12.1 構成

- サーバー: `fandhe-frontend-dist-server` を `FANDHE_FRONTEND_WASM_BUILD=0` で専用 target-dir（`target/bench-nav`）へ release ビルドし、
  モードごとに `127.0.0.1:0` で起動する。loopback 以外なら中止する
- ブラウザ: `playwright-core`（`bench/csr` の固定版を `createRequire` で解決。別の場所は `BENCH_NAV_PW_FROM`）と `BENCH_CHROMIUM`。
  `BENCH_NAV_HEADED=1` で headed にできる。毎反復で新しいコンテキストを使い、組（モード × シナリオ）ごとにブラウザを起動し直す
- 1 反復: `/` を load → リンクへホバーして 1,000 ms 待つ（`moderate` の発火待ち）→ 実クリック → 遷移先の
  `activationStart`・`deliveryType`・LCP を取る → `goBack` して `pageshow.persisted` と `notRestoredReasons` を取る
- シナリオ: `rtt0`（loopback 生）と `rtt100`（CDP `Network.emulateNetworkConditions`、latency 100 ms・throughput 無制限）

### 12.2 指標

- `transition_ms`: 遷移先 LCP。prerender 命中時は `max(0, LCP - activationStart)`
- `hit`: `activationStart > 0`（prerender）または `deliveryType === "navigational-prefetch"`（prefetch）
- `bytes_total`: ページセッションの `Network.loadingFinished.encodedDataLength` の合計
- `bfcache_restored`: 戻る遷移で `persisted === true`。復元されないときは `notRestoredReasons` を `not_restored` へ記録する

### 12.3 集計と限界

- 集計は `bench/nav/aggregate.mjs`（§7 と同じ: 各ランの p50 の下側中央値、p95 の中央値、p50 の min〜max）。ラン数 N は 5 以上、
  ラン内はウォームアップ 3・計測 30 反復を標準とする
- 別プロセス（prerender 用ターゲット）の転送量は CDP の対象外になりうる。`bytes_total` は下限として扱う
- headless Chrome では prerender が prefetch へ縮退して `activationStart` が常に 0 になることがある。その場合は `prerender` の
  効果を主張せず、headed での再計測を行うか限界として記録する
