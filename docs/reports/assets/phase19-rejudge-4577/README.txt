#4577（報告 §66）の生データ。Mac mini で、製品化の前後の main を 1 回ずつビルドして測った。判定に使うのは after/ である。

before/  甲。#4582 の製品化の前（計測コミット e60435d37、wasm-client 0.14.4・wasm-full 0.61.4）。途中の値で、判定に使わない
after/   乙。#4582 の製品化の後（計測コミット 211f21815、wasm-client 0.15.0・wasm-full 0.62.0）

各ディレクトリの中身（同じ構成）
payload.jsonl             ビルドの後の payload（measure.mjs。9 種）
leptos-sha.txt            leptos の wasm の sha256（aggregate.mjs が §59 との照合に読む）
s<試行>-r<ラウンド>-<fw>.jsonl  組 S の 1 ラン（run_csr.mjs --framework <fw> --reps 100。lit だけ --clear-reps 5）。試行 1〜3 がそのまま有効だった
env-and-sha.txt / meta.txt / build-sha.txt  環境（PROTOCOL §7）、wasm の sha256、各 meta.json
run-events.log / run-status.log / quiet.log  ドライバーの記録、段の時刻、静かさの確認
aggregate.md              node bench/csr-rejudge/aggregate.mjs <このディレクトリ> --payload-baseline s59 --scope leaders の出力（再生成して一致を確かめた）

比較相手は §59 で項目ごとに 1 位だった vanilla・lit・leptos に絞った（SCOPE=leaders）。全 7 種の組 F は測っていない。
*.jsonl の notes は bench/update-jitter/sanitize.mjs で chromium の絶対パスを除いた（他のフィールドは変えていない）。
ホスト名・利用者名・絶対パス・プロセス名を含む値が無いことを grep で確かめた。
