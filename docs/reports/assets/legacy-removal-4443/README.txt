#4443 旧経路を削除した後の配布サイズと CSR の速さを Mac mini で測り直す（perf-baseline-2026-12-legacy-removal.md §41）の生データ。

計測コミット（after）: edd3d0bfee50d58735101a1ed85999e0ca6819f4（main。#4478〜#4482 を含む）
比較コミット（before、配布 wasm のみ）: f2e789caa52102ca1d7a4872c997232e5b617539（wasm-full 0.50.0）
ファイル:
  dist-wasm-size.txt    dist-server が配る wasm と glue の raw・gzip・Brotli・sha256（before / after）
  csr-fandhe.jsonl      run_csr.mjs の 1 ラン 1 行（ラン 1〜5 の順）。notes から Chrome 実行ファイルのパスを除いた
  payload-fandhe.jsonl  bench/payload/measure.mjs --framework fandhe
  quiet.log             静かさの確認（配布ビルドと CSR の両段階。閾値を超えたプロセスはコマンド名と CPU% のみ）
  run-events.log        ビルド・各ランの記録（version・rows_ok・escape_ok、sha256、meta.json）
  wasm-sha256.txt・meta-fandhe.json・env.txt
  aggregate.txt         集計（5 ランの p50_ms の下側中央値・範囲・p95 の中央値・mean_ms の中央値・ラン別値・基準 B の判定）
再現手順:
  配布 wasm: 各コミットを新しい展開に置き、PATH の先頭に wasm-bindgen-cli 0.2.128 と wasm-opt 116 を置いて
    cargo build --release --locked -p fandhe-frontend-dist-server
    OUT_DIR/wasm-assets/ の .wasm と .js のサイズを測る
  CSR: (cd bench/csr && npm ci --ignore-scripts) && bash bench/csr/fandhe/build.sh
    node bench/payload/measure.mjs --framework fandhe
    node bench/csr/run_csr.mjs --framework fandhe   # 5 回
