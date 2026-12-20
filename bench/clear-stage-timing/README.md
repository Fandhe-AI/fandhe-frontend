# bench/clear-stage-timing

CSR の clear の fandhe と vanilla の差を、clear_op の段ごとに測り、`textContent` の差の原因を構成の差で絞る計測専用スパイク（#4531 で作り、#4555 で今の main へ作り直し）。
製品コード（`crates/*`）・`templates/`・`bench/csr/fandhe`・`bench/csr/apps/*` は変えない。結果と判定規則は `docs/reports/perf-baseline-2026-12-clear-stage-remeasure.md`（§58）と、#4576 の原因調査 `docs/reports/perf-baseline-2026-12-clear-text-content-cause.md`（§62）。
§48 の値と旧構成（近道・解放を窓の外へ移す案）は BASE `9b12ae44c` と、#4555 の直前のコミットの `bench/clear-stage-timing/` で再現する。

## 構成

§58 の構成と BASE は `70a6533d6` の同ディレクトリで再現する。BASE は `spike.sh` の `BASE`（固定の完全な sha）。1 ラウンドは次の 16 ラン（各 `--reps 100`、1 ラン 1 プロセス）。

| 構成 | モード | パッチ | 内容 |
|---|---|---|---|
| `fandhe-base` | plain | なし | 無改変の main |
| `fandhe-timed` | marks・full | `clear-marks` | clear の経路に 15 個の区間マーク（16 区間）。`apply` の末尾と `update` に明示的な `drop` を足して解放の位置をマークする（意味は変えない） |
| `vanilla-base` | plain | なし | 無改変 |
| `vanilla-timed` | marks | `vanilla-marks` | `render`・`clear` に区間マーク（7 区間） |
| `vanilla-shape-timed` | marks | `vanilla-marks` + `vanilla-shape` | 外枠（`<table>` の空白・`tbody` の `id`）を fandhe にそろえる |
| `vanilla-clone-timed` | marks | `vanilla-clone-marks` + `vanilla-shape` | さらに雛形の `cloneNode`・`firstChild`/`nextSibling` の走査・`nodeValue` で行を組み立てる |
| `vanilla-like-timed` | marks | `vanilla-like-marks` + `vanilla-shape` | さらに行ごとに `tr` とテキストノード 2 個の参照を保持し、clear で捨てる |
| `vanilla-like` | plain | `vanilla-like` + `vanilla-shape` | 上のマークなし（clear 全体の対の差に使う） |
| `fandhe-norefs-timed` | marks | `clear-marks` + `fandhe-norefs` | 診断専用。行の生成後に `root`・スロットの参照を `undefined` へ替える。更新は clear してから作り直す |
| `fandhe-sharedref-timed` | marks | `clear-marks` + `fandhe-sharedref` | 診断専用。同じ参照をコンテナのハンドルの複製へ替える |
| `fandhe-jsset-timed` | marks | `clear-marks` + `fandhe-jsset` | 診断専用。clear で JS から先に `tbody` の `textContent` を空にしてから `bench_clear()` を呼ぶ |
| `vanilla-map-timed` / `vanilla-weakref-timed` / `vanilla-extable-timed` | marks | `vanilla-like-marks` + `vanilla-hold-*` + `vanilla-shape` | 保持の持ち方を Map・WeakRef・externref テーブルへ替える |
| `vanilla-page-timed` | marks | `vanilla-like-marks` + `vanilla-hold-extable` + `../create-stage-timing/vanilla-page` | extable + ページ骨格を fandhe にそろえる |

診断専用の fandhe 構成は削減候補ではない（dist へ置く経路を作らない）。

マーク入りの vanilla 変種の版数は `+spike-<構成>+spike-vclear-timed`（run.mjs は末尾で profile を判定する）。

