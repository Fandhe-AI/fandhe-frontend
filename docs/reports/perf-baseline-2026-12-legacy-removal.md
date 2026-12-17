# 性能の再ベースライン（2026-12）: 旧経路を削除した後の配布サイズと CSR（§41）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) から分けた節を原文のまま収めている。節番号は元の通し番号のままで、他の節の所在は同ファイルの索引で引く。

## 41. 旧経路を削除した後の配布サイズと CSR の Mac mini 再計測（#4443）

Phase 12（#4411）で旧 `Runtime`（#4478）・旧 keyed 照合経路（#4479）・bench の比較構成 `fandhe-legacy`（#4480）を削除し、テンプレート・examples（#4481）と文書（#4482）を追随させた。その後の main で、配布 wasm のサイズと CSR の速さが削除の前後で悪化していないかを Mac mini で測り直す。製品コード（`crates/*`）・`templates/`・`bench/` は変えていない。§1〜§40 の数値は書き換えていない。§39 の「旧 keyed 照合経路を残す」決定は、#4411（ユーザー判断 2026-12-15）で削除へ置き換わった。

### 41.1 判定ルール（計測前に固定）

計測の前に本節を確定する。計測後に基準は変えない。

**(A) 配布サイズ**

- 判定に使う値は、dist-server の `OUT_DIR/wasm-assets/` にある配布 `.wasm` 1 ファイルの gzip（zlib level 9。`bench/payload/measure.mjs` と同じ設定）
- 合格は、after が before より厳密に小さいこと
- before は `f2e789caa`（wasm-full 0.50.0。配布 wasm の入口は旧 `Runtime`）。after は計測コミット（sha は §41.2 に記す）
- 条件は、両者を同じ機械・同じ展開パス・同じ rustc で、wasm-bindgen-cli 0.2.128 と wasm-opt 116 を使い、新しい展開で順にビルドすること。`wasm-opt -Os` が実際にかかったことをビルドログで確かめる
- 参考値（判定に使わない）は、glue JS と合計の gzip、Brotli（q11・lgwin22）、dist-server 自身の事前圧縮

**(B) CSR の速さ**

- 対象系列は `create_ms`・`update_op_ms`・`clear_ms`・`create_op_ms`・`clear_op_ms`
- 合格は、どの系列も p50 の中央値が §38 の新 API の値から +5% 以内であること。p50 は 0.1 ms 刻みなので、3 桁に丸めて比較した実際の上限は次のとおり

| 系列 | §38 の新 API の p50 | 合格上限 |
|---|---|---|
| create_ms | 6.900 | 7.200（+5% は 7.245） |
| update_op_ms | 0.200 | 0.200 |
| clear_ms | 0.600 | 0.600 |
| create_op_ms | 1.400 | 1.400 |
| clear_op_ms | 0.600 | 0.600 |

**(C) 正しさ**: `rows_ok`・`escape_ok` が全ランで真であること。

**取り方**

- p50 は 5 ランの `p50_ms` の下側中央値（PROTOCOL §7）。`mean_ms` の中央値も併記し、p50 と食い違えば両方を書く。判定は p50 で行う
- 1 ラン = 1 プロセス、25 反復
- やり直してよいのは基盤要因の無効ラン（ブラウザ起動失敗・version 不一致・プロセス異常終了）だけ。結果が不利・境界上であることを理由にやり直さない
- 静かさの規則は §35.3 と同じ（1 分 load average が 3 未満で CPU 20% 以上のプロセスが無い状態が 30 秒おきに 3 回続くまで待つ。1 時点の待ちの上限は 60 分）

**比較の性質**: `fandhe-legacy` を削除したため、CSR は §38 と別セッションの値との比較になる。§38 からの環境の差は制約として記録し、基準は変えない。

**未達時の扱い**: 基準を満たさないものがあっても旧経路は戻さない（ユーザー判断 2026-12-15）。原因の見立てと、追加の高速化 issue の候補を書くだけにし、起票は承認を得てから行う。

### 41.2 計測条件

