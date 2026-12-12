# 性能の再ベースライン（2026-12）

## 1. 概要

- 本レポートは issue #4193 の成果物である。Phase 1 で整えた計測ツールで 5 ランの再計測を行い、ADR-1（`docs/design/perf-scoreboard.md`）のスコアボードの各指標の現在値を記録する。T1-1（ノード木を作らない SSR）を前倒しするかの判断材料も併せて示す。判断そのものは行わない
- 計測は 2026-12-12、計測コミット `8708ec3c26fa7ac4f4c36e1163d708109128d4c5`、Mac mini（Apple M4）で行った。js-framework-benchmark（JFB）はユーザー判断で今回は省いた
- SSR 木構築込み（ADR-1 の主指標）は、fandhe 0.1804 ms（rows1k）に対し leptos 0.1525 ms、svelte 0.1793 ms、solid 0.2248 ms である。fandhe は 1 位ではなく、leptos が約 15% 短い。JS 勢に対する 2 倍の目標は届いていない
- 以前の「SSR は solid の約 3.6 倍速い」は、fandhe だけ木構築を計測外にした非対称な比較だった。木構築を含めた同条件では solid 比 1.25 倍である
- CSR は create が 7 種中で最も遅く（8.0 ms）、update は 3.1 ms で react・preact（1.8 ms）、lit（1.6 ms）の約 1.7〜1.9 倍かかる。update では DOM 呼び出し 4608 回のうち 4508 回が読み出しである
- docs-site のビルドは 6744 ms のうち `page_tree` が 6420 ms（95.2%）で、ページ生成（`generate_pages`）は 145 ms（2.1%）にとどまる

### 1.1 スコアボードの現在値

| # | 指標 | 現在値（fandhe） | ADR-1 の目標に対する位置 |
|---|------|------------------|--------------------------|
| 1 | SSR 描画のみ（rows1k） | 0.1076 ms | JS 勢では最速（solid 比 2.09 倍）。木を持たない Rust テンプレート勢の sailfish 0.0954 ms・hypertext 0.0955 ms に届かない。maud 0.1043 ms は仮置きの「同率」基準（§3.5）の範囲内 |
| 2 | SSR 木構築込み（rows1k） | 0.1804 ms | leptos 0.1525 ms に負ける。JS 勢では svelte 0.1793 ms と仮置き基準で同率、solid 比 1.25 倍。「JS 勢全員に 2 倍以上」は未達 |
| 3 | SSG 時間 | docs-site ビルド 6744 ms（622 ページ） | 自己比の基準値。内訳は `page_tree` が支配的 |
| 4 | ナビゲーション遅延 | 未計測 | 本ハーネスの範囲外（PROTOCOL §6） |
| 5 | CSR create（total） | 8.0 ms | 自前ハーネス 7 種で最も遅い |
| 6 | CSR update（total） | 3.1 ms | vanilla（7.0 ms）を除き最も遅い |
| 7 | CSR clear（total） | 0.9 ms | react と同値。vanilla 0.5 ms が最速（lit は異常値で参考扱い） |
| 8 | payload | 44,524 B（gzip、wasm 41,519 B を含む） | JS の preact 5,022 B の約 8.9 倍。Rust/WASM 勢のうち leptos の同一 CSR アプリとは §3.7.1 で比べた（leptos より大きい）。それ以外の Rust/WASM 勢は未計測（JFB を省いたため） |

## 2. 計測環境と手順

### 2.1 環境

| 項目 | 値 |
|------|-----|
| 計測日 | 2026-12-12 |
| 機種 | Mac mini（`Mac16,10`、Apple M4、10 コア、メモリ 16 GiB） |
| OS | macOS 27.0.1（26A434）、Darwin 27.0.0 |
| 電源 | AC 電源、低電力モード無効 |
| コミット | `8708ec3c26fa7ac4f4c36e1163d708109128d4c5` |
| rustc / cargo | 1.100.0 / 1.100.0 |
| Node.js / npm | v24.21.0 / 11.11.1 |
| ブラウザ | Google Chrome 155.0.8059.80（`BENCH_CHROMIUM` で指定） |
| wasm-bindgen-cli | 0.2.127 |
| wasm-opt | version 116（PATH 先頭のものを使用。別に version 133 が入っているが未使用） |
| ビルドプロファイル | release |
| 計測した fandhe の配布 wasm | sha256 `2f79b5ba97251c47035a0c150b5aa0796ce41d0202ee23b11c049303f8885cf4` |

### 2.2 手順と集計規則

- 手順の正は `bench/PROTOCOL.md` §7。SSR・CSR・docs-site を 5 ラン、全フレームワークをラン単位で交互に計測した（ラン 1 で全種、ラン 2 で全種、…）。Rust 勢はラン番号ごとにメンバー順を回転した
- ラン内の反復回数・ウォームアップは PROTOCOL §2 の定義のまま変えていない
- 集計規則（SSR・CSR）は次のとおり。いずれも各ランの要約統計から集計する
  - 中央値: 5 ラン分の `p50_ms` の下側中央値（ソート済み配列の `floor(0.5*(N-1))` 番目）
  - p95: 5 ラン分の `p95_ms` の中央値
  - 範囲: 5 ラン分の `p50_ms` の最小〜最大
- docs-site は 1 ランに 1 回のビルドで、値は 5 ランの値そのものの中央値と 4 番目の値（`floor(0.95*(N-1))` 番目）。ビルド前にウォームアップを 1 回行い、記録しない
- payload は成果物のバイト数で決定的なため、ビルド 1 回の値である（PROTOCOL §7）
- 境界カウンタ（§3.6）は `alloc-counter` feature 付きの別ビルドで測り、時間は出力しない。5 回の反復で全値が一致した（`deterministic: true`）
- 全フレームワークで出力の検証（`rows_ok`・`escape_ok`）は通っている

### 2.3 静かさの基準

- 各ランの直前の 1 分間 load average を `quiet.log` に記録し、閾値は 3 とした。閾値を超えたら待機してやり直す規則である
- 記録した値はラン 1 が 1.46〜1.67、ラン 2 が 1.64〜1.79、ラン 3 が 1.82〜2.39、ラン 4 が 2.25〜2.53、ラン 5 が 2.53〜2.93 で、全ランが閾値 3 を下回った。数えたランでのやり直しは 0 回である。ウォームアップの前に 1 回だけ待機した（load 4.53、180 秒）
- load はラン 1 から 5 へ向けて上がっている。計測自身の負荷が 1 分平均に入っている可能性があるが、切り分けていない
- 計測担当の報告では、計測と無関係な常駐プロセス（仮想マシン）があった。P コア・E コアへの配置は制御していない。この影響は §4.5 の外れ値のランと関係する可能性があるが、検証していない

### 2.4 PROTOCOL との差

| 項目 | PROTOCOL の記述 | 今回の実施 |
|------|----------------|-----------|
| ブラウザ | chromium | macOS の Google Chrome 155 を `BENCH_CHROMIUM` で指定 |
| `bench/csr/fandhe/build.sh` の `mktemp --suffix` | GNU の `mktemp` を前提 | macOS の `mktemp` では動かないため、PATH 上のラッパーで代替 |
| §7 の手順例 | bash の連想配列を使う | macOS 標準の bash 3.2 では連想配列が使えないため、zsh のドライバーで代替。ラン数・交互計測・メンバー順の回転・集計規則は同じ |
| JFB（§9） | 再ベースラインの対象 | ユーザー判断で省いた |

計測ドライバー（zsh）はリポジトリに入れていない（§7）。

## 3. 結果

表中の `ms` は 1 回の描画または操作の所要時間である。単位の記載がない比率は無次元である。

### 3.1 SSR（rows1k）

比率は fandhe の木構築込み（`with_tree_rows1k`）の p50 を 1 としたときの各行の p50 である。1 未満は fandhe より短い。`html bytes` の差はエスケープ対象文字とマークアップの差による（§4.1、PROTOCOL §8.2・§8.3）。

| framework（版） | 範囲 | p50 中央値 (ms) | p95 中央値 (ms) | p50 の範囲 (ms) | 比率 | html bytes |
|----------------|------|-----------------|-----------------|-----------------|------|-----------|
| fandhe 描画のみ | 木を構築済み | 0.1076 | 0.1173 | 0.1031〜0.1460 | 0.60 | 118,931 |
| **fandhe 木構築込み** | 木構築 + 描画 | **0.1804** | 0.1970 | 0.1731〜0.2444 | **1.00** | 118,931 |
| vanilla（v24.21.0） | 木構築込み | 0.5712 | 0.7392 | 0.5543〜0.5772 | 3.17 | 116,931 |
| react 19.2.8 | 木構築込み | 0.4369 | 0.8860 | 0.4309〜0.4455 | 2.42 | 118,944 |
| preact 10.29.8 | 木構築込み | 0.3423 | 0.3777 | 0.3383〜0.3600 | 1.90 | 102,931 |
| vue 3.5.43 | 木構築込み | 0.4432 | 0.5036 | 0.4335〜0.4645 | 2.46 | 116,931 |
| solid 1.9.16 | 木構築込み | 0.2248 | 0.2419 | 0.2217〜0.2275 | 1.25 | 95,938 |
| svelte 5.56.10 | 木構築込み | 0.1793 | 0.3335 | 0.1773〜0.1822 | 0.99 | 92,965 |
| lit 3.3.3 | 木構築込み | 0.7146 | 0.9403 | 0.6959〜0.7207 | 3.96 | 223,037 |
| dioxus 0.7.10 | 木構築込み | 0.3396 | 0.3543 | 0.3361〜0.4655 | 1.88 | 118,918 |
| leptos 0.8.23 | 木構築込み（解放込みの上界） | 0.1525 | 0.1646 | 0.1498〜0.3382 | 0.85 | 98,934 |
| sailfish 0.11.9 | 木なし（行データ生成 + 描画） | 0.0954 | 0.1000 | 0.0911〜0.1975 | 0.53 | 118,931 |
| maud 0.27.0 | 木なし | 0.1043 | 0.1100 | 0.1028〜0.2738 | 0.58 | 108,931 |
| askama 0.16.1 | 木なし | 0.1444 | 0.1539 | 0.1309〜0.2757 | 0.80 | 118,931 |
| hypertext 0.12.1 | 木なし | 0.0955 | 0.1011 | 0.0906〜0.2134 | 0.53 | 98,931 |

fandhe 描画のみを 1 とした比率（描画のみ系列の基準）は、sailfish 0.89、hypertext 0.89、maud 0.97、askama 1.34、leptos 1.42、solid 2.09、svelte 1.67、dioxus 3.16 である。

### 3.2 SSR（rows10k）

比率の基準は §3.1 と同じ（fandhe 木構築込み `with_tree_rows10k` の p50 を 1）。

