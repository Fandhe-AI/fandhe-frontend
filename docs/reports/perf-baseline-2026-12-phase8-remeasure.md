# 性能の再ベースライン（2026-12）: Phase 8 後の再計測と受入基準に届かない理由（§29）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) から分けた節を原文のまま収めている。節番号は元の通し番号のままで、他の節の所在は同ファイルの索引で引く。

## 29. Phase 8 後の再計測と受入基準に届かない理由（#4351）

本節は Phase 8（#4346）の後に、§27 と同じ手順で再計測した結果と、#4181 の受入基準に届かない理由の整理である。Phase 8 では製品コードに何も入らなかったため、本計測は §27 と同じコードの再計測にあたる。受入基準の判定に、§27 比の表・順位・ラウンド別の load average が要るため、省かずに測った。§1〜§28 の数値は書き換えていない。

### 29.1 計測条件

- 計測コミットは `7444fb32`（`7444fb32faac387997f57b7fa0af54d768d367c7`）である。前は §27 の `99870b6e` で、前の値は §27 と `assets/perf-rebaseline-2026-12f/` の生データを使った。前のコミットは作り直していない
- 計測機は Mac mini（§2 の条件）である。計測日は 2026-12-14 で、採用した組は 03:25〜03:38（+0900）である
- `99870b6e` から計測コミットまでの差分は次のものに限られる。成果物に効く変更は無い
  - `bench/create-batch/`（パッチと `spike.sh`）と `bench/talc-alloc/spike.sh`。どちらもスパイク用で、CSR の通常ビルドに入らない
  - `crates/cli/Cargo.toml` の版数、ルートの `Cargo.lock`、テンプレートの `Cargo.lock`
  - docs（perf レポートの §28 と talc の決定記録）と `docs/reports/assets/`
- Phase 8 の結論は次のとおりで、製品コードは変えていない。create の 1 回呼び出し化は §28.7 の基準に届かず、製品化せずに close した（#4349）。talc は #4348 の決定が「入れない」で、決定記録の docs だけをマージした（#4350、#4353）
- wasm の sha256 は §27 と一致した。fandhe の配布 wasm は `09d278e8703c81b124d8c155aaf4a50eb5728ed28d17525c763cd17922d41423` で、§27 の計測時と同じである。leptos と fandhe-thin の wasm も含め、通常ビルドの wasm は counters 用ビルドの前後で変わらなかった。ビルドは §27 と同じ作業ディレクトリ・同じパスで行い、cargo のキャッシュが効いて約 16 秒で終わった。照合結果は `env-and-sha.txt` にある。この一致により、§28.5 で見た「別パスでのビルド差」は本計測には入らない
- 環境は §27 と同じである。rustc 1.100.0、node v24.21.0、wasm-bindgen 0.2.127、wasm-opt 116、Chrome 155.0.8059.80、AC 電源、低電力モード無効、macOS 27.0.1 である。§27 から変わった環境項目は無い
- 手順とスクリプトは §27 と同じである。SSR・CSR・docs-site はラウンド 1〜5 の 5 ランで、全フレームワークをラン単位で交互に回し、Rust 勢はメンバー順を回転した。payload は 1 回、counters は `--stages` ありとなしを 1 回ずつ測った。集計規則は §2.2 のとおりで、各ランの `mean_ms` の中央値も併記する
- 計測は 2 組行った。2 組目を採用する
  - 1 組目: 開始前の確認（1 分 load average が 3 未満、CPU 20% 以上のプロセス無し、30 秒おきに 3 回）を 2 回の待ち直し（各 180 秒、`mediaanalysisd` が CPU 122% で動いていた）の後に通ってから、ビルド直後の索引処理（`mds_stores` 等）と重なったまま計測した。CSR のラウンド 1 の直前に `mds_stores` が CPU 251%、docs-site の各ラウンドの直前に `fseventsd`・`mds` が 23〜32% で出ていた。各ラン直前の load average は 1.36〜2.36 で閾値 3 は超えていない。§27 の 1 組目と同じ状況のため不採用とした
  - 2 組目: 1 組目と同じ成果物で、再ビルドせずに計測だけを回し直した。計測の前に 7 分置き、開始前の確認の閾値を CPU 10% 以上へ厳しくして 3 回連続で静かなことを確かめてから始めた（待ち直しは 0 回）。他の利用者の重いプロセス（cargo・node・chromium 等）は、2 組とも見つからなかった
  - 1 組目と 2 組目の fandhe の CSR は、create 6.8 → 6.7 ms、update 2.1 → 2.1 ms、clear 0.7 → 0.7 ms、create_op 1.4 → 1.4 ms、update_op 0.5 → 0.5 ms で、差は 0.1 ms 以内だった。payload と counters は完全に一致した。1 組目の生データは `assets/` に入れていない。静かさの記録だけを `quiet-set1.log` に残した