- 計測コミット（after）は main の `edd3d0bf`（`edd3d0bfee50d58735101a1ed85999e0ca6819f4`。#4478〜#4482 を含む）。配布 wasm の比較元（before）は `f2e789ca`（`f2e789caa52102ca1d7a4872c997232e5b617539`。wasm-full 0.50.0 の時点で、配布 wasm の入口は旧 `Runtime`。入口を `OwnedRuntime` へ切り替えたのは後の `86ad4784f`（#4468）で、旧 `Runtime` が入口だった最後のコミットはその親の `d7b8a3511`（#4469））。どちらも `git archive` の展開を Mac mini の同じ展開パスに順に置き、新しい `CARGO_TARGET_DIR` でビルドした。計測日は 2026-12-17 00:27〜00:47（+0900）
- 計測機は Mac mini（§2 の条件）。M4・10 コア・16 GB、macOS 27.0.1、AC 電源、低電力モード無効、rustc 1.100.0、node v24.21.0、wasm-opt 116、Chrome 155.0.8059.80（`assets/legacy-removal-4443/env.txt`）。wasm-bindgen-cli は bench 用が 0.2.127、dist-server 用が 0.2.128（作業ディレクトリ内へ `--locked` で導入し、PATH をビルドごとに置き分けた）。§38 と同じ機器・版
- 配布ビルドは `cargo build --release --locked -p fandhe-frontend-dist-server`。before・after とも build script の記録に `wasm-stage cache MISS: running wasm-bindgen` と `running wasm-opt -Os (wasm-opt version 116)` があり、`-Os` が実際にかかった。feature 集合は同じ（`WASM_DIST_FEATURES`）
- CSR は `fandhe`（`meta.json` は `api: owned`・version 0.12.0・`wasm_full_version: 0.58.1`・`wasm_opt: 116`）。期待値は計測コミットの `Cargo.toml`（wasm-client 0.12.0・wasm-full 0.58.1）から導いた。bench の dist は 1 回だけビルドし、以後変えていない。sha256（短縮）は wasm `6a4c6366…`・glue `dbffbcc3…`・bootstrap `be57e340…`
- CSR は 5 ランで、1 ラン = 1 プロセス・25 反復。全ランで version と framework 名が期待どおりだった。無効ランは 0 件、基盤要因のやり直しも 0 件（`run-events.log`）

### 41.3 静かさ

- 配布ビルドの前・bench のビルドの前・各ランの前に、1 分 load average が 3 未満で CPU 20% 以上のプロセスが無い状態が 30 秒おきに 3 回続くまで待った。待ちは 3 回（各 180 秒、累計 9 分）で、配布ビルド（before）の前に 1 回（`fseventsd`、70.8%）、ラン 1 の前に 1 回（システム以外のプロセス、26.6%）、ラン 5 の前に 1 回（`fseventsd`、25.2%）。1 時点の待ちは最大 1 回で上限（60 分）に届いていない。他の利用者のプロセスには触れていない
- 各ラン直前の 1 分 load average は 1.07〜1.34、各ラン直後は 1.07〜1.86。値は `quiet.log` を正とする

### 41.4 配布サイズ

dist-server の `OUT_DIR/wasm-assets/` の 2 ファイル。bytes。差は after − before。判定に使う値は `.wasm` の gzip。

| ファイル | 側 | raw | gzip | Brotli |
|---|---|---|---|---|
| `fandhe_frontend_wasm_full_bg.wasm` | before（f2e789ca） | 270,667 | 121,368 | 100,069 |
| `fandhe_frontend_wasm_full_bg.wasm` | after（edd3d0bf） | 250,094 | 113,444 | 93,877 |
| `fandhe_frontend_wasm_full_bg.wasm` | 差 | −20,573 | **−7,924（−6.5%）** | −6,192 |
| `fandhe_frontend_wasm_full.js` | before | 46,710 | 9,198 | 7,573 |
| `fandhe_frontend_wasm_full.js` | after | 44,189 | 8,777 | 7,288 |
| `fandhe_frontend_wasm_full.js` | 差 | −2,521 | −421 | −285 |
| 合計（wasm + js） | 差 | −23,094 | −8,345 | −6,477 |

- sha256（短縮）は before が wasm `6a950964…`・js `9232b2a1…`、after が wasm `671e844e…`・js `909eea9c…`（`dist-wasm-size.txt`）
- dist-server 自身の事前圧縮（`build.rs` の flate2 level 9）の出力は測っていない（未検証）。`bundle_size.rs` の `total_gzip_bytes` も取っていない