| framework | p50 中央値 (ms) | p95 中央値 (ms) | p50 の範囲 (ms) | 比率 |
|-----------|-----------------|-----------------|-----------------|------|
| fandhe 描画のみ | 0.9923 | 1.030 | 0.9471〜1.043 | 0.57 |
| **fandhe 木構築込み** | **1.733** | 1.827 | 1.672〜1.802 | **1.00** |
| vanilla | 7.046 | 8.180 | 6.866〜7.240 | 4.07 |
| react | 5.115 | 9.023 | 4.934〜5.336 | 2.95 |
| preact | 3.402 | 6.823 | 3.333〜3.576 | 1.96 |
| vue | 4.450 | 8.551 | 4.391〜4.769 | 2.57 |
| solid | 2.560 | 5.194 | 2.525〜2.642 | 1.48 |
| svelte | 1.857 | 2.275 | 1.787〜1.911 | 1.07 |
| lit | 9.179 | 10.11 | 8.895〜9.276 | 5.30 |
| dioxus | 3.387 | 3.405 | 3.259〜3.413 | 1.95 |
| leptos（解放込みの上界） | 1.447 | 1.466 | 1.434〜1.837 | 0.83 |
| sailfish（木なし） | 0.9040 | 0.9633 | 0.8784〜1.856 | 0.52 |
| maud（木なし） | 0.9522 | 1.002 | 0.9320〜1.602 | 0.55 |
| askama（木なし） | 1.301 | 1.318 | 1.274〜1.940 | 0.75 |
| hypertext（木なし） | 0.8557 | 0.8862 | 0.8314〜1.483 | 0.49 |

### 3.3 fandhe の木構築込みと Rust 勢の比

fandhe 木構築込みの p50 を各 Rust 勢の p50 で割った値である（1 より大きいと fandhe が遅い）。ADR-1 §3.3 #2 の撤退条件（Rust 勢に 2 倍以上負けていれば T1 を繰り上げる判断を行う）の材料として、上の表から算出した。

| 相手 | rows1k | rows10k | 備考 |
|------|--------|---------|------|
| leptos | 1.18 | 1.20 | 木を持つ。解放込みの上界（§4.2） |
| dioxus | 0.53 | 0.51 | 仮想木を持つ。fandhe が速い |
| askama | 1.25 | 1.33 | 木なし |
| maud | 1.73 | 1.82 | 木なし |
| sailfish | 1.89 | 1.92 | 木なし |
| hypertext | 1.89 | 2.03 | 木なし |

2 倍を超えるのは rows10k の hypertext だけで、rows1k は全員 2 倍未満である。木を持たない 4 種との比較は fandhe に不利な側へ偏る（§4.1）。

### 3.4 CSR（total）

比率は fandhe を 1 としたときの各行の p50 である（1 未満は fandhe より短い）。単位は ms。Solid の CSR は PROTOCOL §1 により対象外である。

| framework | create p50 | create p95 | create 範囲 | create 比 | update p50 | update p95 | update 範囲 | update 比 | clear p50 | clear p95 | clear 範囲 | clear 比 |
|-----------|-----------|-----------|------------|-----------|-----------|-----------|------------|-----------|-----------|-----------|------------|-----------|
| vanilla | 6.0 | 7.3 | 5.9〜6.0 | 0.75 | 7.0 | 8.1 | 6.7〜7.3 | 2.26 | 0.5 | 0.6 | 0.5〜0.5 | 0.56 |
| react 19.2.8 | 7.0 | 7.6 | 6.9〜7.1 | 0.88 | 1.8 | 2.2 | 1.8〜1.9 | 0.58 | 0.9 | 1.0 | 0.9〜0.9 | 1.00 |
| preact 10.29.8 | 6.4 | 7.2 | 6.3〜7.2 | 0.80 | 1.8 | 2.2 | 1.8〜2.2 | 0.58 | 0.6 | 0.7 | 0.6〜0.7 | 0.67 |
| vue 3.5.43 | 6.5 | 7.3 | 6.4〜7.4 | 0.81 | 2.2 | 2.6 | 2.2〜2.5 | 0.71 | 0.7 | 0.9 | 0.7〜0.7 | 0.78 |
| svelte 5.56.10 | 7.9 | 8.7 | 7.7〜8.1 | 0.99 | 2.3 | 2.6 | 2.2〜2.3 | 0.74 | 0.8 | 0.9 | 0.8〜0.8 | 0.89 |
| lit 3.3.3 | 7.5 | 8.2 | 7.3〜7.6 | 0.94 | 1.6 | 2.0 | 1.6〜1.7 | 0.52 | 808.8 | 1024.3 | 803.4〜817.3 | 898.67 |
| **fandhe 0.6.7** | **8.0** | 8.9 | 8.0〜8.1 | 1.00 | **3.1** | 3.7 | 3.1〜3.4 | 1.00 | **0.9** | 1.0 | 0.9〜0.9 | 1.00 |

vanilla の update は、全行を作り直すため 7.0 ms と長い。lit の clear は異常値で参考扱いである（§4.3）。

### 3.5 CSR（op）

op は `__bench[op]()` の完了（DOM 反映まで）までで、layout flush を含まない。比率は fandhe を 1 とする。単位は ms。

| framework | create_op p50 | create_op 比 | update_op p50 | update_op 比 | clear_op p50 | clear_op 比 |
|-----------|--------------|--------------|--------------|--------------|--------------|--------------|
| vanilla | 0.6 | 0.26 | 1.2 | 0.75 | 0.5 | 0.56 |
| react | 1.6 | 0.70 | 0.3 | 0.19 | 0.9 | 1.00 |
| preact | 1.0 | 0.43 | 0.3 | 0.19 | 0.6 | 0.67 |
| vue | 1.1 | 0.48 | 0.7 | 0.44 | 0.7 | 0.78 |
| svelte | 2.4 | 1.04 | 0.7 | 0.44 | 0.8 | 0.89 |
| lit | 1.5 | 0.65 | 0.1 | 0.06 | 808.5 | 898.33 |
| **fandhe** | **2.3** | 1.00 | **1.6** | 1.00 | **0.9** | 1.00 |

p95 と範囲は添付の生データ（`assets/perf-baseline-2026-12/csr-run*.jsonl`）から求められる。fandhe の update_op は p95 1.9 ms、範囲 1.5〜1.7 ms である。

### 3.6 境界呼び出し数と割り当て数

`bench/csr/run_counters.mjs`（PROTOCOL §10）の出力である。値は 100 行更新・1,000 行 create・clear の 1 操作あたりの回数で、5 回すべて同値だった。時間は出さない。

| framework | create 合計 | create read / write / create | update 合計 | update read / write / create | clear 合計 |
|-----------|------------|------------------------------|------------|------------------------------|-----------|
| vanilla | 8,003 | 0 / 5,002 / 3,001 | 8,003 | 0 / 5,002 / 3,001 | 3 |
| react | 14,002 | 6,002 / 5,000 / 3,000 | 402 | 302 / 100 / 0 | 2,002 |
| preact | 15,000 | 5,000 / 5,000 / 5,000 | 5,101 | 5,000 / 101 / 0 | 3,000 |
| vue | 8,002 | 2 / 5,000 / 3,000 | 102 | 2 / 100 / 0 | 2,002 |
| svelte | 12,000 | 7,000 / 4,000 / 1,000 | 100 | 0 / 100 / 0 | 1,000 |
| lit | 20,000 | 10,000 / 5,000 / 5,000 | 200 | 100 / 100 / 0 | 4,000 |
| **fandhe** | **10,011** | 5,003 / 4,003 / 1,005 | **4,608** | **4,508 / 100 / 0** | **8** |

fandhe の update の読み出し 4,508 回の内訳は次のとおり。

| 呼び出し | 回数 |
|---------|------|
| `Element.getAttribute` | 1,001 |
| `Element.nextElementSibling:get` | 1,000 |
| `Node.childNodes:get` | 400 |
| `Node.nodeType:get` | 400 |
| `NodeList.length:get` | 400 |
| `Element.attributes:get` | 301 |
| `Element.tagName:get` | 301 |
| `NamedNodeMap.length:get` | 301 |
| `CharacterData.data:get` | 200 |
| `Attr.name:get` | 101 |
| `NamedNodeMap.item` | 101 |
| `Document.getElementById`、`Element.firstElementChild:get` | 各 1 |

write は `CharacterData.data:set` の 100 回である。

fandhe の割り当て数（wasm 側の global allocator の計数。JS の GC 割り当ては対象外）は次のとおり。

| 操作 | allocs | deallocs | reallocs | bytes |
|------|--------|----------|----------|-------|
| create | 33,053 | 24,051 | 51 | 1,565,284（約 1.57 MB） |
| update | 48,349 | 48,349 | 147 | 1,972,686（約 1.97 MB） |
| clear | 17,031 | 26,033 | 10 | 589,470（約 0.59 MB） |

### 3.7 payload

`csr/dist/<framework>/` の JS（fandhe は wasm を含む）の gzip である。決定的な値で、wasm-opt 116 でビルドした。

| framework | raw (B) | gzip (B) | 備考 |
|-----------|---------|----------|------|
| vanilla | 1,174 | 570 | |
| preact | 11,910 | 5,022 | |
| lit | 19,059 | 7,423 | |
| svelte | 59,239 | 21,966 | |
| vue | 63,521 | 25,566 | |
| **fandhe** | 107,071 | **44,524** | wasm 98,705 raw / 41,519 gzip、`fandhe_bench.js` 7,945 / 2,801、`bootstrap.js` 421 / 204 |
| react | 195,009 | 60,773 | |

#### 3.7.1 leptos との同一手順比較（#4230）

`bench/csr/leptos/` の leptos CSR アプリ（同じ create・update・clear の行 UI。`run_csr.mjs --framework leptos` で `rows_ok`・`escape_ok` とも true）を、fandhe と同じ手順（`measure.mjs`、zlib level 9）で測った。ビルド条件は両者で同一である（`opt-level="s"`・`lto`・`codegen-units=1`・`panic="abort"`・`strip="debuginfo"`、wasm-opt 116 `-Os`、glue と bootstrap は esbuild minify）。leptos は推奨の `opt-level="z"` ではない。ハイドレーションなしの `csr` feature のみである。

| framework | raw (B) | gzip (B) | 内訳（raw / gzip） |
|-----------|---------|----------|--------------------|
| leptos 0.8.23 | 105,963 | **41,111** | wasm 94,297 / 37,064、`leptos_bench.js` 11,225 / 3,834、`bootstrap.js` 441 / 213 |
| fandhe 0.6.7 | 106,503 | **44,379** | wasm 98,137 / 41,374、`fandhe_bench.js` 7,945 / 2,801、`bootstrap.js` 421 / 204 |

