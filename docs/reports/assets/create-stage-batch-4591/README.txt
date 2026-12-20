#4591 の本計測の生データ（§67）。計測機のホスト名・利用者名・絶対パスは含めない。
- events.log / quiet.log / build-sha.txt: 計測の経過・静かさの判定・ビルドの sha256（配布物の全ファイル）
- agg/: 採った 3 セッション（試行 1〜3、各 5 ラウンド）を構成別に連結した JSONL と、判定 batch-stage.md（n=15）
ラン別の JSONL（raw/）は agg/ と重複するので置かない。env.txt・counters-*.json・dom-shape-*.json は取れていない（§67.8）。

起動の確認（計測機の起動スクリプトの出力。events.log には無い）:
- 起動時に、計測機の clone の HEAD を計測コミット fb7baef115b0bccec54e5519700d9f3d34ff32c7 の完全な SHA と比べ、一致したときだけ次の行が出る。
    REMOTE_SHA_MATCH
  起動はその直後に `LAUNCHED` を出し、起動前の準備（`spike.sh check` と各テスト）の出力で、10 構成のパッチが BASE ab1e135bd に当たること（`ok: ... applies to ab1e135bd`）と、
  aggregate.test・batch-stage.test・clone-method.test・dom-shape.test・layout-cause.test・layout-overlap.test・profile.test・trace-attr.test・validate-run が ok であることを確かめた。
