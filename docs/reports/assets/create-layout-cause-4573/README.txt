#4573 の計測の生データ（§64）。計測機のホスト名・利用者名・絶対パスは含めない。
- events.log / quiet.log / build-sha.txt / env.txt: 計測の経過・静かさの判定・ビルドの sha256・計測機の環境
- agg/: 採った 3 セッション（試行 1〜3、各 5 ラウンド）を構成別に連結した JSONL と、判定 layout-cause.md（n=15）
- agg/gc-overlap.md: 計測後に足した探索用の集計（layout-overlap.mjs の出力。判定には使わない）
trace 本体は保存していない。ラン別の JSONL（raw/）は agg/ と重複するので置かない。
