# 性能の再ベースライン（2026-12）: DOM 所有権モデルのスパイクと新 CSR ランタイムへの移行（§34〜§35）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) から分けた節を原文のまま収めている。節番号は元の通し番号のままで、他の節の所在は同ファイルの索引で引く。

## 34. DOM 所有権モデルのスパイクの Mac mini 計測と採否判定（#4368）

決定記録 `docs/design/csr-dom-ownership-model.md` が採用した「コンパイル時テンプレート + DOM 所有権 + 前回キー列差分」へ進むかを、手書きスパイク `bench/owned-dom/`（#4367）と現行の `bench/csr/fandhe` を同じ条件で Mac mini 上で比べて判定した。製品コード（`crates/*`）・`templates/`・`bench/` は変えていない。§1〜§33 の数値は書き換えていない。

### 34.1 計測条件

- 計測コミット（BASE）は `301d15d3`（`301d15d3eee81510a4cf20c5822cddca37ea88f5`）。計測日は 2026-12-14 10:59〜11:17（+0900）
- 計測機は Mac mini（§2 の条件）。M4・10 コア・16 GB、macOS 27.0.1、AC 電源、低電力モード無効、rustc 1.100.0、node v24.21.0、wasm-bindgen 0.2.127、wasm-opt 116、Chrome 155.0.8059.80（`assets/owned-dom-4368/env.txt`）
- 構成は 2 つ。`fandhe` は `bench/csr/fandhe`（version 0.11.4）、`owned-dom` は `bench/owned-dom`（version 0.1.0）。BASE を同じ展開パスで 1 回ずつビルドし、以後 dist を変えていない。両 `meta.json` の `wasm_opt` は 116。両 `Cargo.lock` の wasm-bindgen は 0.2.127、`[profile.release]`（opt-level "s"・lto・codegen-units 1・panic abort・strip debuginfo）は一致している
- sha256（短縮）: fandhe の wasm `93d0eb8b…`・glue `622a63cb…`・bootstrap `be57e340…`、owned-dom の wasm `8d701da2…`・glue `4eebe042…`・bootstrap `676f6b77…`（`wasm-sha256.txt`）
- CSR は 5 ラウンドで、ラウンド k の構成順は (fandhe, owned-dom) を k−1 回転した並び（奇数ラウンドは fandhe が先）。1 ラン = 1 プロセスで、25 反復。owned-dom の全 5 ランに `--extra-ops` を付けた。追加操作は create・update・clear の 25 反復が終わった後に同じページで走るため、判定系列には影響しない。fandhe は swap・remove・select を持たないので付けていない
- 全 10 ランで version と framework 名が期待どおりで、`rows_ok`・`escape_ok` は両構成とも全ランで真だった。無効ランは 0 件、基盤要因のやり直しも 0 件（`run-events.log`）

### 34.2 判定ルール（計測前に固定）

次の 4 つをすべて満たすとき「採用」とする。

- (A) wasm の gzip が fandhe より 4,096 B 以上小さく、かつ glue・bootstrap を含む合計 gzip でも小さい
- (B) owned-dom の `update_op_ms` の p50 中央値が 0.2 ms 以下
- (C) `create_ms`・`clear_ms`・`create_op_ms`・`clear_op_ms` の p50 中央値が、どれも fandhe 比 +5% を超えない
- (D) `rows_ok`・`escape_ok` が全ランで真

- p50 は 5 ランの `p50_ms` の下側中央値（PROTOCOL §7、`floor(0.5*(N-1))` 番目）。`mean_ms` の中央値も併記し、採否は p50 で決める
- 基準値は同じセッションで測った fandhe の値で、§31・§32・§33 の数値は流用していない
- `run_csr` の p50 は約 0.1 ms 刻みに量子化される。clear 0.7→0.8 ms は +14% のように 1 段で (C) が不合格になり得るが、それでも p50 で決める。(B) の 0.2 ms も同じ刻みの p50 で判定する
- 偽の `rows_ok`・`escape_ok` が 1 件でもあれば (D) 不合格とし、合格するまで測り直さない。やり直すのは出力 JSON が得られない基盤要因に限る