- 採用した 2 組目で、各ラン直前の 1 分 load average は 1.19〜2.85（中央値 1.36、53 回）だった。各ラン直後は 1.19〜5.02 で、5.02 は docs-site の直後の値であり、計測自身の負荷を含む
- ラウンドごとの load average（1 分平均、ラン直前の最小〜最大 / ラウンド最後のランの直後）は次のとおりである。CSR のランの直前は 1.27・1.72・1.43・1.36・1.30、docs-site のランの直前は 1.72・2.85・1.36・1.75・1.56 だった

  | ラウンド | 最初のラン直前 | ラン直前の範囲 | ラウンド最後のラン直後 |
  |----------|----------------|----------------|------------------------|
  | 1 | 1.19 | 1.19〜1.72 | 1.72 |
  | 2 | 1.72 | 1.72〜2.85 | 5.02 |
  | 3 | 1.38 | 1.36〜1.43 | 1.36 |
  | 4 | 1.36 | 1.36〜1.75 | 3.78 |
  | 5 | 1.33 | 1.30〜1.56 | 1.56 |

- 静かさの待ち直しは 3 回（各 180 秒）だった。ラウンド 1 の dioxus の前（load 3.90）、ラウンド 3 の xtask の前（5.02）、ラウンド 5 の xtask の前（3.78）である。いずれも直前のランの計測自身の負荷と、索引処理（`mds` が 30〜52%、`mds_stores` が 104%〔ラウンド 1〕、`fseventsd` が 26〜28%、`mdworker_shared` が 20〜33%）が重なっていた。待った後の load は 1.27・1.38・1.33 に下がり、その状態で計測した
- 閾値以下でも、バックグラウンドの索引処理は完全には止まらなかった。CSR の各ランの直前に出た CPU 10% 以上のプロセスは、ラウンド 1 が `WindowServer`（14.9%）、ラウンド 2 が `mobileassetd`（99.6%）と `syspolicyd`（11.2%）、ラウンド 4 が `syspolicyd`（10.9%）、ラウンド 3・5 は無し。docs-site の各ランの直前は `fseventsd`・`mds`・`mds_stores` が 10〜28% 出ており、docs-site 自身が数百ファイルを書くことへの反応と考えられる（確かめていない）。他の利用者のプロセスではない
- 出力の検査（`escape_ok`・`row_count_ok`・`rows_ok`・`writer_identical_ok`・`deterministic`・`stage_sum_matches`）は、すべて true だった。false は 0 件である
- 生データは [`docs/reports/assets/perf-rebaseline-2026-12g/`](assets/perf-rebaseline-2026-12g/) に置いた（§29.10）。`csr-*`・`counters*` は、従来どおり `notes` から Chrome 実行ファイルの絶対パスを除いた
- PROTOCOL・§27 との差は 2 つある。静かさの確認の閾値を計測前の待ちで CPU 10% 以上へ厳しくしたことと、ラン直前の記録をコマンド名と CPU% だけに匿名化して残したことである。ランの手順・反復回数・集計規則は同じである

### 29.2 スコアボード

§27.2 と同じ 11 指標の表である。差は前から後への変化率である。前の値は §27.2 のとおりで、後の値は 2 組目の 5 ラン中央値である。