### 41.5 CSR

表は 5 ランの `p50_ms` の下側中央値（範囲）、`p95_ms` の中央値、`mean_ms` の中央値。差は今回 − §38 の新 API（別セッション）。

| 系列 | §38 p50 | 今回 p50（範囲） | 今回 p95 | 今回 mean | p50 差 | mean 差（§38 mean 比） |
|---|---|---|---|---|---|---|
| create_ms | 6.900 | 6.800（6.600〜7.400） | 7.800 | 7.016 | −0.100（−1.4%） | +0.068（+1.0%） |
| update_ms | 1.700 | 1.600（1.600〜1.700） | 1.900 | 1.680 | −0.100（−5.9%） | +0.020（+1.2%） |
| clear_ms | 0.600 | 0.600（0.500〜0.600） | 0.600 | 0.544 | 0.000（0.0%） | −0.024（−4.2%） |
| create_op_ms | 1.400 | 1.400（1.400〜1.500） | 1.600 | 1.440 | 0.000（0.0%） | +0.028（+2.0%） |
| update_op_ms | 0.200 | 0.200（0.100〜0.200） | 0.200 | 0.160 | 0.000（0.0%） | 0.000（0.0%） |
| clear_op_ms | 0.600 | 0.500（0.500〜0.500） | 0.600 | 0.532 | −0.100（−16.7%） | −0.016（−2.9%） |
| create_layout_ms（参考） | 5.300 | 5.200（5.200〜5.900） | 6.600 | 5.564 | −0.100（−1.9%） | +0.004（+0.1%） |
| update_layout_ms（参考） | 1.500 | 1.500（1.500〜1.600） | 1.800 | 1.516 | 0.000（0.0%） | +0.008（+0.5%） |

ラン別の `p50_ms`（ラン 1〜5 の順）。

| 系列 | 今回 |
|---|---|
| create_ms | 6.8, 6.7, 7.4, 6.8, 6.6 |
| create_op_ms | 1.4, 1.5, 1.5, 1.4, 1.4 |
| update_op_ms | 0.2, 0.2, 0.2, 0.1, 0.2 |
| clear_op_ms | 0.5, 0.5, 0.5, 0.5, 0.5 |

- p50 と `mean_ms` の向きが食い違うのは create_ms・update_ms・create_op_ms（p50 は同じか小さく、mean は +1〜2% 大きい）と、参考系列の create_layout_ms（p50 −0.100、mean +0.004）・update_layout_ms（p50 0.000、mean +0.008）。差はどれも判定の余裕に収まる。ラン 3 の create_ms（7.4 ms）は外れ値で、前後に異常は無い（load average 1.24〜1.86、無効ランの条件に当たらないためやり直していない）
- bench の payload（`fandhe`、bytes。参考。判定に使わない）

| ファイル | raw | gzip | Brotli | §38.5 の gzip | gzip 差 |
|---|---|---|---|---|---|
| bootstrap.js | 421 | 204 | 150 | 204 | 0 |
| fandhe_bench.js | 11,747 | 3,841 | 3,342 | 3,440 | +401 |
| fandhe_bench_bg.wasm | 117,823 | 51,038 | 42,733 | 28,888 | +22,150 |
| 合計 | 129,991 | 55,083 | 46,225 | 32,532 | +22,551 |

### 41.6 判定

| 基準 | 値 | 結果 |
|---|---|---|
| (A) 配布 `.wasm` の gzip が before より小さい | 121,368 → 113,444 B（−7,924 B） | 満たす |
| (B) CSR 5 系列の p50 が §38 の新 API から +5% 以内 | create 6.800（上限 7.200）、update_op 0.200（0.200）、clear 0.600（0.600）、create_op 1.400（1.400）、clear_op 0.500（0.600） | 満たす |
| (C) `rows_ok`・`escape_ok` が全ランで真 | 5 ラン全て真 | 満たす |

