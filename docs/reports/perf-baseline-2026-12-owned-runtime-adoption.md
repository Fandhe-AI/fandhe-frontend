# 性能の再ベースライン（2026-12）: create を詰めた新 CSR ランタイムの計測・旧経路の扱い・フック費用（§38〜§40）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) から分けた節を原文のまま収めている。節番号は元の通し番号のままで、他の節の所在は同ファイルの索引で引く。

## 38. create を詰めた新しい CSR ランタイムの Mac mini 再計測と採否判定（#4399）

§37（#4398、PR #4405）で create の費用を削った main を、§35（#4378）と同じ手順・同じ基準で Mac mini 上で計測し直した。新 API `fandhe`（`OwnedRuntime`、opt-in feature `owned-dom`）と旧 API `fandhe-legacy` を同じセッションの中で測り、既定へ切り替えるか（#4400 以降を進めるか）の判定に使う。製品コード（`crates/*`）・`templates/`・`bench/` は変えていない。§1〜§37 の数値は書き換えていない。

### 38.1 計測条件

- 計測コミットは main の `e7923bdb`（`e7923bdb72ae82642af4a99eb04b57e1351e5890`。#4405 を含む）。`git archive` で取り出したものを Mac mini の同じ展開パスに置き、2 構成を 1 回ずつビルドして、以後 dist を変えていない。計測日は 2026-12-14 21:20〜21:55（+0900）
- 計測機は Mac mini（§2 の条件）。M4・10 コア・16 GB、macOS 27.0.1、AC 電源、低電力モード無効、rustc 1.100.0、node v24.21.0、wasm-bindgen 0.2.127、wasm-opt 116、Chrome 155.0.8059.80（`assets/owned-runtime-4399/env.txt`）。§35 と同じ機器・版
- 構成は 2 つ。`fandhe` は新 API（`meta.json` は `api: owned`・`wasm_full_version: 0.49.27`）、`fandhe-legacy` は旧 API（`api: legacy`）。version はどちらも wasm-client の 0.11.10、`wasm_opt` は 116。期待値は計測コミットの `Cargo.toml`（wasm-client 0.11.10・wasm-full 0.49.27）から導き、§35 の値は流用していない
- sha256（短縮）: fandhe の wasm `c24b22d1…`・glue `e0011c84…`・bootstrap `be57e340…`、fandhe-legacy の wasm `f6cff752…`・glue `54a0e2df…`・bootstrap `be57e340…`（`wasm-sha256.txt`）
- CSR は 5 ラウンドで、ラウンド k の構成順は (fandhe-legacy, fandhe) を k−1 回転した並び（奇数ラウンドは fandhe-legacy が先）。1 ラン = 1 プロセスで、25 反復
- 全 10 ランで version と framework 名が期待どおりで、`rows_ok`・`escape_ok` は両構成とも全ランで真だった。無効ランは 0 件、基盤要因のやり直しも 0 件（`run-events.log`）

### 38.2 判定ルール（計測前に固定）

§35.2 の 4 基準をそのまま使い、計測前に変えていない。次の 4 つをすべて満たすとき「採用」とする。

- (A) 新 API の wasm の gzip が旧 API より 4,096 B 以上小さく、かつ glue・bootstrap を含む合計 gzip でも小さい
- (B) 新 API の `update_op_ms` の p50 中央値が 0.2 ms 以下
- (C) `create_ms`・`clear_ms`・`create_op_ms`・`clear_op_ms` の p50 中央値が、どれも旧 API 比 +5% 以内
- (D) `rows_ok`・`escape_ok` が全ランで真

- p50 は 5 ランの `p50_ms` の下側中央値（PROTOCOL §7）で、3 桁に丸めてから比較する。`mean_ms` の中央値も併記し、食い違えば両方を書く。採否は p50 で決める
- 基準値は同じセッションの旧 API で、§35〜§37 の数値は流用していない
- やり直してよいのは基盤要因の無効ラン（ブラウザ起動失敗・version 不一致・プロセス異常終了）だけとし、結果が不利・境界上であることを理由にやり直さない。静かさの規則は §35.3 と同じで、§36.1 の常駐プロセス除外へは切り替えていない

### 38.3 静かさ

