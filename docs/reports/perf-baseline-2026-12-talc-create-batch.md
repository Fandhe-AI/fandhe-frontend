# 性能の再ベースライン（2026-12）: talc と create の 1 回呼び出し化（§28）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) から分けた節を原文のまま収めている。節番号は元の通し番号のままで、他の節の所在は同ファイルの索引で引く。

## 28. talc と create の 1 回呼び出し化の Mac mini 計測（#4347）

§21（create の 1 回呼び出し化）と `docs/ci/wasm-allocator-adoption-evaluation.md` の再評価節（talc）は、どちらも Mac mini ではない `Mac16,6` の高負荷下（load average 18〜28）でしか測っていなかった。本節は標準計測機の Mac mini で 4 構成を交互に測り直した結果である。製品コード（`crates/*`）は変えていない。変えたのは `bench/` のスパイク用スクリプトとパッチだけである。§1〜§27 の数値は書き換えていない。

### 28.1 計測条件

- 計測コミット（BASE）は `c752fb5c`（`c752fb5c20e23e502e245d4eeb9dc5503a6ffe38`）。計測日は 2026-12-13 23:12 〜 2026-12-14 02:10（+0900）
- 計測機は Mac mini（§2 の条件）。M4・10 コア・16 GB、macOS 27.0.1、AC 電源、rustc 1.100.0、node v24.21.0、wasm-bindgen 0.2.127、wasm-opt 116、Chrome 155.0.8059.80（`assets/talc-create-batch-4347/env.txt`）
- 構成は 4 つ。いずれも BASE を同じ展開パスでビルドした
  - 基準（`dlmalloc`）: パッチなし
  - `talc`: `talc::wasm::WasmDynamicTalc`（`talc.patch`）
  - `talc-claim`: `WasmGrowAndClaim`（`talc.patch` + `talc-claim.patch`）
  - `create-batch`: create の行生成を JS 1 回の呼び出しにまとめる（`create-batch.patch`）
- 基準の一本化: `talc-alloc/spike.sh` の `dlmalloc` と `create-batch/spike.sh` の `base` は、wasm（`03e54845…`）・glue・bootstrap の sha256 が完全に一致した。以降は 1 つの基準として扱う
- `create-batch.patch` は #4325 で `create_items_from_template` が変わり BASE に当たらなくなったため付け直した。`data-key` の書き込みは main と同じ「`getAttributeNode` で取った `Attr` への `value` 代入」に揃え、測るのは 1 回呼び出し化の効果だけにした。失敗時（例外・型違い・要素数違い）に空配列を返し Rust 側が個別生成へフォールバックする点は §21.1 のまま。snippet は `innerHTML`・`outerHTML`・`insertAdjacentHTML`・`document.write`・`createContextualFragment`・`DOMParser` を使わない（grep で 0 件）。`Attr.value:set` は counters の計数対象外のため、DOM 書き込みの数え方は基準と揃う
- 両 `spike.sh` の BASE を `c752fb5c` に更新し、展開先を `${SPIKE_TMPDIR}/work` に統一した。BASE の更新で `bench/wasm-sections.mjs` が必要になったため、アーカイブ対象へ足した
- 各ラウンドで 4 構成を 1 ランずつ測った。ラウンド k の順序は 4 構成を k−1 だけ回転させた並びで、構成が 4 つのためラウンド 5 はラウンド 1 と同じ並びになる。1 ランは `run_csr.mjs --framework fandhe` の 1 プロセス（各系列 25 反復）。`meta.json` の version が想定の `+spike-<構成>` であること、`rows_ok`・`escape_ok` が真であることを各ランで確かめた。無効ランは 0 件で、やり直しは発生していない
- payload（gzip・Brotli）は構成ごとに 1 回、counters は基準と create-batch の 2 構成で `run_counters.mjs --framework fandhe` と `--stages` を 1 回測った

### 28.2 判定ルール（計測前に固定）

