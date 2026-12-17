#4531 clear_op の内訳（§48）の生データ。
<構成>-<mode>.jsonl: bench/stage-timing/run.mjs の出力（1 行 = 1 ラン。採った 2 セッションの (セッション, ラウンド) 順）。aggregate.md はその集計（dropfirst の説明文を直した aggregate.mjs で再生成。数値は計測時と同じ）。
events.log / quiet.log: bench/clear-stage-timing/session.sh の経過と静かさの確認（他の利用者のプロセスは名前を除いた）。events-try1.log / quiet-try1.log は最初の試行。
env.txt / build-sha.txt: 計測機の環境と、全構成の wasm・bundle の sha256。
counters-fandhe.json / counters-vanilla.json: bench/csr/run_counters.mjs の clear の出力（決定的。BASE 9b12ae44c、BENCH_SKIP_WASM_OPT=1 のビルド）。
