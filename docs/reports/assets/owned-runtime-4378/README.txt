#4378 bench を新しい CSR ランタイムへ移して Mac mini で旧 API と比べる（perf-baseline-2026-12-owned-dom-runtime.md §35）の生データ。

計測コミット: a3ac7efb235243a6c10d37f95501e0cd173f7f90（base は main の 61fbe358866605917e6f2702934eb522ab4e4c90）
構成: fandhe（新 API、OwnedRuntime、bench/csr/fandhe の既定ビルド）/ fandhe-legacy（旧 API、BENCH_FANDHE_API=legacy）。
      どちらも計測コミットを同じ展開パスで 1 回ビルドし、dist を変えずに全ランを測った
ファイル:
  csr-<構成>.jsonl      run_csr.mjs の 1 ラン 1 行（ラウンド 1〜5 の順）。notes から Chrome のパスを除いた
  payload-<構成>.jsonl  bench/payload/measure.mjs --framework <構成>
  quiet.log             静かさの確認（時刻・時点・load average 3 値・待ちの有無と秒数・閾値を超えたプロセスのコマンド名と CPU%）
  run-events.log        ビルド・ラウンド・各ランの記録（version・rows_ok・escape_ok、sha256、meta.json）
  wasm-sha256.txt       計測した 2 構成の sha256 / wasm-sha256-main.txt は同じパスでビルドした main（base）の fandhe（健全性の確認用）
  meta-<構成>.json・env.txt
  aggregate.txt         集計（5 ランの p50_ms の下側中央値・範囲・p95 の中央値・mean_ms の中央値・ラン別値・基準 A〜D）
再現手順:
  (cd bench/csr && npm ci --ignore-scripts)
  bash bench/csr/fandhe/build.sh && BENCH_FANDHE_API=legacy bash bench/csr/fandhe/build.sh
  node bench/payload/measure.mjs --framework fandhe / --framework fandhe-legacy
  node bench/csr/run_csr.mjs --framework fandhe / --framework fandhe-legacy
