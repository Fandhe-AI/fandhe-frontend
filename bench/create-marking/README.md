# bench/create-marking

create の後の GC の重なり（layout の窓に GC が重なる反復の割合）が fandhe で多い件（§64.6）を、#4587（行の一括生成）の後の版で測る道具（#4592）。判定規則と結果は `docs/reports/perf-baseline-2026-12-create-marking-cause.md`（§68）が正。製品コード（`crates/*`・`templates/`・`examples/`）は変えない。

- **段階 1**（本ディレクトリの現状）: 差が続いているかを、fandhe-base・vanilla-base の plain 2 ラン + trace 2 ランで測る
- **段階 2**（`stage2/`）: 確保の種類ごとに外した構成・足した構成を、計測専用のパッチで測る。規則は `docs/reports/perf-baseline-2026-12-create-marking-stage2.md`（§68.10 以降）が正

`bench/create-stage-timing/`（§64 の道具）は変えず、読み込んで使う。`spike.sh`・`session.sh` だけ、BASE と構成が固定のため写して本ディレクトリに置く。

| ファイル | 役割 |
|---|---|
| `spike.sh` | 固定 BASE（`ab1e135bd`）を一時ディレクトリへ展開して構成ごとにビルドし、`bench/.tmp/create-marking/<構成>/` へ置く。`check` はビルドせず展開と印だけ確かめる。`build` は `snippets/` が配信物にあることも確かめる |
| `session.sh` | 静かさの確認・Chrome の版の確認（155 でなければビルドの前に終了コード 6 で止まる）・ビルド・セッション（4 ラン × 5 ラウンド × 3 セッション、ラウンドごとに回転）・無効ランの判定・集計までを回す。他の利用者のプロセスは止めない。静かさの判定は `bench/quiet/` |
| `marking-cause.mjs` | 段階 1 の判定（§68.2・§68.3）と無効ランの判定。`--dir <agg>` で判定の markdown、`--validate <file> <構成> <plain\|trace>` で 1 ラン分の検証。trace の縮約と無効ランの条件は `create-stage-timing/layout-cause.mjs`・`trace-attr.mjs` のものを使う |
| `marking-cause.test.mjs` | 判定の自己テスト（結論の全分岐・しきい値・差 0 の対・n 不足・無効ラン） |

## 手順

```bash
(cd bench/csr && npm ci --ignore-scripts)
bash bench/create-marking/spike.sh check
for t in bench/create-marking/*.test.mjs; do node "$t" || exit 1; done
# 計測機（BENCH_CHROMIUM、pin の wasm-bindgen / wasm-opt が要る）
SPIKE_ONLY="fandhe-base vanilla-base" bash bench/create-marking/spike.sh build
node bench/create-stage-timing/layout-probe.mjs bench/.tmp/create-marking/fandhe-base --mode trace --reps 3 --names   # 名前の確認（時間は見ない）。problems が 0 であること
bash bench/create-marking/session.sh <出力ディレクトリ>
```

手元の動作確認だけ、`MARKING_NO_QUIET=1`・`MARKING_CHROME_MAJOR=<版>`・`MARKING_SESSIONS`・`MARKING_ROUNDS`・`MARKING_GAP_S` で規則を緩められる。緩めたランは `events.log` に `RELAXED` が残り、計測として使えない。

## 段階 2（`stage2/`）

| ファイル | 役割 |
|---|---|
| `*.patch` | 計測専用のパッチ。`refs`（持ち帰る参照を選べるようにする。動作は元と同じ）、`keep-*`（持ち帰る参照を減らす）、`keep-nowrap`（参照を持ち帰らず、Text を作らず td の `textContent` で書く）、`vanilla-add*`（vanilla へ wrapper の生成・表への登録・返す配列・復号文字列を足す）。製品コードには当てない |
| `spike.sh` | 12 構成（fandhe 7・vanilla 5）を一時コピーへパッチを順に当ててビルドする。`check`（当たりの確認）・`build`・`shape`（全構成の create 後の表の HTML と `dom-shape.mjs` の形が base と一致すること。BENCH_CHROMIUM が要る） |
| `dom-hash.mjs` | create 後の表の HTML の sha256（`shape` が使う） |
| `marking-starts.mjs` | trace から marking の開始回数（全 100 反復の範囲を op・layout の窓・それ以外に分ける）を数える（参考値） |
| `probe.mjs` | trace ラン（plain は `bench/stage-timing/run.mjs`。元の差の (G1) だけに使う）（段階 1 の `layout-probe.mjs --mode trace` と同じ窓・縮約）。検証は create に限る（参照を持ち帰らない構成は update を実行できないため） |
| `session.sh` | 静かさ・Chrome の版・ビルド・DOM の一致・セッション（14 ラン〔trace 12・plain 2〕× 8 ラウンド × 2 セッション）・元の差の再現・集計まで。終了コードは冒頭のコメントが正（7 = DOM が base と違う、8 = wasm-opt を省いた・版が違う、9 = ビルドの sha256 の異常、10 = 有効なセッションが 2 未満） |
| `judge.mjs` | 判定（対比 9 つ・Holm・単位ごとの結論）、`--check-session`（セッションの元の差の再現）、`--validate`。`--dir` は構成・ランの妥当性・ラン数を検査してから集計し、状態を標準エラーに出す。`--relaxed` は緩めた実行の印 |
| `judge.test.mjs` | 判定と入力の検査の自己テスト |
| `session.test.mjs` | `session.sh` の止まる条件の自己テスト（ビルドとブラウザは代役。時間は測らない） |

```bash
bash bench/create-marking/stage2/spike.sh check
for t in bench/create-marking/stage2/*.test.mjs; do node "$t" || exit 1; done
bash bench/create-marking/stage2/session.sh <出力ディレクトリ>   # 計測機。MARKING_* は設定しない
```