- 集計: 5 ランの `p50_ms` の下側中央値（PROTOCOL §7）。範囲は 5 ランの `p50_ms` の最小〜最大、p95 は 5 ランの `p95_ms` の中央値。各ランの `mean_ms` の中央値を併記する。p50 は 0.1 ms 刻みのため、update_op のように 0.5 ms 前後の系列では 1 段が 20% になる
- talc・talc-claim: 合計 gzip が基準より小さく、かつ create・update・clear の total と create_op・update_op・clear_op の 6 系列がどれも基準比 +5% を超えないとき「基準を満たす」。`mean_ms` 中央値でも同じ判定を出し、p50 と食い違うときは両方を書く。満たしても採否は人の承認（#4348）で決める
- create-batch: create total の p50 中央値が基準より小さく、かつ 5 ランの p50 範囲が基準の範囲と重ならない（端点が一致したら重なる）とき「基準を満たす」。payload の増加は判定に使わない

### 28.3 静かさ

- 開始前・各ラウンドの前・各ランの前に、1 分 load average が 3 未満で CPU 20% 以上のプロセスが無い状態が 30 秒おきに 3 回続くまで待った（ビルドの前も同じ）。他の利用者のビルドと索引処理（`mds_stores` 等）が断続的に動いており、待ちは 48 回（各 180 秒）、累計で約 2.4 時間だった。待ちの間の最大 load average は 19.0。他の利用者のプロセスには触れていない
- 待ちを抜けた後の各ラン直前の 1 分 load average は 0.87〜2.32（中央値 1.20、20 回）。各ラン直後は 0.88〜4.14（20 回）
- 各ラウンドの前の load average は 1.38・1.07・1.18・1.01・1.18。各ラウンド後は 1.14・2.22・0.88・1.40・1.24
- 値は `quiet.log` を正とする。閾値を超えたプロセスのコマンド名と CPU% だけを残し、ユーザー名・PID・パスは記録していない

### 28.4 CSR

fandhe の CSR（ms）。p50 は 5 ランの中央値（範囲）、差は基準比。

| 系列 | 構成 | p50 中央値（範囲） | p95 中央値 | `mean_ms` 中央値 | p50 差 | `mean_ms` 差 |
|------|------|--------------------|-----------|------------------|--------|--------------|
| create | 基準 | 6.9（6.6〜7.5） | 7.4 | 6.916 | — | — |
| create | talc | 7.5（6.7〜7.7） | 8.1 | 7.588 | +8.7% | +9.7% |
| create | talc-claim | 6.8（6.7〜7.9） | 8.4 | 7.016 | −1.4% | +1.4% |
| create | create-batch | 6.6（6.2〜7.0） | 8.0 | 6.800 | −4.3% | −1.7% |
| update | 基準 | 2.2（2.0〜2.6） | 2.7 | 2.236 | — | — |
| update | talc | 2.4（2.2〜2.6） | 2.9 | 2.560 | +9.1% | +14.5% |
| update | talc-claim | 2.1（2.1〜2.5） | 2.5 | 2.180 | −4.5% | −2.5% |
| update | create-batch | 2.1（2.1〜2.8） | 2.7 | 2.216 | −4.5% | −0.9% |
| clear | 基準 | 0.7（0.7〜0.7） | 0.9 | 0.736 | — | — |
| clear | talc | 0.7（0.6〜0.8） | 0.9 | 0.740 | ±0% | +0.5% |
| clear | talc-claim | 0.7（0.7〜0.8） | 0.8 | 0.696 | ±0% | −5.4% |
| clear | create-batch | 0.7（0.7〜0.9） | 0.9 | 0.728 | ±0% | −1.1% |
| create_op | 基準 | 1.4（1.3〜1.6） | 1.7 | 1.408 | — | — |
| create_op | talc | 1.5（1.4〜1.7） | 1.8 | 1.588 | +7.1% | +12.8% |
| create_op | talc-claim | 1.4（1.4〜1.8） | 1.7 | 1.452 | ±0% | +3.1% |
| create_op | create-batch | 1.0（1.0〜1.1） | 1.2 | 1.036 | −28.6% | −26.4% |
| update_op | 基準 | 0.5（0.5〜0.7） | 0.7 | 0.568 | — | — |
| update_op | talc | 0.6（0.6〜0.6） | 0.8 | 0.652 | +20.0% | +14.8% |
| update_op | talc-claim | 0.6（0.5〜0.6） | 0.7 | 0.572 | +20.0% | +0.7% |
| update_op | create-batch | 0.6（0.5〜0.7） | 0.8 | 0.588 | +20.0% | +3.5% |
| clear_op | 基準 | 0.7（0.7〜0.7） | 0.9 | 0.716 | — | — |
| clear_op | talc | 0.7（0.6〜0.7） | 0.8 | 0.704 | ±0% | −1.7% |
| clear_op | talc-claim | 0.7（0.7〜0.7） | 0.8 | 0.680 | ±0% | −5.0% |
| clear_op | create-batch | 0.7（0.7〜0.8） | 0.8 | 0.708 | ±0% | −1.1% |

