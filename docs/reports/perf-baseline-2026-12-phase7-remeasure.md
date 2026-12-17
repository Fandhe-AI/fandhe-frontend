# 性能の再ベースライン（2026-12）: Phase 7 マージ後の再計測（§27）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) から分けた節を原文のまま収めている。節番号は元の通し番号のままで、他の節の所在は同ファイルの索引で引く。

## 27. Phase 7 マージ後の再計測（#4181）

本節は Phase 7（#4312）のマージ後に、§19 と同じ手順で再計測した結果である。前は §19 の計測コミット `0e4eaba6`、後は今回の計測コミット `99870b6e`（`99870b6ef1e5af83203098f9fb425953ff61da25`）である。前の時間と counters は §19 の値（生データは `assets/perf-rebaseline-2026-12e/`）を使い、`0e4eaba6` を作り直したのは payload の照合と Brotli の取得（§27.5）だけである。§1〜§26 の数値は書き換えていない。

### 27.1 計測条件

- 計測コミットは後が `99870b6e`、前が `0e4eaba6` である
- 計測機は Mac mini（§2 の条件）である。計測日は 2026-12-13 である
- 手順とスクリプトは §19 と同じである。SSR・CSR・docs-site はラウンド 1〜5 の 5 ラン中央値を採った
- 前後のあいだに入った変更のうち、計測対象の成果物に効くものは次の 5 件である
  - #4325（`7ad47a4e`、issue #4316）: create の data-key を `Attr.value` 代入で書く（§20）
  - #4327（`e9b27268`、issue #4313）: update の `nodeType` 再読み取りと `child_handles` の再列挙を減らす
  - #4334（`1cd9df3c`、issue #4321）: bench（fandhe・fandhe-thin・leptos）とテンプレートの wasm から name / producers section を除く
  - #4338（`edc802f9`、issue #4322）: bench の `index.html` とテンプレートに preload を足す（§25）。`index.html` は payload の対象外で、`run_csr.mjs` の時間は初期化後の操作だけを測るため、本節の指標には効かない
  - #4328（`9ee93f5f`、issue #4317）: ベンチアプリの行 id の文字列化から fmt を外す（§26）。製品コードの変更はない
- 残りは計測・評価のみ（#4326・#4330・#4332・#4333・#4336・#4339・#4341）か、計測対象に関係しない変更（#4329・#4337・#4342・#4343）である。#4332 は payload に Brotli を加えた（PROTOCOL §2.3）
- wasm-bindgen は §24 の判定（見送り）どおり、bench の lock は 0.2.127 のままである。#4339 は損益の計測だけで、pin は変わっていない
- 版表記は fandhe CSR が wasm-client 0.11.1 → 0.11.3 である
- 環境は §19 と同じである。rustc 1.100.0、node v24.21.0、wasm-bindgen 0.2.127、wasm-opt 116、Chrome 155.0.8059.80、AC 電源、macOS 27.0.1 である
- 計測は 2 組行った。2 組目を採用する
  - 1 組目: 開始前の確認では 1 分 load average が 1.05〜1.48 で、他の利用者の重いプロセス（cargo・node・chromium 等）は無く、待たずに始めた。ビルドの直後に待ちを挟まず計測へ入ったため、Spotlight の索引処理（`mds_stores`）と重なった。CSR のラウンド 1 の直前に CPU 385%、docs-site のラウンド 4・5 の直前に 22〜24% が出ていた。開始時には `mediaanalysisd`（CPU 122%）も動いていた。各ラン直前の load average は 2.18〜2.54 で閾値 3 は超えていない。コードに差の無い SSR（rows1k 描画のみ +5.3%）と docs-site（+2.9%、5 ランの範囲が §19 と重ならない）が遅く出たため、確認のために 2 組目を取った
  - 2 組目: 1 組目と同じ成果物（wasm の sha256 を開始前に照合）で、再ビルドせずに `measure.zsh` を回し直した。開始前に、1 分 load average が 3 未満で CPU 20% 以上のプロセスが無い状態が 30 秒おきに 3 回続くまで待った（§19 と同じ条件）。待ち始めは他の利用者の rustc のビルドと索引処理が動いており（load average は最大 27.3）、待ち時間は約 8 分だった
  - 2 組目では SSR と docs-site が §19 と同じ水準に戻った（rows1k 描画のみ 0.1053 → 0.1015 ms、docs-site 406.3 → 397.8 ms）。CSR は 1 組目と差が 0.1 ms 以内で、順位は同じだった。1 組目は索引処理との重なりで不採用とし、生データはリポジトリに入れていない