| # | 指標 | 前（`99870b6e`） | 後（`7444fb32`） | 差 | 注 |
|---|------|------------------|------------------|----|----|
| 1 | SSR 描画のみ（rows1k） | 0.1015 ms | 0.0983 ms | −3.2% | コードは同じ。他 FW も同じ向きに動いた（§29.6） |
| 2 | SSR 木構築込み（rows1k） | 0.1749 ms | 0.1728 ms | −1.2% | 同上 |
| 3 | SSG（docs-site 622 ページ、total） | 397.8 ms | 392.3 ms | −1.4% | 5 ランの範囲が重なる（§29.6） |
| 4 | ナビゲーション遅延 | 未計測 | 未計測 | — | 本ハーネスの範囲外（PROTOCOL §6） |
| 5 | CSR create（total） | 6.9 ms | 6.7 ms | −2.9% | react を除く他 FW も −0.1〜−0.3 ms 動いた（react は 7.1 で不変）。環境の揺れ（§29.3） |
| 6 | CSR create_op | 1.4 ms | 1.4 ms | ±0 | §29.3 |
| 7 | CSR update（total） | 2.1 ms | 2.1 ms | ±0 | §29.3 |
| 8 | CSR update_op | 0.5 ms | 0.5 ms | ±0 | §29.3 |
| 9 | CSR clear（total） | 0.7 ms | 0.7 ms | ±0 | §29.3 |
| 10 | payload（gzip） | 46,069 B | 46,069 B | ±0 | 同じ wasm。内訳は §29.5 |
| 11 | payload（Brotli） | 37,849 B | 37,849 B | ±0 | 同上 |

### 29.3 CSR

fandhe の CSR の値（ms）である。前は §27.3 の値（2 組目ではなく、`assets/perf-rebaseline-2026-12f/` の 5 ラン中央値）で、後は 2 組目の 5 ラン中央値である。範囲は 5 ランの `p50_ms` の最小〜最大、p95 は 5 ランの `p95_ms` の中央値、`mean` は各ランの `mean_ms` の中央値である。

| 系列 | 前 p50（範囲） | 後 p50（範囲） | 後 p95 | 前 mean | 後 mean | 注 |
|------|----------------|----------------|--------|---------|---------|----|
| create | 6.9（6.7〜7.0） | 6.7（6.7〜6.9） | 7.3 | 6.968 | 6.848 | 範囲が重なる |
| create_op | 1.4（1.4〜1.4） | 1.4（1.3〜1.4） | 1.6 | 1.396 | 1.352 | 範囲が重なる |
| update | 2.1（2.1〜2.2） | 2.1（2.1〜2.2） | 2.7 | 2.152 | 2.208 | 同じ |
| update_op | 0.5（0.5〜0.6） | 0.5（0.5〜0.6） | 0.7 | 0.564 | 0.564 | 同じ |
| clear | 0.7（0.7〜0.7） | 0.7（0.7〜0.7） | 0.8 | 0.704 | 0.708 | 同じ |
| clear_op | 0.7（0.7〜0.7） | 0.7（0.7〜0.7） | 0.8 | 0.700 | 0.692 | 同じ |