- fandhe は上の表の 44,524 B を再現しなかった。同じランの値（44,379 B）を並べている。差は wasm だけ（41,519 → 41,374 B、JS は一致）で、ツールチェーンの違いによる。今回の環境は rustc 1.100.1、wasm-bindgen CLI 0.2.127、wasm-opt 116、macOS、コミット `01f9a40d`（計測コミット `8708ec3c` とは異なる）。Mac mini での再確認は要対応とする
- leptos の gzip は fandhe より 3,268 B（約 7%）小さい。wasm では leptos が小さく、glue JS では fandhe が小さい。この結果は fandhe に不利な方向である
- 生データは `assets/perf-baseline-2026-12/payload-leptos-4230.jsonl`。CSR の実行時間は報告しない

#### 3.7.2 wasm-thin 構成（#4231）

`fandhe-frontend-wasm-thin` 0.2.9 を使う最小アプリ（`bench/csr/fandhe-thin/`）を、上の fandhe（wasm-client 版）と同じワークロードでビルドし、payload だけを測った。ADR-1 指標 8 の「thin 級なら 2 倍の削減は可能【推測】」を確かめる基準値である。実行時間は報告しない。生データは `assets/perf-baseline-2026-12/payload-wasm-thin-4231.jsonl`。

**構成**

- 依存は `fandhe-frontend-core`・`fandhe-frontend-interactive`・`fandhe-frontend-wasm-thin`（いずれも path）と `wasm-bindgen` 0.2.127。web-sys には依存しない
- WASM 側は `ThinRuntime<Rows>` が既定エスケープ済み HTML 文字列を返し、`bootstrap.js` が `table.innerHTML` へそのまま代入する。操作のたびに tbody 全体を置き換え、keyed 差分は持たない
- プロファイルは `opt-level="s"`・`lto`・`codegen-units=1`・`panic="abort"`・`strip="debuginfo"`。wasm-opt 116 `-Os`、glue と `bootstrap.js` は esbuild minify（fandhe と同じ）
- 同じアプリであることの確認として、`run_csr.mjs --framework fandhe-thin` の検証で `rows_ok` と `escape_ok` がともに true になった（1,000 行の作成、100 行の更新、全削除、`<script>` が文字のまま残ること）

**結果**（同じランで測った fandhe との比較。gzip は zlib level 9）

| 構成 | raw (B) | gzip (B) | gzip 比（÷ fandhe） | 内訳（raw / gzip） |
|------|---------|----------|---------------------|---------------------|
| fandhe（wasm-client） | 106,639 | 44,427 | 1.00 | wasm 98,273 / 41,422、`fandhe_bench.js` 7,945 / 2,801、`bootstrap.js` 421 / 204 |
| **fandhe-thin（wasm-thin、製品版クレートのまま）** | 62,723 | **28,575** | **0.64** | wasm 57,454 / 26,525、`fandhe_thin_bench.js` 4,714 / 1,797、`bootstrap.js` 555 / 253 |
| 参考: `ThinRuntime` 相当をアプリ内に置いた派生（`demo` 無し） | 36,169 | 17,060 | 0.38 | wasm 32,698 / 15,659、glue 2,916 / 1,148、`bootstrap.js` 555 / 253 |

**環境**: Apple M4 Max 搭載機（Mac mini ではない）、rustc 1.100.1、wasm-bindgen-cli 0.2.127、wasm-opt 116、計測コミット `9a13f0d2`（#4231 の変更を載せて測定）。wasm の sha256 は fandhe が `53bfcc04470756604747c3fab58962cd851ee32c0fbef61ee5bd4cc06376efd5`、fandhe-thin が `9bf7cac7fb97a253e62b732996a5603cf60bf046edf58079635cc4424345c62d`。

**読み方**

- wasm-thin の `demo` モジュール（`AppState` に束縛した `initial_html` / `apply` / `hydrate_from_attrs` の `#[wasm_bindgen]` エクスポート）は feature で外せず、このクレートに依存するだけで wasm と glue に混入した。glue の export に `initial_html`・`apply`・`hydrate_from_attrs` が残っている。表の 2 行目はこの混入を含む「製品版クレートの構成」の値である
- 3 行目は混入の寄与を見る参考値である。`ThinRuntime` の数行をアプリ内に写し、`demo` を持たない派生を一時的にビルドした（コミットしていない。gzip の差は約 11.5 KB）。製品版クレートでは再現できない
- ADR-1 指標 8 の推測に対して、製品版のままの実測比は 0.64（約 1.55 倍の削減）、`demo` を除いた参考派生は 0.38（約 2.6 倍の削減）だった。採否の判断はここでは行わない
- 値は Mac mini の基準値（fandhe 44,524 B。rustc 1.100.0）と環境が違う。同じランの比率だけを読むこと。Mac mini での再計測が必要である（今回の fandhe は 44,427 B で、基準値と 97 B 違う）
- PoC-5 の 20,550 B はアプリとツールチェーンの版が違うため、参考扱いにする

**再現**

```sh
bash bench/csr/fandhe/build.sh
bash bench/csr/fandhe-thin/build.sh
node bench/csr/run_csr.mjs --framework fandhe-thin   # rows_ok / escape_ok のみを見る
node bench/payload/measure.mjs --framework fandhe
node bench/payload/measure.mjs --framework fandhe-thin
```

### 3.8 docs-site のビルド

`FANDHE_DOCS_SITE_TIMINGS=1` で release ビルドの工程別時間を取った。出力は 622 ページ・リダイレクト 125 件・アセット 31 件。値は 5 ランの値の中央値と 4 番目の値で、単位は ms である。割合は `total_ms` の中央値に対する各工程の中央値である。

| 工程 | 中央値 | 4 番目 | 最小 | 最大 | 割合 |
|------|--------|--------|------|------|------|
| `setup_ms` | 3.960 | 3.970 | 3.914 | 4.044 | 0.1% |
| `read_sources_ms` | 28.40 | 28.43 | 28.10 | 29.00 | 0.4% |
| `markdown_ms` | 21.33 | 21.38 | 21.23 | 22.08 | 0.3% |
| `highlight_ms` | 19.47 | 19.69 | 19.41 | 19.96 | 0.3% |
| **`page_tree_ms`** | **6419.90** | 6438.93 | 6278.17 | 6491.13 | **95.2%** |
| `search_index_ms` | 50.03 | 50.20 | 49.87 | 51.22 | 0.7% |
| `stylesheets_ms` | 3.746 | 3.757 | 3.678 | 3.933 | 0.1% |
| `linkcheck_ms` | 49.37 | 49.54 | 48.63 | 51.58 | 0.7% |
| **`generate_pages_ms`** | **144.70** | 145.82 | 142.99 | 148.13 | **2.1%** |
| `assets_write_ms` | 2.106 | 2.149 | 1.949 | 2.388 | 0.03% |
| `other_ms` | 0.0000 | 0.0000 | 0.0000 | 0.0000 | 0% |
| **`total_ms`** | **6744.44** | 6761.59 | 6603.69 | 6818.03 | 100% |

内訳の推定は `render_only_ms_est` 86.85 ms と `write_ms_est` 56.49 ms で、合計は `generate_pages_ms` に近い。`render_write_share` は 0.0214 である。各工程の中央値の合計は `total_ms` の中央値と一致しない（工程ごとに別のランが中央値になるため）。`page_tree` の内部は今回分解していない。

### 3.10 エスケープ集合を絞った版の描画時間（#4234）

T1-5（高速版エスケープ、オプトイン）の実装前に、時間への効果の上限を測った。プロトタイプは `bench/escape-narrow/`（独立ワークスペース、`publish = false`、外部依存なし）にあり、製品コード（`crates/*`）と既定エスケープ（REQ-1）は変えていない。

絞り込み版は、本文で `& < >`、二重引用符の属性値で `& " < >` だけをエスケープする。既定版は両文脈とも `& < > " '` の 5 文字である。走査方式（バイト列の位置検索と区間一括コピー）は同じで、変えたのは対象バイト集合と置換の腕だけである。

3 系列を同一プロセス・同一反復で、反復ごとに順番を巡回させて測った（xtask `bench-ssr` と同じワークロードと反復回数。木構築と出力の drop は計測外）。

| 系列 | 中身 |
|------|------|
| `core_render` | `fandhe_frontend_core::render`（本物の既定版） |
| `strict_copy` | core の `render_into` の骨格を写し、エスケープは core の `escape_html_into`（写しの忠実性の対照） |
| `narrow` | `strict_copy` と同じ骨格に絞り込み版エスケープ |

主結果は `narrow / strict_copy` の比である（違いはエスケープ関数だけ）。骨格は core（コミット `7ac0c75f`）の `render_into` を写した。`strict_copy` の出力は `core_render` とバイト単位で一致することを、全ランで検証している。

- 環境: macOS 27.2.1（arm64）、rustc 1.100.1、コミット `7ac0c75f`。**他のワークフローと並列で実行した**。ランごとの 1 分間 load average は 8.24・8.06・8.06・7.90・7.90 で、静かな状態ではない。したがって比だけを正式な値とし、絶対値は参考にとどめる。計測固定機（Mac mini）での再計測は要対応とする
- 集計規則は §2.2 と同じ（p50 は 5 ランの下側中央値、範囲は最小〜最大、p95 は中央値、比はランごとに求めた値の中央値）

| 系列 | rows1k p50（ms） | 範囲 | rows1k p95 | rows10k p50（ms） | 範囲 | rows10k p95 |
|------|------|------|------|------|------|------|
| `core_render` | 0.1168 | 0.1123〜0.1198 | 0.1211 | 1.1491 | 1.0714〜1.1738 | 1.1919 |
| `strict_copy` | 0.1228 | 0.1149〜0.1249 | 0.1295 | 1.1986 | 1.1299〜1.2556 | 1.2404 |
| `narrow` | 0.0920 | 0.0896〜0.0929 | 0.0973 | 0.8935 | 0.8530〜0.9537 | 0.9409 |

| 比（p50） | rows1k 中央値 | rows1k 範囲 | rows10k 中央値 | rows10k 範囲 |
|------|------|------|------|------|
| `narrow / strict_copy`（主結果） | 0.7520 | 0.7441〜0.7802 | 0.7549 | 0.7454〜0.7612 |
| `strict_copy / core_render`（写しの忠実性） | 1.0491 | 1.0226〜1.0578 | 1.0546 | 1.0189〜1.0697 |
| `narrow / core_render` | 0.7878 | 0.7711〜0.7978 | 0.7961 | 0.7665〜0.8125 |