- 採用した 2 組目で、各ラン直前の 1 分 load average は 1.64〜2.42（中央値 2.10、54 回）だった。各ラン直後は 1.64〜3.26 だった。CSR の各ラウンド直前は 1.64・1.94・2.17・2.30・2.40、docs-site の各ラウンド直前は 1.94・2.10・2.42・2.40・1.94 だった
- 2 組目の静かさの待ち直しは 4 回（各 180 秒）だった。ラウンド 1 の dioxus の前（load 3.07）が 1 回、docs-site のラウンド 5 の前が 3 回である。docs-site のラウンド 5 の待ちの間は、他の利用者のビルドが動いていた（load 16〜17）。ビルドが終わり load が 1.94 に下がってから計測した
- 出力の検査（`escape_ok`・`row_count_ok`・`rows_ok`・`writer_identical_ok`・`deterministic`・`stage_sum_matches`）は、すべて true だった。false は 0 件である。counters と payload の値は 1 組目と 2 組目で一致した
- 再現性を確かめた。`0e4eaba6` を作り直した wasm の sha256 は 12e の成果物（`f40e1e50…`）と一致した。計測に使った後の wasm の sha256 は `09d278e8…` で、`9ee93f5f` で作り直した wasm と一致した。照合結果は `payload-bisect-sha.log` に残した
- 生データは [`docs/reports/assets/perf-rebaseline-2026-12f/`](assets/perf-rebaseline-2026-12f/) に置いた。12e と同名の 20 ファイル（`ssr-run1〜5.jsonl`、`csr-run1〜5.jsonl`、`docs-site-run1〜5.jsonl`、`payload.jsonl`、`counters.jsonl`、`counters-stages.jsonl`、`payload-bisect.log`、`payload-bisect-sha.log`）である。`csr-*`・`counters*` は、従来どおり `notes` から Chrome 実行ファイルの絶対パスを除いた
- `payload-bisect.log` は 12e と形式が違う。Brotli を測るため、commit ごとの値は旧 commit の `measure.mjs` ではなく、main の `bench/payload/lib/sizes.mjs` と同じ条件（gzip level 9、Brotli quality 11・lgwin 22）で測る計測用スクリプトで取った。後の commit の値は `payload.jsonl`（main の `measure.mjs`）と全ファイルで一致した。`0e4eaba6` と後の commit では、fandhe に加えて leptos と fandhe-thin も測った

### 27.2 スコアボード

§19.2 と同じ指標に、payload の Brotli を加えた表である。差は前から後への変化率である。

