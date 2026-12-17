#4356 -Oz を pin の wasm-opt 116 で Mac mini 計測（perf-baseline-2026-12-hashbrown-wasm-oz.md §31）の生データ。

計測コミット（BASE）: a680713d92adf61856f4895109602db5a5955e46
構成: os（無改変、wasm-opt -Os）/ oz（bench/wasm-oz/oz.patch、wasm-opt -Oz）。rustc 側の opt-level は変えていない
パッチの sha256:
  233b45be4d47710dba20be8e35d9e41c34ee33549482f96edbf7e30aee4de060  oz.patch
ファイル:
  csr-<構成>.jsonl      run_csr.mjs --framework fandhe の 1 ラン 1 行（ラウンド 1〜5 の順）。notes から Chrome のパスを除いた
  payload-<構成>.jsonl  bench/payload/measure.mjs --framework fandhe
  quiet.log             静かさの確認（時刻・時点・load average 3 値・待ちの有無と秒数・閾値を超えたプロセスのコマンド名と CPU%）
  run-events.log        ビルド・ラウンド・各ランの記録（wasm・glue・bootstrap の sha256 を含む）
  env.txt・wasm-sha256.txt・aggregate.txt（集計。下側中央値）
再現手順:
  (cd bench/csr && npm ci --ignore-scripts)
  export SPIKE_TMPDIR=<専用ディレクトリ>
  bash bench/wasm-oz/spike.sh build
  bash bench/wasm-oz/spike.sh use <os|oz>
  node bench/csr/run_csr.mjs --framework fandhe / node bench/payload/measure.mjs --framework fandhe