### 34.3 静かさ

- 開始前・ビルド前・各ラウンドの前・各ランの前に、1 分 load average が 3 未満で CPU 20% 以上のプロセスが無い状態が 30 秒おきに 3 回続くまで待った。待ちは 4 回（各 180 秒、累計 12 分）で、ビルド前に 3 回（他の利用者のビルドと索引処理）、ラウンド 1 の owned-dom の前に 1 回（`fseventsd`）。待ちの間の最大 load average は 21.45。他の利用者のプロセスには触れていない
- 待ちを抜けた後の各ラン直前の 1 分 load average は 1.30〜1.64。各ラン直後は 1.28〜1.64
- 値は `quiet.log` を正とする。閾値を超えたプロセスのコマンド名と CPU% だけを残し、ユーザー名・PID・パスは記録していない

### 34.4 CSR の比較

表は 5 ランの `p50_ms` の下側中央値（範囲）、`p95_ms` の中央値、`mean_ms` の中央値。差は owned-dom − fandhe。

| 系列 | fandhe p50（範囲） | owned-dom p50（範囲） | fandhe p95 | owned-dom p95 | fandhe mean | owned-dom mean | p50 差 | mean 差 |
|---|---|---|---|---|---|---|---|---|
| create_ms | 6.600（6.500〜6.700） | 6.600（6.500〜6.800） | 7.600 | 7.600 | 6.836 | 6.820 | 0.000（0.0%） | −0.016（−0.2%） |
| update_ms | 2.200（2.000〜2.200） | 1.600（1.500〜1.600） | 2.600 | 1.800 | 2.196 | 1.584 | −0.600（−27.3%） | −0.612（−27.9%） |
| clear_ms | 0.700（0.700〜0.700） | 0.500（0.500〜0.600） | 0.800 | 0.600 | 0.716 | 0.520 | −0.200（−28.6%） | −0.196（−27.4%） |
| create_op_ms | 1.400（1.400〜1.500） | 1.300（1.200〜1.300） | 1.600 | 1.400 | 1.396 | 1.288 | −0.100（−7.1%） | −0.108（−7.7%） |
| update_op_ms | 0.500（0.500〜0.600） | 0.100（0.100〜0.100） | 0.700 | 0.100 | 0.568 | 0.068 | −0.400（−80.0%） | −0.500（−88.0%） |
| clear_op_ms | 0.700（0.700〜0.700） | 0.500（0.500〜0.600） | 0.800 | 0.600 | 0.704 | 0.508 | −0.200（−28.6%） | −0.196（−27.8%） |
| create_layout_ms（参考） | 5.200（5.200〜5.300） | 5.300（5.300〜5.300） | 6.300 | 6.400 | 5.452 | 5.548 | +0.100（+1.9%） | +0.096（+1.8%） |
| update_layout_ms（参考） | 1.600（1.500〜1.700） | 1.500（1.500〜1.500） | 2.000 | 1.700 | 1.632 | 1.512 | −0.100（−6.2%） | −0.120（−7.4%） |
| clear_layout_ms（参考） | 0.000（0.000〜0.000） | 0.000（0.000〜0.000） | 0.100 | 0.100 | 0.012 | 0.012 | 0.000 | 0.000 |

ラン別の値（`p50_ms`、ラウンド 1〜5 の順。mean はラン別の一覧が `aggregate.txt` にある）。

| 系列 | fandhe | owned-dom |
|---|---|---|
| create_ms | 6.6, 6.7, 6.7, 6.6, 6.5 | 6.8, 6.7, 6.5, 6.6, 6.6 |
| update_op_ms | 0.5, 0.5, 0.6, 0.5, 0.6 | 0.1, 0.1, 0.1, 0.1, 0.1 |
| clear_ms | 0.7, 0.7, 0.7, 0.7, 0.7 | 0.5, 0.6, 0.5, 0.5, 0.5 |