| # | 指標 | 前（`0e4eaba6`） | 後（`99870b6e`） | 差 | 注 |
|---|------|------------------|------------------|----|----|
| 1 | SSR 描画のみ（rows1k） | 0.1000 ms | 0.1015 ms | +1.5% | SSR のコードは前後で同じ。揺れの範囲（§27.6） |
| 2 | SSR 木構築込み（rows1k） | 0.1753 ms | 0.1749 ms | −0.2% | 同上 |
| 3 | SSG（docs-site 622 ページ、total） | 394.9 ms | 397.8 ms | +0.7% | コードは前後で同じ。揺れの範囲（§27.6） |
| 4 | ナビゲーション遅延 | 未計測 | 未計測 | — | 本ハーネスの範囲外（PROTOCOL §6） |
| 5 | CSR create（total） | 7.0 ms | 6.9 ms | −1.4% | 0.1 ms は表示の最小刻み 1 段。誤差内（§27.3） |
| 6 | CSR create_op | 1.5 ms | 1.4 ms | −6.7% | 改善（§27.3） |
| 7 | CSR update（total） | 2.1 ms | 2.1 ms | ±0 | §27.3 |
| 8 | CSR update_op | 0.6 ms | 0.5 ms | −16.7% | 0.1 ms 刻み 1 段で、範囲は重なる（§27.3） |
| 9 | CSR clear（total） | 0.7 ms | 0.7 ms | ±0 | §27.3 |
| 10 | payload（gzip） | 46,244 B | 46,069 B | −175 B（−0.4%） | 内訳は §27.5 |
| 11 | payload（Brotli） | 37,984 B | 37,849 B | −135 B（−0.4%） | 内訳は §27.5 |

### 27.3 CSR

fandhe の CSR の値（ms）である。前は §19.3 の値（ラウンド 1〜4・6 の 5 回の中央値）で、後はラウンド 1〜5 の 5 回の中央値である。

| 系列 | 前 | 後 | 注 |
|------|----|----|----|
| create | 7.0 | 6.9 | 後の範囲は 6.7〜7.0。前の範囲は 6.9〜7.8（ラウンド 1〜4 は 6.9〜7.0）で重なる |
| create_op | 1.5 | 1.4 | 後は 5 回とも 1.4。前の範囲 1.5〜1.8 と重ならない |
| update | 2.1 | 2.1 | 後の範囲は 2.1〜2.2、前の範囲は 2.1〜2.4 |
| update_op | 0.6 | 0.5 | 後の範囲は 0.5〜0.6、前の範囲は 0.5〜0.6 で重なる |
| clear | 0.7 | 0.7 | ±0 |
| clear_op | 0.7 | 0.7 | ±0 |

- create_op は、他 FW の変化が ±0〜−0.1 ms（svelte 2.5 → 2.4、他は不変）で、fandhe の −0.1 ms は範囲が重ならない。表示の最小刻み 1 段の差なので、各ランの `mean_ms` の中央値でも比べた。fandhe は 1.520 → 1.396 ms（−0.124 ms）で、他 FW の変化は −0.036〜+0.020 ms だった。改善と判断する
- create は他 FW も ±0〜+0.2 ms 動いた（vanilla 5.9 → 6.0、preact 6.3 → 6.4、lit 7.4 → 7.6、vue・react・svelte は不変）。fandhe の −0.1 ms は刻み 1 段で範囲も重なるため、create の改善とは言い切れない。`mean_ms` の中央値では 7.052 → 6.968 ms（−0.084 ms）で、create_op の減少分（−0.124 ms）より小さい
- update は ±0 である。#4327 で DOM 読み出しは 800 回減った（§27.4）。update_op は 0.6 → 0.5 ms で、`mean_ms` の中央値では 0.604 → 0.564 ms（−0.040 ms）である。他 FW の update_op の `mean_ms` の変化は −0.012〜+0.008 ms だった。方向は読み出しの減少と合うが、表示の刻み 1 段・範囲の重なり・差 0.04 ms のため、改善の傾向にとどめる
- 時間は commit ごとに切り分けて測っていない。前後の 2 点の比較である
- 他 FW との順位（5 回の中央値、ms）は次のとおりである
  - create: vanilla 6.0、preact 6.4、vue 6.5、fandhe 6.9、react 7.1、lit 7.6、svelte 7.9。4 位のまま。react との差は 0.1 → 0.2 ms に広がった。vanilla との差は 1.1 → 0.9 ms、preact との差は 0.7 → 0.5 ms、vue との差は 0.5 → 0.4 ms である
  - update: lit 1.6、react 1.8、preact 1.8、fandhe 2.1、vue 2.2、svelte 2.3、vanilla 6.9。4 位のまま。lit との差 0.5 ms は不変である
  - clear: vanilla 0.5、preact 0.6、vue 0.7、fandhe 0.7、svelte 0.8、react 0.9、lit 816.3（参考、従来どおり異常値）。vue が 0.8 → 0.7 になったため、単独 3 位から 3 位タイになった。fandhe の値は変わらず、vanilla との差 0.2 ms も不変である
  - create_op: vanilla 0.6、preact 1.0、vue 1.0、fandhe 1.4、lit 1.5、react 1.6、svelte 2.4。lit との 4 位タイから単独 4 位になった
  - update_op: lit 0.1、react 0.3、preact 0.3、fandhe 0.5、vue 0.7、svelte 0.7、vanilla 1.2。4 位のまま。vue・svelte との差は 0.1 → 0.2 ms になった

