#4555 の生データ。時間の計測は採れていない（報告の「実施状況」を参照）。
counters-fandhe-<sha>.json   run_counters.mjs の出力（ea08d808e = #4546 の直前（#4542 取り込み後・#4544 前）、a68854c83 = #4546、5b417a4b5 = 今の main）
counters-vanilla-5b417a4b5.json  同 vanilla
counters-clear-dealloc-by-section.json  clear-marks.patch + BENCH_ALLOC_COUNTER=1 の一時ビルドで、各マーク時点の解放件数を読んだ区間別の件数（時間は採っていない）
dom-shape-*.json             create の後の #bench-table の形（dom-shape.mjs）。fandhe-base と vanilla-like は同一、vanilla-base は外枠が違う
env.txt, build-sha.txt       手元の環境とスモーク用ビルドの sha
                             build-sha.txt は 8 構成分。vanilla-shape-timed は index.html だけが違うので bundle.js の sha は vanilla-timed と同じ。
                             vanilla の sha は bundle.js だけの値で、session.sh の sha_of（bundle.js と index.html の連結）とは照合方式が違う。計測機の build-sha.txt と突き合わせない。
