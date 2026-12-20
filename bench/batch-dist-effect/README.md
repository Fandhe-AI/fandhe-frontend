# bench/batch-dist-effect

行の一括生成（ADR-4、#4582・#4587）の効果 −0.438 ms は、一覧の更新が 1 か所だけの計測用アプリ（`bench/csr/fandhe`）での値だった（§65.7）。
利用者の配布物に近い wasm（イベントの配線・ハイドレーションの入口・複数の更新箇所を含む）でも、create が速くなり update・clear が遅くならないかを確かめる道具（#4593）。
判定規則と結果は `docs/reports/perf-baseline-2026-12-batch-dist-effect.md`（§69）が正。製品コード（`crates/`・`templates/`・`examples/`）は変えない。

## 構成と計測するアプリ

| 構成 | 中身 |
|---|---|
| `batch` | BASE（既定は固定の main の sha、`BDE_BASE` で上書き）のまま |
| `batch-aa` | `batch` の成果物の複製（版数の印だけ違う A/A の対照） |
| `rowwise` | `rowwise.patch`。一括のコードを wasm に残したまま、入口の `black_box(false)` で必ず 1 行ずつの経路へ戻す（§65 の inert と同じ考え方） |

アプリは `app/`（独立 workspace・`--locked`）。依存は `bench/csr/fandhe` と同じ 4 件（core・interactive・wasm-full・wasm-bindgen）で、`Cargo.lock` は `bench/csr/fandhe/Cargo.lock` を種にしている（wasm-bindgen 0.2.127）。
release 設定は `templates/app/wasm`・`examples/interactive-view-transitions/wasm` と同じ。wasm-full の feature は dist-server が配布する集合（`WASM_DIST_FEATURES`）。

- 計測する一覧は `#bench-table`（`main_view.rs` の `Bench`）。`bench/csr/fandhe` と同じ 1,000 行・同じ DOM の形・同じ操作（create・update・clear）で、束縛はテキストだけ（一括の対象）
- 別の型 `Side`（`side_view.rs`）が、テキストだけの一覧・属性束縛つきの一覧・単一領域の 3 領域を持つ。`OwnedRuntime` は型ごとに単相化されるため、反映と新規行の挿入の経路が wasm に 2 組入る（`wasm-funcs.mjs` が確かめる）
- 両方の型で `wire`（イベントのルート委譲）が実際に呼ばれ、`#side` は起動のたびに `hydrate` する。`index.html` は `Bench` を空の一覧へ mount、`hydrated.html` は SSR 済みの 1,000 行を `hydrate` で引き継ぐ
- ページは `page.mjs` が作る（SSR の行は既定エスケープを通す）

## ファイル

| ファイル | 役割 |
|---|---|
| `variants.sh` | `check`（パッチが BASE に当たり印が付くかを両方向で確認）、`build`（3 構成を同じパスで順にビルド。`bench/.tmp/batch-dist-effect/<構成>/` と関数名つきの `-raw/<構成>.wasm`） |
| `precheck.sh`・`check.mjs` | ビルド直後の決定的な確認（公開面・一括の経路・DOM の一致・配線・ハイドレーション・既定エスケープ。下の「確認する項目」） |
| `wasm-surface.mjs`・`wasm-funcs.mjs` | 配布する wasm に入口が残っていること、関数名つきの wasm に `Bench`・`Side` それぞれの経路があること |
| `run-hydrated.mjs` | 引き継いだ行の update の計測（`reset` → `update` を繰り返す。`bench/stage-timing/run.mjs` は clear・create から始めるため使えない） |
| `session.sh` | 静かさの確認・ビルド・セッション（構成 × 5 ラウンド、回転）・無効判定・判定まで |
| `check-opt.mjs` | 全構成が pin の版の wasm-opt を通したビルドかの確認（省略したビルドは計測に進めない） |
| `validate-run.mjs`・`judge.mjs` | 無効ランの判定、判定規則の実装（`create-batch/rows-judge.mjs` の符号検定・しきい値・集計を借りる） |
| `*.test.mjs` | 純関数の自己テスト（ブラウザ・ビルド不要） |

## 手順

```bash
(cd bench/csr && npm ci --ignore-scripts)
export PATH=<wasm-bindgen 0.2.127 と wasm-opt 116 のある bin>:$PATH BENCH_CHROMIUM=<Chrome の実行ファイル>
bash bench/batch-dist-effect/variants.sh check
bash bench/batch-dist-effect/session.sh <出力ディレクトリ>   # 共有計測機。ビルド・確認・3 セッション・判定まで（約 80 分。静かさの待ちで延びる）
```

`session.sh` の出力と終了コードは、スクリプトの冒頭を参照する。再開は同じ出力ディレクトリを渡す（`build-sha.txt` のビルドを使い回す）。
ビルドと確認だけを行うなら `variants.sh build` → `precheck.sh bench/.tmp/batch-dist-effect <出力ディレクトリ>`。
自己テスト: `for t in bench/batch-dist-effect/*.test.mjs; do node "$t"; done`。

## 確認する項目（`precheck.sh`）

- 配布する wasm に `bench_*`・`side_hydrate` の公開名、`addEventListener` の import、`fw_build_rows` の import が残る（LTO で消えていない）。関数名つきの wasm に `Bench`・`Side` それぞれの `apply_with`・`insert_new_run` がある
- `batch` と `batch-aa` は同じ wasm、`rowwise` だけ違う
- `check.mjs`（実際の Chrome）: 一括の関数の呼び出し回数（batch は create・`#side` の fill で 1 回以上、rowwise は 0 回、引き継いだ行の更新は両方 0 回）、create 後の `#bench-table`・fill 後の `#side`・引き継ぎページの DOM（値を含む全木の sha256）が 2 構成で同じ、`data-action` 要素への実クリックで状態が変わる、引き継ぎでノードが作り直されない、ラベルが文字として入り script・img・svg が増えない
- 短いラン（reps 3）で `rows_ok`・`escape_ok` が真
