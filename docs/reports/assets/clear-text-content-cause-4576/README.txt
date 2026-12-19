#4576 の計測の生データ（§62）。計測機のホスト名・利用者名・絶対パスは含めない。
- events.log / quiet.log / build-sha.txt / env.txt: 計測の経過・静かさの判定・成果物の sha256・計測機の環境
- table-refs.txt: create の後に externref テーブルが持つノードの数（構成ごと。table-refs.mjs）
- dom-shape-*.json: create 後の #bench-table の形
- agg/: 採った 3 セッション（試行 1〜3、各 5 ラウンド）を構成別に (セッション, ラウンド) 順で連結した JSONL と aggregate.md（n=15）
JSONL は判定に使う ops.clear だけを残し、ops.create・ops.update を除いた（大きさのため）。ラン別の JSONL（raw/）は agg/ と重複するので置かない。
