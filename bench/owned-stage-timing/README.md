# bench/owned-stage-timing

新しい CSR ランタイム（`bench/csr/fandhe` の `OwnedRuntime`）の create・update を工程別に測り、`Binding::checked`・`find_slot`・`instantiate` の確保・`apply` の Vec の寄与を切り分ける計測専用スパイク（#4397、#4495、#4502）。
製品コード（`crates/*`）・`templates/`・`bench/csr/fandhe` は変えない。結果は `docs/reports/perf-baseline-2026-12-owned-create-tuning.md` §36（#4397）と `docs/reports/perf-baseline-2026-12-create-update-headroom.md`（#4495、生データは `docs/reports/assets/owned-stage-timing-4495/`）と同報告の「pin の wasm-opt での工程別と C2〜C4 の判定（#4502）」（生データは `docs/reports/assets/owned-stage-timing-4502/`）。

## 構成

| ファイル | 役割 |
|---|---|
| `spike.sh` | 固定 BASE を一時ディレクトリへ展開し、構成ごとにパッチを当てて同じパスでビルドし `bench/.tmp/owned-stage-timing/<構成>/` へ置く。`check` はビルドせず全パッチが BASE に当たるかだけ確かめる。`use base` は dist の `fandhe` を `owned-base` へ差し替える |
| `stage-marks.patch` | `owned-timed`。wasm-client・wasm-full に区間マーク（`__fwStage.mark`）を足す |
| `no-checked.patch` | `owned-nochecked`。core の `bound::check` の検証を外す（安全機構を外す計測専用の構成） |
| `checked-x8.patch` | `owned-checkedx8`。`checked` を 1 回あたり 7 回多く呼ぶ（1 回の費用を傾きで出す） |
| `find-slot-x8.patch` | `owned-findslotx8`。`TemplateInstance::set` の `find_slot` を 1 回あたり 7 回多く呼ぶ（C2 の費用を傾きで出す。安全機構は外さない） |
| `instantiate-alloc-x8.patch` | `owned-allocx8`。`instantiate` で束縛点数ぶんの Vec 3 本と前回値用の String を 7 回多く確保して捨てる（C3 の上限の目安。安全機構は外さない） |
| `vec-x8.patch` | `owned-vecx8`。`TemplateList::apply` の冒頭で、fresh・old_slots・rows 相当の Vec 3 本を 7 回多く確保して捨てる（C4 の判定値。安全機構は外さない） |
| `profile.mjs` | 区間と import 分類の表（`bench/stage-timing/run.mjs --profile owned` が読む） |
| `aggregate.mjs` | JSONL → 工程別の表、除去・増幅構成の差、1 回あたりの費用、候補別の寄与（markdown） |

構成は `owned-base`・`owned-timed`・`owned-nochecked`・`owned-checkedx8`・`owned-findslotx8`・`owned-allocx8`・`owned-vecx8`。
`owned-nostrip`・`owned-nochecked-nostrip` は、main から `strip_dangerous_attrs` が消えた（#4437）ため廃止した。#4397 の生データ（nostrip・both と旧区間表）の再集計は、廃止前のコミット `3107b820d` の `aggregate.mjs`・`profile.mjs`（`git show 3107b820d:bench/owned-stage-timing/aggregate.mjs`）で行う。

#4495 の生データ（`docs/reports/assets/owned-stage-timing-4495/`、区間 13 個）は、区間 `fresh_alloc` の追加（#4502）後の `aggregate.mjs`・`profile.mjs` では読めない（`sections differ`）。再集計は追加前のコミット `56fd52123` の `aggregate.mjs`・`profile.mjs`（`git show 56fd52123:bench/owned-stage-timing/aggregate.mjs`）で行う。
旧 API との比較構成は、旧 keyed 経路の撤去（#4439・#4440）で外した。#4397 の旧 API の値（`docs/reports/assets/owned-stage-timing-4397/legacy.jsonl`）の集計は、撤去前のコミット `1d2c32d9b` の `aggregate.mjs`（旧 API の入力 `--legacy` あり。`git show 1d2c32d9b:bench/owned-stage-timing/aggregate.mjs` で取り出す）で再現する。
除去・増幅の構成は安全機構を外すため、一時ディレクトリと `bench/.tmp/` にだけ置く。dist へ置けるのは base だけ。