- 開始前・ビルド前・各ラウンドの前・各ランの前に、1 分 load average が 3 未満で CPU 20% 以上のプロセスが無い状態が 30 秒おきに 3 回続くまで待った。待ちは 6 回（各 180 秒、累計 18 分）で、ラウンド 2 の前に 1 回（システム以外のプロセス、61.3%）、ラウンド 3 の前・ラウンド 3 の fandhe の前・ラウンド 4 の前・ラウンド 5 の前・ラウンド 5 の fandhe の前に各 1 回（`fseventsd`）。1 時点の待ちは最大 1 回で上限（60 分）に届いていない。他の利用者のプロセスには触れていない
- 待ちを抜けた後の各ラン直前の 1 分 load average は 1.09〜1.33、各ラン直後は 1.12〜1.56
- 値は `quiet.log` を正とする

### 38.4 CSR の比較

表は 5 ランの `p50_ms` の下側中央値（範囲）、`p95_ms` の中央値、`mean_ms` の中央値。差は新 API − 旧 API。参考列に §35 の新 API の p50（別セッション、#4405 より前）を並べる。判定には使わない。

| 系列 | 旧 API p50（範囲） | 新 API p50（範囲） | 旧 p95 | 新 p95 | 旧 mean | 新 mean | p50 差 | mean 差 | 参考: §35 新 API p50 |
|---|---|---|---|---|---|---|---|---|---|
| create_ms | 6.600（6.500〜6.800） | 6.900（6.700〜6.900） | 7.100 | 7.800 | 6.752 | 6.948 | +0.300（+4.5%） | +0.196（+2.9%） | 6.800 |
| update_ms | 2.100（2.000〜2.100） | 1.700（1.600〜1.700） | 2.400 | 1.900 | 2.116 | 1.660 | −0.400（−19.0%） | −0.456（−21.6%） | 1.700 |
| clear_ms | 0.700（0.700〜0.700） | 0.600（0.600〜0.600） | 0.800 | 0.600 | 0.720 | 0.568 | −0.100（−14.3%） | −0.152（−21.1%） | 0.600 |
| create_op_ms | 1.400（1.300〜1.400） | 1.400（1.300〜1.400） | 1.600 | 1.600 | 1.384 | 1.412 | 0.000（0.0%） | +0.028（+2.0%） | 1.500 |
| update_op_ms | 0.600（0.500〜0.600） | 0.200（0.100〜0.200） | 0.700 | 0.200 | 0.580 | 0.160 | −0.400（−66.7%） | −0.420（−72.4%） | 0.200 |
| clear_op_ms | 0.700（0.600〜0.700） | 0.600（0.500〜0.600） | 0.800 | 0.600 | 0.692 | 0.548 | −0.100（−14.3%） | −0.144（−20.8%） | 0.500 |
| create_layout_ms（参考） | 5.200（5.100〜5.300） | 5.300（5.200〜5.400） | 5.800 | 6.400 | 5.368 | 5.560 | +0.100（+1.9%） | +0.192（+3.6%） | 5.300 |
| update_layout_ms（参考） | 1.500（1.500〜1.500） | 1.500（1.400〜1.500） | 1.700 | 1.700 | 1.548 | 1.508 | 0.000（0.0%） | −0.040（−2.6%） | 1.500 |
| clear_layout_ms（参考） | 0.000 | 0.000 | 0.100 | 0.100 | 0.024 | 0.016 | 0.000 | −0.008 | 0.000 |

ラン別の値（`p50_ms`、ラウンド 1〜5 の順。mean のラン別は `aggregate.txt`）。

| 系列 | 旧 API | 新 API |
|---|---|---|
| create_ms | 6.6, 6.6, 6.6, 6.5, 6.8 | 6.9, 6.9, 6.7, 6.8, 6.9 |
| create_op_ms | 1.4, 1.4, 1.4, 1.3, 1.4 | 1.3, 1.4, 1.4, 1.4, 1.4 |
| update_op_ms | 0.5, 0.6, 0.5, 0.6, 0.6 | 0.2, 0.1, 0.1, 0.2, 0.2 |
| clear_op_ms | 0.7, 0.6, 0.7, 0.7, 0.7 | 0.6, 0.5, 0.5, 0.6, 0.6 |

- create_op の p50 は新旧とも 1.4 ms で並び、差は 0.0%（`mean_ms` は +0.028 ms、+2.0%）。§35 の +15.4%（1.3 → 1.5）から差が消えた。旧 API 側が §35 の 1.3 から 1.4 になっており、新 API の 1.5 → 1.4 と合わせて差が縮んでいる。別セッションの値なので原因の切り分けは参考にとどめる
- create の total は +0.3 ms（+4.5%）で、`mean_ms` は +0.196 ms（+2.9%）。create の total の大半は共通の create_layout_ms（約 5.2〜5.3 ms）で、新 API は create_layout も +0.1 ms 大きい。新 API の create は 5 ランすべてで旧 API 以上（範囲は 6.7〜6.9 対 6.5〜6.8 で重なる）
- update・clear・update_op・clear_op は新 API が速い（update_op −66.7%、clear_op −14.3%）。p50 と `mean_ms` の向きは全系列で一致し、食い違いは無い
- 新 API の create の p95 は 7.8 ms（旧 API は 7.1 ms）で、§35（8.0 対 6.8）より差が縮んだ