- 描画時間の短縮率 `1 − narrow / strict_copy` は rows1k で 24.8%（範囲 22.0〜25.6%）、rows10k で 24.5%（範囲 23.9〜25.5%）である。core 本体との比（`1 − narrow / core_render`）でも 21.2%（rows1k）・20.4%（rows10k）である
- 写しは core 本体より約 5% 遅い（`strict_copy / core_render`）。コード生成の差と考えられるが、原因は調べていない。主結果は同じ骨格どうしの比なので影響を受けないが、core 本体との比は写しの差を含む。両方を載せた
- **0.1076 ms に対する差**: §3.1 の fandhe（描画のみ）0.1076 ms に主結果の比を当てると、絞り込み版は約 0.081 ms、差は約 0.027 ms である（`narrow / core_render` の比を当てると約 0.023 ms）。並列ラン中の比からの推定で、固定機での再計測を待つ
- **出力バイト数**: rows1k は 118,931 B → 98,931 B（−20,000 B、−16.8%）で、hypertext と同じバイト数である。rows10k は 1,207,932 B → 1,007,932 B（−200,000 B、−16.6%）である。1 行あたり 20 B（`&quot;` 2 個と `&#x27;` 2 個の差）が減る
- ワークロードの属性値は `id="bench-table"` の 1 つだけで特殊文字を含まない。時間差はほぼ本文側の絞り込みによる

#### 仮説との照合

出力が同じ 118,931 B の sailfish（0.0954 ms）と、98,931 B の hypertext（0.0955 ms）がほぼ同じ時間だったことから、時間への効果は小さいと予想していた。同じ骨格での測定では、予想と異なり約 25% の短縮が出た。エンジンが異なる比較（§4.1）ではバイト数と時間が対応しないが、本文の `"` と `'` を残すと、置換のたびの分割コピーと `push_str` が行あたり 4 回減る。短縮はバイト数だけでなく、置換の回数の減少にも依る。

#### XSS コーパス

`crates/core/tests/xss_escape.rs` の 2 つのペイロード集合（重複を除いた 12 件）を、既定版と絞り込み版の両方で、本文（`<p>…</p>`）と二重引用符の属性値（`<p data-x="…">`）に通した。判定は、本文では要素内側に `<` が無いこと、属性値では値が `"` で閉じて直後が `">` であり値に生の `"` と `<` が無く属性数が 1 のままであること、両文脈で生の `<script`・`<img`・`<svg`・`<iframe` が出ないこと、5 種のエンティティの復号で元のペイロードに戻ること（欠落と二重エスケープが無いこと）である。固定リテラルとの完全一致は `bench/escape-narrow/tests/xss_corpus.rs` が別に固定している。

陰性対照として、属性値に本文用の絞り込み関数（`"` を残す）を使う誤用を同じ判定にかけた。`"` を含む 2 件（3・4 番）で不合格になり、判定が空振りしていないことを確かめた。

| # | ペイロード | 既定 本文 | 既定 属性 | 絞り込み 本文 | 絞り込み 属性 | 陰性対照 属性（本文用関数の誤用） |
|---|---|---|---|---|---|---|
| 1 | `&lt;script&gt;alert('xss')&lt;/script&gt;&lt;img src=x onerror=alert(1)&gt;` | 合格 | 合格 | 合格 | 合格 | 合格 |
| 2 | `&lt;svg onload=alert(1)&gt;` | 合格 | 合格 | 合格 | 合格 | 合格 |
| 3 | `&lt;iframe src="javascript:alert(1)"&gt;&lt;/iframe&gt;` | 合格 | 合格 | 合格 | 合格 | 不合格 |
| 4 | `"&gt;&lt;script&gt;alert(1)&lt;/script&gt;` | 合格 | 合格 | 合格 | 合格 | 不合格 |
| 5 | `' onmouseover='alert(1)` | 合格 | 合格 | 合格 | 合格 | 合格 |
| 6 | `&lt;script&gt;` | 合格 | 合格 | 合格 | 合格 | 合格 |
| 7 | `日本語&lt;script&gt;alert('侵入')&lt;/script&gt;絵文字🎉` | 合格 | 合格 | 合格 | 合格 | 合格 |
| 8 | `&lt;script&gt;alert('xss')&lt;/script&gt;` | 合格 | 合格 | 合格 | 合格 | 合格 |
| 9 | `&lt;img src=x onerror=alert(1)&gt;` | 合格 | 合格 | 合格 | 合格 | 合格 |
| 10 | `&amp;lt;` | 合格 | 合格 | 合格 | 合格 | 合格 |
| 11 | `&lt;/title&gt;&lt;script&gt;alert(1)&lt;/script&gt;` | 合格 | 合格 | 合格 | 合格 | 合格 |
| 12 | `こんにちは&lt;script&gt;alert(1)&lt;/script&gt;世界` | 合格 | 合格 | 合格 | 合格 | 合格 |

- 絞り込み版の安全は次の前提の下でのみ成り立つ。属性値は常に二重引用符で囲む（core のレンダラが保証する）。`'` を残してよいのは本文と二重引用符の属性値だけである。単一引用符や引用符なしの属性値、`<script>`・`<style>` などの raw text 要素、JS・CSS の文脈では安全でない（後者は既定版でも対象外）。オプトイン API の設計では、この前提を型で守る必要がある
- 生データは `assets/perf-baseline-2026-12/escape-narrow-4234-run1〜5.jsonl`。再現は §7 を参照

### 3.11 release の lto と wasm の panic 戦略（#4204）

- イシューの前提と異なり、ルート `Cargo.toml` には `[profile.release]` 表が無く、あったのは 6 クレートへの `codegen-units = 1`（`[profile.release.package.*]`）だけだった。LTO は未指定（rustc 既定の thin-local）である
- 環境: rustc 1.100.1、macOS（aarch64）、wasm-bindgen-cli と wasm-opt 129 あり。計測中の load average は 8〜9 で静かではない。比率のみを参照する（§2.3 の基準は満たしていない）
- 手順: `[profile.release] lto` を off（指定なし）・`"thin"`・`"fat"` に一時的に変えた 3 案の `xtask` を別 target-dir に作り、`xtask bench-ssr` を 5 ラン、ランごとに案の順序を回して測った。集計規則は §2.2 と同じ。全案・全ランで `escape_ok`・`row_count_ok` が真、`html_bytes_1k` は 118,931 B で一致した（添付 `ssr-lto-4204-run1〜5.jsonl`、各行の `lto` キーが案）

| 系列 | off p50 (ms) | thin p50 | fat p50 | thin の差 | fat の差 |
|------|------|------|------|------|------|
| rows1k 描画のみ | 0.1097 | 0.1086 | 0.1092 | -1.0% | -0.5% |
| rows10k 描画のみ | 1.0761 | 1.0107 | 1.0613 | -6.1% | -1.4% |
| rows1k 木構築込み | 0.2163 | 0.2025 | 0.2029 | -6.4% | -6.2% |
| rows10k 木構築込み | 2.0912 | 1.9811 | 1.9771 | -5.3% | -5.5% |

- 判定規則（事前に固定）: REQ-10 の再ビルド中央値が 4.0 秒超なら不採用、REQ-11 が FAIL なら不採用、木構築込み rows1k の p50 が 3% 以上短く rows10k で悪化しない案を候補とし、候補が複数で差が 1 ポイント以内なら thin を選ぶ
- REQ-10 / ビルド / サイズ（dist-server、`FANDHE_FRONTEND_WASM_BUILD` は既定のままネスト WASM ビルド込み）:

| 項目 | off | thin | fat |
|------|------|------|------|
| `rebuild_latency` 中央値 (s、上限 5.0) | 0.727 | 2.160 | 4.562 |
| dist-server のコールドビルド (s) | 18.5 | 19.7 | 22.2 |
| strip 後バイナリ (B) | 1,450,984 | 1,402,504 | 1,148,520 |
| `bundle_size` の `total_gzip_bytes` (上限 200,000) | 125,580 | 125,533 | 125,532 |

- 採否: native は LTO を指定しない（thin・fat とも不採用）。thin は木構築込みを約 5〜6% 短くし閾値 3% を超えたが、PR の CI（#4251）で REQ-10 の再ビルド中央値が 5.2 秒（samples 5.197 / 5.201 / 5.200）となり上限 5.0 秒を超えた。ローカルの 2.16 秒は CI ランナーと乖離していた。fat はローカルでも 4.56 秒で余裕が無い。REQ-10 の上限は緩めない。REQ-10 を避けるための別プロファイル（例: `[profile.dist]`）は作らない（計測対象と配布物がずれるため）。効果の再評価は、CI の再ビルド時間に余裕ができたときに行う
- native の `panic = "abort"` は入れない。dist-server では 1 ハンドラの panic がプロセス全体を落とし、可用性と DoS 耐性が下がる
- wasm の panic: `rustc --print cfg --target wasm32-unknown-unknown` は `panic="abort"` を返す。配布構成（`WASM_DIST_FEATURES`）の `wasm-full` を、通常（`-C opt-level=s` のみ）と `-C panic=abort` 追加の 2 通りでビルドしたところ、生 `.wasm` は 1,434,169 B・sha256 `0419639391c8a96d853cb2dea0d603dc2d9430639226243685e04d7e4fa4bb07` で完全に一致した。よって `.cargo/config.toml`（sha256 固定）は変えない。`catch_unwind` と panic フックは wasm 側に無い
- LTO は `[profile.release]` のため、ネスト WASM ビルドにも効く。上の `bundle_size` は不変（-47 B）で、WASM だけを分ける手段は無い
- 不採用のため、LTO 導入時に検討した `crates/dist-server/build.rs` の `rerun-if-changed` 追加は行っていない

### 3.12 Node の属性・テキストを借用化した場合の木構築（#4235）

木構築込み（0.1804 ms）と描画のみ（0.1076 ms）の差は約 0.07 ms で、主因は文字列の割り当てと推測されていた。Node の内部表現を `Cow` で借用できる形にした場合に、木構築の時間と割り当て数がどれだけ変わるかをプロトタイプで測った。プロトタイプは `bench/node-borrow/`（独立ワークスペース、`publish = false`、外部依存なし）にあり、製品コード（`crates/*`）と既定エスケープ（REQ-1）は変えていない。

プロトタイプの形は次のとおり。

- `GNode<S>` は core の `Node` と同じ形（`Element { tag, attrs, children }` / `Text` / `RawHtml`）で、文字列型だけを `S` に抜いた。`S = String` が所有版（`owned_copy`、写しの忠実性の対照）、`S = Cow<'a, str>` が借用版（`proto`）である。同じ描画・構築コードを両方で使うため、差は文字列の持ち方と容量指定だけになる
- `proto` は属性名・値・テキストを `Cow::Borrowed` で持てる。`'static` で使えば静的リテラルだけを借用し、寿命 `'a` 付きで使えば呼び出し側のデータも借用する。属性 `Vec` は後で足す要素数ぶんの容量を先に確保する
- 描画は core の `render_into` を origin/main `ecff7be5` 時点（#4244 の検証巻き上げと #4249 のエスケープ変更を含む）で写した。エスケープ・URL 検証は core の公開関数をそのまま呼び、非エスケープの出力点は `RawHtml` の腕だけである。`keyed_list` も写し、検証順序・上限・出力は core と同じにした。重複検出だけは core 非公開の `FxStrMap` の代わりに std の `HashSet` を使う

