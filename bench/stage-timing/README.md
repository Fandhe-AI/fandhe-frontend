# bench/stage-timing

fandhe の CSR ベンチ（`bench/csr/fandhe`）で、create・update・clear の op 時間を段階別に分ける計測専用スパイク（#4366）。
製品コード（`crates/*`）・`templates/` は変えない。結果は `docs/reports/perf-baseline-2026-12-csr-stage-timing.md` §33、生データは `docs/reports/assets/csr-stage-timing-4366/`。

計測対象は `spike.sh` の固定 BASE（`5d754984`）にある旧 keyed 経路（`apply_keyed_list_*`）で、`stage-timing.patch` もこの BASE に当てる。旧経路は現在のツリーから削除済み（#4439）で、本スパイクは #4366 の報告を再現するためだけに使う。新 API の工程別計測は `bench/owned-stage-timing/`（PROTOCOL §10.8）を使う。

## 構成

| ファイル | 役割 |
|---|---|
| `stage-timing.patch` | 固定 BASE のコピーだけに当てる。`wasm-client` に `stage_mark`（`__fwStage.mark` の extern）を足し、`apply_keyed_list_*`・`compose_achieved_children`・ベンチ crate の境界で区間マークを呼ぶ |
| `spike.sh` | `build`: base と timed を同じ展開パスでビルドし `bench/.tmp/stage-timing/` へ置く。`use base`: `bench/csr/dist/fandhe` を base へ差し替える |
| `run.mjs` | playwright ランナー。`--mode plain`（マークなし）・`marks`（区間マークだけ）・`full`（マーク + 全 wasm import の計時） |
| `classify.mjs` | import 名 → 分類（`dom_write` / `dom_read` / `attr_enum` / `boundary_internal` / `observer` / `unclassified`） |
| `aggregate.mjs` | JSONL → 段階別の表（markdown） |

区間は `entry` `rows` `tree` `store_rows` `lookup` `prep_old` `prep_new` `ops` `parent_attrs` `cache` `old_drop` `compose` `commit` `exit`。
反復ごとに区間の合計が `op_ms` に一致する（マークの構成上の恒等式）。

新 API（`OwnedRuntime`）向けの区間・分類は `run.mjs --profile owned` で選び、`bench/owned-stage-timing/` が持つ（#4397）。既定の `--profile legacy` は本スパイクの BASE 用の表である。

## 手順

```bash
(cd bench/csr && npm ci --ignore-scripts)
bash bench/stage-timing/spike.sh build        # pin の wasm-bindgen / wasm-opt が要る
export BENCH_CHROMIUM=<chrome の実行ファイル>
node bench/stage-timing/run.mjs --mode plain --dist bench/.tmp/stage-timing/fandhe-base  --reps 100 --out plain.jsonl
node bench/stage-timing/run.mjs --mode marks --dist bench/.tmp/stage-timing/fandhe-timed --reps 100 --out marks.jsonl
node bench/stage-timing/run.mjs --mode full  --dist bench/.tmp/stage-timing/fandhe-timed --reps 100 --out full.jsonl
node bench/stage-timing/aggregate.mjs --plain plain.jsonl --marks marks.jsonl --full full.jsonl
```

ラウンドごとに 3 構成（と `run_csr.mjs --framework fandhe|vanilla`）を回転させて繰り返し、`aggregate.mjs` はラウンド k の marks と full の対で行を作る。
`spike.sh use base` は `bench/csr/dist/fandhe` を旧経路のビルドに置き換える。計測後は必ず `bash bench/csr/fandhe/build.sh` で現在の `OwnedRuntime` のビルドへ戻す（戻さないと `run_csr.mjs`・`payload/measure.mjs` が旧経路を測る）。
pin の wasm-opt が無い手元では `BENCH_SKIP_WASM_OPT=1` でスモークだけ行い、数値は報告に使わない。

## 読み方と限界

- 照合（Rust のみ）は「marks の区間時間 − full の DOM 時間（ラッパーが記録する no-op 1 回分を回数分差し引いた補正値）」の推定。`createTextNode` での偏りの確認（較正）が 1 から離れるほど幅が広がる
- per-call 計時は約 5 µs 刻みの量子化を受けるため、反復の平均だけを使う。`full` は import の包みで op 時間が増える（`plain` との差が負荷）
- `length`・`get`・`item` は配列・NodeList・NamedNodeMap で区別できず `dom_read` に入る。`attr_enum` は下限
- `stale_update_keys` が空でない経路、paint（PROTOCOL §2.2）、P/E コアの配置は測っていない
- `compose` の旧木 drop は `stale_update_keys` が空の経路だけを `old_drop` に分けている（`compose` の区間マークも else 分岐だけ）。空でない経路では `compose_achieved_children` の処理全体と旧木の drop が `cache` 区間に含まれる（今回の 3 操作はいずれも空の経路を通るので計測値には影響しない）
- 生データを大きくしないため、JSONL は区間 × 分類を反復の合計だけで持つ（`ct_sum`・`cn_sum`）。区間の時間 `t` は反復ごと