- 計測前に固定した読み方は次のとおりである。wasm の sha256 が §27 と一致するため、前後の差は揺れとして読む。改善・悪化と判定するのは、5 ランの範囲が重ならず、他 FW が同じ向きに動いていない場合だけとする。本計測にそれに当たる系列は無い
- create の −0.2 ms は、他 FW の create も同じ向きに動いている（vanilla 6.0 → 5.8、preact 6.4 → 6.3、vue 6.5 → 6.4、lit 7.6 → 7.3、svelte 7.9 → 7.7、react は 7.1 で不変）。`mean_ms` の中央値でも fandhe は −0.120 ms で、他 FW の −0.120〜−0.228 ms（vanilla −0.156、preact −0.120、vue −0.124、react −0.124、lit −0.200、svelte −0.228）の範囲に収まる。環境側の揺れ（時間帯・温度・OS の背景処理）で、fandhe の改善とは読まない
- update・update_op・clear・clear_op は、p50 の値・範囲とも §27 と同じである。DOM 読み出し 2,213 回（§29.4）のまま変えていないため、想定どおりである
- 各ランの p50（5 ラン）は次のとおりである。create 6.7・6.7・6.7・6.9・6.7、create_op 1.3・1.4・1.4・1.4・1.3、update 2.2・2.1・2.1・2.2・2.1、update_op 0.5・0.6・0.5・0.5・0.6、clear は 5 回とも 0.7 である
- 他 FW との順位（5 ラン中央値、ms）は次のとおりである
  - create: vanilla 5.8、preact 6.3、vue 6.4、fandhe 6.7、react 7.1、lit 7.3、svelte 7.7。4 位のまま。1 位の vanilla との差は 0.9 ms（§27 と同じ）、preact との差は 0.4 ms（§27 は 0.5）、vue との差は 0.3 ms（0.4）である
  - update: lit 1.6、react 1.8、preact 1.8、fandhe 2.1、svelte 2.2、vue 2.2、vanilla 6.7。4 位のまま。1 位の lit との差は 0.5 ms で不変である
  - clear: vanilla 0.5、preact 0.6、fandhe 0.7、vue 0.7、svelte 0.8、react 0.9、lit 820.0（参考、従来どおり異常値）。3 位タイのまま。vanilla との差は 0.2 ms で不変である
  - create_op: vanilla 0.6、preact 1.0、vue 1.0、fandhe 1.4、lit 1.5、react 1.6、svelte 2.4。4 位のまま。vanilla との差は 0.8 ms（§27 は 0.8）、preact・vue との差は 0.4 ms である
  - update_op: lit 0.1、react 0.3、preact 0.3、fandhe 0.5、vue 0.7、svelte 0.7、vanilla 1.2。4 位のまま。1 位の lit との差は 0.4 ms である
- 1 位との差は、create −0.9、update −0.5、clear −0.2、create_op −0.8、update_op −0.4 ms である。どの系列も、1 位または最速勢と同率ではない

### 29.4 counters（fandhe）

| 操作 | DOM 読み出し | DOM 書き込み | 割り当て（allocs） | bytes |
|------|--------------|--------------|--------------------|-------|
| create | 20 | 3,006 | 10,046 | 744,420 |
| update | 2,213 | 100 | 9,937 | 572,322 |
| clear | 14 | 1 | 24 | 25,122 |

- §27.4 の後の値と、全項目が一致した。他 6 FW の counters と、`--stages` の工程別の値も §27 と一致した。`deterministic`・`stage_sum_matches` は真である。同じ wasm のため、一致が期待どおりである
- clear の DOM 読み出しは fandhe が 14 回、vanilla が 0 回である。書き込みは fandhe が 1 回、vanilla が 2 回である。clear の割り当ては 24 回に減ったが、旧木の dealloc は 10,026 回ある

### 29.5 payload

gzip / Brotli の bytes である。合計は bootstrap を含む。

| FW | bootstrap | glue JS | wasm | 合計 gzip | 合計 Brotli |
|----|-----------|---------|------|-----------|-------------|
| fandhe | 204 / 150 | 2,966 / 2,615 | 42,899 / 35,084 | 46,069 | 37,849 |
| leptos | 213 / 152 | 3,832 / 3,402 | 37,564 / 31,234 | 41,609 | 34,788 |
| fandhe-thin（参考） | 253 / 187 | 1,158 / 1,019 | 15,418 / 13,062 | 16,829 | 14,268 |

