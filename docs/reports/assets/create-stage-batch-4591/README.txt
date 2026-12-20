#4591 の本計測の生データ（§67）。計測機のホスト名・利用者名・絶対パスは含めない。
- events.log / quiet.log / build-sha.txt: 計測の経過・静かさの判定・ビルドの sha256（配布物の全ファイル）
- agg/: 採った 3 セッション（試行 1〜3、各 5 ラウンド）を構成別に連結した JSONL と、判定 batch-stage.md（n=15）
ラン別の JSONL（raw/）は agg/ と重複するので置かない。env.txt・counters-*.json・dom-shape-*.json は取れていない（§67.8）。