### 38.5 payload

gzip / Brotli の bytes。合計は bootstrap を含む。

| 構成 | ファイル | raw | gzip | Brotli |
|---|---|---|---|---|
| fandhe-legacy | bootstrap.js | 421 | 204 | 150 |
| fandhe-legacy | fandhe_bench.js | 8,347 | 2,965 | 2,612 |
| fandhe-legacy | fandhe_bench_bg.wasm | 94,552 | 40,717 | 33,748 |
| fandhe-legacy | 合計 | 103,320 | 43,886 | 36,510 |
| fandhe | bootstrap.js | 421 | 204 | 150 |
| fandhe | fandhe_bench.js | 10,349 | 3,440 | 3,000 |
| fandhe | fandhe_bench_bg.wasm | 63,814 | 28,888 | 24,450 |
| fandhe | 合計 | 74,584 | 32,532 | 27,600 |

- 差（新 − 旧）は wasm の gzip −11,829 B・Brotli −9,298 B、合計の gzip −11,354 B・Brotli −8,910 B。glue は +475 B（gzip）増えた
- §35 の新 API からの変化は、wasm の gzip が +929 B（27,959 → 28,888）、合計の gzip が +931 B（31,601 → 32,532）。#4405 の変更で新 API の wasm が増えた。旧 API の wasm gzip は −118 B（40,835 → 40,717）。どちらも別セッションのビルドどうしの値で、判定には使わない

### 38.6 判定

| 基準 | 値 | 結果 |
|---|---|---|
| (A) wasm gzip −4,096 B 以上、合計 gzip も小さい | wasm −11,829 B、合計 −11,354 B | 満たす |
| (B) 新 API の update_op p50 ≤ 0.2 ms | 0.200 ms（mean 0.160 ms） | 満たす |
| (C) create・clear の total と op の p50 が旧 API 比 +5% 以内 | create +4.5%、clear −14.3%、create_op 0.0%、clear_op −14.3% | 満たす |
| (D) `rows_ok`・`escape_ok` が全ランで真 | 両構成 10 ラン全て真 | 満たす |

- 4 基準すべてを満たすため「採用」とする
- (B) は基準の上限（0.2 ms）ちょうどで、刻みの余裕は無い。5 ランの p50 は 0.2, 0.1, 0.1, 0.2, 0.2 で、`mean_ms` は 0.160 ms
- (C) の create は +4.5% で、基準（+5%）まで 0.5 ポイントしか余裕が無い。p50 は 0.1 ms 刻みで、6.6 に対し 6.9 は +0.3 ms の 3 段差である。あと 1 段（7.0 ms）で基準を超える。`mean_ms` は +2.9% で、こちらは余裕がある。基準どおり p50 で決める
- (C) の create_op は p50 で差が消えたが、`mean_ms` は +2.0% で新 API が僅かに大きい

### 38.7 差の理由・未検証・制約

- create_op の差が消えた理由は、#4405 が束縛点の解決の共有接頭辞走査と `strip_dangerous_attrs` の `hasAttributes()` 前置判定を入れたことによる見立て（未検証）。§35 と本節は別セッションで、旧 API 側も 1.3 → 1.4 と動いているため、#4405 単独の効果の大きさは本計測からは言えない
- 工程別の再計測（`bench/owned-stage-timing`）は本 issue の受け入れ条件外で、BASE が古いため実施していない（未検証）。create の total が旧 API より約 0.3 ms 大きい内訳（`create_layout_ms` の +0.1 ms を含む）は切り分けていない
- 新 API の wasm は #4405 で §35 より gzip +929 B 増えた。どの変更が支配的かは確かめていない
- mount は最初の `bench_*` 呼び出しで遅延して行うため、`run_load.mjs` の初期化時間の計測からは外れる。新 API の初期化費用は本節の数値に含まれない
- 更新ごとの `strip_dangerous_attrs` を含む計測である
- 本計測は `--framework fandhe` が opt-in の `owned-dom` ランタイムを測っている。既定の切り替えは #4400 で行う
- counters（DOM 読み書き回数・割り当て数）・初期化時間・メモリは測っていない。paint を含まない（PROTOCOL §2.2）。P/E コアへの配置は制御していない
- 属性を持つ行での `strip` 前置判定の費用、URL 属性の `checked` の費用は測っていない

