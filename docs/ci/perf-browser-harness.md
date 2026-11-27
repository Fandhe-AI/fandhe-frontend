# 実ブラウザ性能計測ハーネス（TASK-11.5a）

## 1. 目的とトレーサビリティ

- TASK-11.5【Conditional Go 条件 1】（親イシュー #85、REQ-11）は、PoC-5 の
  Node.js 近似計測に代えて、実ブラウザで初期ロード（描画＋ハイドレーション完了
  300ms 以内）・DOM 操作性能（16ms/フレーム予算内）を正式計測するタスク
  （`docs/spec/05-tasks.md` TASK-11.5）。成果物は `crates/wasm-full/tests/perf_browser.rs`
  （`wasm-pack test --headless`）＋計測レポート。
- 本イシュー（TASK-11.5a・#86）はその 3 分割の 1 番目「計測ハーネス構築」。
  **計測を実行できる仕組み（テストハーネス・実行手順・CI 配線・出力契約）を
  作ることがスコープ**であり、正式計測の実行・しきい値判定は TASK-11.5b（#87）、
  計測レポート・条件 1 解消判定は TASK-11.5c（#88）へ引き継ぐ。
- TASK-6.3a（#65・マージ済み）で構築済みの実ブラウザテスト環境
  （`.github/workflows/ci.yml` の `browser-test` ジョブ・`docs/guides/browser-testing.md`）を
  再利用する。

## 2. 現状（TASK-11.5b・#87 で製品経路へ差し替え済み）

`Runtime<C>`/`mount()`/`hydrate()`（`docs/design/wasm-full-architecture.md` 第 3.2 節、
TASK-11.2d・#77、TASK-11.4b・#83 でマージ済み）を直接経由する製品経路で計測する
（TASK-11.5a・#86 時点は `Runtime` 未実装のため近似計測だったが、TASK-11.5b・#87
で差し替えを完了した）。

- `initial_load`: `AppState::new()` → `fandhe_frontend_interactive::render_for_hydration()` →
  `fandhe_frontend_core::render()`（既定エスケープ済み HTML）→ `set_inner_html`（サーバー側
  責務相当・計測対象外）ののち、`fandhe_frontend_wasm_full::Runtime::hydrate` 呼び出し完了
  までの経過時間を計測する（状態復元＋イベント配線という製品経路そのもの）。
  有界サンプル数（`INITIAL_LOAD_SAMPLES = 30`）で mean/p95/max を算出する
- `dom_update`: `fandhe_frontend_wasm_full::Runtime::mount` 済み DOM の
  `[data-testid='inc-btn']` へ合成 `click` イベント（`bubbles: true`）を発火し、
  その同期実行（イベント委譲 → `dispatch` → 条件付き `dom::paint`）を 1 操作として
  固定回数（`DOM_UPDATE_SAMPLES = 100`）計測する

id 衝突対策（`Runtime::hydrate` が読み取る root 要素 id `interactive-root` は
`AppState::view` 固定値のため）として、`initial_load` はサンプルごとに一意な
ラッパー要素を生成し、`Runtime::hydrate` 呼び出し後に `remove()` して撤去する
（`perf_browser.rs::run_initial_load` 参照）。

## 3. 出力契約（機械可読 1 行サマリ）

各計測は以下の書式で `console.log`（ブラウザ側）へ 1 行出力する。

```text
perf-browser: metric=<name> samples=<n> mean_ms=<x> p95_ms=<x> max_ms=<x>
```

- `metric`: `initial_load` または `dom_update`
- `samples`: 収集したサンプル数
- `mean_ms`/`p95_ms`/`max_ms`: 経過時間（ミリ秒、小数点以下 3 桁）の平均・95 パーセンタイル・最大値

この契約は `perf_browser.rs` 内 `format_summary_line` のテスト
（`tests::format_summary_line_matches_contract`）で固定される。TASK-11.5b（#87）・
TASK-11.5c（#88）はこの行を収集して正式計測・レポートに用いる契約とする。

## 4. 性能予算（REQ-11、feature `perf-assert` で有効化）

| 定数 | 値 | 対応する計測 |
|------|-----|-------------|
| `INITIAL_LOAD_BUDGET_MS` | 300.0 | `initial_load`（`mean_ms` 基準） |
| `FRAME_BUDGET_MS` | 16.0 | `dom_update`（`p95_ms` 基準、1 操作あたり） |
| `FRAME_OVERAGE_RATIO_BUDGET` | 0.05 | `dom_update`（16ms 超過率の目安） |