系列は次のとおり（xtask `bench-ssr` と同じワークロードと反復回数。同一プロセス・同一反復で系列の順番を巡回させた。木・HTML の drop は計測外）。

| 系列 | 中身 |
|------|------|
| `*_tree` | 木構築だけ（`core` / `owned` / `proto`）。撤退基準の分母 |
| `*_render` | 構築済みの木の描画だけ |
| `*_with_tree` | 構築 + 描画（bench-ssr の木構築込みに対応） |
| `rowdata_only` | ラベル・id 文字列の生成だけ（Node の表現では縮められない下限） |
| `data_core_tree` / `data_proto_tree` | 借用データ版。行データを計測窓の外で先に作り、core は `clone()`、proto は `Cow::Borrowed` で渡す（診断系列） |
| CSR 形 | `bench/csr/fandhe` の `build_tbody_node` と同じ構造（1,000 行の `tr > td + td` を `keyed_list` で包む）。`core` / `owned` / `proto_static`（静的リテラルと容量だけ借用、ラベルは複製）/ `proto_borrowed`（ラベルも行データから借用） |

- 環境: macOS 27.2.1（arm64）、rustc 1.100.1、コミット `ecff7be5`。**他のワークフローと並列で実行した**。計測開始時の load average（1・5・15 分）は 12.71・11.45・9.76 で、静かな状態ではない。したがって比だけを正式な値とし、絶対値は参考にとどめる。計測固定機（Mac mini）での再計測は要対応とする
- 集計規則は §2.2 と同じ（p50 は 5 ランの下側中央値、範囲は最小〜最大、比はランごとに求めた値の中央値）

#### SSR 規定ワークロード（p50、ms）

| 系列 | rows1k | 範囲 | rows10k | 範囲 |
|------|------|------|------|------|
| `core_tree` | 0.0658 | 0.0657〜0.0676 | 0.6631 | 0.6464〜0.6729 |
| `owned_tree` | 0.0654 | 0.0648〜0.0663 | 0.6557 | 0.6538〜0.6683 |
| `proto_tree` | 0.0612 | 0.0606〜0.0620 | 0.6177 | 0.6150〜0.6270 |
| `core_render` | 0.1076 | 0.1037〜0.1111 | 1.0916 | 1.0761〜1.1217 |
| `owned_render` | 0.1095 | 0.1074〜0.1113 | 1.1102 | 1.1084〜1.1323 |
| `proto_render` | 0.1108 | 0.1077〜0.1119 | 1.1150 | 1.1055〜1.1647 |
| `core_with_tree` | 0.1738 | 0.1715〜0.1762 | 1.7692 | 1.7527〜1.7848 |
| `owned_with_tree` | 0.1754 | 0.1727〜0.1780 | 1.7858 | 1.7516〜1.7948 |
| `proto_with_tree` | 0.1718 | 0.1689〜0.1728 | 1.7438 | 1.7180〜1.7829 |
| `rowdata_only` | 0.0372 | 0.0358〜0.0382 | 0.3728 | 0.3599〜0.3798 |

| 比（p50） | rows1k 中央値 | rows1k 範囲 | rows10k 中央値 | rows10k 範囲 |
|------|------|------|------|------|
| `proto_tree / owned_tree`（主結果） | 0.9327 | 0.9208〜0.9502 | 0.9406 | 0.9359〜0.9490 |
| `proto_tree / core_tree` | 0.9266 | 0.9174〜0.9346 | 0.9318 | 0.9296〜0.9626 |
| `owned_tree / core_tree`（写しの忠実性） | 0.9937 | 0.9655〜1.0063 | 0.9952 | 0.9861〜1.0144 |
| `proto_with_tree / owned_with_tree` | 0.9778 | 0.9712〜0.9843 | 0.9769 | 0.9655〜0.9956 |
| `proto_render / owned_render` | 1.0050 | 1.0031〜1.0118 | 1.0051 | 0.9937〜1.0286 |

- 木構築の短縮率 `1 − proto_tree / owned_tree` は rows1k で 6.7%（範囲 5.0〜7.9%）、rows10k で 5.9%（範囲 5.1〜6.4%）である。木構築込み全体では約 2.2〜2.3% である。描画は借用版が約 0.5% 遅い（`Cow` の分岐のぶん）
- `rowdata_only`（0.0372 ms）は `core_tree`（0.0658 ms）の約 57% を占める。ラベルの `format!` と id の `to_string()` は Node の表現を変えても残る
- 0.1804 ms − 0.1076 ms の差に対しては、木構築込みの短縮が約 2% にとどまるため、差の縮小はほぼ見込めない

#### 借用データ版（診断）と CSR 形

| 系列 | rows1k p50（ms） | 範囲 | 比 |
|------|------|------|------|
| `data_core_tree` | 0.0532 | 0.0521〜0.0539 | |
| `data_proto_tree` | 0.0243 | 0.0241〜0.0248 | `data_proto / data_core` 0.4667（範囲 0.4478〜0.4760） |

rows10k は `data_core_tree` 0.5444 ms、`data_proto_tree` 0.2505 ms で、比は 0.4596 である。

| CSR 形（1,000 行 create、p50 ms） | 値 | 範囲 | 比 |
|------|------|------|------|
| `core_tree` | 0.1141 | 0.1136〜0.1161 | |
| `owned_tree` | 0.0965 | 0.0949〜0.0993 | `owned / core` 0.8421 |
| `proto_static_tree` | 0.0873 | 0.0858〜0.0894 | `static / owned` 0.9043（範囲 0.9009〜0.9109） |
| `proto_borrowed_tree` | 0.0753 | 0.0744〜0.0771 | `borrowed / owned` 0.7796（範囲 0.7764〜0.7863） |
| `rowdata_only` | 0.0263 | 0.0254〜0.0268 | |

- CSR 形の時間は参考値である。`owned_tree` は core 本体より約 16% 速い。写しの `keyed_list` は重複検出に std の `HashSet` を使い、core は専用の `FxStrMap` を使うなど実装が違うため、core 本体との比には実装差が入る。主比較は同じ骨格どうし（`proto_*` と `owned`）である
- `update`（`i % 10 == 0` の行のラベルへ ` !!!` を追記）は create と同じ構造で、割り当て回数は create と同じである（下表）

#### 割り当て数

native の計数アロケータ（feature `alloc-counter`、`System` へ委譲して回数を数える）で、1 回の構築の窓（drop を含まない）を数えた。3 回の実行で全値が一致した（`deterministic: true`）。SSR の行あたりは 1,000 行と 2,000 行の差から求めた（固定費が相殺される）。

| 工程 | 実装 | 全体の allocs | 行あたり allocs | 行あたり bytes |
|------|------|------|------|------|
| SSR 規定 rows1k 構築 | `core` | 5,014 | 5 | 424 |
| | `owned` | 5,014 | 5 | 424 |
| | `proto` | 5,010 | 5 | 424 |
| SSR 借用データ版 rows1k 構築 | `data_core` | 5,014 | 5 | 378 |
| | `data_proto` | 3,010 | 3 | 320 |
| 行データ生成 | `rowdata_only` | 2,002 | 2 | 152 |
| SSR 規定 rows1k 描画 | `core` / `owned` / `proto` | 各 1（realloc 1） | 0 | 255（累計確保バイト。alloc + realloc の new_size。出力 HTML は 118,931 B で約 119 B/行） |
| CSR 形 create 構築 | `core` | 8,009 | 約 8 | |
| | `owned` | 8,008 | 約 8 | |
| | `proto_static` | 7,004 | 約 7 | |
| | `proto_borrowed` | 6,004 | 約 6 | |

CSR 形の update 構築は create と同数（`core` 8,009、`owned` 8,008、`proto_static` 7,004、`proto_borrowed` 6,004）である。バイト数は `core` 734,564 B、`owned` 701,764 B、`proto_static` 549,590 B、`proto_borrowed` 496,700 B（64 ビット、create）である。

**発生源の内訳**（行あたり。手で数えた見込みと計数値が一致した）:

| 発生源 | SSR `core` / `owned` | SSR `proto` | CSR `core` | CSR `proto_static` | CSR `proto_borrowed` |
|------|------|------|------|------|------|
| 動的文字列（ラベルの `format!`・id の `to_string()`） | 2 | 2 | 3（key・td 用 id・`label.clone()`） | 3 | 2（ラベルは借用） |
| 静的リテラルの文字列化（`KEY_ATTR.to_string()`） | 0 | 0 | 1 | 0 | 0 |
| `Vec`（td の children ×2、tr の children） | 3 | 3 | 3 | 3 | 3 |
| 行の attrs `Vec`（`core` は `push` による成長、`proto` は容量を先に確保） | 0 | 0 | 1 | 1 | 1 |
| 合計 | 5 | 5 | 8 | 7 | 6 |

`proto` の attrs `Vec` は `with_capacity(1)` の 1 割り当てで、`core` の `push` による成長と同数になる。減るのは `KEY_ATTR.to_string()` の 1 件（`proto_static`）と、ラベルの複製の 1 件（`proto_borrowed`）である。SSR 規定ワークロードの属性は `vec![]`（割り当てなし）で静的リテラルの属性は `id="bench-table"` 1 組だけのため、`Cow` にしても減るのは 1 回の構築で 4 件（全体 5,014 → 5,010）にとどまる。children は `vec![..]` と `collect()` ですでに容量が正確である。

- CSR create の割り当て 33,053 回（§3.6、wasm 側の計数）のうち、木構築工程が占める回数は native の `core` で 8,009 回（約 24%）である。割り当ての回数は wasm32 でも変わらないが、バイト数はポインタ幅の違いで変わる（上の表は 64 ビット）
- **CSR の DOM 経路では測れない**: `wasm-client` の `apply_keyed_list*` は core の `Node` を受け取るため、プロトタイプの型を通すには製品コードの変更が要る。そこで木構築工程だけを native で数える代替とした。DOM 適用工程の割り当ては対象外である

#### バイト一致の検証と型の大きさ

- `proto`・`owned` の SSR 出力（rows1k・rows10k、規定と借用データ版）と、CSR 形 4 実装の出力（create・update 後）は、core の `render` とバイト単位で一致した（全ランの `verify` が true。`bench/node-borrow/tests/equivalence.rs` でも固定）。生の `<script>alert(1)</script>` は出ず、`<tr` の件数は行数と一致する。HTML は rows1k で 118,931 B である
- `crates/core/tests/xss_escape.rs` 系のペイロード 12 件を本文と二重引用符の属性値に入れ、写しの描画が `core::render` と完全に一致することを `tests/xss_corpus.rs` で確認した。属性名・タグ名・URL・イベントハンドラ属性の除外も同様に一致する
- `size_of`: core の `Node` は 64 B、`GNode<Cow<str>>` も 64 B、`GNode<String>` も 64 B で、`Cow` にしても型の大きさは変わらない（`Cow<str>` は `String` と同じ 24 B）
- 生データは `assets/perf-baseline-2026-12/node-borrow-4235-run1〜5.jsonl`（時間）と `node-borrow-4235-allocs.jsonl`（割り当て）。再現は §7 を参照

