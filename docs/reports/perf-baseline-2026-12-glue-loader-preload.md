# 性能の再ベースライン（2026-12）: glue の読み込み・wasm-bindgen 0.2.130・preload・fmt 呼び出し元（§23〜§26）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) から分けた節を原文のまま収めている。節番号は元の通し番号のままで、他の節の所在は同ファイルの索引で引く。

## 23. glue の既定 URL 解決と ArrayBuffer 経由の読み込みを省く自前ローダーの計測（#4323）

製品コードは変えず、`--omit-default-module-path` と自前ローダーが glue と payload をどれだけ減らすかを測った。結論は「採用しない」である。

### 23.1 採用基準（計測前に固定）

- 採用候補は B と D だけである。C は glue の後加工（生成物へ `export` を足す）が要るため、数値によらず採用しない。C は「後加工してでも削れる上限」を示す
- B または D の合計 gzip の減少が A 比で 100 B 未満なら採用しない
- D が 100 B 以上減っても、bundle 化の効果（C0 との差）を除いたローダー変更分が 100 B 未満なら採用しない。同期 instantiate の制約や、初期化時間の悪化が交互計測で一貫して見えた場合も採用しない

### 23.2 構成

| ID | 内容 |
|----|------|
| A | 現行。glue と bootstrap を個別に esbuild で minify |
| B | A に `--omit-default-module-path` を付け、bootstrap から `init({ module_or_path: new URL("fandhe_bench_bg.wasm", import.meta.url) })` を呼ぶ |
| C | glue へ `export { __wbg_get_imports, __wbg_finalize_init }` を追記し（`c-glue.diff`）、bootstrap で `instantiateStreaming(fetch(url), __wbg_get_imports())` を直接呼ぶ。bootstrap と glue を esbuild の `--bundle --minify` で 1 本にする |
| C0 | C の対照。後加工なしで、A と同じ `init()` のまま bundle しただけ |
| D | B の flag を付け、`initSync({ module: await WebAssembly.compileStreaming(fetch(url)) })` を呼ぶ。bundle して未使用の `__wbg_init`・`__wbg_load` を tree-shake させる |

- wasm は全構成で同じ（A の wasm-opt 済み）。wasm-bindgen 直後の wasm の sha256 は全構成で一致した（`wasm-sha256.txt`）
- minify 後の出力の grep（`checks.txt`）で、C・D は `arrayBuffer`・`expectedResponseType` が消え、D は `instantiateStreaming` も消えていた。B は glue から `import.meta.url` が消えて bootstrap 側へ移った。A・B・C0 は `arrayBuffer` が 1 件残る
- DOM へ書き込む API は使っていない

### 23.3 payload（gzip / Brotli、bytes）

| 構成 | glue | bootstrap | wasm | 合計 gzip | 合計 Brotli | gzip 差 | Brotli 差 |
|------|------|-----------|------|-----------|-------------|---------|-----------|
| A | 2,966 / 2,615 | 204 / 150 | 43,285 / 35,369 | 46,455 | 38,134 | 基準 | 基準 |
| B | 2,937 / 2,596 | 245 / 207 | 同上 | 46,467 | 38,172 | +12 | +38 |
| C | なし（bundle） | 2,459 / 2,193 | 同上 | 45,744 | 37,562 | −711 | −572 |
| C0 | なし（bundle） | 2,973 / 2,608 | 同上 | 46,258 | 37,977 | −197 | −157 |
| D | なし（bundle） | 2,595 / 2,303 | 同上 | 45,880 | 37,672 | −575 | −462 |

- B は glue が 29 B 減る一方、bootstrap が 41 B 増え、合計では 12 B 増えた。flag で消える既定 URL の `if` は 1 つで、`__wbg_load` の ArrayBuffer 後戻りと `initSync` は残る
- C0 の −197 B は bundle 化だけの効果（import・export の接続コードの除去）である
- D − C0 は gzip −378 B、Brotli −305 B。これが ArrayBuffer 後戻りと `__wbg_init` の tree-shake の効果である
- C − D は gzip −136 B。後加工で `initSync` の分も落とせるが、後加工が要る

