create-op-breakdown-4530: perf-baseline-2026-12-create-op-breakdown.md（§50）の生データ。
- counters-fandhe.json / counters-vanilla.json: create の DOM 呼び出し数（種別ごと）と fandhe の確保件数（node bench/csr/run_counters.mjs）
- dom-shape-*.json: create 後の #bench-table の形（node bench/create-stage-timing/dom-shape.mjs）。fandhe-base・vanilla-base・vanilla-clone
- env.txt: 採取環境
時間の計測（JSONL・aggregate.md・events.log・quiet.log・build-sha.txt・layout-probe）は、共有計測機で実施できず含まない（§50.0）。
