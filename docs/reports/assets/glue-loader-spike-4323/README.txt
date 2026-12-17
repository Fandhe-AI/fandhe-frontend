#4323 glue ローダー構成のスパイク生データ。解釈と判定は docs/reports/perf-baseline-2026-12-glue-loader-preload.md §23。
- payload-<id>.txt: node bench/payload/measure.mjs --framework fandhe の出力（gzip・Brotli 込み）
- init-<id>.jsonl: bench/glue-loader/init_time.mjs の 7 ラン（1 ラン 20 ナビゲーションの中央値）。交互に計測
- rows-check.jsonl: 各構成で create() を 1 回呼んだ #bench-body tr の行数（1000）
- quiet.log: 各ラン直前の loadavg（1 分値）。PROTOCOL の閾値 3 を超えており、絶対値は参考扱い
- checks.txt: minify 後の出力に対する grep の語数（arrayBuffer 等）とファイルの raw バイト数
- wasm-sha256.txt: 構成ごとの wasm-bindgen 直後の wasm の sha256（全構成で一致）と、共用した wasm-opt 済み wasm の sha256
- c-glue.diff: 構成 C が glue へ加える後加工
- env.txt / env-chromium.jsonl: 計測環境
再現: bash bench/glue-loader/spike.sh build（PATH に wasm-bindgen-cli 0.2.127・wasm-opt 116）→ node bench/glue-loader/init_time.mjs --runs 7 --out <path>。