- create の total は両構成とも約 6.6 ms で差が無い。total の大半は共通の create_layout_ms（約 5.2〜5.3 ms）で、スパイクが縮めたのは create_op の 0.1 ms だけである
- p50 と `mean_ms` は全系列で同じ向きで、食い違いは無い

### 34.5 参考: swap・remove・select（owned-dom のみ）

fandhe はこれらの操作を持たないため比較対象は無い。

| 系列 | p50（範囲） | p95 | mean |
|---|---|---|---|
| swap_ms | 0.400（0.300〜0.400） | 0.400 | 0.352 |
| remove_ms | 0.300（0.300〜0.300） | 0.400 | 0.328 |
| select_ms | 0.000（0.000〜0.000） | 0.100 | 0.032 |
| swap_op_ms | 0.000（0.000〜0.000） | 0.100 | 0.036 |
| remove_op_ms | 0.000（0.000〜0.000） | 0.100 | 0.036 |
| select_op_ms | 0.000（0.000〜0.000） | 0.100 | 0.028 |

### 34.6 payload

| 構成 | ファイル | raw | gzip | Brotli |
|---|---|---|---|---|
| fandhe | bootstrap.js | 421 | 204 | 150 |
| fandhe | fandhe_bench.js | 8,347 | 2,965 | 2,610 |
| fandhe | fandhe_bench_bg.wasm | 94,536 | 40,710 | 33,638 |
| fandhe | 合計 | 103,304 | 43,879 | 36,398 |
| owned-dom | bootstrap.js | 395 | 254 | 203 |
| owned-dom | owned_dom.js | 4,861 | 1,844 | 1,617 |
| owned-dom | owned_dom_bg.wasm | 46,285 | 20,546 | 17,244 |
| owned-dom | 合計 | 51,541 | 22,644 | 19,064 |

- 差（owned-dom − fandhe）は wasm の gzip −20,164 B・Brotli −16,394 B、合計の gzip −21,235 B・Brotli −17,334 B

### 34.7 判定

| 基準 | 値 | 結果 |
|---|---|---|
| (A) wasm gzip −4,096 B 以上、合計 gzip も小さい | wasm −20,164 B、合計 −21,235 B | 満たす |
| (B) owned-dom の update_op p50 ≤ 0.2 ms | 0.100 ms（mean 0.068 ms） | 満たす |
| (C) create・clear の total と op の p50 が fandhe 比 +5% 以内 | create 0.0%、clear −28.6%、create_op −7.1%、clear_op −28.6% | 満たす |
| (D) `rows_ok`・`escape_ok` が全ランで真 | 両構成 10 ラン全て真 | 満たす |

- `mean_ms` で判定しても同じ結果で、p50 との食い違いは無い。採否は p50 で決めた。4 基準すべてを満たすため「採用」とする

### 34.8 未検証・制約

- counters（DOM 読み書き回数）・初期化時間・メモリは測っていない。paint を含まない（PROTOCOL §2.2）。P/E コアへの配置は制御していない
- p50 は約 0.1 ms 刻みに量子化されている。(B) の 0.1 ms は刻みの下限に近く、0.2 ms との余裕は 1 段である。`mean_ms` は 0.068 ms だった
- スパイクは手書きで、製品化後のマクロ出力と同一ではない。fandhe は REQ-1 の自己修復・読み戻し・MutationObserver・属性の照合など現行の安全機構を含む経路を測っており、スパイクはそれらを持たない。決定記録が既定から外して opt-in にする方針のため比較は方針どおりだが、payload の差 20 KB の全てが描画モデルの差ではない（機能の差を含む）。製品化後に同じ手順で再計測して差を確認する必要がある
- swap・remove・select は fandhe に対応する操作が無く、比較していない

### 34.9 再現手順・生データ

