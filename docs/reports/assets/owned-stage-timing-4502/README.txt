#4502 pin の wasm-opt で owned-stage-timing を測り直し、C2〜C4 の採否を判定する（perf-baseline-2026-12-create-update-headroom.md の「pin の wasm-opt での工程別と C2〜C4 の判定（#4502）」節）の生データ。

計測コミット: 56fd5212394e90a0d630eea5f9766c672dc56216（main）。製品コードは変えていない。
ファイル:
  plain.jsonl marks.jsonl full.jsonl nochecked.jsonl checkedx8.jsonl findslotx8.jsonl allocx8.jsonl vecx8.jsonl
                        bench/stage-timing/run.mjs --profile owned の 1 ラン 1 行（ラウンド 1〜5 の順）。marks と full は owned-timed、他は plain モード
  aggregate.txt         集計（工程別・差・傾き・候補別の寄与）
  meta-owned-*.json     各構成の meta.json（wasm_opt 116・api owned）
  wasm-sha256.txt       成果物（wasm）の sha256
  env.txt               機種・OS・ツールの版・電源
  quiet.log             静かさの確認（閾値を超えたプロセスはコマンド名と CPU% のみ）
  run-events.log        ビルド・各ランの記録（version・rows_ok・escape_ok・rc）
順序: ラウンド k は構成順（plain・marks・full・nochecked・checkedx8・findslotx8・allocx8・vecx8）を k-1 回転。
再現手順:
  PATH の先頭に wasm-bindgen-cli 0.2.127 と wasm-opt 116 を置く（BENCH_SKIP_WASM_OPT は設定しない）
  (cd bench/csr && npm ci --ignore-scripts) && bash bench/owned-stage-timing/spike.sh build
  bench/owned-stage-timing/README.md の手順で 5 ラウンド計測し、aggregate.mjs へ全入力を渡す