### 27.4 counters（fandhe、前 → 後）

| 操作 | DOM 読み出し | DOM 書き込み | 割り当て（allocs） | bytes |
|------|--------------|--------------|--------------------|-------|
| create | 20 → 20 | 4,006 → 3,006 | 10,046 → 10,046 | 787,530 → 744,420 |
| update | 3,013 → 2,213 | 100 → 100 | 10,337 → 9,937 | 574,722 → 572,322 |
| clear | 14 → 14 | 1 → 1 | 24 → 24 | 25,122 → 25,122 |

- 他 6 FW の counters は 12e の生データ（§19 の値）と完全に一致した。計数対象に `Element.hasAttributes` が加わった（PROTOCOL §10）が、他 FW の値は変わらない
- create の書き込み −1,000 は、`Element.setAttribute` 1,001 → 1 である。#4325 で data-key の書き込みを `Attr.value` 代入へ移したためで、`Attr.value:set` は計数対象外である（§20）。実質の書き込み回数は同じで、この −1,000 は数えられない API への移動である
- create の bytes −43,110 は rows 段（116,000 → 72,890）だけの変化で、#4328 のベンチアプリ側の変更による（§26.3 の値と一致する）。apply 段（allocs 1,036、bytes 253,486、読み出し 19）は変わらない
- update の読み出し −800 の内訳は、`Node.nodeType:get` 900 → 400、`Node.childNodes:get` 400 → 300、`Element.attributes:get` 301 → 101、`NamedNodeMap.length:get` 301 → 101、`Element.hasAttributes` 0 → 200（新設）である。§19.8 で後続の候補とした `nodeType` の再読み取り（+500 回）は、#4327 で 500 回減って §19 の前（`dd979a4b`）の 400 回へ戻った
- update の割り当ては apply 段だけが変わった（allocs 2,328 → 1,928、bytes 156,278 → 153,878、読み出し 3,012 → 2,212）

### 27.5 payload（commit ごと）

gzip / Brotli の bytes である。合計は bootstrap（gzip 204 / Brotli 150）を含む。

| commit | glue JS | wasm | 合計 gzip | 合計 Brotli | 直前との差（gzip / Brotli） |
|--------|---------|------|-----------|-------------|-----------------------------|
| `0e4eaba6`（前） | 2,902 / 2,552 | 43,138 / 35,282 | 46,244 | 37,984 | — |
| `7ad47a4e`（#4325） | 2,942 / 2,585 | 43,195 / 35,278 | 46,341 | 38,013 | +97 / +29 |
| `e9b27268`（#4327） | 2,966 / 2,615 | 43,117 / 35,252 | 46,287 | 38,017 | −54 / +4 |
| `1cd9df3c`（#4334。直前との間の他の commit は計測・テンプレートのみ） | 2,966 / 2,615 | 43,115 / 35,239 | 46,285 | 38,004 | −2 / −13 |
| `9ee93f5f`（#4328。直前との間の他の commit は計測・テスト・preload のみ） | 2,966 / 2,615 | 42,899 / 35,084 | 46,069 | 37,849 | −216 / −155 |
| `99870b6e`（後） | 同上 | 同上 | 46,069 | 37,849 | 0 / 0（wasm の sha256 が `9ee93f5f` と一致） |