- 生データは [`docs/reports/assets/owned-dom-4368/`](assets/owned-dom-4368/)（`csr-fandhe.jsonl`・`csr-owned-dom.jsonl`・`payload-fandhe.jsonl`・`payload-owned-dom.jsonl`・`quiet.log`・`run-events.log`・`env.txt`・`wasm-sha256.txt`・`aggregate.txt`・`README.txt`）。`csr-*.jsonl` は `notes` から Chrome 実行ファイルのパスを除いた
- 手順は `(cd bench/csr && npm ci --ignore-scripts)`、`bash bench/csr/fandhe/build.sh`、`bash bench/owned-dom/build.sh`、`node bench/payload/measure.mjs --framework <fandhe|owned-dom>`、`node bench/csr/run_csr.mjs --framework fandhe`、`node bench/csr/run_csr.mjs --framework owned-dom --extra-ops`
- 計測ドライバー（5 ラウンド・静かさの確認）と集計スクリプトは §2.4・§27・§33 と同じくリポジトリへ入れていない

判定: 採用


## 35. bench を新しい CSR ランタイムへ移した Mac mini 計測と採否判定（#4378）

`bench/csr/fandhe` を wasm-full の `OwnedRuntime`（opt-in feature `owned-dom`、#4377）で書き直し、旧 API（`apply_keyed_list` 経路）と同じ条件で Mac mini 上で比べた。旧 API は同じ crate の feature `legacy-api` として残し、`BENCH_FANDHE_API=legacy` でビルドする比較構成 `fandhe-legacy` にした。製品コード（`crates/*`）・`templates/` は変えていない。§1〜§34 の数値は書き換えていない。結果は #4379（既定の切り替え）の採否判定に使う。

### 35.1 計測条件

- 計測コミットは `a3ac7efb`（`a3ac7efb235243a6c10d37f95501e0cd173f7f90`）、base（main）は `61fbe358`（`61fbe358866605917e6f2702934eb522ab4e4c90`）。計測日は 2026-12-14 16:10〜16:38（+0900）
- 計測機は Mac mini（§2 の条件）。M4・10 コア・16 GB、macOS 27.0.1、AC 電源、低電力モード無効、rustc 1.100.0、node v24.21.0、wasm-bindgen 0.2.127、wasm-opt 116、Chrome 155.0.8059.80（`assets/owned-runtime-4378/env.txt`）
- 構成は 2 つ。`fandhe` は新 API（`OwnedRuntime`、`meta.json` は `api: owned`・`wasm_full_version: 0.49.26`）、`fandhe-legacy` は旧 API（`api: legacy`）。version はどちらも wasm-client の 0.11.9、`wasm_opt` は 116。計測コミットを同じ展開パスで 1 回ずつビルドし、以後 dist を変えていない。`[profile.release]` と wasm-bindgen（0.2.127）は両構成で同じ
- sha256（短縮）: fandhe の wasm `28d8fd31…`・glue `cbd1da17…`・bootstrap `be57e340…`、fandhe-legacy の wasm `b925bd89…`・glue `1ec0975c…`・bootstrap `be57e340…`（`wasm-sha256.txt`）
- 健全性の確認: 同じパスでビルドした main（base）の fandhe は wasm `8bf30f28…`・glue `1ec0975c…`・bootstrap `be57e340…`（`wasm-sha256-main.txt`）。fandhe-legacy の glue と bootstrap は main と一致したが、wasm は一致しなかった。旧経路のコードは移しただけ（ロジック不変）だが、モジュール分割と依存の optional 化で最適化の結果が変わったと推定する。原因は確かめていない。fandhe-legacy の wasm gzip（40,835 B）は §34.6 の fandhe（40,710 B）より 125 B 大きい。比較は同じセッションの 2 構成どうしで行い、main の値は判定に使わない
- CSR は 5 ラウンドで、ラウンド k の構成順は (fandhe-legacy, fandhe) を k−1 回転した並び（奇数ラウンドは fandhe-legacy が先）。1 ラン = 1 プロセスで、25 反復
- 全 10 ランで version と framework 名が期待どおりで、`rows_ok`・`escape_ok` は両構成とも全ランで真だった。無効ランは 0 件、基盤要因のやり直しも 0 件（`run-events.log`）

### 35.2 判定ルール（計測前に固定）

次の 4 つをすべて満たすとき「採用」とする。