- 各ランの値は `assets/talc-create-batch-4347/aggregate.txt` にある
- update_op の p50 差 +20% は 0.5 → 0.6 ms の 1 段である。`mean_ms` では基準比 +0.7%（talc-claim）・+3.5%（create-batch）・+14.8%（talc）になる
- talc の create は、ラウンド 1〜3 が 7.7・7.7・7.5 ms、ラウンド 4〜5 が 6.7・6.7 ms と二群に分かれた。基準はラウンド順に 7.5・6.9・6.7・6.9・6.6 ms。時間帯による揺れか構成の差かは、この 5 ランでは切り分けられない

### 28.5 payload

gzip / Brotli の bytes。合計は bootstrap（gzip 204 / Brotli 150）を含む。

| 構成 | glue JS | wasm | snippet | 合計 gzip | 合計 Brotli | gzip 差 | Brotli 差 |
|------|---------|------|---------|-----------|-------------|---------|-----------|
| 基準 | 2,966 / 2,615 | 43,039 / 35,100 | なし | 46,209 | 37,865 | — | — |
| talc | 2,966 / 2,615 | 40,341 / 33,205 | なし | 43,511 | 35,970 | −2,698（−5.8%） | −1,895（−5.0%） |
| talc-claim | 2,966 / 2,615 | 40,275 / 33,251 | なし | 43,445 | 36,016 | −2,764（−6.0%） | −1,849（−4.9%） |
| create-batch | 3,126 / 2,757 | 43,052 / 35,181 | 400 / 345 | 46,782 | 38,433 | +573（+1.2%） | +568（+1.5%） |

基準の wasm は §27 の `99870b6e` の値（gzip 42,899）より 140 B 大きい。`99870b6e` から BASE までの差分は docs/reports・テンプレートの Cargo.lock と cli の版数（ルート Cargo.lock の cli 項目を含む）だけで、CSR wasm の依存グラフには入らないため、差は一時パスでのビルドの差による。比較は本節の基準に対してだけ行う。

### 28.6 counters

| 操作 | 項目 | 基準 | create-batch |
|------|------|------|--------------|
| create | DOM 呼び出し（読み出し / 書き込み / 生成） | 20 / 3,006 / 1,005 | 20 / 3,006 / 1,005 |
| create | allocs / bytes | 10,046 / 744,420 | 10,049 / 998,259 |
| update | DOM 呼び出し（読み出し / 書き込み） | 2,213 / 100 | 2,213 / 100 |
| update | allocs / bytes | 9,937 / 572,322 | 9,937 / 572,322 |
| clear | DOM 呼び出し（読み出し / 書き込み） | 14 / 1 | 14 / 1 |
| clear | allocs / bytes | 24 / 25,122 | 24 / 25,122 |

- `deterministic`・`rows_ok`・`escape_ok`・`stage_sum_matches` はすべて真
- create-batch の create の DOM 呼び出し数が基準と同じなのは、JS 内の呼び出しも数えるためである（§21.5）。境界を越える回数の削減を示す指標ではない。create の bytes が +253,839 B 増えるのは、行の文字列と終端位置の配列を wasm 側で組み立てて渡すため
- talc と talc-claim は実測していない。`alloc-counter` feature と排他で、counters ビルドでは talc の `#[global_allocator]` が cfg で外れ、基準と同じコードになる。割り当て要求数・DOM 呼び出し数は global allocator の差で変わらないため、基準と同値として扱う