- 全 9 種の payload は §27.5 の値と完全に一致した（生データの `payload.jsonl` が前の生データと同一）。同じ wasm・同じ glue のため、一致が期待どおりである
- 順位（gzip）は vanilla 570、preact 5,022、lit 7,423、fandhe-thin 16,829、svelte 21,966、vue 25,566、leptos 41,609、fandhe 46,069、react 60,773 である。Brotli の順位も同じ並びで、vanilla 485、preact 4,573、lit 6,706、fandhe-thin 14,268、svelte 19,752、vue 23,209、leptos 34,788、fandhe 37,849、react 52,279 である。fandhe は Rust/WASM 勢で最小ではない
- leptos との差は gzip 4,460 B、Brotli 3,061 B である。内訳（gzip）は wasm が +5,335 B、glue が −866 B、bootstrap が −9 B である。Brotli は wasm が +3,850 B、glue が −787 B、bootstrap が −2 B である。差は wasm 側にある
- fandhe-thin は leptos より小さいが、`demo` 相当を持たない別構成の参考値で、同じアプリではない（§3.7.2）。受入基準の比較相手は leptos と同じ CSR アプリの fandhe である

### 29.6 SSR と docs-site

fandhe の SSR と docs-site（5 ラン中央値、前 → 後）である。コードは前後で同じである。

| 系列 | 前（§27） | 後 | 差 | 後の 5 ランの範囲 |
|------|-----------|----|----|--------------------|
| SSR rows1k 描画のみ | 0.1015 ms | 0.0983 ms | −3.2% | 0.0968〜0.1098 |
| SSR rows1k 木構築込み | 0.1749 ms | 0.1728 ms | −1.2% | 0.1679〜0.1893 |
| SSR rows10k 描画のみ | 0.9594 ms | 0.9537 ms | −0.6% | 0.9141〜0.9703 |
| SSR rows10k 木構築込み | 1.7236 ms | 1.6786 ms | −2.6% | 1.6408〜1.7343 |
| SSR writer_rows1k | 0.1420 ms | 0.1410 ms | −0.7% | 0.1363〜0.1537 |
| SSR writer_fmt_rows1k | 0.1009 ms | 0.1021 ms | +1.2% | 0.0985〜0.1170 |
| docs-site total | 397.8 ms | 392.3 ms | −1.4% | 390.1〜430.7 |
| docs-site page_tree | 165.7 ms | 164.6 ms | −0.7% | 163.4〜169.6 |
| docs-site generate_pages | 56.2 ms | 56.6 ms | +0.7% | 56.0〜81.8 |
| docs-site search_index | 49.2 ms | 48.4 ms | −1.6% | 47.9〜50.2 |
| docs-site linkcheck | 48.5 ms | 47.8 ms | −1.4% | 47.6〜49.0 |

- 比較対象の SSR rows1k の変化は、JS 勢が −5.8%（vue）〜−2.3%（lit）で全て短くなった（vanilla −5.0%、solid −4.0%、preact −3.5%、svelte −3.4%、react −2.4%）。fandhe の −3.2% はこの幅に収まり、環境の揺れと読む
- Rust 勢は、ラウンド 1 と 5 で 2〜2.5 倍遅く出た（ラウンド 1 は leptos 0.303、askama 0.267、maud 0.259、sailfish 0.249、hypertext 0.212 ms。ラウンド 5 も同程度）。§12.8・§19.6・§27.6 と同じ傾向である。5 ランの下側中央値は外れ値 2 回の影響を受け、leptos は 0.1509 → 0.1777 ms（+17.8%）、sailfish は 0.0936 → 0.1010 ms（+7.9%）、maud は 0.1025 → 0.1073 ms（+4.7%）に動いた。外れ値の無いラウンド 2〜4 では leptos 0.1493〜0.1777、sailfish 0.0948〜0.1010、maud 0.1006〜0.1073、hypertext 0.0938〜0.0953 ms である。Rust 勢どうしの順位は外れ値に左右されるため、SSR の順位は受入基準には使わない
- SSR rows1k の描画のみの順位は hypertext 0.0953、fandhe 0.0983、sailfish 0.1010、maud 0.1073 ms で、fandhe は 2 位になった。ただし上位 3 種の差は約 0.003〜0.005 ms で、Rust 勢の外れ値による中央値の動き（上の項）と同じ大きさである。コードの改善ではない
- docs-site total は、ラウンド 2 が 430.7 ms で外れ、残りの 4 ランは 390.1〜400.8 ms だった。ラウンド 2 の docs-site の直前の load average は 2.85 で、本計測のラン直前で最も高く、`mds` が 13.5% で動いていた。外れ値を除いた 4 ランの中央値は約 391.9 ms で、5 ランの中央値と同じ水準である
- docs-site の 5 ランの範囲は前 393.9〜401.9 ms、後 390.1〜430.7 ms で重なる。コードが同じため、前後の差は揺れとして読む

