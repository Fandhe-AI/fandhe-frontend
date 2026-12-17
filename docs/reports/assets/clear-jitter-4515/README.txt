clear-jitter-4515: clear の fandhe と vanilla の差が揺れかの確認（#4515、レポート §45）

規則コミット: 2a0f71f04e16e4c286423cb43938340d6cbd3d91（2026-12-17 17:58:47 +0900。計測前に確定）
計測コミット: 同上（git archive で展開した 1 回のビルド）。計測日 2026-12-17、セッション 18:58〜19:48。

ファイル
- t<試行>-r<ラウンド>-<fw>.jsonl  1 ファイル = 1 ラン（run_csr.mjs --framework <fw> --reps 100）。
                                   試行 1〜3 がそのままセッション 1〜3（廃棄・やり直しは 0 件）
- meta.json                        fandhe の bench ビルドの meta（版・wasm-opt・api）
- env-and-sha.txt                  環境と fandhe wasm の sha256（ホスト名・ユーザー名・パスは除去）
- quiet.log                        各ラン直前の load average と上位プロセス（CPU% とコマンド名のみ）
- quiet-gate.log                   ビルド前・各セッション前の静かさの確認（待ち直しを含む）
- run-events.log                   セッション・ラウンド・各ランの終了コード
- aggregate.txt                    集計（(A) セッション別・(B) 合算・(C) 対の差と符号検定。集計スクリプトは入れていない）

ラウンド内の順序: k mod 3 = 1 は fandhe→vanilla→preact、2 は vanilla→preact→fandhe、0 は preact→fandhe→vanilla。
無効ランの基準（§45.1）: 終了コードが 0 でない、rows_ok / escape_ok が偽、clear_ms.iters が 100 でない、fandhe の版が想定と違う。件数は 0。
匿名化: CSR の notes から Chrome 実行ファイルのパスを除き、除いた後に notes 以外の値が変わっていないことを照合した。他の利用者のバイナリ名は other-user-release-binary に置換した。
