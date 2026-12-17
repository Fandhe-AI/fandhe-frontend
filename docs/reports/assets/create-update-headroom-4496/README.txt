#4496 create_op・update_op の削減を Mac mini で判定計測する（perf-baseline-2026-12-create-update-headroom.md の「Mac mini での判定」節）の生データ。

計測コミット（after、判定対象）: 059c84f8a094a4991401f05172d79d18b8fa86b8（main。#4494・#4497 を含む。wasm-client 0.12.2 / wasm-full 0.58.3）
比較コミット（before、参考。判定に使わない）: aa3b9cba0904663760945de2652baf6606a2f5b9（#4494 の親。wasm-client 0.12.0 / wasm-full 0.58.1）
ファイル:
  csr-fandhe-before.jsonl / csr-fandhe-after.jsonl  run_csr.mjs の 1 ラン 1 行（ラウンド 1〜5 の順）。notes から Chrome 実行ファイルのパスを除いた
  payload-fandhe-before.jsonl / payload-fandhe-after.jsonl  bench/payload/measure.mjs --framework fandhe（参考値）
  meta-fandhe-*.json    build.sh の meta.json（wasm_opt 116・api owned）
  wasm-sha256.txt       成果物の sha256
  env.txt               機種・OS・ツールの版・電源
  quiet.log             静かさの確認（閾値を超えたプロセスはコマンド名と CPU% のみ）
  run-events.log        ビルド・各ランの記録（version・rows_ok・escape_ok・rc）
  aggregate.txt         集計（5 ランの p50_ms の下側中央値・範囲・p95 の中央値・mean_ms の中央値・ラン別値・after の判定）
順序: 各ラウンドで before と after を 1 ランずつ回す。奇数ラウンドは before→after、偶数ラウンドは after→before。
再現手順（各コミットを git archive で新しい展開に置く）:
  PATH の先頭に wasm-bindgen-cli 0.2.127 と wasm-opt 116 を置く（BENCH_SKIP_WASM_OPT は設定しない）
  (cd bench/csr && npm ci --ignore-scripts) && bash bench/csr/fandhe/build.sh
  node bench/payload/measure.mjs --framework fandhe
  node bench/csr/run_csr.mjs --framework fandhe   # 5 回（1 ラン 1 プロセス・25 反復）