- (A) は 7,924 B の余裕がある
- (B) の update_op・create_op は上限ちょうどで、刻みの余裕が無い。create_op はラン別が 1.4, 1.5, 1.5, 1.4, 1.4 で、あと 1 ランが 1.5 なら下側中央値が 1.5 になり基準を超えていた。update_op は 5 ランのうち 4 ランが 0.2 で、`mean_ms` は §38 と同じ 0.160 ms。create は上限まで 4 段（0.4 ms）、clear は上限ちょうど（0.600）、clear_op は 1 段下
- 基準はすべて満たすため、旧経路の削除で配布サイズも CSR の速さも悪化していない

### 41.7 差の理由・未検証・制約

- 配布 wasm の縮小（−7,924 B）の要因は切り分けていない（未検証）。before と after の間（`f2e789caa..edd3d0bf`）には #4444〜#4482 が入り、要因の候補は旧 `Runtime` の削除（#4478）と旧 keyed 照合経路の削除（#4479）のほかに、配布 wasm の入口の `OwnedRuntime` への切り替え（#4468）、外部が付けた属性の除去の撤去（#4469）、wasm-full・wasm-client・core などの実体を変える #4444〜#4447・#4451・#4459〜#4467 がある。縮小を旧経路の削除だけの効果とは言えない
- bench の `fandhe` の wasm は §38.5 より gzip で +22,150 B（raw +54,009 B）大きい。CSR の速さには出ていない。原因は測っていない（未検証）。§38 の計測コミット `e7923bdb` 以降には #4406〜#4482 が入る。#4444〜#4469 で `OwnedRuntime` 側へ移した機能（presence・layout-animation・入れ子の一覧・ハイドレーションなど）が bench の構成へ入った可能性があるが、確かめていない。bench の wasm は配布 wasm とは feature 集合が異なり、判定の対象外
- CSR は §38 と別セッションの値との比較で、同じセッションの基準構成が無い（`fandhe-legacy` を削除したため）。§38 からの環境の差は、macOS・rustc・node・Chrome・wasm-opt・Mac mini の機器が同じで、ビルドの内容（コミット）だけが違う。それでも別セッションの揺れ（§38 の旧 API でも create が 6.5〜6.8 動いた）は含む
- counters（DOM 読み書き回数・割り当て数）・初期化時間・メモリは測っていない。paint を含まない（PROTOCOL §2.2）。P/E コアへの配置は制御していない
- 後続の候補（いずれも未起票。起票は承認を得てから行う）
  - 候補 1: bench の `fandhe` の wasm が §38 から +22 KB（gzip）増えた原因の切り分け（twiggy 等でコミットごとに増分を取る）。配布 wasm の縮小とは別の問題で、bench の構成と配布構成の feature の違いも確かめる
  - 候補 2: create_op・update_op が基準の上限ちょうどなので、余裕を広げる高速化の余地の調査（§36 の工程別計測の再実施）
- 基準を満たさない系列は無く、旧経路を戻す案は書かない（ユーザー判断 2026-12-15）

### 41.8 再現手順・生データ

- 生データは [`docs/reports/assets/legacy-removal-4443/`](assets/legacy-removal-4443/)（`dist-wasm-size.txt`・`csr-fandhe.jsonl`・`payload-fandhe.jsonl`・`quiet.log`・`run-events.log`・`env.txt`・`wasm-sha256.txt`・`meta-fandhe.json`・`aggregate.txt`・`README.txt`）。`csr-fandhe.jsonl` は `notes` から Chrome 実行ファイルのパスを除いた
- 配布 wasm の手順は、各コミットを新しい展開に置き、PATH の先頭に wasm-bindgen-cli 0.2.128 と wasm-opt 116 を置いて `cargo build --release --locked -p fandhe-frontend-dist-server` を実行し、`OUT_DIR/wasm-assets/` の 2 ファイルを `bench/payload/lib/sizes.mjs` と同じ設定で測る
- CSR の手順は `(cd bench/csr && npm ci --ignore-scripts)`、`bash bench/csr/fandhe/build.sh`、`node bench/payload/measure.mjs --framework fandhe`、`node bench/csr/run_csr.mjs --framework fandhe`（5 回）
- 計測ドライバー（静かさの確認・ランの回し方）と集計スクリプトは §35.9 と同じくリポジトリへ入れていない

判定: 基準を満たす
