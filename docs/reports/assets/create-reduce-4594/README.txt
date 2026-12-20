#4594 の計測の生データ（§70）。計測機のホスト名・利用者名・絶対パスは含めない。
- events.log / quiet.log / opt.log / env.txt / build.json / build-sha.txt: 計測の経過・静かさの判定・wasm-opt の版の照合・環境・配布物の大きさと当てたパッチの sha256・ビルドの sha256
- interim.json: 2 セッション後の中間判定。next.json: 判定の後にすること
- agg/: 採った 3 セッション（試行 1〜3、各 5 ラウンド）を構成別に連結した JSONL（base・base-aa・all・vanilla-base と、引き継いだ行の h-*）と、計測機の判定 judge.md・result.json
- precheck/: ビルド直後の確認（create 後の DOM の形 shape-*.json・短いラン quick-*.jsonl）
ラン別の JSONL（raw/）・valid.list（絶対パスを含む）・ビルドログ・stderr は置かない（agg/ と重複、または絶対パスを含む）。
再計算: node bench/create-reduce/judge.mjs final --dir <この agg/> --precheck ok --record bench/create-reduce/patches/all.safety.json --chrome <この env.txt>。judge.md と一致する。