### 3.13 直書きライター型のプロトタイプ（#4233）

T1-1（ノード木を作らず直接書き出す方式）で木構築込みがどこまで縮むかを、実装前に測った。プロトタイプは `bench/direct-writer/`（独立ワークスペース、`publish = false`、外部依存なし）にあり、製品コード（`crates/*`）と既定エスケープ（REQ-1）は変えていない。

`HtmlWriter` は生のマークアップを受け取る公開 API を持たない。テキスト・`Display`・`fmt::Arguments`・属性値は書き込まれる断片ごとに `escape_html_into` を通り、タグ名と属性名は `&'static str` に限る（実行時の `String` は型で拒否され、`compile_fail` doctest で固定している）。実行時の検査（タグ名の分類、属性名のホワイトリスト、イベントハンドラ属性の除外、URL・srcset の判定、void 要素）は core の `render_into` と同じものを省いていない。省いた検査は無い。`Node::RawHtml` を出すのは `HtmlWriter::node` の内部だけで、core のオプトイン境界の写しである。

| 系列 | タイマー内の範囲 |
|------|------------------|
| `with_tree` | `page(rows)` → `render`（xtask `measure_rows` と同じ。木構築込み） |
| `render_only` | 上の `render` のみ |
| `writer`（主） | 行データ（`i.to_string()` とラベルの `format!`）の生成 + ライターでの書き出し。`String::new()` から伸ばす（木が無く容量を見積もれない。ライターに不利な条件） |
| `writer_fmt`（補） | 行ごとの割り当てなし。`text_display(i)` とラベルの `text_fmt(format_args!(..))` を直接書く。ライター型の上限側の値 |
| `writer_node`（補） | 構築済みの木を `HtmlWriter::node` で書き出す（描画のみに相当）。容量は core と同じ見積もり |

木・行データ・出力の drop はすべてタイマー停止後で、入力と出力は `black_box` を通す。5 系列を同一プロセス・同一反復で、反復ごとに順番を巡回させた（ウォームアップ込み）。ワークロード・反復回数は `xtask bench-ssr` と同じ（rows1k は 20 + 100、rows10k は 2 + 10）。`writer` と `writer_fmt` が `with_tree` より得ているのは「木そのものの費用」に加え、`writer_fmt` では行ごとの `String` 割り当てである。`writer` は木構築込みと同じ割り当て条件に揃えてあり、sailfish・hypertext の計測範囲（行データ生成 + 描画）とも対応する。

- 環境: Darwin 27.2.0（arm64、Apple M4 Max）、rustc 1.100.1、コミット `ecff7be5`（core 0.5.0）。**他のワークフローと並列で実行した**。ランごとの 1 分間 load average は 9.29・9.96・9.17・9.20・9.61 で、静かな状態ではない。したがって比だけを正式な値とし、絶対値は参考にとどめる。固定機（Mac mini）での再計測は要対応とする
- 5 ランで、各ランに `direct-writer`・sailfish・hypertext を 1 周ずつ、ラン番号ごとに順番を回転させて計測した。sailfish・hypertext との比は同じラン内の別プロセスの p50 どうしで求めた
- 集計規則は §2.2 と同じ（p50 は 5 ランの下側中央値、範囲は最小〜最大、p95 は中央値、比はランごとに求めた値の中央値）

| 系列 | rows1k p50（ms） | 範囲 | rows1k p95 | rows10k p50（ms） | 範囲 | rows10k p95 |
|------|------|------|------|------|------|------|
| `with_tree` | 0.1757 | 0.1707〜0.1795 | 0.1857 | 1.7576 | 1.7437〜1.7725 | 1.8563 |
| `render_only` | 0.1090 | 0.1072〜0.1133 | 0.1157 | 1.0798 | 1.0516〜1.0867 | 1.1209 |
| `writer` | 0.1323 | 0.1283〜0.1411 | 0.1420 | 1.3361 | 1.3061〜1.3553 | 1.4261 |
| `writer_fmt` | 0.1154 | 0.1115〜0.1218 | 0.1229 | 1.1372 | 1.1176〜1.1482 | 1.1936 |
| `writer_node` | 0.1115 | 0.1082〜0.1180 | 0.1240 | 1.0925 | 1.0778〜1.1249 | 1.1597 |
| sailfish | 0.1072 | 0.1014〜0.1172 | 0.1138 | 1.0937 | 1.0906〜1.1093 | 1.1694 |
| hypertext | 0.0994 | 0.0940〜0.1015 | 0.1067 | 0.9930 | 0.9310〜1.0661 | 1.0865 |

| 比（p50、1 より大きいと分子が遅い） | rows1k 中央値 | rows1k 範囲 | rows10k 中央値 | rows10k 範囲 |
|------|------|------|------|------|
| `with_tree / writer`（主結果、高速化倍率） | 1.331 | 1.272〜1.341 | 1.327 | 1.291〜1.335 |
| `with_tree / writer_fmt`（補） | 1.516 | 1.474〜1.532 | 1.539 | 1.531〜1.586 |
| `writer / render_only` | 1.212 | 1.196〜1.246 | 1.238 | 1.226〜1.271 |
| `writer_node / render_only`（補） | 1.023 | 1.010〜1.042 | 1.025 | 1.003〜1.052 |
| `writer / sailfish` | 1.272 | 1.141〜1.302 | 1.213 | 1.194〜1.224 |
| `writer / hypertext` | 1.325 | 1.271〜1.501 | 1.348 | 1.254〜1.421 |
| `writer_fmt / sailfish` | 1.121 | 1.011〜1.125 | 1.031 | 1.024〜1.049 |
| `writer_fmt / hypertext` | 1.155 | 1.124〜1.296 | 1.138 | 1.077〜1.229 |
| `with_tree / sailfish`（参考） | 1.656 | 1.519〜1.707 | 1.594 | 1.578〜1.623 |
| `with_tree / hypertext`（参考） | 1.758 | 1.704〜1.910 | 1.785 | 1.649〜1.891 |

- 木構築の占有率 `1 − render_only / with_tree` は rows1k で 37.8%（範囲 36.9〜38.8%）、rows10k で 38.7%（範囲 37.9〜40.7%）で、§6.2 の「約 4 割」と整合する
- **受け入れ条件 (a)**: 木構築込み 0.1804 ms（§3.1）に主結果の倍率 1.331 を当てると、`writer` は約 0.1355 ms、`writer_fmt`（1.516）は約 0.1190 ms と推定される。Mac mini の sailfish 0.0954 ms・hypertext 0.0955 ms との差は、`writer` で約 +0.040 ms（約 1.42 倍）、`writer_fmt` で約 +0.024 ms（約 1.25 倍）である。並列ラン中の比からの推定であり、固定機での再計測を待つ。同じラン内の直接比では `writer` は sailfish の 1.27 倍・hypertext の 1.33 倍、`writer_fmt` は 1.12 倍・1.16 倍遅い。木構築込み（1.66 倍・1.76 倍）からは縮むが、追いつかない
- 非対称の注記: エスケープ集合とバイト数が異なる。hypertext の出力は 98,931 B で、`writer` 系列は fandhe の 118,931 B（sailfish と同じ）である（§4.1・§3.10）。hypertext との比は、エスケープ集合の差を含む
- `writer_node / render_only` は 1.02 倍で、構築済みの木を `HtmlWriter::node` 経由で書き出しても描画のみとほぼ同じ速さである（差は 1〜5%）。`Node` をライターへ流す単一の出力経路にしても、描画のみは遅くならない
- **受け入れ条件 (b)**: 全 5 ラン・両行数で `verify` が真だった。`writer`・`writer_fmt`・`writer_node` の出力は `fandhe_frontend_core::render(&page(rows))` とバイト単位で一致し（rows 0・1・2・1000・10000 は `tests/byte_identity.rs` でも固定）、独立に組み立てた固定リテラル `Row {i} &amp; &quot;quoted&quot; &#x27;single&#x27; &lt;script&gt;alert(1)&lt;/script&gt;` が全行にあり、生のラベルは無く、`<tr` の件数が行数と一致し、`html_bytes` は rows1k が 118,931 B、rows10k が 1,207,932 B だった
- 生データは `assets/perf-baseline-2026-12/direct-writer-4233-run1〜5.jsonl`（各ラン 3 行）。再現は §7 を参照

## 4. 公平性の注記

### 4.1 Rust テンプレート勢の比較は非対称である

- sailfish・maud・askama・hypertext は木・vnode を持たず、計測範囲は「行データ（ラベルの `format!` を含む）の生成 + 描画」である（PROTOCOL §6・§8.1）。木構築という独立した工程を持つ fandhe・leptos・dioxus・JS 勢と並べると、テンプレート勢に有利な側へ偏る。すなわち fandhe に不利な比較である
- 出力のバイト数が異なる。fandhe はテキスト中の `& < > " '` の 5 文字を常にエスケープし（REQ-1、ADR-1 D4）、`html_bytes_1k` は 118,931 B である。maud・hypertext・leptos・solid・svelte・preact はエスケープする文字が少なく、出力が短い（maud 108,931 B、hypertext 98,931 B、solid 95,938 B など）。差の内訳は PROTOCOL §8.2・§8.3 にある。エスケープ対象を減らせば時間も短くなる方向の差であり、fandhe に不利である。時間への寄与は §3.10 で測った。同じ骨格でエスケープ集合だけを 3 文字（属性は 4 文字）に絞ると、描画時間は約 25% 短くなった（並列ラン中の比。固定機での再計測待ち）
- sailfish・askama・fandhe の `html_bytes_1k` は 118,931 B で一致する。この 3 者はエスケープする文字集合が同じである

### 4.2 leptos は解放込みの上界である

- leptos の `to_html(self)` はビューを値渡しで消費するため、ビュー本体の解放が計測区間に含まれる（PROTOCOL §6・§8.1）。leptos の値は解放を含む上界で、leptos に不利な側へ偏る
- 診断系列 `drop_only` の p50 の中央値は rows1k・rows10k とも 0、p95 の中央値は rows10k で 0.0001 ms であり、計測の分解能以下である。この偏りは本ワークロードでは無視できる大きさで、かつ偏りは leptos に不利な方向であるため、「leptos が fandhe より約 15% 短い」という結論は偏りを差し引いても成り立つ（PROTOCOL §6 の確認項目）
- `drop_only` は描画後に内部で解放される量と一致しない近似値である

