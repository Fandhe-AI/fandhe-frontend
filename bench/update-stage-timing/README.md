# bench/update-stage-timing

CSR の update の「Rust のみで動く部分」（`assemble` 区間から DOM 時間を引いた残差）を段に分けて測る計測専用スパイク（#4556）。
製品コード（`crates/*`）・`templates/`・`bench/csr/**` は変えない。パッチは BASE を一時ディレクトリへ展開したコピーにだけ当てる。判定規則と結果は `docs/reports/perf-baseline-2026-12-update-op-breakdown.md`（§57）。

## 方式

行あたりの Rust のみの時間（約 59 ns）は境界越えの import 1 回と同じ桁で、行ループの内側にマークを置くと測定の費用が対象を超える。
そのためループの外は区間マーク（`update-marks.patch`）、ループの中は x8 増幅の傾き `(x8 − base) / 7` で測る。

## 構成

| ファイル | 役割 |
|---|---|
| `spike.sh` | 固定 BASE を展開して構成ごとにパッチを当て、同じパスでビルドして `bench/.tmp/update-stage-timing/<構成>/` へ置く。`check` はビルドせず全パッチが当たるかを確かめる。dist へ置く経路は作らない |
| `update-marks.patch` | `fandhe-timed`。update の経路に 14 個の区間マーク（`__fwStage.mark`）。行ループと `fill` の内側には置かない |
| `value-x8.patch` | `row_value` を 7 回余分に呼ぶ |
| `checked-x8.patch` | `Binding::checked` を 7 回余分に呼ぶ |
| `findslot-x8.patch` | `find_slot_at` を 7 回余分に呼ぶ |
| `compare-x8.patch` | `read_prev` と `needs_write` を 7 回余分に呼ぶ |
| `setprev-x8.patch` | 実際の `set_prev_from` の後に、同じ値・同じ長さの範囲更新を 7 回（shift は起きない。下限の目安） |
| `fill-x8.patch` | 残る行で `fill` を 7 回余分に呼ぶ（全束縛が同値でスキップされ DOM に触れない。段の和との照合用） |
| `move-x8.patch` | 行の取り出しと書き戻しを 7 回余分に行う（骨格の下限の目安） |
| `profile.mjs` | 区間表（15 区間）。`bench/stage-timing/run.mjs --profile update` が読む。import の分類は `bench/owned-stage-timing/profile.mjs` |
| `validate-run.mjs` | 1 ランが無効ランの条件に当たらないかを確かめる |
| `aggregate.mjs` | JSONL → 粗い区間・assemble の分解・段ごとの時間・照合の markdown |
| `session.sh` | 共有計測機で静かさの確認・ビルド・セッション（10 ラン × 5 ラウンド）・集計までを回す。静かさの判定は `bench/quiet/` |

全パッチの共通の約束: 安全機構（`checked`・`BoundValue` 経由の書き込み・属性 sink の再検証・型確認・前回値の保持・キー検証・fail-closed）を外さない。余分な呼び出しの結果は `black_box` で捨てる。

## 手順

```bash
(cd bench/csr && npm ci --ignore-scripts)
bash bench/update-stage-timing/spike.sh check
bash bench/update-stage-timing/spike.sh build          # SPIKE_ONLY=<構成> で絞る。環境: pin の wasm-bindgen / wasm-opt
node bench/stage-timing/run.mjs --profile update --mode marks --dist bench/.tmp/update-stage-timing/fandhe-timed --reps 100
bash bench/update-stage-timing/session.sh <出力ディレクトリ>   # 共有計測機。環境: BENCH_CHROMIUM
```

自己テスト: `for t in bench/update-stage-timing/*.test.mjs; do node "$t"; done`。

限界: x8 の傾きは上限の目安。`setprev-x8` と `move-x8` は下限の目安。テキスト束縛だけなので URL 検証は走らない。paint・P/E コアは測らない。