- 正味は gzip −175 B（−0.4%）、Brotli −135 B（−0.4%）である。raw 合計は 108,690 → 108,290 B である
- 減少のほぼ全ては #4328 のベンチアプリ側の変更（gzip −216 B）で、製品のアプリが整数の文字列化に fmt を使う場合には効かない。製品側（#4325・#4327）の正味は gzip +43 B、Brotli +33 B の増加である
- #4334 の section 除去は fandhe では gzip −2 B で、ほぼ効果がない。wasm-opt が既定で name section を落としているためと推定するが、確かめていない
- fandhe-thin は 16,895 → 16,829 B（gzip、−66 B）、Brotli 14,279 → 14,268 B（−11 B）である。commit ごとには切り分けていない
- leptos は 41,611 → 41,609 B（gzip、−2 B）、Brotli 34,787 → 34,788 B（+1 B）である。#4334 で leptos の build.sh のフラグも変わったが、gzip・Brotli ともほぼ変わらない（raw は 106,931 → 107,043 B）
- JS 勢 6 種の値は §19 と同じである（lockfile とビルドは前後で同じ）
- 順位（gzip）は vanilla 570、preact 5,022、lit 7,423、fandhe-thin 16,829、svelte 21,966、vue 25,566、leptos 41,609、fandhe 46,069、react 60,773 で、§19 と同じである。Brotli の順位も vanilla 485、preact 4,573、lit 6,706、fandhe-thin 14,268、svelte 19,752、vue 23,209、leptos 34,788、fandhe 37,849、react 52,279 で、gzip と食い違わない
- leptos との差は gzip 4,633 → 4,460 B、Brotli 3,197 → 3,061 B である。Rust/WASM 勢で最小ではない

### 27.6 SSR と docs-site

fandhe の SSR と docs-site（5 ラン中央値、前 → 後）は次のとおりである。Phase 7 の変更は SSR（core・server・app・`bench/ssr`・`bench/ssr-rust`・xtask）と docs-site（`crates/docs-site`・`site/`）のコードに触れていない。docs-site の入力の原稿は `docs/guides/deployment.md` が 8 行増えただけで、ページ数は 622 のままである。

| 系列 | 前 | 後 | 差 |
|------|----|----|----|
| SSR rows1k 描画のみ | 0.1000 ms | 0.1015 ms | +1.5% |
| SSR rows1k 木構築込み | 0.1753 ms | 0.1749 ms | −0.2% |
| SSR rows10k 描画のみ | 0.9541 ms | 0.9594 ms | +0.6% |
| SSR rows10k 木構築込み | 1.7383 ms | 1.7236 ms | −0.8% |
| SSR writer_rows1k | 0.1444 ms | 0.1420 ms | −1.7% |
| SSR writer_fmt_rows1k | 0.1010 ms | 0.1009 ms | −0.1% |
| docs-site total | 394.9 ms | 397.8 ms | +0.7% |
| docs-site page_tree | 166.5 ms | 165.7 ms | −0.5% |
| docs-site generate_pages | 55.2 ms | 56.2 ms | +1.8% |
| docs-site search_index | 49.3 ms | 49.2 ms | −0.2% |
| docs-site linkcheck | 49.0 ms | 48.5 ms | −1.0% |

