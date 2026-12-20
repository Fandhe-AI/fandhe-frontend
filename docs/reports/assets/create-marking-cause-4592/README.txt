#4592 の段階 1 の計測の生データ（§68）。計測機のホスト名・利用者名・絶対パスは含めない。
- events.log / quiet.log / build-sha.txt / env.txt: 計測の経過・静かさの判定・ビルドの sha256・計測機の環境
- agg/: 採った 3 セッション（試行 1〜3、各 5 ラウンド）を構成別に連結した JSONL と、判定 marking-cause.md（n=15）
trace 本体は保存していない。ラン別の JSONL（raw/）は agg/ と重複するので置かない。
