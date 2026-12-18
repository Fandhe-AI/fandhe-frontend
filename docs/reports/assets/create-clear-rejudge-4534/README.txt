削減後の main の create・clear 再判定と #4181 全体の判定（#4534、レポート §52）

計測コミット: ba0bb9606eacc75d1ce98b804eea538c6d2b4c37（origin/main の HEAD。#4542・#4546・#4548 を含む）
計測日: 2026-12-18 (+0900)。ビルド 08:30:51〜08:31:37、組 F 08:43:09〜08:46:49、組 S のセッション 09:12〜09:14・09:39〜09:41・10:07〜10:08。

ファイル
- csr-F1-run1〜5.jsonl      組 F。全 7 種（既定、反復 25）を 1 ラン 1 ファイル（1 行 1 FW）で 5 ラン
- csr-thin-F1-run1〜5.jsonl fandhe-thin の CSR（参考。判定外）
- payload-F1.jsonl          payload 9 種（gzip・Brotli・raw）
- s<セッション>-r<ラウンド>-<fw>.jsonl  組 S。6 種（fandhe・vanilla・preact・react・vue・svelte）、反復 100。3 セッション × 5 ラウンド
- meta.txt                  fandhe・fandhe-thin・leptos の dist の meta.json と、計測コミットの crate の version
- env-and-sha.txt           環境と wasm の sha256（ホスト名・ユーザー名・パスは除去）
- quiet.log                 各ラン・各確認の直前の load average と上位プロセス（コマンド名と CPU% のみ）
- quiet-gate.log            ビルド前・組 F 前・各セッション前の静かさの確認
- run-events.log            各ランの終了コード、sha256 の照合、lit の分岐、セッションの採否
- run-status.log            ビルド・組・セッションの開始と終了の時刻
- aggregate.txt             集計（代表値・範囲・p95・mean・符号検定・判定。集計スクリプトは入れていない）

無効ランの基準（§52.1）に当たったラン: 0 件。やり直し: 0 回。捨てたラウンド: 0。
quiet.log の注記: セッション 1 の開始前の確認（09:07〜09:12）とラウンド 1〜3・r4 の react・vue の直前に、名前基準の外のテスト実行ファイル（fandhe_ai_backend_metal-…）が最大 100.0% で現れる（基準には数えられていない。r2 の fandhe の 1 回目の確認の same=1 は名前基準に当たった別のプロセスによる。レポート §52.2）。
匿名化: CSR の notes から Chrome 実行ファイルのパスを除き、除いた後に notes 以外の値が変わっていないことを照合した。quiet.log は、コマンド名と CPU% だけに絞り、ユーザー名を含む接続プロセス名を除いた。
