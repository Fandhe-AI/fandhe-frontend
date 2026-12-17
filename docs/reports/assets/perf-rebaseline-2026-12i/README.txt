perf-rebaseline-2026-12i: 今の main と他フレームワークの同一セッション再計測（#4512、レポート §44）

計測コミット: 9f95680c87e7a8065499e56ca0f5cc30d850545c（origin/main の HEAD）
計測日: 2026-12-17 (+0900)。ビルド 17:07:57、計測 17:16:25〜17:19:45。1 組のみ。

ファイル
- csr-run1〜5.jsonl       CSR 7 種（vanilla・react・preact・vue・svelte・lit・fandhe）。1 ファイル = 1 ラン
- csr-thin-run1〜5.jsonl  fandhe-thin の CSR（参考。順位・判定に使わない）
- ssr-run1〜5.jsonl       SSR（参考。JS 勢・Rust 勢）
- payload.jsonl           payload 9 種（gzip・Brotli・raw）
- env-and-sha.txt         環境と wasm の sha256（ホスト名・ユーザー名・パスは除去）
- quiet.log               各ラン直前の load average と上位プロセス（コマンド名と CPU% のみ）
- quiet-gate.log          ビルド前・計測前の静かさの確認
- run-events.log          ラウンド順・各ランの終了コード
- aggregate.txt           集計（代表値・範囲・p95・mean・判定。集計スクリプトは入れていない）

ラウンド内の順序: SSR（xtask → node → Rust 6 種を回転）→ CSR（7 種 1 プロセス）→ fandhe-thin の CSR。payload は最後に 1 回。
無効ランの基準（§44.1）: 終了コードが 0 でない、rows_ok / escape_ok が偽、fandhe の版が想定と違う。件数は 0。
匿名化: quiet-gate.log の他の利用者のバイナリ名は other-user-release-binary に置換した。CSR の notes から Chrome 実行ファイルのパスを除き、除いた後に notes 以外の値が変わっていないことを照合した。