既定（feature 無効）ではしきい値アサーションを有効化しない。既定のテストは
ハーネス自己検証（サンプル数 > 0・値が有限かつ非負・出力行の形式）のみを行う。
`--features perf-assert` を付けて実行すると、`initial_load_meets_budget`/
`dom_update_meets_frame_budget` のしきい値アサーションを有効化する。

CI（`perf-harness` ジョブ）では 2026-07-17 実測（`docs/reports/perf-browser-report.md`
第 4 節、initial_load mean 0.034〜0.343ms・dom_update p95 0.090〜0.105ms）が
しきい値（300ms/16ms）に対し約 1000 倍の余裕を持つことを踏まえ、共有
self-hosted runner の負荷変動を考慮してもフレークリスクは低いと判断し、
`--features perf-assert` を**常時有効化**して性能リグレッションの検知ゲートと
している（イシュー #451、採用案 B、2026-07-20 決定。第 6 節参照）。統制された
ローカル環境での正式計測・`docs/reports/perf-browser-report.md` 更新を伴う
計測の位置づけは変更しない（TASK-11.5b・#87 で実施済み）。

CI と統制ローカル環境の使い分けは以下の通り。

| 実行環境 | 目的 | feature | レポート更新 |
|---------|------|---------|--------------|
| CI（`perf-harness` ジョブ、PR・main push ごと。変更が skip 対象のパス〔`.agents/**` 等〕だけの PR では計測の step を飛ばす〔`.claude/rules/ci.md`「発火条件の方針」〕） | 性能リグレッションのしきい値検知ゲート（main push では常時実行） | `perf-assert` 有効（イシュー #451） | しない |
| 統制されたローカル環境 | 正式計測・レポート確定 | `perf-assert` 有効（手動実行） | `docs/reports/perf-browser-report.md` を更新する |

## 5. ローカル実行手順

```bash
# 1. wasm32 ターゲットの追加（初回のみ）
rustup target add wasm32-unknown-unknown

# 2. wasm-pack の導入（未導入の場合）
cargo install wasm-pack --locked

# 3. ローカルの chromedriver パスを指定して実行（ハーネス自己検証のみ）
# `-- --nocapture` を付けないと、テスト成功時に libtest が console 出力
# （`perf-browser:` サマリ行）を握りつぶし出力契約が確認できない。
CHROMEDRIVER=/path/to/chromedriver wasm-pack test --headless --chrome wasm-full --test perf_browser -- --nocapture

# 4. 正式計測（しきい値アサーション有効化、統制されたローカル環境でのみ実行）
CHROMEDRIVER=/path/to/chromedriver wasm-pack test --headless --chrome wasm-full --test perf_browser --features perf-assert -- --nocapture
```

Chrome/Chromium と対応する chromedriver がローカルに必要（バージョン整合に注意、
`docs/guides/browser-testing.md` 第 6 節のトラブルシュートを参照）。

## 6. CI 構成（`.github/workflows/ci.yml` の `perf-harness` ジョブ）

- `browser-test` ジョブ（TASK-6.3a・#65、TASK-11.2d・#77 が担当する wasm-full
  存在ガード追加のスコープ）とはコンフリクトを避けるため、**独立ジョブとして
  追加**した
- ランナー: `ubuntu-latest`・`timeout-minutes: 20`
- `crates/wasm-full/tests/perf_browser.rs` の存在ガード（`browser-test` ジョブの
  `crates/wasm-client/Cargo.toml` ガードパターン踏襲。並列実行中の他イシューによる
  想定外の欠落でもジョブを失敗させない）
- wasm32 target 追加 → wasm-pack v0.13.1 の SHA256 検証付き導入（`browser-test`
  ジョブと同一バージョン・同一チェックサム）→ ランナー内蔵 chromedriver
  （`CHROMEWEBDRIVER`）を明示指定して `wasm-pack test --headless --chrome
  crates/wasm-full --test perf_browser --features perf-assert` を実行
- 実行結果から `perf-browser:` サマリ行を `$GITHUB_STEP_SUMMARY` へ転記（
  `loc-check` ジョブのパターン踏襲）