### 29.7 まとめ

本計測の時点で、#4181 の受入基準「CSR 全操作で 1 位か最速勢と同率、payload は Rust/WASM 勢で最小」は、満たしていない。数値は §27 から実質変わっていない。Phase 8 で製品コードが変わらなかったため、想定どおりである。

- create 6.7 ms は vanilla 5.8・preact 6.3・vue 6.4 に届かない。1 位との差は 0.9 ms で、§27 から変わらない
- update 2.1 ms は lit 1.6 に届かない（差 0.5 ms）。DOM 読み出しは 2,213 回のままである
- clear 0.7 ms は vanilla 0.5 に届かない（差 0.2 ms）。preact 0.6 にも届かず、vue と同率の 3 位である
- payload 46,069 B（gzip）は leptos 41,609 B より 4,460 B 大きい（Brotli は 37,849 B 対 34,788 B で 3,061 B）。Rust/WASM 勢で最小ではない
- react を除く他 FW も同じ向きに −0.1〜−0.3 ms 動いたため（react は 7.1 で不変）、create の −0.2 ms は fandhe の変化として扱わない。SSR と docs-site も同様に揺れの範囲である

### 29.8 受入基準に届かない理由

差ごとに、原因・根拠の節・方針を変えた場合の見込みを並べる。見込みは、実測値は値と節を示し、実測が無いものは「推定」「未検証」と明記する。数値は本節の実測（§29.2〜§29.5）である。