- (A) 新 API の wasm の gzip が旧 API より 4,096 B 以上小さく、かつ glue・bootstrap を含む合計 gzip でも小さい
- (B) 新 API の `update_op_ms` の p50 中央値が 0.2 ms 以下
- (C) `create_ms`・`clear_ms`・`create_op_ms`・`clear_op_ms` の p50 中央値が、どれも旧 API 比 +5% 以内
- (D) `rows_ok`・`escape_ok` が全ランで真

- p50 は 5 ランの `p50_ms` の下側中央値（PROTOCOL §7）。`mean_ms` の中央値も併記し、食い違えば両方を書く。採否は p50 で決める
- 基準値は同じセッションの旧 API で、§32〜§34 の数値は流用していない
- p50 は約 0.1 ms 刻みに量子化されている。1 段の差（0.1 ms）が小さい系列では 5% を超えうるが、それでも p50 で決める

### 35.3 静かさ

- 開始前・ビルド前・各ラウンドの前・各ランの前に、1 分 load average が 3 未満で CPU 20% 以上のプロセスが無い状態が 30 秒おきに 3 回続くまで待った。待ちは 4 回（各 180 秒、累計 12 分）で、ラウンド 1 の前に 1 回（システム以外のプロセス）、ラウンド 1 の fandhe の前・ラウンド 2 の前・ラウンド 5 の fandhe の前に各 1 回（`fseventsd`）。他の利用者のプロセスには触れていない
- 待ちを抜けた後の各ラン直前の 1 分 load average は 1.09〜1.52、各ラン直後は 1.09〜1.64
- 値は `quiet.log` を正とする

### 35.4 CSR の比較

表は 5 ランの `p50_ms` の下側中央値（範囲）、`p95_ms` の中央値、`mean_ms` の中央値。差は新 API − 旧 API。参考列に §34 のスパイク（owned-dom、別セッションの値）の p50 を並べる。

| 系列 | 旧 API p50（範囲） | 新 API p50（範囲） | 旧 p95 | 新 p95 | 旧 mean | 新 mean | p50 差 | mean 差 | 参考: スパイク p50 |
|---|---|---|---|---|---|---|---|---|---|
| create_ms | 6.600（6.500〜6.600） | 6.800（6.600〜6.800） | 6.800 | 8.000 | 6.656 | 7.032 | +0.200（+3.0%） | +0.376（+5.6%） | 6.600 |
| update_ms | 2.200（2.100〜2.300） | 1.700（1.700〜1.700） | 2.400 | 1.900 | 2.188 | 1.708 | −0.500（−22.7%） | −0.480（−21.9%） | 1.600 |
| clear_ms | 0.700（0.700〜0.700） | 0.600（0.600〜0.600） | 0.800 | 0.700 | 0.692 | 0.580 | −0.100（−14.3%） | −0.112（−16.2%） | 0.500 |
| create_op_ms | 1.300（1.300〜1.400） | 1.500（1.400〜1.500） | 1.500 | 1.600 | 1.352 | 1.464 | +0.200（+15.4%） | +0.112（+8.3%） | 1.300 |
| update_op_ms | 0.600（0.500〜0.600） | 0.200（0.200〜0.200） | 0.700 | 0.300 | 0.580 | 0.180 | −0.400（−66.7%） | −0.400（−69.0%） | 0.100 |
| clear_op_ms | 0.700（0.600〜0.700） | 0.500（0.500〜0.600） | 0.800 | 0.700 | 0.680 | 0.556 | −0.200（−28.6%） | −0.124（−18.2%） | 0.500 |
| create_layout_ms（参考） | 5.200（5.100〜5.200） | 5.300（5.200〜5.300） | 5.400 | 6.600 | 5.308 | 5.580 | +0.100（+1.9%） | +0.272（+5.1%） | 5.300 |
| update_layout_ms（参考） | 1.600（1.500〜1.700） | 1.500（1.500〜1.500） | 1.900 | 1.700 | 1.616 | 1.532 | −0.100（−6.2%） | −0.084（−5.2%） | 1.500 |
| clear_layout_ms（参考） | 0.000 | 0.000 | 0.100 | 0.000 | 0.012 | 0.008 | 0.000 | −0.004 | 0.000 |