### 28.7 判定

- talc: 基準を満たさない
  - 合計 gzip は −2,698 B で条件 1 を満たす
  - 条件 2 は、p50 で create +8.7%・update +9.1%・create_op +7.1%・update_op +20.0%（1 段）が +5% を超える。`mean_ms` でも create +9.7%・update +14.5%・create_op +12.8%・update_op +14.8% が超える。p50 と `mean_ms` の結論は一致する
- talc-claim: p50 では基準を満たさず、`mean_ms` では満たす（食い違う）
  - 合計 gzip は −2,764 B で条件 1 を満たす
  - p50 では update_op が +20.0%（0.5 → 0.6 ms の 1 段）で +5% を超える。ほかの 5 系列は −4.5〜±0% で超えない
  - `mean_ms` では 6 系列が −5.4〜+3.1% で、すべて +5% 以内
  - どちらを採るかは後から選ばない。差の大きさは量子化の 1 段にとどまり、基準側の update_op の範囲（0.5〜0.7）も talc-claim の値（0.5〜0.6）を含む。判断材料として両方を人（#4348）へ渡す
- 依存追加を伴うため、満たす・満たさないにかかわらず採否は人の承認で決める。本節は採否を決めない
- create-batch: 基準を満たさない
  - create total の p50 中央値は 6.6 ms で基準 6.9 ms より小さく、条件 1 を満たす
  - 5 ランの p50 範囲は 6.2〜7.0 ms で、基準の 6.6〜7.5 ms と重なるため条件 2 を満たさない。`mean_ms` の差は −1.7%
  - create_op は 1.4 → 1.0 ms（−28.6%、範囲 1.3〜1.6 に対し 1.0〜1.1 で重ならない）と一貫して短くなる。total は layout flush（約 6 ms）が支配的で、差が範囲に埋もれる
  - payload は gzip +573 B（+1.2%）。判定には使わない
  - よって #4349（製品化）に進む前提の「create total の改善」は、この 5 ランでは示せていない

### 28.8 未検証・制約

- 非 ASCII の UTF-16 オフセットは未検証（ベンチのラベルが ASCII のみ。§21.5 から継続）
- メモリ使用量・初期化時間（`run_load.mjs`）は未計測
- 各構成 5 ランで、range が 0.1〜1.0 ms 刻みの量子化に近い。talc の create の二群（§28.4）のような時間帯の揺れを、追加ランでは確かめていない
- 通常の `bench/csr/fandhe/build.sh` の成果物との sha256 照合は行っていない（一時パスでのビルドの差は §28.5 の注のとおり）
- 計測機では `bench/csr/dist` を通常版へ戻していない（専用の作業ディレクトリのため、リポジトリ側の `dist` は変わらない）

### 28.9 再現手順・生データ

- 生データ: [`docs/reports/assets/talc-create-batch-4347/`](assets/talc-create-batch-4347/)（`csr-<構成>.jsonl`・`payload-<構成>.jsonl`・`counters-*.jsonl`・`quiet.log`・`run-events.log`・`env.txt`・`wasm-sha256.txt`・`aggregate.txt`・`README.txt`）。`csr-*`・`counters*` は、従来どおり `notes` から Chrome 実行ファイルのパスを除いた
- 手順: `(cd bench/csr && npm ci --ignore-scripts)` のあと、`SPIKE_TMPDIR=<専用ディレクトリ>` を指定して `bash bench/talc-alloc/spike.sh build`・`bash bench/create-batch/spike.sh build`・`BENCH_ALLOC_COUNTER=1 bash bench/create-batch/spike.sh build` を実行する。構成の切り替えは `spike.sh use <構成>`、計測は `node bench/csr/run_csr.mjs --framework fandhe`・`node bench/payload/measure.mjs --framework fandhe`・`node bench/csr/run_counters.mjs --framework fandhe [--stages]`
- 計測ドライバーと集計スクリプトは §2.4・§27 と同じくリポジトリへ入れていない