| 差（§29 の値） | 原因 | 根拠の節 | 方針を変えた場合の見込み |
|----------------|------|----------|--------------------------|
| create 6.7 ms 対 vanilla 5.8 ms（−0.9）、create_op 1.4 ms 対 0.6 ms（−0.8） | create total の大半は全 FW 共通の layout・描画（約 5〜6 ms）で、fandhe の差は op 段にある。数えた DOM 呼び出しは fandhe 4,031 回で、vanilla の 8,003 回より少ない（`counters-stages.jsonl`）。fandhe の内訳の大半は、テンプレートの複製（`cloneNode` 999 回）、fragment への追加（`appendChild@fragment` 1,000 回）、テキスト書き込み（`CharacterData.data:set@detached` 2,000 回）である。`setAttribute` は 1 回、束縛点の走査（`firstChild`・`nextSibling`）は 5 回で、走査は §13.2 で省いた。`data-key` は計数対象外の `Attr.value` 代入で書くため、行ごとの書き込み（約 1,000 回）は数に出ない（§20）。呼び出しが少ないのに op 段が遅い理由の候補は、各呼び出しが WASM-JS 境界を越える費用（vanilla は JS 内で完結する）だが、時間の内訳を測っておらず未検証である | §3.9、§13.2、§20、§27.3、§28.4、§29.4 | create の 1 回呼び出し化は create_op を 1.4 → 1.0 ms に縮めた（実測、§28.4）。preact・vue と同率になるが、vanilla の 0.6 ms には届かない。create total は 6.9 → 6.6 ms で範囲が重なり、改善とは言えない（§28.7）。payload は gzip +573 B。残る 0.4 ms の op の差の原因は未検証 |
| update 2.1 ms 対 lit 1.6 ms（−0.5）、update_op 0.5 ms 対 0.1 ms（−0.4） | 行単位の dirty 追跡（signal 相当）を持たず、全行を照合する。非採用の設計である（`docs/policy/intentional-non-adoption.md` §3.4）。加えて、外部変更からの自己修復のための DOM 読み出し（2,213 回）と、REQ-1 の既定エスケープの維持が残る | §6.1、§19.8、§27.3、§27.8、§29.4 | 推定の上限: update_op の差 0.4 ms を全部消しても total は約 1.7 ms で、lit の 1.6 ms と同率かどうかの境目である（推定・未検証）。読み出しを 800 回減らしても total は動かなかった（§27.3）ため、読み出しの削減だけでは届かない見込みである。signal 相当の導入は、§3.4 の再評価トリガー（単一状態機械の全再評価コストが性能受入基準を超えることの実測）を満たすかの判断が要る |
| clear 0.7 ms 対 vanilla 0.5 ms（−0.2） | 原因は特定していない。§3.9 時点の「割り当てが支配する」という読み（allocs 9,025）は、今の allocs 24（§29.4）では成り立たない。候補は旧木の drop（dealloc 10,026 回）と、DOM 読み出し 14 回（vanilla は 0 回、書き込みは fandhe 1 回・vanilla 2 回）である。どちらも未検証 | §3.9、§6.9、§27.4、§28.4、§29.4 | talc-claim では clear の `mean_ms` が −5.4% だった（実測、§28.4）が、talc は入れないと決めた（#4348）。それ以外は未検証 |
| payload 46,069 B 対 leptos 41,609 B（+4,460 B、gzip）、Brotli 37,849 B 対 34,788 B（+3,061 B） | 差は wasm 側にある（+5,335 B）。glue JS は fandhe のほうが小さい（−866 B）。`apply_keyed_list_core` 系が約 24 KB（raw）で、fail-closed の照合・自己修復・キャッシュの経路を含む。まれな経路は `match` の中に散っていて、分離しても総量は減らない。allocator は dlmalloc である | §3.7.1、§8.6.1、§12.6.2、§15.2、§15.5、§26、§27.5、§28.5、§29.5 | talc-claim なら gzip −2,764 B（実測、§28.5）。§28.5 の絶対値 43,445 B は、本節より wasm が 140 B 大きい §28.5 の基準 46,209 B に対する値で、本節の 46,069 B に換算すると約 43,305 B になる。それでも leptos より約 1.7 KB 大きい（§28.5 の絶対値どうしなら約 1.8 KB）。talc は入れないと決めた（#4348）。intern・0.2.130・自前ローダーは効果が無いか増える（§22〜§24）。自己修復の経路を削れば減るが、その場合は fail-closed をやめることになる（未検証）。fandhe-thin は leptos より小さいが、同じアプリではない参考構成で、受入基準の比較相手ではない |

- SSR は #4181 の受入基準に含まれていないため、この表には入れない。事実は §29.6 のとおりで、描画のみの順位は 2 位（hypertext の次）、木構築込みは Rust テンプレート勢 4 種（sailfish・hypertext・maud・askama）より遅い。leptos との前後は Rust 勢の外れ値の影響が大きく、判断しない
- 4 つの差はどれも、1 つの変更では消せない。create_op は 1 回呼び出し化で preact・vue 並みまで縮むが、vanilla との差は残る。update は signal 相当の導入が要り、clear は原因が未特定である。payload は allocator の差を足しても leptos に届かない

### 29.9 採用しなかった案と後続案

