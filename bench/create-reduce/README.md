# bench/create-reduce

create の操作時間を縮める案を、計測機で選別し、採否を決める道具（#4594）。規則と結果は [`docs/reports/perf-baseline-2026-12-create-reduce.md`](../../docs/reports/perf-baseline-2026-12-create-reduce.md)（§70）が正。製品コード（`crates/`）は変えない。

- **段階 1（`screen`）**: base・base-aa と 7 案を、create だけで比べて選ぶ
- **段階 2（`adopt`）**: 残った案を重ねた `all` を、base・base-aa・vanilla-base と比べて採否を決める

## ファイル

| ファイル | 役割 |
|---|---|
| `config.mjs` | 構成の一覧・回数・しきい値・外す順の唯一の定義。`all` の中身と段階 1 の結果の照合 |
| `variants.sh` | `check`・`build`・`safety`・`test`・`record`。パッチや #4593 の道具が無ければ、無いものを表示して止まる |
| `precheck.sh` | ビルド直後の確認（DOM の形・`batch-path.mjs`・`rows-safety.mjs`・短いラン・段階 2 は `check.mjs`） |
| `session.sh` | 静かさの確認からビルド・確認・計測・判定まで。終了コードは冒頭を参照 |
| `env-info.mjs` | 計測の環境（OS・CPU・node・rustc・wasm-bindgen・wasm-opt・Chrome の版、コミット）を `<出力>/env.txt` へ残す。作業ツリーに変更があれば始めない |
| `batch-path.mjs` | 計測アプリの create が、1,000 行すべてを一括の経路で作ることの確認 |
| `validate-run.mjs`・`judge.mjs`・`build-info.mjs` | 無効ランの判定、規則の実装、計測したビルドの控え（大きさ・パッチの sha256・base-aa が同一バイトか） |
| `safety-record.mjs`・`safety-baseline.json` | 契約テストとブラウザの XSS 回帰テストの記録（規則 6）と、無変更の BASE での基準 |
| `power.mjs` | 検出できる差の見積もり（§70.5）。計測はしない |
| `patches/` | `<構成>.patch`、`all.list`（`all` の中身）、`TESTED`（`variants.sh test` に合格したパッチの sha256）、`all.safety.json`（規則 6 の記録）。後の 2 つは自動で書く |
| `*.test.mjs` | 自己テスト（ビルド・ブラウザ不要） |

計測・統計・安全面の道具は `stage-timing/`・`create-batch/`・`create-stage-timing/`・`quiet/` のものを使う。段階 2 は `bench/batch-dist-effect/`（#4593）も要る。無ければ止まる。

## パッチの決まり

- BASE（`variants.sh` の固定の sha）に `git apply` で当たる差分で、`crates/` の中のソースとテストだけを触る
- 案ごとに BASE から作る（他の案を前提にしない）
- `all.patch` は、残った案を 1 つに重ねた BASE からの差分。`all.list` には、重ねた案を 1 行ずつ書く。規則に従って外した案は `-名前` で残す

## 手順

```bash
(cd bench/csr && npm ci --ignore-scripts)
for t in bench/create-reduce/*.test.mjs; do node "$t" || exit 1; done

# パッチごとのテスト。wasm-bindgen はルートの Cargo.lock と同じ版（BASE では 0.2.128）が要る
bash bench/create-reduce/variants.sh test screen

# 計測機。wasm-bindgen は bench の lock と同じ 0.2.127、wasm-opt は 116
export PATH=<その 2 つのある bin>:$PATH BENCH_CHROMIUM=<Chrome の実行ファイル>
bash bench/create-reduce/session.sh screen <出力>          # 段階 1。<出力> は作業ツリーの外に置く（中に置くと「変更あり」で止まる）。<出力>/agg/judge.md と result.json（kept.json として使う）

# all.patch と all.list を作り、テストしてから段階 2
bash bench/create-reduce/variants.sh test adopt            # 上と同じく 0.2.128 で
CHROMEDRIVER=<手元の Chrome と同じ版の chromedriver> bash bench/create-reduce/variants.sh record adopt   # 手元で。0.2.128 の wasm-bindgen-test-runner も要る
CR_KEPT=<出力>/agg/result.json bash bench/create-reduce/session.sh adopt <出力2>

# 次にすること。無効・未確定で測り直したときは、--previous に前回の result.json を渡す（測り直しは別の出力ディレクトリで）
node bench/create-reduce/judge.mjs next --result <出力>/agg/result.json [--previous <前回>]
node bench/create-reduce/judge.mjs next --result <出力2>/agg/result.json --stage1 <出力>/agg/result.json --list bench/create-reduce/patches/all.list

# all.safety.json を計測の後に揃えたときは、測り直さずに判定だけやり直す
node bench/create-reduce/judge.mjs adopt --dir <出力2>/agg --precheck ok --record bench/create-reduce/patches/all.safety.json --json <出力2>/agg/result.json
```

- `TESTED` は、パッチを当てた後のテストに通ったことだけを示す。パッチがテスト自体を変えていれば、契約テスト・XSS 回帰テストを弱めていないかを別にレビューする
- ブラウザテストは `test` ではなく `record` が走らせる。対象は `all` だけ。記録が無い・計測したパッチと sha256 が違うときは、段階 2 の判定が「未確定」になる

## 手元の試走

```bash
CR_NO_QUIET=1 CR_ONLY="base base-aa" CR_SESSIONS=2 CR_ROUNDS=2 CR_REPS=10 CR_GAP_S=1 \
  bash bench/create-reduce/session.sh screen <出力>
```

回数・静かさ・構成を 1 つでも緩めると、`events.log` に `RELAXED` が残り、表だけを出して判定は出さない。値は結論に使わない。
