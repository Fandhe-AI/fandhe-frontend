# bench/create-reduce

create の操作時間を縮める 7 案を 1 つに重ねた `all` の採否を、計測機で決める道具（#4594）。規則と結果は [`docs/reports/perf-baseline-2026-12-create-reduce.md`](../../docs/reports/perf-baseline-2026-12-create-reduce.md)（§70）が正。製品コード（`crates/`）は変えない。

計測は 1 回だけで、`base`・`base-aa`・`all`・`vanilla-base` の 4 構成を比べる。2 セッション採ったところで `judge.mjs interim` が「打ち切り」か「追加」かを決め、追加なら 3 セッションまで測って 1 回だけ採否を出す。途中で人は判断しない。

## ファイル

| ファイル | 役割 |
|---|---|
| `config.mjs` | 構成の一覧・回数・しきい値・打ち切る境・外す順の唯一の定義。`all.list` の検査 |
| `variants.sh` | `check`・`build`・`safety`・`test`・`record`。パッチや #4593 の道具が無ければ、無いものを表示して止まる。組は `adopt`（計測する 4 構成）か `parts`（案ごとの確認用。時間は測らない） |
| `precheck.sh` | ビルド直後の確認（wasm-opt の版・DOM の形・`batch-path.mjs`・`rows-safety.mjs`・短いラン・`check.mjs`） |
| `session.sh` | 静かさの確認からビルド・確認・計測・中間判定・採否まで。終了コードは冒頭を参照 |
| `env-info.mjs` | 計測の環境（OS・CPU・node・rustc・wasm-bindgen・wasm-opt・Chrome の版、コミット）を `<出力>/env.txt` へ残す。作業ツリーに変更があれば始めない |
| `batch-path.mjs` | 計測アプリの create が、1,000 行すべてを一括の経路で作ることの確認 |
| `validate-run.mjs`・`judge.mjs`・`build-info.mjs` | 無効ランの判定、規則の実装、計測したビルドの控え（大きさ・パッチの sha256・base-aa が同一バイトか） |
| `safety-record.mjs`・`safety-baseline.json` | 契約テストとブラウザの XSS 回帰テストの記録（規則 6）と、無変更の BASE での基準 |
| `power.mjs` | 打ち切る境と回数の模擬計算（§70.5）。計測はしない |
| `patches/` | `<構成>.patch`、`all.list`（`all` の中身）、`AUDITED`（セキュリティ監査に合格した `all.patch` の sha256。監査の後に手で書く。違う版は計測に使えない）、`TESTED`（`variants.sh test` に合格したパッチの sha256）、`all.safety.json`（規則 6 の記録）。後の 2 つは自動で書く |
| `../session-resume.sh`・`../run-data.mjs` | 再開のときの前のセッションの終わり、集計の前の検査（どちらも `batch-dist-effect/` と共用） |
| `../dist-sha.sh` | ビルドの成果物一式の sha256（`batch-dist-effect/` と共用。自己テストは `../dist-sha.test.mjs`） |
| `*.test.mjs` | 自己テスト（ビルド・ブラウザ不要）。`session.test.mjs` は、代役のビルドとランで止まる条件と終了コードを確かめる |

計測・統計・安全面の道具は `stage-timing/`・`create-batch/`・`create-stage-timing/`・`quiet/` のものを使う。`bench/batch-dist-effect/`（#4593）も使う。

## パッチの決まり

- BASE（`variants.sh` の固定の sha）に `git apply` で当たる差分で、`crates/` の中のソースとテストだけを触る
- 案ごとのパッチは BASE から作る（他の案を前提にしない）
- `all.patch` は、7 案を 1 つに重ねた BASE からの差分。`all.list` に重ねた案を 1 行ずつ書く。規則に従って外した案は `-名前` で残す

## 手順

```bash
(cd bench/csr && npm ci --ignore-scripts)
for t in bench/dist-sha.test.mjs bench/create-reduce/*.test.mjs; do node "$t" || exit 1; done

# 手元でのテスト。wasm-bindgen と wasm-bindgen-test-runner は、ルートの Cargo.lock と同じ版（BASE では 0.2.128）が要る
bash bench/create-reduce/variants.sh test parts            # 7 案
bash bench/create-reduce/variants.sh test adopt            # all
CHROMEDRIVER=<手元の Chrome と同じ版の chromedriver> bash bench/create-reduce/variants.sh record adopt

# 計測機。wasm-bindgen は bench の lock と同じ 0.2.127、wasm-opt は 116
export PATH=<その 2 つのある bin>:$PATH BENCH_CHROMIUM=<Chrome の実行ファイル>
bash bench/create-reduce/session.sh <出力>                 # <出力> は作業ツリーの外に置く（中に置くと「変更あり」で止まる）

# 次にすること。未確定で測り直したときは、--previous に前回の result.json を渡す（測り直しは別の出力ディレクトリで）
node bench/create-reduce/judge.mjs next --result <出力>/agg/result.json --list bench/create-reduce/patches/all.list [--previous <前回>]

# all.safety.json を計測の後に揃えたときは、測り直さずに判定だけやり直す
node bench/create-reduce/judge.mjs final --dir <出力>/agg --precheck ok --record bench/create-reduce/patches/all.safety.json --json <出力>/agg/result.json
```

- 中間判定は `<出力>/interim.json` と `events.log` の `INTERIM` に、採否は `events.log` の `JUDGE` に残る
- 有効なセッションが足りないまま終わると、終了コードは 10 になる（打ち切り・A/A の無効は 0）
- `BENCH_SKIP_WASM_OPT=1` のビルドは計測へ進まない。ビルド直後と再開のときに、`meta.json` の `wasm_opt` を `bench/wasm-opt-pin.sh` の版と照合する
- `variants.sh` の `CR_TMPDIR` は、ビルドの場所を決める。空の専用ディレクトリを指す（中の `work/` などを作り直す）
- `TESTED` は、パッチを当てた後のテストに通ったことだけを示す。パッチがテスト自体を変えていれば、契約テスト・XSS 回帰テストを弱めていないかを別にレビューする
- 記録（`all.safety.json`）が無い・計測したパッチと sha256 が違うときは、判定が「未確定」になる

## 手元の試走

```bash
CR_NO_QUIET=1 CR_ROUNDS=1 CR_REPS=10 CR_GAP_S=1 CR_INTERIM=continue bash bench/create-reduce/session.sh <出力>
```

- `CR_INTERIM`（`stop`・`continue`・`invalid`）は、中間判定の結果を差し替えて分岐を確かめるためのもの
- 1 つでも使うと `events.log` に `RELAXED` が残り、表だけを出して判定は出さない。値は結論に使わない
