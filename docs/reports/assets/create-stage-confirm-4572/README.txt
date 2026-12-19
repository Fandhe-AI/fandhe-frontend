#4572 の計測の生データ（§60）。計測機のホスト名・利用者名・絶対パスは含めない。
- counters-fandhe.json / counters-vanilla.json: 決定的なカウンタ（BASE a0e174ce7）
- dom-shape-*.json: create 後の #bench-table の形
- events.log / quiet.log / build-sha.txt / env.txt: 計測の経過・静かさの判定・ビルドの sha256・計測機の環境
- agg/: 採った 3 セッション（試行 1〜3、各 5 ラウンド）を構成別に (セッション, ラウンド) 順で連結した JSONL と aggregate.md（n=15）
ラン別の JSONL（raw/）は agg/ と重複するので置かない。layout-probe は採っていない。