- 役割は `--features perf-assert` 付きで仕様しきい値（`INITIAL_LOAD_BUDGET_MS`
  300ms・`FRAME_BUDGET_MS` 16ms・16ms 超過率 5% 以下）に対するリグレッション
  検知を main push と、コードを含む PR では**常時実行**すること（イシュー #451、
  採用案 B、2026-07-20 決定。skip 対象のパスだけの PR では計測の step を飛ばす。
  `.claude/rules/ci.md`「発火条件の方針」）。
  当初（TASK-11.5a・#86）はハーネス自己検証テストの通過確認のみのスモーク
  実行だったが、TASK-11.5b・#87 での正式計測実施（第 4 節）を経て、共有
  self-hosted runner の負荷変動を考慮してもフレークリスクが低いと判断し
  CI 常時アサートへ移行した。統制されたローカル環境での正式計測・レポート
  更新の位置づけは変更しない（第 4 節の表を参照）

`wasm-pack` 導入ステップが `browser-test` ジョブと重複している点は認識済みで、
両ジョブの統合は TASK-11.2d（#77）マージ後の整理事項として本節に記録する
（`.claude/rules/out-of-scope-tracking.md` に従い、ユーザー承認なしに新規 Issue
起票はしない）。

## 7. TASK-11.5b/c への引き継ぎ表（#87 消化により消し込み済み）

| 事項 | 状態 |
|------|------|
| `INITIAL_LOAD_BUDGET_MS`/`FRAME_BUDGET_MS` に対するしきい値アサーションの有効化・正式計測の実行（統制環境） | 完了（TASK-11.5b・#87。feature `perf-assert`、`docs/reports/perf-browser-report.md` 第 4 節） |
| `Runtime::mount`/`Runtime::hydrate`（#77/#83）マージ後の `run_initial_load`/`run_dom_update_iteration` 差し替え判断 | 完了（差し替え済み、第 2 節） |
| 計測レポート作成・Conditional Go 条件 1 解消判定 | TASK-11.5c（#88）成果物（`docs/reports/perf-browser-report.md`）を確定 |
| `perf-harness` ジョブと `browser-test` ジョブの wasm-pack 導入ステップ統合 | 未着手（新規 Issue 起票は未承認のため未実施、`.claude/rules/out-of-scope-tracking.md`） |
| バンドルサイズ CI 計測 | TASK-11.6（#89） |

## 8. セキュリティ考慮事項（OWASP Top 10 観点）

- **A03 インジェクション/XSS（REQ-1）**: ハーネスは HTML 文字列を一切手組みしない。
  `set_inner_html` へ渡すのは `fandhe_frontend_core::render()`（既定エスケープ）を経由した
  出力のみ（`crates/wasm-full/src/dom.rs`・`docs/api/hydration-api.md` と同一の不変条件）。
  `raw_html()` は使用しない
- **A04 安全でない設計**: 計測ループは固定サンプル数（`DOM_UPDATE_SAMPLES = 100`）
  で有界とし、無制限のメモリ・リスナー蓄積を作らない（イベント配線は既存
  `wire_events` の 1 回限り登録方式を踏襲）
- **A05 セキュリティ設定ミス**: CI ジョブは `permissions: contents: read`（
  ワークフロー全体設定）を維持。シークレット参照なし。`run:` への `${{ }}`
  外部入力補間を作らない。`submodules: false` でチェックアウト面を最小化
- **A06/A08 脆弱な依存・サプライチェーン**: `wasm-bindgen-test` は Cargo.lock
  固定＋ `--locked` 実行の dev-dependency。追加パッケージの `build.rs` 有無は
  `cargo run -p xtask -- list-build-scripts --package fandhe-frontend-wasm-full` で確認済み
  （dev 依存は同ツールの列挙対象外のため製品面の build.rs 保有数は不変）。
  wasm-pack はバージョン固定＋ SHA256 チェックサム検証、chromedriver は
  ランナー内蔵バイナリ明示指定（実行時自動ダウンロード封止）。第三者製 action の
  新規追加なし
- **依存グラフ上限（REQ-3）**: 追加は dev-dependency であり標準サーバー構成の
  60 件/深さ 6 に影響しない（`cargo run -p xtask -- check-deps --package
  fandhe-frontend-core` の結果が不変であることを実装時に確認済み）
- **秘密情報**: 計測ハーネス・CI・本ドキュメントにクレデンシャルを含めない
