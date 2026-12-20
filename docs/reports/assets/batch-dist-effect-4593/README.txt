#4593 の計測の生データ（§69）。計測機のホスト名・利用者名・絶対パスは含めない。
- events.log / quiet.log / build-sha.txt / env.txt: 計測の経過・静かさの判定・ビルドの sha256・環境
- agg/: 採った 3 セッション（試行 1〜3、各 5 ラウンド）を構成別に連結した JSONL（batch・batch-aa・rowwise と、引き継いだ行の h-*）と、判定 judge.md・サイズ sizes.md
- precheck/: ビルド直後の確認（check.log・関数名つき wasm の関数数 funcs-*.json・配布 wasm の公開面 surface-*.json・短いラン quick-*.jsonl）
ラン別の JSONL（raw/）・valid.list（絶対パスを含む）・ビルドログ・stderr・関数名つきの wasm は置かない（agg/ と重複、または絶対パスを含む）。
再計算: bench/batch-dist-effect/judge.mjs に agg/ の JSONL を渡す（--payload 113836:113874 --safety ok）。judge.md と一致する。