- 比較対象の SSR rows1k の変化は −8.0%（sailfish）〜+3.9%（vanilla）だった（askama −3.9%、dioxus +0.5%、leptos +0.7%、maud +1.3%、solid +1.4%、hypertext +1.8%、react +2.0%、lit +2.1%、svelte +2.3%、preact +2.4%、vue +2.7%）。fandhe の差はこの幅に収まり、揺れの範囲と判断する
- SSR rows1k の描画のみの順位は sailfish 0.0936、hypertext 0.0963、fandhe 0.1015、maud 0.1025 で、§19 の 2 位（hypertext 0.0946 の次）から 3 位になった。sailfish が 0.1017 → 0.0936 ms（−8.0%）と速く出たためで、fandhe の値は揺れの範囲である。上位 4 種の差は約 0.009 ms である。木構築込みの 0.1749 ms は、Rust テンプレート勢 4 種（sailfish・hypertext・maud・askama）と leptos 0.1509 ms より遅く、svelte 0.1838 ms より速い。この並びは §19 と同じである
- docs-site total は 5 ランの範囲が前 390.3〜540.7 ms（ラウンド 5 を除くと 390.3〜403.8 ms）、後 393.9〜401.9 ms で重なる
- Rust 系列の外れ値は、ラウンド 1 で 2〜2.5 倍遅く出た（leptos 0.338、askama 0.304、maud 0.251、hypertext 0.238、sailfish 0.218 ms）。§12.8・§19.6 と同じ傾向で、中央値への影響はない

### 27.7 まとめ

本計測の時点で、#4181 の受入基準「CSR 全操作で 1 位か最速勢と同率、payload は Rust/WASM 勢で最小」は満たしていない。事実は次のとおりである。

- create 6.9 ms は vanilla 6.0・preact 6.4・vue 6.5 に届かない。差は縮んだ（vanilla との差 1.1 → 0.9 ms）が、fandhe 自身の −0.1 ms は誤差内である。op 段は create_op 1.5 → 1.4 ms（vanilla 0.6、preact・vue 1.0）で、ここは改善した
- update 2.1 ms は lit 1.6 に届かない。#4327 で DOM 読み出しは 3,013 → 2,213 回に減ったが、update の total は変わらず、update_op の −0.04 ms（`mean_ms`）は傾向にとどまる
- clear 0.7 ms は vanilla 0.5 に届かない（差 0.2 ms）
- payload 46,069 B（gzip）は leptos 41,609 B より 4,460 B 大きい（Brotli では 37,849 B 対 34,788 B で 3,061 B）。Rust/WASM 勢で最小ではない。減少分の −175 B はほぼベンチアプリ側の変更（#4328）で、製品側の正味は +43 B である
- 改善は create_op（−6.7%）である。create・update・update_op・clear は fandhe の値として誤差内で、create は他 FW 比では差が縮んだ。SSR と docs-site はコードの変化がなく、揺れの範囲である

### 27.8 詰めきれない要因

- create_op の −0.1 ms が #4325（`Attr.value` 代入）と #4328（ベンチアプリの行 id の文字列化）のどちらによるかは、commit ごとに時間を測っていないため切り分けていない。#4328 は製品コードを変えていないため、製品のアプリでは同じ改善にならない可能性がある
- update は読み出しを 800 回減らしても total が動かなかった。§19.8 の読みどおり、残りの差は行単位の dirty 追跡（signal 相当、非採用）、REQ-1 の既定エスケープ、外部変更からの自己修復の読み出しによる
- Phase 7 で評価した候補のうち、文字列 intern（§22）・wasm-bindgen 0.2.130（§24）・自前ローダー（§23）は採用していない。talc（`docs/ci/wasm-allocator-adoption-evaluation.md` の再評価節、合計 gzip −5.6% の計測値）と create の 1 回呼び出し化（§21、create_op −31%・payload +655 B の計測値）は、採否がユーザー判断待ちである。いずれも別機・高負荷下の値で、Mac mini では測っていない。本計測の値は、これらを含まない
- preload（#4322）の効果は `run_load.mjs` の初期化時間で現れる指標で、本節の計測項目（§19 と同じ）には含めていない。Mac mini での `run_load.mjs` の計測は未実施である

