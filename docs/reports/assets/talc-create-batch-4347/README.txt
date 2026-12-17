#4347 talc と create の 1 回呼び出し化の Mac mini 計測（perf-baseline-2026-12-talc-create-batch.md §28）の生データ。

計測コミット（BASE）: c752fb5c20e23e502e245d4eeb9dc5503a6ffe38
構成と成果物:
  dlmalloc    基準。bench/talc-alloc/spike.sh の dlmalloc（create-batch/spike.sh の base と wasm・glue の sha256 が一致、wasm-sha256.txt）
  talc        talc::wasm::WasmDynamicTalc（bench/talc-alloc/talc.patch）
  talc-claim  WasmGrowAndClaim（talc.patch + talc-claim.patch）
  batch       create の行生成を JS 1 回にまとめる（bench/create-batch/create-batch.patch）
パッチの sha256:
  e1f7c96e9d348c7b77dfd99ea10dd243d442dfea4e09e97d3461f35442874c7c  create-batch.patch（c752fb5c 向けに付け直したもの）
  b06bdb851d05e752fd303da81216f2ef5058e5cb5b2e094e78522b4d99e586d9  talc.patch
  7a82628e1f7174e64f2f8b64702810ceafc2e53e8285e2f71ad9908b1549c9ee  talc-claim.patch
ファイル:
  csr-<構成>.jsonl      run_csr.mjs --framework fandhe の 1 ラン 1 行（ラウンド 1〜5 の順）。notes から Chrome のパスを除いた
  payload-<構成>.jsonl  bench/payload/measure.mjs --framework fandhe
  counters-{base,batch}.jsonl・counters-stages-{base,batch}.jsonl  run_counters.mjs（talc 2 構成は alloc-counter と排他のため未計測）
  quiet.log             静かさの確認（時刻・時点・load average 3 値・待ちの有無と秒数・閾値を超えたプロセスのコマンド名と CPU%。他プロジェクトのプロセス名は <other-process> に置換）
  run-events.log        ラウンドと各ランの記録
  env.txt・wasm-sha256.txt・aggregate.txt（集計。下側中央値）
再現手順:
  (cd bench/csr && npm ci --ignore-scripts)
  export SPIKE_TMPDIR=<専用ディレクトリ>
  bash bench/talc-alloc/spike.sh build
  bash bench/create-batch/spike.sh build
  BENCH_ALLOC_COUNTER=1 bash bench/create-batch/spike.sh build
  bash bench/talc-alloc/spike.sh use <dlmalloc|talc|talc-claim> | bash bench/create-batch/spike.sh use batch
  node bench/csr/run_csr.mjs --framework fandhe / node bench/payload/measure.mjs --framework fandhe
  bash bench/create-batch/spike.sh use base|batch fandhe-counters && node bench/csr/run_counters.mjs --framework fandhe [--stages]