### 23.4 初期化までの時間

`window.__bench` が揃うまでのナビゲーション開始からの時間（ms）。新しい context で 1 ナビゲーションずつ、20 回の中央値を 1 ランとし、7 ランを構成ごとに交互に回した。

| 構成 | ready 中央値（範囲） | instantiate 近似 中央値 |
|------|---------------------|------------------------|
| A | 12.9（12.8〜18.7） | 0.9 |
| B | 13.5（12.1〜14.0） | 0.9 |
| C | 12.4（12.1〜14.6） | 0.9 |
| C0 | 12.2（11.8〜13.3） | 0.8 |
| D | 11.9（11.4〜12.9） | 0.9 |

範囲は重なるが、bundle した構成（C・C0・D）は A より 0.5〜1 ms 程度低い傾向にある（D は 7 ラン中 7 ランで A より速い）。D と C0 の差、つまりローダー変更そのものの効果は一貫しない。悪化が一貫していないため §23.1 の不採用条件の判定は変わらない。loadavg は 10〜15 で、PROTOCOL の閾値（3）を大きく超えた。絶対値は参考である。各構成で `create()` を 1 回呼び、1,000 行になることを確かめた。

### 23.5 判定

採用しない。

- B は合計が 12 B 増え、基準（100 B 以上の減少）に届かない。公開の flag だけで済むが、効果はない
- C は後加工（glue への export 追記）が要り、wasm-bindgen の版ごとに識別子の存在を確かめる追従が要る。上限値として −711 B（gzip）だけを残す
- D は基準の数値は満たす（−575 B、C0 を除いても −378 B）が、削減の源泉は bundler による tree-shake である。製品の配布経路（`fw new` のテンプレート、dist-server の `build.rs`）は npm 非依存（REQ-12）で bundler を持たない。bundle なしの D は、B と同じく ArrayBuffer 後戻りのコードが glue に残るため、削減は B の程度にとどまる（この構成そのものは測っていない）。bench だけに効く最適化を製品へ持ち込む根拠にはならない
- B の flag を付けると、引数なしの `init()` がすべて壊れる。テンプレート 4 組・examples・dist-server の `build.rs`・xtask の smoke に影響する。効果のない B のために入れない
- 配信が `application/wasm` を返さないと、ArrayBuffer 後戻りのない構成（C・D）は初期化に失敗する（黙って遅い経路へ落ちない）。bench の harness と dist-server は `application/wasm` を返す

### 23.6 未検証・制約

- Mac mini（PROTOCOL §7）での計測は未実施。人手の要対応
- bundle なしの D、`--target deno` の glue、`run_csr.mjs` による B・D の create/update/clear の非退行確認は未実施
- 本計測の wasm は `bench/csr/fandhe/build.sh` を一時パスで実行したもので、通常のビルドと wasm の絶対サイズがわずかに異なり得る。差だけを読む

### 23.7 再現手順・生データ

- PATH へ wasm-bindgen-cli 0.2.127 と wasm-opt 116 を置き、`bash bench/glue-loader/spike.sh build` → `spike.sh use <A|B|C|C0|D>` → `node bench/payload/measure.mjs --framework fandhe`。初期化時間は `node bench/glue-loader/init_time.mjs --runs 7 --out <jsonl>`（`BENCH_CHROMIUM` で chrome を指定）。計測後は `bench/csr/fandhe/build.sh` で通常版へ戻す
- 生データ: `docs/reports/assets/glue-loader-spike-4323/`（`README.txt` に各ファイルの説明）

## 24. wasm-bindgen 0.2.130（externref 固定スロット）の損益（#4324）

