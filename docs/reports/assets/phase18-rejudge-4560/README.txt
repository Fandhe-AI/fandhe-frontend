#4560（報告 §59）の生データ。計測コミット 2af6fbc41 を 1 回ビルドして Mac mini で測った。

csr-F1-run1〜5.jsonl      組 F（run_csr.mjs 既定の 7 種・反復 25）。1 ファイル 7 行（1 ラン）
csr-thin-F1-run1〜5.jsonl fandhe-thin の CSR（参考、判定外）
payload-F1.jsonl          組 F の後の payload（measure.mjs）
leptos-sha.txt            leptos の wasm の sha256（aggregate.mjs が §52 との照合に読む。値は env-and-sha.txt と同じ）
s<試行>-r<ラウンド>-<fw>.jsonl  組 S の 1 ラン（run_csr.mjs --framework <fw> --reps 100）。試行 1〜3 がそのまま有効だった
env-and-sha.txt / meta.txt / build-sha.txt  環境（PROTOCOL §7）、wasm の sha256、各 meta.json
run-events.log / run-status.log / quiet.log  ドライバーの記録、段の時刻、静かさの確認
poll.log                  計測中の ssh による状態ファイルの読み取り時刻（ランとの重なりは報告 §59.9）
aggregate.md              bench/csr-rejudge/aggregate.mjs の出力（このディレクトリから再生成して一致を確かめた）

*.jsonl の notes は bench/update-jitter/sanitize.mjs で chromium の絶対パスを除いた（他のフィールドは変えていない）。
ホスト名・利用者名・絶対パス・プロセス名を含む値が無いことを grep で確かめた。
