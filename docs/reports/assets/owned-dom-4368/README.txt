#4368 DOM 所有権モデルのスパイクを Mac mini で測って採否を判定する（perf-baseline-2026-12-owned-dom-runtime.md §34）の生データ。

計測コミット（BASE）: 301d15d3eee81510a4cf20c5822cddca37ea88f5
構成: fandhe（bench/csr/fandhe、現行の製品経路）/ owned-dom（bench/owned-dom、手書きスパイク）。どちらも BASE を同じ展開パスで 1 回ビルドし、dist を変えずに全ランを測った
ファイル:
  csr-<構成>.jsonl      run_csr.mjs の 1 ラン 1 行（ラウンド 1〜5 の順）。owned-dom のみ --extra-ops 付き。notes から Chrome のパスを除いた
  payload-<構成>.jsonl  bench/payload/measure.mjs --framework <構成>
  quiet.log             静かさの確認（時刻・時点・load average 3 値・待ちの有無と秒数・閾値を超えたプロセスのコマンド名と CPU%）
  run-events.log        ビルド・ラウンド・各ランの記録（version・rows_ok・escape_ok、wasm・glue・bootstrap の sha256、meta.json）
  env.txt・wasm-sha256.txt
  aggregate.txt         集計（5 ランの p50_ms の下側中央値・範囲・p95 の中央値・mean_ms の中央値・ラン別値・基準 A〜D の判定）
再現手順:
  (cd bench/csr && npm ci --ignore-scripts)
  bash bench/csr/fandhe/build.sh && bash bench/owned-dom/build.sh
  node bench/payload/measure.mjs --framework fandhe / --framework owned-dom
  node bench/csr/run_csr.mjs --framework fandhe
  node bench/csr/run_csr.mjs --framework owned-dom --extra-ops