- 結論: 見送り。pin は変えない。fandhe の payload が増え、境界呼び出しの減少は確認できない。時間は差が出ず、`crates/*` は変えていない

### 24.1 比較条件

- before は bench の lock 0.2.127（製品の root lock は 0.2.128）、after は 0.2.130（js-sys / web-sys 0.3.107、wasm-bindgen-futures 0.4.80）。差は 3 リリースにまたがる
- 上流 0.2.130 は、reference types 有効時に `static_string` と予約値（`undefined` / `null` / `true` / `false`）を `externref` テーブルの固定スロットへ置く。before の glue も `__wbindgen_externrefs` を使っており、経路自体は既に externref である。after は固定スロットの初期化が足される
- wasm-bindgen-cli は 0.2.127 と 0.2.130 を一時 root へ導入し、wasm-opt は 116（pin）を使った。`syn` は lock 上 2.0.119 から 3.0.10 へ動き、`once_cell` は外れる
- 採用基準: payload が悪化せず、時間に範囲を超える悪化が無いこと。payload が増えるなら、境界呼び出しの減少で相殺できること

### 24.2 payload（gzip、B）

| 構成 | before | after | 差 |
|------|--------|-------|----|
| fandhe（glue 2,966 → 3,011 / wasm 43,357 → 43,682） | 46,527 | 46,897 | +370（+0.8%） |
| fandhe-thin | 16,934 | 16,898 | -36 |
| leptos（参考。bench lock は同時に 0.2.130 へ上げた） | 41,677 | 41,745 | +68 |

- Brotli 合計は fandhe 38,171 → 38,441（+270）、fandhe-thin 14,321 → 14,306（-15）
- `bundle_size`（wasm-full、REQ-11、上限 200,000 B）は 130,521 → 131,417 B（+896、+0.7%）。上限内。この行だけ root workspace のテストなので、before は root lock の 0.2.128、after は root を一時的に 0.2.130 へ上げた値で、上の表（bench lock 0.2.127 起点）とは起点の版が異なる

### 24.3 境界呼び出し（`BENCH_ALLOC_COUNTER=1`、fandhe）

- create 4,031 / update 2,313 / clear 15 の DOM 呼び出しと、割り当て回数・バイト数は before / after で完全に一致した。計数対象は DOM API であり、定数文字列と予約値の受け渡しが減っても、この指標には現れない

### 24.4 時間（参考値）

- fandhe を before / after 交互に 7 ラン（`run_csr.mjs`、各 25 iters）。p50 の中央値と範囲（ms）は次のとおりで、両版の範囲は重なる

| 操作 | before | after |
|------|--------|-------|
| create | 7.20（7.00〜7.40） | 7.20（7.10〜7.40） |
| update | 2.30（2.20〜2.60） | 2.40（2.20〜2.70） |
| clear | 0.70（0.70〜0.70） | 0.70（0.60〜0.80） |

- 計測機は Mac16,6 で PROTOCOL §7 の Mac mini ではなく、loadavg は 11〜18 だった（静かさ条件 < 3 を満たさない）。時間は未検証で、差が無いという読みも参考にとどまる

### 24.5 判定

- fandhe の payload が +0.8% 増え、境界呼び出しの減少も時間の改善も確認できない。効果を示せないため、版の一括更新は見送る。fandhe-thin の -36 B は決定的な実差で、無視できる大きさ
- 再評価: 上流が固定スロットの対象を広げる、または Mac mini の静かな環境で時間の改善が立証できたとき

### 24.6 再現・生データ

- 基準の BASE は `1cd9df3c`（main）。計測用の変更はコミットへ含めず、一時的な作業コピーだけで行った
- 再現: BASE の bench lock（0.2.127）で `bench/csr/fandhe` / `bench/csr/fandhe-thin` をビルドして `node bench/payload/measure.mjs` で before を取る。次に bench の lock を `cargo update -p wasm-bindgen --precise 0.2.130`（js-sys / web-sys / wasm-bindgen-futures も連動）で上げ、wasm-bindgen-cli 0.2.130 でビルドし直して after を取る
- 生データ（`docs/reports/assets/` 配下）は置いていない。数値は本節の表が唯一の記録