### 38.8 再現手順・生データ

- 生データは [`docs/reports/assets/owned-runtime-4399/`](assets/owned-runtime-4399/)（`csr-fandhe.jsonl`・`csr-fandhe-legacy.jsonl`・`payload-fandhe.jsonl`・`payload-fandhe-legacy.jsonl`・`quiet.log`・`run-events.log`・`env.txt`・`wasm-sha256.txt`・`meta-*.json`・`aggregate.txt`・`README.txt`）。`csr-*.jsonl` は `notes` から Chrome 実行ファイルのパスを除いた
- 手順は `(cd bench/csr && npm ci --ignore-scripts)`、`bash bench/csr/fandhe/build.sh`、`BENCH_FANDHE_API=legacy bash bench/csr/fandhe/build.sh`、`node bench/payload/measure.mjs --framework <fandhe|fandhe-legacy>`、`node bench/csr/run_csr.mjs --framework <fandhe|fandhe-legacy>`
- 計測ドライバー（5 ラウンド・静かさの確認）と集計スクリプトは §35.9 と同じくリポジトリへ入れていない

判定: 採用

## 39. 旧 keyed 照合経路の扱いと配布サイズの差分（#4402）

- 決定: 旧 keyed 照合経路（wasm-client の `apply_keyed_list*` 系）は削除しない。`Runtime`（既定 on の layout-animation・stagger・drag-gesture・presence 配線、dist-server の配布 WASM、`bench/jfb/fandhe`）がこの経路を feature ゲートなしで呼び、`OwnedRuntime` は `events::wire_events` 以外を配線せず `AppState` も `OwnedView` を持たないため。移行の手引き §1・§2 の約束も維持する。理由・撤去の前提条件・追跡先（未起票、起票にはユーザー承認が要る）は `docs/design/csr-dom-ownership-model.md` の「追補: #4402 の決定」を正とする。
- 変更範囲: `crates/` は不変で、bench 側は「#4402 で撤去する」という注記を残す理由と撤去条件へ書き換えただけ（コメントのみ）。`bench/csr/fandhe` は wasm32 向けに既定構成と `legacy-api,alloc-counter` 構成の両方で `cargo build --release --locked` が通ることを確認した。
- wasm gzip の差分: 0 B の見込み（ビルド入力が同一のため）。dist ビルド（`build.sh`）は手元の wasm-bindgen-cli が 0.2.128 で Cargo.lock の 0.2.127 と不一致のため停止し、sha256・raw・gzip・Brotli の実測は未検証。
- 参考値（今回の差分ではない）: §38.5 の旧 API の wasm gzip 40,717 B と新 API の 28,888 B の差は、旧経路を製品から外せた場合の上限の目安。
- CSR bench の測り直し: 製品コードが不変のため行っていない（未検証）。
- 再現: `bash bench/csr/fandhe/build.sh` と `BENCH_FANDHE_API=legacy bash bench/csr/fandhe/build.sh` のあと、`node bench/payload/measure.mjs --framework fandhe` と `--framework fandhe-legacy`（wasm-bindgen-cli 0.2.127 が前提）。

## 40. 一覧の更新前後のフックの費用（#4424）

- 変更: `OwnedRuntime` の反映に、全領域の更新の前後で呼ぶ crate 内専用のフックを足した。要否は mount 時に 1 回だけ作る表（`MotionPlan`）で決め、opt-in の無い領域では更新ごとの DOM 呼び出しと割り当てを足さない（`Vec::new()` の空の控えと `is_empty` の判定だけ）。
- feature を切った構成: `layout-animation`・`presence`・`stagger`・`drag-gesture` のすべてが無効ならモジュールは `cfg` で入らず、呼び出しは中身の無いスタブ（`owned_dom` の `no_hooks`、フィールドを持たない型と空の `#[inline(always)]` メソッド）になる。契約は `crates/wasm-full/tests/owned_list_hooks_contract.rs` が固定する。
- 計測: wasm の raw・gzip・sha256 の比較と、feature 有効・opt-in なしでの create / update / clear の前後比較は未検証（手元の wasm-bindgen-cli が Cargo.lock の版と一致せず `bench/csr/fandhe/build.sh` が使えない。Mac mini でも未実施）。
- 手順: `bash bench/csr/fandhe/build.sh` を `origin/main` と本変更で行い wasm の sha256 が一致することを確かめる。feature を足す構成は追跡ファイルを変えない一時コピーで 4 つを足してビルドし、`node bench/csr/run_csr.mjs --framework fandhe` を交互に走らせる。

