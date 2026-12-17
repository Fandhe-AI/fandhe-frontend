# 性能の再ベースライン（2026-12）: 初期の計測結果（SSR・CSR・境界呼び出し・payload・docs-site）（§3 導入〜§3.8）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) から分けた節を原文のまま収めている。節番号は元の通し番号のままで、他の節の所在は同ファイルの索引で引く。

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

write は `CharacterData.data:set` の 100 回である。create・clear の工程別の内訳は §3.9 を参照する。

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

##### demo feature 分離後の参考値（#4256）

`demo` を既定 off の feature へ分離した（wasm-thin 0.3.0）。chromium・wasm-opt・esbuild を使う §3.7.2 の正式手順による再計測は未実施（未計測）。参考として `cargo build --release --target wasm32-unknown-unknown -p fandhe-frontend-wasm-thin` の cdylib を `gzip -9` した値のみ記す（手順が §3.7.2 と異なる）。

| 構成 | gzip -9（B） |
|---|---|
| 既定（demo off、エクスポートなし） | 294 |
| `--features demo` | 40,475 |

既定構成の cdylib はエクスポートを持たないため、利用者アプリ側の glue・wasm には `demo` の 3 エクスポートが含まれない。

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

