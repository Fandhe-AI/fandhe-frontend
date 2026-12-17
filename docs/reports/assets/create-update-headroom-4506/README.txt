#4506 C2 を入れた main で create_op・update_op を Mac mini で判定する（perf-baseline-2026-12-create-update-headroom.md の「C2 を入れた main での Mac mini 判定（#4506）」節）の生データ。

計測コミット（after、判定対象）: e7306badc469037d1cfb4c216ae2194355b55e47（main。#4503 の C2 を含む。wasm-client 0.12.3 / wasm-full 0.58.4）
比較コミット（before、参考。判定に使わない）: 0faf5b911（C2 の直前の main。0.12.2 / 0.58.3）
確認: `git diff --stat 56fd52123 0faf5b911 -- crates bench/csr bench/payload bench/wasm-opt-pin.sh` は空（#4502 の計測 BASE と製品コード・ベンチ入力が同じ）。after は計測時点の origin/main の HEAD と一致。
C3・C4 は採らずに閉じた（#4504・#4505）ので、入っているのは C2 だけ。
ファイル:
  csr-fandhe-before.jsonl / csr-fandhe-after.jsonl  run_csr.mjs の 1 ラン 1 行（ラウンド 1〜5 の順）。notes から Chrome 実行ファイルのパスを除いた
  meta-fandhe-*.json    build.sh の meta.json（wasm_opt 116・api owned）
  wasm-sha256.txt       成果物の sha256
  env.txt               機種・OS・ツールの版・電源
  quiet.log             静かさの確認
  run-events.log        ビルド・各ランの記録（version・rows_ok・escape_ok・rc）
  aggregate.txt         集計（5 ランの p50_ms の下側中央値・範囲・p95 の中央値・mean_ms の中央値・ラン別値・after の判定）
payload の計測は省いた（#4496 でも参考値で、判定に使わない）。
順序: 各ラウンドで before と after を 1 ランずつ回す。奇数ラウンドは before→after、偶数ラウンドは after→before。
無効ランの基準（計測前に固定）: rc が 0 でない、rows_ok か escape_ok が偽、version が期待値と違う。無効ランは同じラウンド・同じ側を 1 回だけやり直し、2 回続けば中止する。今回は 0 件。
再現手順（各コミットを git archive で新しい展開に置く。ラウンドの回転と静かさの確認は使い捨てのシェルで行った）:
  PATH の先頭に wasm-bindgen-cli 0.2.127 と wasm-opt 116 を置く（BENCH_SKIP_WASM_OPT は設定しない）
  (cd bench/csr && npm ci --ignore-scripts) && bash bench/csr/fandhe/build.sh
  node bench/csr/run_csr.mjs --framework fandhe   # 5 回（1 ラン 1 プロセス・25 反復）
  各ランの前に 1 分 load 3 未満かつ CPU 20% 以上のプロセスなし、を 3 回連続で確かめる。待ちが 60 分を超えたら中止する。
