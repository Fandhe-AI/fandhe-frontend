# bench/create-marking

create の後の GC の重なり（layout の窓に GC が重なる反復の割合）が fandhe で多い件（§64.6）を、#4587（行の一括生成）の後の版で測る道具（#4592）。判定規則と結果は `docs/reports/perf-baseline-2026-12-create-marking-cause.md`（§68）が正。製品コード（`crates/*`・`templates/`・`examples/`）は変えない。

- **段階 1**（本ディレクトリの現状）: 差が続いているかを、fandhe-base・vanilla-base の plain 2 ラン + trace 2 ランで測る
- **段階 2**: 確保の種類ごとに外した構成・足した構成を測る。規則の骨子は §68.5、詳細は計測の前に固定する。構成のパッチは、そのときに足す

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