## 25. wasm の取得を JS 評価と並行にする preload（#4322）

### 25.1 変更

- `templates/embed/embed.html`・`templates/app/static/embed.html`（と cli 同梱コピー）・`bench/csr/fandhe/index.html` の `<head>` に、glue の `modulepreload` と wasm の `preload`（`as="fetch"` / `type="application/wasm"` / `crossorigin`）を追加した。`crossorigin` は glue の既定 `init()` が `fetch`（cors）で取得するのに合わせるための必須属性で、外すと要求が一致せず二重取得になる。
- dist-server は HTML 本文を変えず、hydrate script を参照する 200 の HTML ページに `Link` 応答ヘッダを付ける。URL は論理パス（`/static/wasm/...`）のまま出す。ハッシュ付き URL に書き換わると glue 内の `_bg.wasm` の解決と一致せず二重取得になるため。wasm を出荷しないビルドでは出さない。`page_shell`（SSR と SSG 共通）は変えない。
- 計測は `bench/csr/run_load.mjs`（PROTOCOL §2.4）。

### 25.2 結果

Google Chrome 158.0.8127.108（headless、`BENCH_CHROMIUM` で指定）で `bench/csr/run_load.mjs --framework fandhe --reps 10` を、`index.html` の preload あり・なしで交互に 3 ラン実行した（ビルドは `BENCH_SKIP_WASM_OPT=1`。取得順序の検証が目的で wasm-opt の有無に依存しないため。wasm-bindgen-cli は Cargo.lock の 0.2.127）。各値は 10 反復の p50 を 3 ランぶん並べたもの（ms）。

| シナリオ | preload | `wasm_fetch_start_ms` | `wasm_start_minus_js_end_ms` | `init_ms` | initiator | `wasm_requests_max` |
|---|---|---|---|---|---|---|
| rtt0 | あり | 3.1 / 3.2 / 3.1 | -3.6 / -3.6 / -4.2 | 12.6 / 11.7 / 12.7 | `link` | 1 |
| rtt0 | なし | 10.8 / 11.4 / 14.9 | 0.8 / 0.8 / 0.9 | 12.6 / 12.8 / 16.6 | `fetch` | 1 |
| rtt100 | あり | 104.0 / 104.3 / 104.5 | -107.0 / -106.1 / -105.7 | 212.8 / 213.1 / 213.6 | `link` | 1 |
| rtt100 | なし | 316.5 / 317.3 / 316.5 | 0.9 / 1.1 / 0.9 | 422.9 / 424.2 / 422.1 | `fetch` | 1 |

- 受入基準 1: preload ありでは wasm の取得開始が JS の受信完了より前（`wasm_start_minus_js_end_ms` が負）で、なしでは JS 受信完了の直後（正）。取得開始は rtt100 で約 317 ms から約 104 ms へ前倒しされ、`init_ms` は約 423 ms から約 213 ms へ短縮した（loopback の rtt0 は差がノイズに埋もれる）。
- 受入基準 2: 全ラン・全シナリオで `wasm_requests_max` が 1（CDP の要求数）で、二重取得はない。initiator が `link` なので preload の要求が使われている。
- 二重取得の判定は `wasm_requests_max` が担う。Chrome の preload 未使用警告は load の数秒後に出て、本計測は初期化検知で context を閉じるため警告を捕まえられない。このため `preload_unused_warnings` は指標から外した。
- 未検証: dist-server の `Link` 応答ヘッダの `rel=modulepreload` がブラウザで効くか（wasm を埋め込んだ dist-server ビルドでの実測は未実施）。効かない場合は wasm の `rel=preload` だけを残す。

再現手順:

