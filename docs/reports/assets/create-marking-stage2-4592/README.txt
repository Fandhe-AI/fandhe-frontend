#4592 の段階 2 の計測の生データ（§68.10 以降）。計測機のホスト名・利用者名・絶対パスは含めない。
- events.log / quiet.log / build-sha.txt / env.txt: 計測の経過・静かさの判定・ビルドの sha256（fandhe-base と vanilla-base は plain と trace の 2 行ずつ）・環境
- gap-check.log / shape.log: セッションごとの元の差の再現、全構成の create 後の表の sha256 の照合
- agg/: 採った 2 セッション（試行 1・2、各 8 ラウンド）を構成別に連結した JSONL（trace 12 構成・plain 2 構成）と、判定 marking-stage2.md（n=16）
trace 本体は保存していない。ラン別の JSONL（raw/）・valid.list（絶対パスを含む）・ビルドログ・stderr は置かない（agg/ と重複、または絶対パスを含む）。
再計算: node bench/create-marking/stage2/judge.mjs --dir <この agg/>。marking-stage2.md と一致する。