| ファイル | 役割 |
|---|---|
| `spike.sh` | 固定 BASE を一時ディレクトリへ展開し、構成ごとにパッチ（`,` 区切りで順に）を当てて同じパスでビルドし `bench/.tmp/clear-stage-timing/<構成>/` へ置く。`check` はビルドせず全パッチが当たり、効きの印が付くかを確かめる。dist へ置く経路は作らない。`BENCH_ALLOC_COUNTER` は拒否する |
| `clear-marks.patch` | `crates/wasm-client` の clear の経路へ 15 個の区間マーク（`stage_mark.rs` を足す）と、解放の位置を示す明示的な `drop` を入れる |
| `vanilla-marks.patch` | `bench/csr/apps/vanilla/main.js` の `render`・`clear` に区間マークを入れる（組み立て方は無改変） |
| `vanilla-shape.patch` | `bench/csr/common/index.template.html` の外枠（`<table>` 内の空白・`tbody` の `id`）を fandhe にそろえる。`main.js` は変えない |
| `vanilla-clone-marks.patch` | `main.js` に区間マークと、雛形の `cloneNode` による組み立てを入れる。雛形はモジュールスコープで初回の組み立て時に 1 回だけ作り、clear では作らない |
| `vanilla-like-marks.patch` | `vanilla-clone-marks` に加え、行ごとに `tr` とテキストノード 2 個の参照を保持し、次の `render` で捨てる |
| `vanilla-like.patch` | `vanilla-like-marks` からマークを除いたもの |
| `vanilla-build.mjs` | spike.sh 専用。パッチ済みの vanilla を `bench/csr/build.mjs` と同じ esbuild 設定でバンドルする |
| `profile.mjs` | 区間表（fandhe 16・vanilla 7）。`bench/stage-timing/run.mjs` の `--profile clear` / `--profile vanilla-clear` が読む |
| `session.sh` | 共有計測機で規則どおりに静かさの確認・全構成のビルド・セッション（16 ラン × 5 ラウンド、ラウンドごとに回転）・無効ランの判定・集計までを回す。他の利用者のプロセスは止めない。静かさの判定は `bench/quiet/`（規則は同 README） |
| `validate-run.mjs` | 1 ランの JSONL が無効ランの条件（`rows_ok`・`escape_ok`・反復数・版数の印・恒等式・`unclassified`）に当たらないかを確かめる |
| `table-refs.mjs` | create の後に externref テーブルが持つノードの数を数える（参照を外す構成が意図どおりかの確認。時間は測らない） |
| `aggregate.mjs` | JSONL → 差の再現（G）・段の帰属（S）・text_content の階段（T）・`textContent` の差の原因の判定（前提、主判定 P1/P2 と Holm 補正、残り・内訳・補助、説明できた割合、full の import 分類による境界の判定。規則は §62.1）・clear 全体の対の差の markdown。符号検定（n < 10 は undecided）・恒等式の確認を含む |

## 手順

```bash
(cd bench/csr && npm ci --ignore-scripts)
bash bench/clear-stage-timing/spike.sh check
bash bench/clear-stage-timing/spike.sh build      # pin の wasm-bindgen / wasm-opt が要る。SPIKE_ONLY=<構成> で 1 構成だけ
node bench/clear-stage-timing/profile.test.mjs && node bench/clear-stage-timing/aggregate.test.mjs && node bench/clear-stage-timing/validate-run.test.mjs
```

計測機では `bash bench/clear-stage-timing/session.sh <出力ディレクトリ>` で全体を回す（`agg/aggregate.md` に集計が出る）。中断したときは `WAITED_S`・`START_ATTEMPT`・`LAST_END` で引き継ぐ（`LAST_END` が無ければ `events.log` から取る）。
各 JSONL は 1 行 = 1 ラン（ラウンド順）。ラウンドごとに構成の順を回転させて回す。pin の wasm-opt が無い手元では `BENCH_SKIP_WASM_OPT=1` でスモークだけ行い、数値は報告に使わない。

DOM の形の確認は `node bench/create-stage-timing/dom-shape.mjs <dist>`（create の後の `#bench-table`）。
決定的なカウンタ（DOM 呼び出し数・確保と解放の数）は `BENCH_ALLOC_COUNTER=1 bash bench/csr/fandhe/build.sh` と `node bench/csr/run_counters.mjs --framework fandhe|vanilla`（PROTOCOL §10）で採る（時間の計測には混ぜない）。
clear は確保が 0 件でも成功する。取り違えの確認は、必ず確保する create の確保件数で行う（`bench/csr/lib/alloc-probe.mjs`）。

## 読み方と限界

- 区間マークは JS 呼び出し 1 回あたり数 µs の負荷を足す。寄与の判定は plain 計測の対の差で行い、マークは内訳の形を見るのに使う
- 時計は約 5 µs 刻み。差は反復平均 × 複数ラウンドの対の差で見る
- vanilla の `prev.length = 0`（保持した参照の解放）は `append` 区間に入る（fandhe では `row_drop`）。区間の名前は同じでも位置が違う
- paint と P/E コアの配置は測っていない（PROTOCOL §2.2）
- `full` の import 分類は、`text_content` 区間のうち `set_textContent` の import の中の時間を取り出し、境界・glue を原因から外せるかの判定に使う（式は §62.1）