ラン別の値（`p50_ms`、ラウンド 1〜5 の順。mean のラン別は `aggregate.txt`）。

| 系列 | 旧 API | 新 API |
|---|---|---|
| create_ms | 6.5, 6.6, 6.5, 6.6, 6.6 | 6.8, 6.7, 6.6, 6.8, 6.8 |
| create_op_ms | 1.3, 1.3, 1.3, 1.3, 1.4 | 1.4, 1.5, 1.5, 1.4, 1.5 |
| update_op_ms | 0.5, 0.6, 0.5, 0.6, 0.6 | 0.2, 0.2, 0.2, 0.2, 0.2 |
| clear_op_ms | 0.7, 0.7, 0.7, 0.6, 0.7 | 0.5, 0.6, 0.5, 0.6, 0.5 |

- update・clear は新 API が速い（update_op −66.7%、clear −14.3%・clear_op −28.6%）。create は新 API が遅く、create_op は +0.2 ms（+15.4%）、create の total は +0.2 ms（+3.0%）。create の total の大半は共通の create_layout_ms（約 5.2〜5.3 ms）で、create_op の差 0.2 ms がそのまま total に出ている
- create_op の差は 5 ランすべてで新 API が 0.1〜0.2 ms 大きい（範囲が重なるのは 1.4 の 1 点だけ）。`mean_ms` の差は +0.112 ms（+8.3%）で、p50 と向きが同じ。p50 と `mean_ms` に食い違いは無い
- 新 API の create の p95 は 8.0 ms（旧 API は 6.8 ms）で、裾が広い

### 35.5 payload

gzip / Brotli の bytes。合計は bootstrap を含む。

| 構成 | ファイル | raw | gzip | Brotli |
|---|---|---|---|---|
| fandhe-legacy | bootstrap.js | 421 | 204 | 150 |
| fandhe-legacy | fandhe_bench.js | 8,347 | 2,965 | 2,611 |
| fandhe-legacy | fandhe_bench_bg.wasm | 94,744 | 40,835 | 33,801 |
| fandhe-legacy | 合計 | 103,512 | 44,004 | 36,562 |
| fandhe | bootstrap.js | 421 | 204 | 150 |
| fandhe | fandhe_bench.js | 10,376 | 3,438 | 3,005 |
| fandhe | fandhe_bench_bg.wasm | 61,657 | 27,959 | 23,601 |
| fandhe | 合計 | 72,454 | 31,601 | 26,756 |

- 差（新 − 旧）は wasm の gzip −12,876 B・Brotli −10,200 B、合計の gzip −12,403 B・Brotli −9,806 B。glue は +473 B（gzip）増えた
- §34.6 のスパイク（wasm gzip 20,546 B）より、新 API の wasm は 7,413 B 大きい

### 35.6 既存値との並び

別セッション（§32 の計測）の値の引用で、判定には使わない。

| FW | 合計 gzip | 合計 Brotli | 出典 |
|---|---|---|---|
| fandhe（新 API） | 31,601 | 26,756 | 本節 |
| fandhe（旧 API） | 44,004 | 36,562 | 本節 |
| leptos | 41,609 | 34,788 | §32.5 |
| vanilla | 570 | 485 | §32.5 |

- 新 API の wasm 構成は、同じ CSR アプリの leptos（gzip 41,609 B）より 10,008 B 小さい。旧 API は leptos より 2,395 B 大きかった
- CSR の p50（ms、§32.3、別セッション）: vanilla は create 5.9・update 6.7・clear 0.5・create_op 0.6・update_op 1.2・clear_op 0.5。新 API は create 6.8・update 1.7・clear 0.6・create_op 1.5・update_op 0.2・clear_op 0.5。leptos の CSR 時間は未計測である（payload のみ）

### 35.7 判定