### 4.3 lit の clear

lit の clear は p50 808.8 ms（範囲 803.4〜817.3 ms）で、他の framework の約 900 倍である。過去の計測（ADR-1 §3.3 #7 の 994 ms）にも同様の記録があり、異常値として扱う。比較から外す根拠にはせず、注記にとどめる。原因は調べていない。

### 4.4 CSR の分解能は 0.1 ms である

CSR の時間は 0.1 ms 刻みである。clear の 0.5〜0.9 ms や update_op の 0.1〜0.3 ms の差は分解能に近く、比率（0.19、0.06 など）は粗い。update_op の lit 0.1 ms に対する比 0.06 は特に信頼できない。ADR-1 §3.5 の「同率」判定（中央値の差が、双方の p95 と中央値の差のうち大きい方の範囲内なら同率）も、この刻みの影響を受ける。参考として当てはめると次のとおりで、いずれも判定の基準となる値は仮置きである。

- create: fandhe 8.0 ms と vanilla 6.0 ms は差 2.0 ms で、p95 との差（0.9 と 1.3）より大きいため同率ではない
- update: fandhe 3.1 ms と lit 1.6 ms は差 1.5 ms で、p95 との差（0.6 と 0.4）より大きいため同率ではない
- clear: fandhe 0.9 ms と react 0.9 ms は同値である。vanilla 0.5 ms との差 0.4 ms は p95 との差（0.1 と 0.1）より大きい。ただし分解能に近い

### 4.5 外れ値のラン

- Rust 勢（sailfish・maud・askama・hypertext・leptos）に、p50 が中央値の 1.4〜2.6 倍になる外れ値のランが含まれる（rows1k では、たとえば sailfish の最大 0.1975 ms は中央値 0.0954 ms の約 2.1 倍、maud の最大 0.2738 ms は中央値 0.1043 ms の約 2.6 倍）。計測担当の報告ではラン 1 などにある。fandhe の p50 の最大（0.2444 ms）も中央値 0.1804 ms の約 1.35 倍である
- 中央値（5 ラン中の 3 番目）は 1 ランの外れ値の影響を受けないため、本レポートの結論は変わらない。範囲の上端を読むときは外れ値を含むことに注意する
- ラン 1 の SSR 計測の直前の `quiet.log` では、Spotlight の索引作成（`mds`・`mdworker_shared`）が CPU の上位に見える。外れ値との関係は検証していない
- JS 勢の p50 の範囲は狭い（たとえば solid 0.2217〜0.2275 ms）。svelte は p95 が p50 の約 1.9 倍（0.3335 / 0.1793）で、裾が長い

### 4.6 その他

- Rust 勢のうち、CSR 側の dioxus・sycamore は未計測（leptos は payload のみ §3.7.1。CSR 実行時間は未計測）。JS 最速勢の ivi・blockdom・Vue Vapor・Inferno・Marko は JFB を省いたため未計測である（ADR-1 §3.1）
- 境界カウンタは呼び出し回数であり、時間ではない。呼び出し 1 回あたりのコストは種類で異なる（§6.1）

## 5. 過去の値との関係

### 5.1 「SSR は solid の約 3.6 倍速い」の訂正

ADR-1 §1.1 が引く旧値（`docs/reports/perf-improvement-before-after-report.md` §14.2、2026-08-24、単発の mean）は、solid 0.4135 ms に対し fandhe 0.1154 ms で、比は約 3.6 倍（0.4135 / 0.1154 ≒ 3.58）だった。この比較は fandhe だけ木構築を計測外にしており、非対称だった。

| 比較 | 条件 | 比 |
|------|------|-----|
| 旧: solid / fandhe（描画のみ） | 別機、単発の mean。fandhe だけ木構築が計測外 | 約 3.6 倍 |
| 今回: solid / fandhe 木構築込み（rows1k） | 同条件（双方とも木構築を含む） | 1.25 倍 |
| 今回: solid / fandhe 描画のみ（rows1k） | 旧と同じ非対称な組み合わせ | 2.09 倍 |

同条件の比は 1.25 倍で、旧値から見積もられる優位より小さい。非対称な組み合わせの 2.09 倍が旧値の 3.6 倍と異なる理由は、計測機・版・集計方法が異なるため切り分けられない。以後「solid より速い」と述べるときは、系列（木構築込みか描画のみか）を明示する。

### 5.2 基準の置き換え

- 以前の計測は別機（MacBook Pro M4 Max）で行っていた。PROTOCOL §8.3 にも M4 Max の 7 ラン（leptos rows1k 0.19 ms、dioxus rows1k 0.42 ms など）の値があるが、機種が異なるため本レポートの値とは直接比べない
- 以後の前後比較は、Mac mini のこの値を基準にする。比較するときは同じ機種・同じ版・同じ手順（§2）で計測し直す
- CSR の旧値（total の mean: create 12.880 / update 4.900 / clear 1.268 ms、`perf-improvement-before-after-report.md` §14.3.1）は別機・単発の mean で、今回の中央値（8.0 / 3.1 / 0.9 ms）との差は改善の実績として読まない
- payload は旧値 44,322 B に対し今回 44,524 B（+202 B）である。ビルド環境と版が異なるため、増加の原因は調べていない

## 6. Phase 2 への示唆

判断が要る点は「要判断」と書き、結論を断定しない。

### 6.1 CSR update（#4196〜#4200）

- fandhe の update は 100 行の更新で DOM 呼び出し 4,608 回のうち 4,508 回が読み出しで、write は 100 回だけである。react は 402 回（write 100 回）、vue は 102 回、svelte は 100 回で、write の 100 回は同じである。差は読み出しにある。読み出しの大半は `getAttribute`・`nextElementSibling`・`childNodes`・`nodeType`・`NodeList.length` である（§3.6）。live DOM の読み出しを減らす #4200 の対象である
- 割り当てが update で 48,349 回・約 1.97 MB あり、100 行の更新に対して多い（ADR-1 §3.3 #6 の「木の再構築と深いコピー」の見立てと整合する）。ただし DOM 読み出しの寄与と分離できていない
- 呼び出し回数だけでは update の差を説明できない。preact は update で `Node.nextSibling:get` を 5,000 回読むが、update は 1.8 ms で最速級である。読み出しの種類（`NodeList` や属性文字列の生成を伴う `childNodes`・`getAttribute` など）と、wasm 側の木再構築・割り当てのどちらが update の差を作っているかは、時間のプロファイルを取るまで確定しない
- ADR-1 §3.3 #6 の撤退条件は、T0-1（#4196 配下）のフレームワーク側だけの op 改善が 30% 未満ならプロファイル取得へ戻る。今回の update_op は 1.6 ms で、30% 改善の目安は約 1.1 ms 以下である。react・preact の 0.3 ms は、この 30% 改善の先にある
- create は総呼び出し数（10,011）が react（14,002）や lit（20,000）より少ないのに、total が 7 種中最長である。呼び出しの回数以外（割り当て 33,053 回など）に原因がある可能性があり、ADR-1 の create の目標（1 位か最速勢と同率）との差は 2.0 ms（vanilla 比）である。#4196〜#4200 の範囲に create の改善が含まれるかは、本レポートでは確認していない

### 6.2 SSR のホットパス（#4201〜#4204）

- 描画のみで fandhe は JS 勢の中で最速だが、sailfish・hypertext に約 13% 及ばない（0.1076 / 0.0954 ≒ 1.13）。maud とは仮置きの「同率」基準の範囲内である
- 木構築込みでは、描画のみの約 1.68 倍の時間がかかり（0.1804 / 0.1076）、木構築がおよそ 4 割を占める（中央値同士の差から求めた近似）。ADR-1 の主指標である木構築込みを縮めるには、描画ホットパスだけでなく木構築のコストも対象になる
- release の LTO は #4204 で評価し、REQ-10 の再ビルド上限を超えるため不採用とした（thin の木構築込み短縮は約 5〜6%、§3.11）
- ADR-1 §3.3 #1 の撤退条件は、T0-2（#4201 配下）の描画ホットパス改善が合計 15% 未満なら、その施策は不採用とし描画モデルの判断へ移る。15% は上の値のうち 0.1076 ms を約 0.0915 ms にする改善に当たる

### 6.3 SSG（#4205）

- ADR-1 §3.3 #3 の撤退条件は「ビルド時間の内訳で render + 書き出しが 3 割未満なら、`generate_pages` の並列化（#4205）は打ち切り、呼び出し側の並列化へ切り替える」である。今回の `generate_pages` は 145 ms（2.1%）で、3 割を大きく下回り、条件に文面上は該当する
- `page_tree` が 6420 ms（95.2%）を占めるため、#4205 が狙うページ生成を並列化しても、ビルド全体の短縮は最大でも約 2% にとどまる。効くのは `page_tree` の側である
- `page_tree` が何を含み、並列化できるかは今回分解していない。#4205 の範囲を `page_tree` に広げるか、撤退条件のとおり打ち切るかは **要判断** である

### 6.4 T1-1（ノード木を作らない SSR）の前倒し

ADR-1 §3.3 #2 の撤退条件は、ベースラインで Rust 勢に 2 倍以上負けていれば、T1（直書き・静的片）を T0 と同列に繰り上げる判断を行う、としている。判断の材料は次のとおり。

- 2 倍以上の差は、rows10k の hypertext（2.03 倍）だけである。rows1k は最大 1.89 倍（sailfish・hypertext）で、2 倍に届かない。差は 2 倍の境界付近にある
- 木を持つ leptos との差は 1.18〜1.20 倍で、小さい
- 2 倍以上負けている比較相手は、木構築が存在しないテンプレートエンジンである。この比較は fandhe に不利な側へ偏る（§4.1）。撤退条件の「2 倍」をこの非対称な比較にそのまま当てはめてよいかも、判断の対象になる
- ADR-1 の目標「Rust 勢の中で 1 位か同率、かつ JS 勢の全員に 2 倍以上」に対し、木構築込みは JS 勢の最速 svelte と同率で、2 倍以上の差はない。目標との差は大きい
- 木構築込みの 0.1804 ms のうち約 4 割が木構築である（§6.2 の近似）。木を作らない経路で縮められる幅の見積もりは、本計測（§3.1〜§3.3）からは得られない。直書きライター型のプロトタイプで測った結果は §3.13、撤退基準との照合は §6.8 に記した

T1-1 を前倒しするかは **要判断** である。

### 6.5 その他

- 本計測は JFB・ナビゲーション遅延・Rust 勢の CSR・sycamore を含まない。ADR-1 §7 の見直し条件に従い、「同率」の仮置き基準は今回の実測ばらつきで見直せる。例として、SSR の p50 の範囲は JS 勢が ±3% 程度、Rust 勢と fandhe は外れ値を含むと 1.3〜2.6 倍である