| 案 | 状態 | 理由 | 根拠 |
|----|------|------|------|
| wasm-bindgen の文字列 intern | 不採用 | payload が +3.1〜5.3% で、基準（+1%）を超える。時間の改善も示せない | §22.6 |
| 自前ローダー（`--omit-default-module-path` 等） | 不採用 | B は合計が +12 B で効果が無く、引数なしの `init()` を壊す。C は glue への後加工と版ごとの追従が要る。D の削減は bundler の tree-shake が源で、npm 非依存（REQ-12）の配布経路には効かない | §23.5 |
| wasm-bindgen 0.2.130 | 見送り | payload が +0.8%。境界呼び出しの減少も時間の改善も確認できない。再評価は上流が固定スロットの対象を広げるとき、または静かな環境で時間の改善が立証できたとき | §24.5 |
| talc / talc-claim | 入れない（#4348 の決定） | 素の talc は p50 で create +8.7%・update +9.1%、`mean_ms` で create +9.7%・update +14.5% 悪化した。talc-claim は p50 で update_op が +20%（0.5 → 0.6 ms の 1 段）で、事前に固定した基準に届かない（`mean_ms` では届く）。依存も増やさない | §28.7、`docs/ci/wasm-allocator-adoption-evaluation.md` |
| create の 1 回呼び出し化 | 製品化しない（#4349） | create total の範囲が基準と重なり、基準に届かない。payload は gzip +573 B | §28.7 |
| #4281 の案 A: ページ関数と SSR 応答の writer 化 | 起票していない（承認待ち） | REQ-7 の解釈と `hydrate.js` の自動判定について判断が要る。app・server・dist-server の semver バンプが要る | §9.6 |
| 案 B: Node 構築の小改善 | 起票していない（承認待ち） | 見込みの上限が小さい（約 2〜7%）。core のバンプが連鎖する | §9.6 |
| 案 C: スコアボード定義の判断 | 起票していない（承認待ち） | ADR-1 の判断事項である | §9.6 |
| 案 D: xtask と診断の `tree_only` の差の切り分け | 起票していない（承認待ち） | 案 B の見込みを見直すための前提 | §9.6 |
| -Oz の pin 環境（wasm-opt 116）での検証 | 未検証・起票していない（承認待ち） | §18 では pin ではない wasm-opt で試した | §19.8 |
| hashbrown の単相化 | 未検証・起票していない（承認待ち） | 変更が大きく、keyed_apply のテストへの影響が大きい | §26.4 |

- 案 A〜D は、SSR の指標（スコアボード 1・2）に効く案で、CSR と payload の受入基準には効かない
- 上の 2 つの未検証の案は、payload に効く可能性がある。効果の見込みは測っていない

### 29.10 再現手順・生データ

- 生データ: [`docs/reports/assets/perf-rebaseline-2026-12g/`](assets/perf-rebaseline-2026-12g/)
  - `ssr-run1〜5.jsonl`、`csr-run1〜5.jsonl`、`docs-site-run1〜5.jsonl`、`payload.jsonl`、`counters.jsonl`、`counters-stages.jsonl`（12f と同名）
  - `quiet.log`: 採用した 2 組目の各ラン直前・直後の 1 分 load average と、CPU 10% 以上のプロセスのコマンド名・CPU%、待ち直しの記録、ラン開始・完了のイベント
  - `quiet-set1.log`: 不採用とした 1 組目の同じ記録
  - `env-and-sha.txt`: 環境と、wasm の sha256 の照合結果（§27 の値を含む）
  - `quiet*.log` にはユーザー名・PID・パスを入れていない。`csr-*`・`counters*` は `notes` から Chrome 実行ファイルのパスを除いた
- 手順: `(cd bench/csr && npm ci --ignore-scripts)` のあと `bench/csr/fandhe/build.sh`・`node bench/csr/build.mjs`・`BENCH_ALLOC_COUNTER=1` の別ビルドで成果物を作り、`bench/PROTOCOL.md` §7 のとおり、ラウンドごとに全フレームワークを交互に回す。SSR は `cargo run -p xtask --release --locked -- bench-ssr`・`node bench/ssr/run_ssr.mjs`・`bench/ssr-rust` の 6 メンバー、CSR は `node bench/csr/run_csr.mjs`、docs-site は `FANDHE_DOCS_SITE_TIMINGS=1 target/release/docs-site --out <dir>`、payload は `node bench/payload/measure.mjs`、counters は `node bench/csr/run_counters.mjs [--stages]` である
- 計測ドライバー（zsh）と集計スクリプトは §2.4・§27 と同じくリポジトリへ入れていない。計測前に静かさを確かめる手順を 1 本足したが、これもリポジトリに入れていない
- 起票が要る事項（§29.9 の後続案）は、承認が出るまで起票しない。#4181 を close するかは、本節を判断材料としてユーザーが決める

