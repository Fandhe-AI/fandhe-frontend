payload-rejudge-4520: 配布サイズ削減後の main の payload 再判定と CSR の非退行（#4520、レポート §47）

計測コミット: 1073651f23d17287582959ab8748e9fb1f35e0d1（origin/main の HEAD。#4522・#4521・#4526 を含み、#4527 は含まない）
計測日: 2026-12-17 (+0900)。ビルド 22:49:15〜22:49:26、計測 22:57:27〜22:57:34。1 組のみ。

ファイル
- csr-fandhe-run1〜5.jsonl  fandhe の CSR（--framework fandhe）。1 ファイル = 1 ラン
- payload.jsonl             payload 9 種（gzip・Brotli・raw）
- meta.txt                  fandhe・fandhe-thin・leptos の dist の meta.json と、計測コミットの crate の version
- env-and-sha.txt           環境と wasm の sha256（ホスト名・ユーザー名・パスは除去）
- quiet.log                 各ラン直前の load average と上位プロセス（コマンド名と CPU% のみ）
- quiet-gate.log            ビルド前・計測前の静かさの確認
- run-events.log            各ランの終了コード
- run-status.log            ビルド・計測の開始と終了の時刻
- aggregate.txt             集計（代表値・範囲・p95・mean・判定。集計スクリプトは入れていない）

無効ランの基準（§47.1）に当たったラン: 0 件。やり直し: 0 回。
匿名化: CSR の notes から Chrome 実行ファイルのパスを除き、除いた後に notes 以外の値が変わっていないことを照合した。quiet.log は export の際にコマンド名と CPU% だけに絞った。