| 基準 | 値 | 結果 |
|---|---|---|
| (A) wasm gzip −4,096 B 以上、合計 gzip も小さい | wasm −12,876 B、合計 −12,403 B | 満たす |
| (B) 新 API の update_op p50 ≤ 0.2 ms | 0.200 ms（mean 0.180 ms） | 満たす |
| (C) create・clear の total と op の p50 が旧 API 比 +5% 以内 | create +3.0%、clear −14.3%、create_op **+15.4%**、clear_op −28.6% | 満たさない（create_op） |
| (D) `rows_ok`・`escape_ok` が全ランで真 | 両構成 10 ラン全て真 | 満たす |

- (C) は create_op の +0.2 ms（+15.4%）だけが基準を超えた。p50 の刻み 0.1 ms で 1.3 → 1.5 と 2 段動いたことによる。`mean_ms` でも +8.3% で、基準の 5% を超える。向きは p50 と同じ
- (B) は基準の上限（0.2 ms）ちょうどで、刻みの余裕は無い。`mean_ms` は 0.180 ms
- 4 基準のうち 1 つを満たさないため「不採用」とする

### 35.8 差の理由・未検証・制約

- create_op が遅い理由の見立て（未検証）: 新 API は 1,000 行ぶんの `Binding::checked` による値の検証と、更新ごとの `strip_dangerous_attrs`（各行の属性の読み出し。PR #4394 で本計測に含めると決めた費用）を通る。§34 のスパイクはこれらを持たず、create_op は 1.3 ms で旧 API と同じだった。製品の経路はスパイクにない安全機構を持つぶん create が遅い。属性の読み出しの有無を切り分けた計測はしていない
- update・clear が速いのは、前回のキー列との差分で 100 行だけを書き、全行の木の再構築と比較を避けるためで、スパイクと同じ向きである。update_op はスパイク（0.1 ms）より 0.1 ms 遅い
- スパイクとの payload の差（wasm gzip 7,413 B）は、製品経路の安全機構と `wasm-full` 側のコード（`owned_dom` と `events`）を含む。どの部分が支配的かは確かめていない
- mount は最初の `bench_*` 呼び出しで遅延して行うため、`run_load.mjs` の初期化時間の計測からは外れる。新 API の初期化費用は本節の数値に含まれない
- 更新ごとの `strip_dangerous_attrs` を含む計測である
- 既定の切り替え（#4379）の前は、`--framework fandhe` は opt-in の `owned-dom` ランタイムを測っている。不採用の場合、#4379 で既定を戻すまでこの意味が続く
- counters（DOM 読み書き回数・割り当て数）・初期化時間・メモリは測っていない。新 API の工程別カウンタ（`--stages`）は作っていない。paint を含まない（PROTOCOL §2.2）。P/E コアへの配置は制御していない
- 旧 API の wasm は main の fandhe と sha256 が一致しなかった（§35.1）。同じセッションの 2 構成どうしの比較で、判定に影響しない

### 35.9 再現手順・生データ

- 生データは [`docs/reports/assets/owned-runtime-4378/`](assets/owned-runtime-4378/)（`csr-fandhe.jsonl`・`csr-fandhe-legacy.jsonl`・`payload-fandhe.jsonl`・`payload-fandhe-legacy.jsonl`・`quiet.log`・`run-events.log`・`env.txt`・`wasm-sha256.txt`・`wasm-sha256-main.txt`・`meta-*.json`・`aggregate.txt`・`README.txt`）。`csr-*.jsonl` は `notes` から Chrome 実行ファイルのパスを除いた
- 手順は `(cd bench/csr && npm ci --ignore-scripts)`、`bash bench/csr/fandhe/build.sh`、`BENCH_FANDHE_API=legacy bash bench/csr/fandhe/build.sh`、`node bench/payload/measure.mjs --framework <fandhe|fandhe-legacy>`、`node bench/csr/run_csr.mjs --framework <fandhe|fandhe-legacy>`
- 計測ドライバー（5 ラウンド・静かさの確認）と集計スクリプトは §2.4・§27・§33・§34 と同じくリポジトリへ入れていない

判定: 不採用