```
bench/csr/fandhe/build.sh
BENCH_CHROMIUM=<chrome のパス> node bench/csr/run_load.mjs --framework fandhe --reps 10
```

preload なしは `bench/csr/dist/fandhe/index.html` から 2 つの `<link>` を除いて同じコマンドを実行する。

### 25.3 対象外

- `examples/interactive-view-transitions/static/embed.html`、`bench/csr/fandhe-thin/index.html`、`bench/jfb/fandhe` の HTML。
- 103 Early Hints。
- `run_load.mjs` の `make bench-cross` への組み込み。

## 26. fmt の呼び出し元の削減（#4317）

親ツリー #4181 の Phase 7。fmt と hashbrown の単相化を減らす候補のうち、本節では fmt 側（ベンチアプリの id 文字列化と、製品の `format!`）を試験した。

### 26.1 計測条件

- base: origin/main `b4c62c55`。機種: Apple Silicon の macOS、Google Chrome（システム）、wasm-bindgen 0.2.127・wasm-opt 116（`--locked` で一時ディレクトリへ導入、pin どおり）
- payload は `bash bench/csr/fandhe/build.sh` + `node bench/payload/measure.mjs --framework fandhe`。時間は `run_csr.mjs` 3 ラン（各 25 iteration）。counters は `run_counters.mjs --stages`
- 生データは `assets/perf-rebaseline-2026-12e/` の `*-4317-*`・`payload-4317.log`

### 26.2 候補ごとの結果

| 候補 | 内容 | 合計 gzip | 差 | 採否 |
|------|------|-----------|-----|------|
| base | - | 46,340 B | - | - |
| P1（製品） | wasm-client の `format!` 3 か所と `bool::to_string` を `push_str` 連結へ | 46,340 B | 0 B | 不採用（ベンチの wasm に入っておらず効果なし） |
| B1（ベンチアプリ） | 行 id の `to_string`・`format!` を手書き 10 進変換へ | 46,109 B | −231 B | 採用 |

- 製品側の差は 0 B、ベンチアプリ側の差は −231 B（wasm gzip 43,234 → 43,003 B）である。製品側の変更が無いため、クレートの version は変えていない（ベンチアプリは `publish = false`）
- 出力はバイト一致を確認した（`u32::MAX` を含む 8 値で `to_string`・`format!` と比較。ベンチ crate は wasm 専用で native の `cargo test` が通らないため、同一コードを単体の rustc でも検証した）。`run_csr.mjs` の `rows_ok`・`escape_ok` は true

### 26.3 時間と counters

- p50（create / update / clear）: base 7.5〜7.6 / 2.5〜2.7 / 0.7〜0.8 ms、採用後 7.5〜7.9 / 2.4〜2.5 / 0.7〜0.8 ms。揺れの範囲で、悪化はない
- DOM 呼び出し数は前後で完全に一致した。割り当ては create の rows 段が 116,000 → 72,890 B に減り、他の項目は不変である。label は update の ` !!!` 追記で再確保しないよう 4 バイトの余白を持たせた

### 26.4 試験していない候補（未検証）

- hashbrown の単相化（`HashMap<String, Node>`・`FxStrMap` の値型の統一など）は本節では試験していない。変更が大きく、既存の keyed_apply のテストへの影響が大きいため、別の変更として扱う
- twiggy での呼び出し元の分類（`Formatter::pad` の出所を含む）は未実施である。製品側の `format!` が bench の wasm に入っていないことは、P1 の差が 0 B であることから確認した
- `bundle_size`（REQ-11）での P1 の効果は未計測である
- 上記 2 件（hashbrown の単相化・twiggy での `Formatter::pad` の呼び出し元特定）は #4317 の「やること」のうち本変更の対象外で、本変更は #4317 の部分対応（`Refs`）である。後続の追跡先 Issue は起票未了（起票は承認待ち）で、承認後に番号を本節へ追記する