### 6.6 高速版エスケープ（T1-5）の撤退基準との照合（#4234）

- 撤退基準は「描画時間の短縮が 10% 未満なら高速版エスケープは不採用」である。§3.10 の短縮率は rows1k で 24.8%（範囲 22.0〜25.6%）、rows10k で 24.5%（範囲 23.9〜25.5%）で、全ランが 10% を上回る。core 本体との比でも約 20〜21% で、同様である。撤退基準には該当しない
- 測ったのは、同じ骨格でエスケープ集合だけを絞った場合の時間であり、採用を決めるものではない。0.1076 ms に対する差は約 0.023〜0.027 ms である
- 計測は他のワークフローと並列で、load average が約 8 の状態で行った。比は同じプロセス・同じ反復で巡回計測したため、ラン間の範囲は 4 ポイント程度に収まったが、絶対値は参考である。Mac mini での再計測は要対応とする
- 採用する場合の API 設計（`'` を残してよい文脈の型による保証、REQ-1 を既定のまま保つこと）は、別のイシューの対象である。安全の前提は §3.10 に記した
- 撤退基準の判定に、採用の可否は含まれない。採用するかは **要判断** である

### 6.7 Node の借用化の撤退基準との照合（#4235）

- 撤退基準は「木構築の時間が 30% 未満しか縮まなければ、本実装は見送る」である。判定には SSR 規定ワークロードの `tree_only` の短縮率 `1 − proto / owned_copy` を使う。§3.12 の値は rows1k で 6.7%（範囲 5.0〜7.9%）、rows10k で 5.9%（範囲 5.1〜6.4%）で、全ランが 30% を下回る。core 本体との比（`1 − proto / core`）でも 7.3%（rows1k）・6.8%（rows10k）である。**撤退基準に該当し、本実装は見送りとなる**
- 理由は割り当て数で説明できる。SSR 規定ワークロードの 1 行あたりの割り当て 5 件は、動的文字列 2 件と children の `Vec` 3 件で、属性は空かつ静的リテラルが 1 組だけのため、`Cow` と容量指定では減らない（5,014 → 5,010）。ワークロードを変えて基準を満たすことはしない
- 判断材料として、基準の分母ではない系列を示す。呼び出し側のデータを借用できる場合（借用データ版）は木構築が約 53% 短縮し（`data_proto / data_core` 0.4667）、割り当ては 1 行あたり 5 → 3 件になる。CSR 形では、静的リテラルと容量だけの借用化（`proto_static`）で約 10%、ラベルまで借用する場合（`proto_borrowed`）で約 22% の短縮、割り当ては 1 行あたり 8 → 7 → 6 件である。いずれも、寿命付きの借用で呼び出し側のデータを木に渡せることが効果の源泉であり、`Cow<'static>` だけでは効果は小さい
- `Node<'a>` を製品に入れた場合の API への波及は次のとおりで、いずれも小さくない。(1) 寿命パラメータが `Node` を扱う全上位クレート（app・server・wasm-client・wasm-full・headless-ui・pre-styled-ui・docs-site 等）の型・関数へ広がる。(2) CSR の Runtime は前回の木をキャッシュするため、借用した木をそのまま保持できず、保持のための `into_owned` で割り当てが戻る。(3) `el` の引数型の変更は破壊的変更である（破壊的変更は許可されている）。(4) 描画は `Cow` の分岐のぶん約 0.5% 遅くなる
- 0.1804 ms に対しては、規定ワークロードの木構築込みの短縮は約 2% にとどまる。借用データ版の効果は実アプリの SSR（DB などから得たデータを描く形）に近いが、この計測は 1 種類の構造の木での値である
- 計測は他のワークフローと並列で、load average が約 12.7 の状態で行った。比は同じプロセス・同じ反復で巡回計測したが、絶対値は参考である。Mac mini での再計測は要対応とする
- 採否の判定は **要判断** である。撤退基準には該当するが、借用データ版の効果を別の設計（例えば `Node` の型は変えず、呼び出し側のデータを複製しない構築 API だけを足す）で得る可否は、別のイシューの対象である

### 6.8 T1-1（直書き）の撤退基準との照合（#4233）

- 撤退基準は「木構築込みに対する高速化が 1.5 倍未満なら、本実装は見送る」である。主系列 `writer` の倍率（`with_tree / writer`）は rows1k で 1.331（範囲 1.272〜1.341）、rows10k で 1.327（範囲 1.291〜1.335）で、全ランが 1.5 倍を下回る。**撤退基準に該当する**。補系列 `writer_fmt`（行ごとの割り当てを除いた上限側）は rows1k で 1.516（範囲 1.474〜1.532）、rows10k で 1.539（範囲 1.531〜1.586）で、1.5 倍の境界付近にあり、rows1k は一部のランで下回る
- この判定は、並列ラン中（load average 約 9）に比で求めた値であり、固定機での再計測を待つ。木構築込みを sailfish・hypertext の水準（約 0.095 ms）まで縮める幅は、`writer` でも `writer_fmt` でも得られない（§3.13）
- 判定は採用の可否を決めない。T1-1 を本実装にするか、再評価を待つかは **要判断** である
- 本実装にする場合の API 案
  - §3.13 の `HtmlWriter` を core に置く。タグ名・属性名は `&'static str`、テキストと値は常にエスケープし、生 HTML は既存の `raw_html()` のオプトインだけにする
  - 二重化を避けるため、core の `render_into(&Node, &mut String)` を `HtmlWriter::node` に置き換え、`render()` を「容量を見積もった `HtmlWriter` に `node()` を流して `finish()`」にする。要素 API と `Node` 経路が同じ出力プリミティブ（タグ検査・属性ポリシー・エスケープ）を共有し、セキュリティ不変条件の実装が 1 か所に保たれる。`writer_node / render_only` が 1.02 倍であることが、この置き換えで描画のみが遅くならない根拠である
  - 段階的な移行: まず `HtmlWriter` と `node()` を追加して `render()` を載せ替え、次に SSR のホットパス（行・リスト）へ要素 API を適用する
  - 残る論点: SSG、ハイドレーションの束縛点・keyed との接続（束縛点は `Node` 木を前提にしている）、ストリーミング出力、容量ヒント（木が無いと見積もれず `String` の再確保が増える）
- 木構築を避けても得られる倍率が 1.3〜1.5 倍にとどまる主因は、行データの `String` 割り当て（`writer` と `writer_fmt` の差）と、書き出し側の呼び出しコストである。木構築の占有率（約 4 割）が上限であり、描画のみの時間は縮まらない

## 7. 再現手順

- 手順の正は `bench/PROTOCOL.md` である。複数回計測と環境記録は §7、SSR の計測範囲と出力差は §8、境界呼び出し数・割り当て数カウンタは §10（実行は §10.1）、指標定義は §6 を参照する
- SSR・CSR・Rust 勢は §7 の手順例のとおり、5 ラン、全フレームワークをラン単位で交互に計測する。payload は `node bench/payload/measure.mjs` を使う
- docs-site のビルド時間は、環境変数 `FANDHE_DOCS_SITE_TIMINGS=1` を付けて release の `docs-site` を `--out` 付きで実行する。ウォームアップを 1 回行い、5 ラン計測する
- macOS で再現する場合は、§2.4 の差（`mktemp --suffix` の代替、bash 3.2 での連想配列の代替）に注意する
- 今回の計測ドライバー（zsh）と集計スクリプトはリポジトリに入れていない。集計規則は §2.2 のとおりで、PROTOCOL §7 と同一である
- 生データ（PROTOCOL §7 の「全ランの生 JSON 行」）は [`docs/reports/assets/perf-baseline-2026-12/`](assets/perf-baseline-2026-12/) に添付している（ssr-run1〜5.jsonl・csr-run1〜5.jsonl・docs-site-run1〜5.jsonl・payload.jsonl・counters.jsonl の 17 ファイル、計 92,914 バイト）。docs-site-run*.jsonl は元の出力のうち JSON の行だけを残した。除去したのは、csr-run*.jsonl と counters.jsonl の `notes` キーに含まれていた Chrome 実行ファイルの絶対パスで、`/Applications/Google Chrome.app/Contents/MacOS/` を空文字へ置き換えた（`jq` でキーを指定して置換し、他の値は変えていない）。ホスト名・ユーザー名・メールアドレスを含む値は元から無い。quiet.log・events.log・env.txt・実行ログは利用者名やプロセス名を含むため添付しない
- #4234 の計測は `cargo run --release --locked --manifest-path bench/escape-narrow/Cargo.toml` を 5 回実行し、標準出力の JSON 1 行を保存した。集計規則は §2.2 と同じである。XSS コーパスの判定表は `--xss-table` で出せる。添付は `escape-narrow-4234-run1〜5.jsonl` の 5 ファイルで、上の 17 ファイルとは別である。絶対パス・ホスト名・利用者名は含まない
- #4204 の計測は §3.11 の手順で行い、`xtask bench-ssr` の JSON 1 行に案を示す `lto` キーを足して `ssr-lto-4204-run1〜5.jsonl` に保存した（他の添付とは別。絶対パス・ホスト名・利用者名は含まない）。wasm の比較は `CARGO_ENCODED_RUSTFLAGS` で `-Copt-level=s` と `-Cpanic=abort` を渡して行った
- #4233 の計測は `cargo run --release --locked --manifest-path bench/direct-writer/Cargo.toml` を 5 回実行し、各ランで `bench-ssr-sailfish`・`bench-ssr-hypertext`（`bench/ssr-rust/`）も同じ形で実行した。ラン番号ごとに 3 者の順番を回転させ、標準出力の JSON 1 行を保存した。集計規則は §2.2 と同じで、sailfish・hypertext との比は同じラン内の p50 どうしで求める。添付は `direct-writer-4233-run1〜5.jsonl` の 5 ファイル（各 3 行）で、他の添付とは別である。絶対パス・ホスト名・利用者名を含む値が無いことを `grep` で確認した（除去・置換は無い）
- 添付データから集計値を再計算できる。fandhe の SSR rows1k の `p50_ms` は 5 ラン分が 0.1035・0.1031・0.1076・0.1460・0.1111 で、中央値は 0.1076、範囲は 0.1031〜0.1460 となり、§3.1 の表と一致する
- #4235 の時間計測は `cargo run --release --locked --manifest-path bench/node-borrow/Cargo.toml` を 5 回実行し、標準出力の JSON 1 行を保存した。割り当て数は `cargo run --release --locked --manifest-path bench/node-borrow/Cargo.toml --features alloc-counter --bin allocs`（時間は出さない、同一プロセスで 3 回繰り返し一致を `deterministic` に出す）である。添付は `node-borrow-4235-run1〜5.jsonl` と `node-borrow-4235-allocs.jsonl` の 6 ファイルで、絶対パス・ホスト名・利用者名は含まない