区間は `entry` `lookup` `action` `keys` `validate` `reconcile` `rows_build` `insert` `assemble_prep` `assemble` `commit_keys` `tail` `fresh_alloc` `exit`。`fresh_alloc` は `apply` の `host.fresh` の確保だけを区切る（`reconcile` 区間の途中に入る）。
マークは op あたり create で約 14 個。反復ごとに区間の合計が `op_ms` に一致する。

## 手順

```bash
(cd bench/csr && npm ci --ignore-scripts)
bash bench/owned-stage-timing/spike.sh check      # 全パッチが BASE に当たるか（ビルドなし）
bash bench/owned-stage-timing/spike.sh build      # pin の wasm-bindgen / wasm-opt が要る。SPIKE_ONLY=<構成> で 1 構成だけ
export BENCH_CHROMIUM=<chrome の実行ファイル>
R="node bench/stage-timing/run.mjs --profile owned --reps 100"
$R --mode plain --dist bench/.tmp/owned-stage-timing/owned-base  --out plain.jsonl
$R --mode marks --dist bench/.tmp/owned-stage-timing/owned-timed --out marks.jsonl
$R --mode full  --dist bench/.tmp/owned-stage-timing/owned-timed --out full.jsonl
$R --mode plain --dist bench/.tmp/owned-stage-timing/owned-nochecked --out nochecked.jsonl   # checkedx8・findslotx8・allocx8・vecx8 も同様
node bench/owned-stage-timing/aggregate.mjs --plain plain.jsonl --marks marks.jsonl --full full.jsonl --nochecked nochecked.jsonl --checkedx8 checkedx8.jsonl --findslotx8 findslotx8.jsonl --allocx8 allocx8.jsonl --vecx8 vecx8.jsonl
node bench/owned-stage-timing/profile.test.mjs && node bench/owned-stage-timing/aggregate.test.mjs
```

ラウンドごとに構成を回転させて繰り返す。`aggregate.mjs` は同じラウンドの plain との対で差を取る。
pin の wasm-opt が無い手元では `BENCH_SKIP_WASM_OPT=1` でスモークだけ行い、数値は報告に使わない。

## 読み方と限界

- 寄与の判定は除去構成の plain 計測（マークなし）の差で行う。`run_csr.mjs` の p50 は 0.1 ms 刻みで、この差を分解できない
- 行ごとに交互に起きる工程（複製・解決・書き込み・追加）は `full` の import 分類で分ける。`full` の DOM 時間は per-call 計時の偏りを持つ参考値で、Rust のみの残差は推定
- 本ベンチの束縛はテキストだけで URL 検証は走らない。`checked` の寄与は URL 属性を持たない行での下限
- 増幅構成の回数は、行 1,000 × 束縛 2（ROW の id・label）。`find_slot` は create・update とも全行・全束縛の `set` で 2,000 回、`instantiate` は create の 1,000 回で update は 0 回。値は傾きによる推定で、`owned-allocx8` は確保そのものの上限の目安（確保をまとめても消せない分を含む）。`owned-vecx8` は `apply` 1 回あたりの 3 本の確保・初期化・解放の費用で、C4 の判定に使う（区間の直接計時は解放を含まないため照合用）
- `validate` 区間は、同一キー列のとき比較だけになる
- `length`・`item` は配列・NodeList・NamedNodeMap で区別できない
- update は残る行への `fill` が `assemble` 区間に入る。clear は `reconcile` 区間の `textContent` 消去が支配する
- 行の実体化と挿入の区間（`rows_build`・`insert`）は `insert_new_run` の 2 行以上の経路にだけマークを置く。1 行だけの連続区間で作る行は `reconcile` 区間に入る（本ベンチの create は 1,000 行が 1 区間なので影響しない）
- paint（PROTOCOL §2.2）と P/E コアの配置は測っていない
