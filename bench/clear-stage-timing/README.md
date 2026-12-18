# bench/clear-stage-timing

CSR の clear の fandhe と vanilla の差（§45 で +0.07 ms と確定。差のほぼすべてが clear_op）が、clear_op のどの段にあるかを測る計測専用スパイク（#4531）。
製品コード（`crates/*`）・`templates/`・`bench/csr/fandhe`・`bench/csr/apps/*` は変えない。結果と判定規則は `docs/reports/perf-baseline-2026-12-clear-op-breakdown.md`（§48）。

## 構成

| ファイル | 役割 |
|---|---|
| `spike.sh` | 固定 BASE を一時ディレクトリへ展開し、構成ごとにパッチを当てて同じパスでビルドし `bench/.tmp/clear-stage-timing/<構成>/` へ置く。`check` はビルドせず全パッチが当たり、効きの印が付くかを確かめる。dist へ置く経路は作らない |
| `vanilla-build.mjs` | spike.sh 専用。パッチ済みの vanilla を `bench/csr/build.mjs` と同じ esbuild 設定でバンドルする |
| `clear-marks.patch` | `fandhe-timed`。clear の経路に 15 個の区間マーク（`__fwStage.mark`）を置く。行ループの内側にはマークを置かない。`apply` の末尾と `update` に明示的な `drop` を足して解放の位置をマークする（意味は変えない） |
| `vanilla-marks.patch` | `vanilla-timed`。vanilla の `render`・`clear` に区間マークを置く |
| `vanilla-retain.patch` | `vanilla-retain`。create で作った `tr` と `td` 2 個の参照を保持し、clear の `textContent` の後に捨てる（fandhe の行がハンドルを持つ形に合わせる） |
| `defer-row-drop.patch` | `fandhe-deferdrop`。N→0 のとき行とキーの解放を次の反映の冒頭へ回す。総仕事量は減らない |
| `drop-before-clear.patch` | `fandhe-dropfirst`。空列は `apply` を通らず、状態を解放してから `textContent` 1 回で戻る |
| `clear-fast-path.patch` | `fandhe-fastpath`。空列は既存の `TemplateList::clear` と同じ処理（`textContent` 1 回の後に状態を解放）で戻る |
| `defer-state-drop.patch` | `fandhe-statedefer`。bench アプリの `Act::Clear` の状態 Vec の解放を次の create へ回す（アプリ側。フレームワークの候補ではない） |
| `profile.mjs` | 区間表（fandhe 16・vanilla 7）。`bench/stage-timing/run.mjs` の `--profile clear` / `--profile vanilla-clear` が読む |
| `session.sh` | 共有計測機で §48.1 の規則どおりに静かさの確認・全構成のビルド・セッション（10 ラン × 5 ラウンド、ラウンドごとに回転）・無効ランの判定・集計までを回す。他の利用者のプロセスは止めない。静かさの判定は `bench/quiet/`（規則は同 README）で、§48・§50 の確定値は旧規則（単発 20%、ログに自プロセス名）で採ったため、旧規則の再現は本変更より前のコミットで行う |
| `validate-run.mjs` | 1 ランの JSONL が §48.1 の無効ランの条件（`rows_ok`・`escape_ok`・反復数・版数の印・恒等式・`unclassified`）に当たらないかを確かめる |
| `aggregate.mjs` | JSONL → 差の再現（G）・段の帰属（S）・ハンドル保持（R）・候補の見込み（C）の markdown。符号検定・恒等式の確認を含む |

近道・順序の構成は、空列の検証（`validate_keys`）が自明に通ることと、終状態が `TemplateList::clear` と同じ（keys・rows が空、コンテナが空）であることに依拠する。
検証済みキー・`BoundValue`・既定エスケープ・前回値の保持には触れない。dist へ置けるのは無改変のビルドだけで、これらの構成は置かない。

## 手順

```bash
(cd bench/csr && npm ci --ignore-scripts)
bash bench/clear-stage-timing/spike.sh check
bash bench/clear-stage-timing/spike.sh build      # pin の wasm-bindgen / wasm-opt が要る。SPIKE_ONLY=<構成> で 1 構成だけ
export BENCH_CHROMIUM=<chrome の実行ファイル>
D=bench/.tmp/clear-stage-timing
R="node bench/stage-timing/run.mjs --reps 100"
$R --profile clear --mode plain --dist $D/fandhe-base --out fb.jsonl
$R --profile clear --mode marks --dist $D/fandhe-timed --out fm.jsonl
$R --profile clear --mode full  --dist $D/fandhe-timed --out ff.jsonl
$R --profile vanilla-clear --mode plain --dist $D/vanilla-base --out vb.jsonl
$R --profile vanilla-clear --mode marks --dist $D/vanilla-timed --out vm.jsonl
$R --profile vanilla-clear --mode plain --dist $D/vanilla-retain --out vr.jsonl
for c in deferdrop dropfirst fastpath statedefer; do $R --profile clear --mode plain --dist $D/fandhe-$c --out $c.jsonl; done
node bench/clear-stage-timing/aggregate.mjs --fandhe-base fb.jsonl --fandhe-marks fm.jsonl --vanilla-base vb.jsonl --vanilla-marks vm.jsonl \
  --vanilla-retain vr.jsonl --deferdrop deferdrop.jsonl --dropfirst dropfirst.jsonl --fastpath fastpath.jsonl --statedefer statedefer.jsonl
node bench/clear-stage-timing/profile.test.mjs && node bench/clear-stage-timing/aggregate.test.mjs && node bench/clear-stage-timing/validate-run.test.mjs
```

計測機では、上の個別のランの代わりに `bash bench/clear-stage-timing/session.sh <出力ディレクトリ>` で全体を回す（`agg/aggregate.md` に集計が出る）。

各 JSONL は 1 行 = 1 ラン（ラウンド順）。ラウンドごとに構成の順を回転させて回し、静かな共有計測機で行う（規則は報告 §48.1）。
pin の wasm-opt が無い手元では `BENCH_SKIP_WASM_OPT=1` でスモークだけ行い、数値は報告に使わない。

決定的なカウンタ（DOM 呼び出し数・fandhe の確保と解放の数）は `BENCH_ALLOC_COUNTER=1 bash bench/csr/fandhe/build.sh` と `node bench/csr/run_counters.mjs --framework fandhe|vanilla`（PROTOCOL §10）で採る。
clear は確保が 0 件でも成功する。取り違え（別の wasm インスタンスを読むこと）の確認は、必ず確保する create の確保件数で行う（`bench/csr/lib/alloc-probe.mjs`、自己テストは `node bench/csr/lib/alloc-probe.test.mjs`）。

## 読み方と限界

- 区間マークは JS 呼び出し 1 回あたり数 µs の負荷を足す。寄与の判定は plain 計測（マークなし）の対の差で行い、マークは内訳の形を見るのに使う
- 時計は約 5 µs 刻み。差 0.07 ms は反復平均 × 複数ラウンドの対の差で見る
- paint と P/E コアの配置は測っていない（PROTOCOL §2.2）
- `full` の import 分類は clear では `set_textContent` 1 回しか呼ばれないことの確認に使う
