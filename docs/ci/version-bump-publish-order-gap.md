# version バンプ PR と crates.io 公開の順序ギャップ是正方針（イシュー #884）

## 1. 背景

`templates/app`（`fw new --template app`）は fandhe-frontend-core / -app /
-interactive / -wasm-client への crates.io バージョン依存で完結する
（`docs/design/template-vendor-to-version-switch.md`）。これらのクレートの
`src/` を変更する PR では、次の 3 つの機械検証が同時に働く。

| 機構 | 場所 | 強制内容 |
|---|---|---|
| version-bump-guard（#638） | `.github/workflows/ci.yml` の `version-bump-guard` ジョブ / `crates/xtask/src/check_version_bump.rs` | 公開済みクレートの `src/`・`Cargo.toml`・`build.rs` 変更に version バンプを強制 |
| template_vendor_drift テスト | `crates/cli/tests/template_vendor_drift.rs` | `templates/app/Cargo.toml`・`templates/app/wasm/Cargo.toml` の依存要求が正本 `crates/*/Cargo.toml` の `version` と完全一致することを強制 |
| template-app-wasm-smoke ジョブ（#411） | `.github/workflows/ci.yml` の `template-app-wasm-smoke` ジョブ | `fw new --template app` 生成物を crates.io 実 index で依存解決してビルド検証 |
| `test` ジョブの app テンプレート gate e2e（#351、実質は三すくみの第 3 の当事者） | `.github/workflows/ci.yml` の `test` ジョブ・`crates/cli/tests/new_gate_e2e.rs::fw_new_app_template_output_passes_fw_gate`/`fw_new_app_template_default_escape_check_detects_injected_violation` | `fw new --template app` 生成物へ `fw gate`（内部で crates.io 実 index での依存解決を伴う）を実行して PASS/期待 FAIL を検証 |

バンプ先バージョンは PR マージ・crates.io 公開前は index に存在しないため、
guard とドリフトテストを満たすと smoke・app テンプレート gate e2e の双方が
必ず fail する（三すくみ構造。実際には smoke ジョブと test ジョブの 2 経路が
同型の症状を示す）。

### PR #872 での実例

PR #872（`feat(headless-ui): SignaturePad を実装する`、ブランチ
`feat/843-signature-pad`）で、`fandhe-frontend-wasm-client` を対象に
release ワークフロー（`mode: publish`）が同一 PR ブランチに対して 2 回実行
された。

| run ID | 実行日時 (UTC) | 対象クレート | 結果 |
|---|---|---|---|
| 30095512591 | 2026-07-24T13:05:20Z | fandhe-frontend-wasm-client | success（1 回目の公開） |
| 30100463714 | 2026-07-24T14:18:33Z | fandhe-frontend-wasm-client | success（2 回目の公開） |

両 run とも `headBranch: feat/843-signature-pad`（PR マージ前のブランチ ref）
から `cargo publish` まで到達している。1 回目の公開後に当該 PR ブランチへ
追加 push が発生し、`version-bump-guard` が「公開済み + `src/` 変更あり」を
再検知して再バンプを要求し、2 回目の公開に至ったと推定される（**再バンプ
ループ**）。この運用は release.yml が想定する「マージ後・人間の明示判断による
公開」という設計意図（後述）に反しており、レビュー未完のブランチコードが
crates.io へ複数回公開される事態を招く。

## 2. 関係コンポーネントの設計前提

- **version-bump-guard**（`.github/workflows/ci.yml`）: `pull_request` イベントで
  常時実行。crates.io sparse index への到達性を前提とし、到達不可は
  `environment error: ` プレフィックスで fail-closed に停止する。
- **template_vendor_drift テスト**（`crates/cli/tests/template_vendor_drift.rs`）:
  ネットワーク照会なし。`templates/app` の依存要求とワークスペース内正本の
  `version` の文字列一致のみを見る。
- **template-app-wasm-smoke ジョブ**（`.github/workflows/ci.yml`）: `fw new
  --template app` で生成したプロジェクトを実際に `cargo build` させ、
  crates.io 実 index に対する依存解決が成立することを検証する。path 依存や
  vendor 同梱を持たないため、バンプ先バージョンが未公開の間は必ず失敗する。
- **release.yml**（`workflow_dispatch` 起点）: `crate`（choice 型、11 クレート
  固定選択肢）・`version`（文字列、Cargo.toml の version と完全一致必須）・
  `mode`（`dry-run-only`（既定・安全側）/ `publish`）の 3 入力を取る。
  既定値が `dry-run-only` である設計意図は「実公開は明示的な人間判断を必須
  とする」ことであり、これが不可逆操作（crates.io 公開、yank のみ可能）の
  唯一の承認境界になっている。

## 3. 3 案の比較

比較軸: (a) fail-closed 性の維持 (b) 不可逆操作（crates.io 公開）の承認境界
(c) CI 運用の複雑さ (d) 再発時の手作業量。

### 案 1: マージ前ブランチ公開の正式化

PR レビュー完了後、マージ前に PR ブランチ ref から release.yml を手動実行して
crates.io へ先行公開し、guard・drift テスト・smoke をすべて green にしてから
マージする運用を正式手順化する。

- (a) 維持: smoke は実 index 検証のまま変わらない。
- (b) **最悪**: レビュー未完・マージ前のブランチコードを公開する運用が常態化
  する。公開は取消不能（yank のみ）であり、release.yml の「明示的
  `mode: publish`」設計意図（人間承認の重み）に反する運用が定着する。
  さらに PR #872 の実例が示すとおり、公開後に追加 push が入ると
  version-bump-guard が再度「公開済み + `src/` 変更あり」を検知し、再バンプ
  → 再公開の**再バンプループ**を誘発する。
- (c) 低い（手順文書のみで実装コードの変更は不要）。ただし再バンプループ
  回避手順（「公開後は push 禁止」）は人手の規律に依存し脆弱。
- (d) 高い（PR ごとに release.yml 手動実行が 1〜2 回発生する。PR #872 では
  実際に 2 回発生した）。

### 案 2: smoke ジョブの依存解決フォールバック

`template-app-wasm-smoke` ジョブに、生成プロジェクトが要求する
fandhe-frontend-* の各バージョンを sparse index へ照会し、未公開であることを
確認できた場合のみ `[patch.crates-io]`（ワークスペース内 `crates/*` への
path 指定）を注入して依存解決するフォールバックを追加する。

- (a) 条件付き維持: sparse index 照会で「未公開」を fail-closed に確認できた
  場合のみフォールバックが発動し、`::warning::` アノテーション + 1 行サマリで
  発動を明示する（サイレントなテスト弱体化にしない）。index 到達不可は
  version-bump-guard と同型の `environment error: ` で fail-closed 停止する。
- (b) **最良**: 公開はマージ後の `workflow_dispatch` による人間の明示判断の
  ままで一切動かさない。フォールバックはあくまで CI 内部の検証経路の調整で
  あり、crates.io への実公開とは無関係。
- (c) 中程度: `template-app-wasm-smoke` ジョブ 1 箇所への未公開判定ステップ
  + `[patch.crates-io]` 注入ロジックの追加が必要。sparse index 照会は
  `check_version_bump` の既存パターンを踏襲できる。
- (d) **ゼロ**: PR 作成者はマージ後の通常 release 運用（1 回の
  `workflow_dispatch` 実行）のみで完結し、ブランチ公開・再バンプ対応は不要
  になる。

### 案 3: マージ後公開の自動化

main への push をトリガーに、バンプされたクレートを自動検知して release
ワークフローを自動実行し公開する。

- (a) 弱体化: 公開が完了するまでの間、main の smoke ジョブが fail する状態を
  「既知事象」として一定期間容認することになる。
- (b) 悪い: main push を起点に不可逆操作（crates.io 公開）を自動実行する。
  release.yml の既定 `dry-run-only`（安全側・人間の明示選択を必須とする）
  という設計と正面から矛盾する。
- (c) 高い: main push トリガーの自動公開ワークフロー新設 + smoke fail を
  「公開待ち」として区別表示する機構 + `CARGO_REGISTRY_TOKEN` の自動供給
  経路拡大（現状は `workflow_dispatch` の `mode: publish` 選択時のみに限定
  注入されており、常時稼働ワークフローへの供給はサプライチェーン面の露出を
  増やす）が必要。
- (d) 低い（自動化により定常運用の手作業はほぼゼロ）。ただし公開失敗時の
  復旧は手動対応が必要。

### 比較表

| 軸 | 案 1 | 案 2 | 案 3 |
|---|---|---|---|
| (a) fail-closed | 維持 | 条件付き維持（明示アノテーション） | 弱体化 |
| (b) 承認境界 | 最悪（常態的ブランチ公開・再バンプループ） | 最良（不変） | 悪い（自動公開） |
| (c) 複雑さ | 低（ただし運用脆弱） | 中 | 高 |
| (d) 手作業量 | 高（PR #872 で実際に 2 回発生） | ゼロ | 低（復旧時のみ手動） |

## 4. 採用案と理由

**採用案: 案 2（smoke ジョブの依存解決フォールバック）**。

理由:

- 不可逆操作（crates.io 公開）の承認境界を一切動かさない唯一の案である。
  security.md のサプライチェーン観点（依存追加・公開操作は脅威面の拡大）に
  照らして最重要の判断軸であり、他の 3 軸より優先する。
- フォールバックは「バンプ先バージョンが sparse index に未公開であることを
  確認できた場合のみ」発動し、発動時は `::warning::` アノテーション + 1 行
  サマリで明示するため「テストの弱体化」に当たらない。index 到達不可は
  fail-closed に停止し、緩和用の workflow_dispatch 入力・環境変数は設けない
  （既存の迂回禁止原則を踏襲）。
- むしろ `[patch.crates-io]` 経由の path 依存は「これから公開されるコード
  そのもの」を検証する経路であり、検証対象の実質は crates.io 実解決版より
  むしろ向上する（先行公開されていない未レビューコードを誤って公開する
  リスクがそもそも生じない）。
- 案 1 は緊急時の暫定手順として §6 に最小化して記録するが、正式運用には
  しない（PR #872 の再バンプループが示す運用脆弱性のため）。
- 案 3 は再評価トリガー（§7）付きで不採用として記録する。

## 5. 実装スコープ（後続 issue へ引き渡す粒度）

本イシューでは設計・文書化のみを行い、以下は後続 issue のスコープとする
（当初の対象は smoke ジョブのみだったが、#895 で `test` ジョブの app
テンプレート gate e2e にも同型のデッドロックが残存していたことが判明し、
スコープを両ジョブへ拡張した。詳細は「実装結果（イシュー #895）」参照）。

1. **未公開判定ステップの追加**: `template-app-wasm-smoke` ジョブに、生成
   プロジェクトの `templates/app/Cargo.toml`・`templates/app/wasm/Cargo.toml`
   が要求する fandhe-frontend-* 各クレートのバージョンを sparse index
   （`https://index.crates.io`）へ照会するステップを追加する。`curl` には
   `--connect-timeout`・`--max-time` を付与し、到達不可・異常応答（HTTP
   非 200 系・body 空/パース不能）は `environment error: ` プレフィックスで
   fail-closed 停止する（`check_version_bump` の `query_index` と同型）。
2. **`[patch.crates-io]` 注入によるフォールバック**: 未公開バージョンが 1 つ
   でもあれば、生成プロジェクトのルート `Cargo.toml`・`wasm/Cargo.toml` へ
   `[patch.crates-io]`（ワークスペース内 `crates/*` への path 指定）を注入
   して依存解決する。未公開バージョンは `Cargo.lock` の再生成自体が crates.io
   側で不能なため、フォールバック発動時は `--locked` を外す判断が必要になる
   （この場合の再現性低下は許容し、その旨をログに明記する）。
3. **アノテーション・サマリ契約**: フォールバック発動時は `::warning::` +
   Step Summary への 1 行サマリ（契約例:
   `template-app-wasm-smoke: dep=<crate> version=<v> resolution=<crates-io|path-override>`）
   を出力する。全依存が公開済みであればフォールバック経路には一切入らず、
   従来どおり crates.io 実解決のみで完結する。
4. **緩和経路を設けない**: workflow_dispatch 入力・環境変数によるフォール
   バックの有効/無効切り替えは設けない（既存の迂回禁止原則と同型）。
5. **回帰テスト方針の検討事項**: サマリ行契約の固定方法（grep ベースの
   CI アノテーション抽出契約とするか）、`[patch.crates-io]` 注入ロジックを
   xtask 側のサブコマンドとして切り出し単体テスト可能にするか、あるいは
   ワークフロー YAML 内のシェルスクリプトとして完結させるかは後続 issue で
   検討する。

### 実装結果（イシュー #885）

上記 5 項目はすべて xtask サブコマンド `patch-template-smoke`
（`crates/xtask/src/patch_template_smoke.rs`、`main.rs::run_patch_template_smoke`）
として実装済み。

```
cargo run --locked -p xtask -- patch-template-smoke \
  --project-dir <fw new が生成したプロジェクト> \
  --repo-root <リポジトリ checkout の絶対パス> \
  [--index-base-url <URL>]   # テスト専用の差し替え口（既定 https://index.crates.io）
```

- `check_version_bump::query_index`（sparse index 照会の fail-closed 契約）を
  そのまま再利用し、pin・契約の二重管理を避けた。
- 対象は生成プロジェクトのルート `Cargo.toml`・`wasm/Cargo.toml` の直接依存
  （`fandhe-frontend-* = "X.Y.Z"` 形式）。テーブル形式・path 依存の検出、
  既存 `[patch.crates-io]` セクションの検出はいずれも fail-closed エラーとする
  （想定外状態を無条件に上書きしない）。
- 依存 1 件ごとに 1 行サマリ
  `template-app-wasm-smoke: dep=<crate> version=<v> resolution=<crates-io|path-override>`
  を出力する契約（`patch_template_smoke::format_dep_report`）。
- `.github/workflows/ci.yml` の `template-app-wasm-smoke` ジョブは「fw new」
  ステップの直後に本サブコマンドを実行する。`resolution=path-override` の
  発動時は `::warning::` アノテーション + Step Summary への転記でサイレントな
  弱体化にしない。index 到達不可・異常応答は `environment error: `
  プレフィックス付きで fail-closed に停止し、version-bump-guard と同型の
  `if PIPELINE; then ... fi` 判定パイプラインで「runner/ネットワーク起因」と
  「コード起因」を CI アノテーションとして区別する。
- 発動有無を切り替える workflow_dispatch input・環境変数は設けていない
  （項目 4 の方針どおり）。
- CLI 契約の回帰テストは `crates/xtask/tests/cli_patch_template_smoke.rs`
  （終了コード・1 行サマリ書式・`[patch.crates-io]` 注入・`Cargo.lock` 削除・
  各エラー分類を固定）。

### 実装結果（イシュー #895）

#885 の対応範囲は `template-app-wasm-smoke` ジョブのみだったため、
`.github/workflows/ci.yml` の `test` ジョブが実行する
`crates/cli/tests/new_gate_e2e.rs::fw_new_app_template_output_passes_fw_gate`
（および `fw_new_app_template_default_escape_check_detects_injected_violation`）
には同型のデッドロックが残存していた。イシュー #895 で `xtask
patch-template-smoke` をテスト側から再利用する形で是正した。

- `new_gate_e2e.rs::apply_patch_template_smoke`（テストローカルヘルパー）
  が `cargo run --locked -p xtask -- patch-template-smoke --project-dir
  <scratch> --repo-root <このリポジトリの checkout 絶対パス>` をサブプロセス
  として起動する。`Command` への引数個別渡し（シェル非経由）であり、
  `project_dir`/`repo_root` はテストが自ら生成した scratch パス・
  `canonicalize()` 済みリポジトリルートで外部入力ではない。
- `xtask` のライブラリ化・`fandhe-frontend-cli` への dev-dependency 追加は
  行わなかった（`fandhe-frontend-cli` は crates.io 公開済みかつ外部依存ゼロ
  方針を維持しており、依存グラフへの影響を避けるため）。サブプロセス方式は
  依存グラフを一切変えず、smoke ジョブと完全に同一の CLI 契約（1 行サマリ・
  `environment error: ` プレフィックス・終了コード）を再利用できる。
- `fw gate` は cargo 起動へ常に `--locked` を付与するため、フォールバック
  発動時（`[patch.crates-io]` 注入に伴いルート `Cargo.lock` が削除される）は
  テスト側で `cargo generate-lockfile` を実行して再生成してから `fw gate` を
  呼ぶ。再現性低下は smoke ジョブ側と同じく既知・許容の判断（本文書 §5
  項 2 の判断をテスト経路にも踏襲）。`wasm/Cargo.lock` は `fw gate` の対象
  外（`fw gate` はプロジェクトルートのみをビルド対象にする）のため再生成
  不要。
- `.github/workflows/ci.yml` の `test` ジョブは、従来の 2 ステップ
  （`--skip example_` / `example_` フィルタ）を 3 ステップへ再編した:
  1. `--skip example_ --skip fw_new_app_template`（examples・app テンプレート
     を除く残り 7 件）
  2. `fw_new_app_template` フィルタ（app テンプレート gate e2e 2 件）。
     `resolution=path-override` を含む出力があれば `::warning::` + Step
     Summary へ転記し、失敗時は `environment error: ` プレフィックス有無で
     「runner/ネットワーク起因」と「コード起因」を CI アノテーションとして
     区別する（version-bump-guard・smoke ジョブと同型の判定パイプライン）。
  3. `example_` フィルタ（examples e2e 5 件、従来どおり）
  3 フィルタが相互排他かつ `new_gate_e2e.rs` 全 14 件を重複・漏れなく
  網羅することは `cargo test ... -- --list` で確認済み（7 + 2 + 5 = 14）。
- サマリ行プレフィックス `template-app-wasm-smoke: ` はテスト経路でも
  そのまま共用する（呼び出し元別のプレフィックス化は契約変更を伴うため
  見送り。`patch_template_smoke.rs`/`main.rs` のドキュメンテーションコメント
  へ呼び出し元が 2 経路になった旨を追記済み）。
- 緩和用の環境変数・CLI フラグは追加していない（項目 4 の迂回禁止原則を
  テスト経路にも継続適用）。
- 全依存が公開済みの通常時（本 PR 時点の `templates/app` 依存はすべて
  公開済み）は `apply_patch_template_smoke` がファイルを一切変更せず
  `resolution=crates-io` のみを報告してそのまま `fw gate` へ進むことを
  ローカル実行で確認済み（crates.io 実解決の検証能力は不変）。

## 6. 暫定運用（案 2 実装済み（#885）につき原則不要）

案 2（`patch-template-smoke` フォールバック）は実装済みであり、
templates/app が依存する crates.io バージョン依存クレートのバンプ PR は
本フォールバックにより smoke ジョブが green のまま進行できる。以下は
案 2 実装前に運用していた緊急手順の記録であり、正式運用として推奨するもの
ではない（フォールバックが何らかの理由で機能しない場合の最終手段としてのみ
参照する）。**ai-review 導入後（イシュー #1306）は §10「同時公開フロー」が
正式な選択肢であり、下記手順 2 の「公開後は当該 PR へ一切 push しない」は
§10.2 項目 3・4 の「lock 再生成コミットは許容し、それ以外の追加変更・
force-push を禁止する」条件付き許容へ読み替える。**

1. PR を最終形まで完成させ、レビュー完了後に release.yml を PR ブランチ ref
   から `mode: publish` で実行する。
2. **公開後は当該 PR へ一切 push しない**（再バンプループ防止。PR #872 の
   実例が示すとおり、公開後の追加 push は version-bump-guard の再検知 →
   再バンプ → 再公開を招く）。
3. 失敗している smoke ジョブのみ re-run する。
4. green 化を確認したら即マージする。
5. やむを得ず追加 push が必要になった場合は、再バンプおよび再公開を受け
   入れる（PR #872 と同じ経路をたどることを許容する）。

## 7. 不採用案の再評価トリガー

案 3（マージ後公開の自動化）は、案 2 運用後もテンプレート依存クレートの
バンプ頻度が高く、マージ後の release.yml 手動実行が月あたり一定回数
（目安: 月 4 回超）の負担となった場合に再評価する。再評価時は
`CARGO_REGISTRY_TOKEN` の自動供給経路拡大に伴うサプライチェーン面の露出増
（security.md A08）を主要な検討事項とする。

上記トリガーに基づく実際の再評価を実施した結果は §9（イシュー #896）に
記録済みである。

## 8. `.claude/rules/ci.md`・CLAUDE.md への反映

本イシュー（#884）に対応する PR で、`.claude/rules/ci.md` の
`version-bump-guard` ジョブの記述末尾へ本文書への参照を追記済みである
（受け入れ条件「`.claude/rules/ci.md` から設計文書への参照が追記されている」
を充足）。CLAUDE.md の `docs/ci/` 列挙にも本文書名を追加済み。

## 9. 案 3 の再評価（イシュー #896）

§7 の再評価トリガーに基づき、案 2（`patch-template-smoke` フォールバック）
実装後の運用実績を踏まえて案 3（マージ後 crates.io 公開の自動化）を
再評価する。構成は `docs/ci/cargo-semver-checks-evaluation.md`（イシュー
#656）と同型（運用実績の集計 → 評価 → 結論 → 再評価トリガー → 将来参考メモ）
とする。

### 9.1 運用実績の集計

- **観察対象・起点**: 案 2 はイシュー #885 で `xtask patch-template-smoke`
  として実装され、PR #893（マージコミット `2aefada`、
  2026-07-24T15:55:48Z（UTC。ローカル表記では 2026-07-25T00:55:48+09:00）
  マージ）で main へ入った。案 3 が対象とする「案 2 運用後のマージ後
  release.yml 手動実行」の集計はこの時刻以降を起点とする。
- **本評価作成時点**: 2026-07-24（マージから数時間程度）。**観察期間は
  実質ゼロ**であり、cargo-semver-checks 評価（イシュー #656、観察期間
  実質 1 日・PR 1 件で見送り結論）よりもさらに短い。
- **案 2 マージ以降のマージ後 release.yml 実行回数**: 0 件。
  `gh run list --workflow release.yml` の全履歴（直近 50 件、
  2026-07-21T15:35Z〜2026-07-24T14:18Z）はいずれも案 2 マージ時刻
  （2026-07-24T15:55:48Z）より前であり、マージ後の release run 自体が
  まだ 1 件も発生していない。
- **案 2 マージ以前の実績（参考。案 3 の判定対象には含めない）**:
  `headBranch` 別に分類すると、`main`（通常のマージ後手動公開、初回一括
  公開 #608 等を含む）が大半を占める一方、PR ブランチからの緊急公開が
  2 系統確認できる: `feat/843-signature-pad`（PR #872 の再バンプループ、
  同一クレートへの publish run が 2 回連続）・
  `fix/632-embedded-example-drift`（同一 PR ブランチへの release run が
  4 回連続）。これらはいずれも案 2 導入前の「三すくみデッドロック」回避を
  目的とした緊急手順（§6）の実例であり、案 2 導入後は smoke ジョブの
  フォールバックにより発生しなくなる想定の事象である。案 3 の再評価トリガー
  （§7、「月 4 回超」）が対象とするのは案 2 運用下でのマージ後手動実行の
  負担であり、これらの導入前の緊急公開実績はその判定に含めない。
- **案 2 マージ直後の main CI（run 30107372939、2026-07-24T15:55:52Z 開始）**:
  `fw new --template app` の wasm ビルド込み e2e ジョブを含め全ジョブ
  green。ただし本 run は「フォールバック実装コードがマージ後の CI でも
  green であること」を確認したのみで、実際にバンプ済み未公開バージョンに
  対してフォールバックが発動した実績（`resolution=path-override`）では
  ない（案 2 マージ時点でテンプレート依存クレートに未公開バンプは存在
  しないため）。
- **評価可能になる条件**: 以下のいずれかを満たした時点で改めて定量評価を
  行う。
  1. 案 2 運用下でテンプレート依存クレート（core / app / interactive /
     wasm-client）の version バンプを伴う PR が 3 件以上マージされ、
     マージ後 release.yml 実行の所要時間・頻度が観測できること。
  2. 案 2 マージから観察期間が 1 か月以上経過していること。
  3. `resolution=path-override`（フォールバック発動）が 1 回以上記録され、
     発動から実際の crates.io 公開までのリードタイムが実測できること。

集計に用いたコマンド（再現用。PR 本文・ログはユーザー制御の信頼しない
入力のため、シェルへ直接展開せず `--json`/`--jq` の構造化出力のみを
参照した）:

```bash
git log --format='%H %cI %s' -1 2aefada

gh run list --workflow release.yml \
  --json databaseId,createdAt,headBranch,conclusion -L 50

gh run list --workflow ci.yml --branch main \
  --json databaseId,createdAt,conclusion -L 20

gh run view <run-id> --json jobs \
  --jq '.jobs[] | select(.name | contains("template-app-wasm-smoke")) | {name,conclusion}'
```

### 9.2 論点評価

§3 の案 3 評価時点から状況が変化したかを 3 論点で確認する。

1. **不可逆操作の承認境界**: release.yml は現在も `workflow_dispatch` +
   `mode: publish` の明示選択のみを公開の承認境界としている（§2）。
   main push トリガーへ置き換える場合、fail-closed に定義するために
   最低限次の要素が必要になる: (a) バンプ検知の決定的判定
   （`check_version_bump` が既に持つロジックを流用可能）、(b) 対象クレート
   の許可リスト固定（release.yml の `crate` choice 型入力と同じ 11 件
   固定）、(c) 公開失敗時に後続の自動公開を止め手動復旧に倒す挙動、
   (d) 二重公開防止（sparse index の既公開チェックを `query_index` から
   流用可能）。これらを実装しても、「レビュー済み main のコードのみが
   対象になる」利点と「公開の実行自体に人間の明示判断が介在しなくなる」
   というトレードオフは変わらず残る。案 2 採用時の判断
   （§4「不可逆操作の承認境界を一切動かさない唯一の案」を他の 3 軸より
   優先する）から状況の変化はない。
2. **`CARGO_REGISTRY_TOKEN` の供給経路**: 現状は `workflow_dispatch` の
   `mode: publish` 選択時のみステップ限定注入（§2・`.claude/rules/ci.md`）
   であり、これを push トリガーの常時稼働ワークフローへ拡大することは
   トークンの到達可能面を増やす（security.md A08 相当。悪意ある/侵害された
   依存や Action がワークフロー実行のたびにトークンへ到達し得る経路が
   常設される）。`pull_request` 系イベントとの分離維持（フォーク PR から
   トークンへ到達できない設計）は自動化後も維持できるが、
   `workflow_dispatch` 限定という現在の「発火条件そのものが人間操作」な
   構造は失われる。この評価軸も §3 の案 3 評価から変化していない。
3. **依存順公開の自動化可否**: release.yml は現状クレート横断の順序保証を
   持たない（§2）。自動化する場合は `cargo metadata` ベースの依存グラフを
   トポロジカルソートし、公開後の sparse index 反映待ち（headless-ui →
   pre-styled-ui のバンプ時に実際に必要だった反映確認、`.claude/rules/ci.md`
   の `dep-version-check` 項参照）を組み込む実装が要る。
   `xtask check-dep-versions`（イシュー #657）が既に workspace 内の
   `path + version` 併記依存グラフを `cargo metadata --no-deps` から
   構築しているため、依存順序の抽出自体は実装可能性として既存資産を
   流用できる。ただし本評価時点でこの部分の実装は行っていない
   （実装可否の評価に留める）。

### 9.3 結論

**現時点では見送りを継続する。** 根拠:

1. **観察期間が実質ゼロ**: 案 2 マージから本評価作成までの間にマージ後
   release.yml 実行が 1 件も発生しておらず、§7 の再評価トリガー
   （「月 4 回超」）を判定する材料が存在しない。cargo-semver-checks 評価
   （観察期間 1 日で見送り）よりもさらに短い観察期間で「採用」へ倒す
   根拠はない。
2. **承認境界・トークン露出の論点に状況変化がない**: §9.2 の論点 1・2 は
   案 2 採用時（§4）の評価から変わっておらず、案 3 の本質的なリスク
   （不可逆操作の自動化・トークン供給経路拡大）は解消されていない。
3. **案 2 により当面のブロッカーは解消済み**: 案 2（`patch-template-smoke`）
   により PR 進行を妨げていた三すくみデッドロック（§1）は解消されており、
   案 3 が解決しようとしていた残課題は「マージ後の release.yml 手動実行が
   1 回発生する」という定常運用上の軽微な手作業のみである。この手作業量
   （§7 の目安: 月 4 回超）が負担化している実績がまだない以上、
   不可逆操作の承認境界を弱める変更に踏み切る理由がない。

### 9.4 再評価トリガー（更新）

§7 のトリガーを踏襲しつつ、以下を追加する。次のいずれかに該当した場合、
再評価のためのイシューを起票する:

- 案 2 運用下でのマージ後 release.yml 手動実行が月あたり 4 回超に達した
  場合（§7 の既存トリガー）。
- `patch-template-smoke` のフォールバック発動（`resolution=path-override`）
  が恒常化し、フォールバック発動から実際の crates.io 公開までのリードタイム
  （バンプ先バージョンが未公開のまま生成プロジェクトが妥当性検証を受け続ける
  期間）が定常的な問題として顕在化した場合。
- 公開クレート数・公開頻度が大きく増え、マージ後公開の自動化による手作業
  削減効果が、承認境界を弱めるリスクを明確に上回ると判断できる材料が
  揃った場合。

### 9.5 採用する場合の実装方式メモ（将来の再評価用参考）

- トリガー判定: `check_version_bump` の crates.io sparse index 照会
  （`query_index`）と `cargo metadata` によるバンプ検知ロジックをそのまま
  再利用する。
- 対象クレートの許可リスト: release.yml の `crate` choice 型入力にある
  固定選択肢（11 件）をそのまま流用し、リスト外のクレートは対象にしない
  （新規クレート追加時は明示的なリスト更新を要求する）。
- 依存順制御: `xtask check-dep-versions`（イシュー #657）が構築する
  workspace 内 `path + version` 併記依存グラフを流用し、トポロジカル
  ソート順に公開する。公開後は sparse index への反映を
  `check_version_bump::query_index` 相当のポーリングで確認してから次の
  クレートへ進む。
- トークン供給: 現行の「`mode: publish` 選択ステップにのみ限定注入」の
  原則を維持し、自動実行ワークフローでも「公開を実行するジョブ内の
  該当ステップの `env:` にのみ注入・ログ非出力」を踏襲する。
  `pull_request` 系イベントとの分離（フォーク PR からトークンへ到達
  できない構成）は必須要件とする。
- 失敗時の挙動: 公開失敗時は後続クレートの自動公開を停止し、手動復旧
  （release.yml の `workflow_dispatch` 実行）へフォールバックする
  「fail-closed」設計とする。既存の `environment error: ` プレフィックス
  による環境エラーとコード起因失敗の区別規約（`docs/design/gate-design.md`
  §2.3a）を踏襲する。
- 二重公開防止: `check_version_bump::query_index` による既公開チェックを
  公開直前にも再照会し、トリガーから公開実行までの間に他経路（手動
  `workflow_dispatch` 等）で先に公開済みになっていた場合はスキップする。

## 10. 同時公開フロー（ユーザー決定 2026-08-10、イシュー #1306）

### 10.1 背景（ai-review 導入後の新たなデッドロック）

案 2（`patch-template-smoke`）は `template-app-wasm-smoke` ジョブ・app テンプレート
gate e2e の三すくみ（§1・§5）を解消したが、`templates/app/wasm/Cargo.lock`
自体の再生成は依然として crates.io 側にバンプ先バージョンが公開されるまで
不能である（`Cargo.lock` はチェックサム込みでロックするため、未公開バージョン
に対しては生成できない）。従来はこの lock 再生成を公開後の後続 PR へ先送りする
運用だった（PR #1148 → #1150 が先例）。

しかし ai-review（イシュー #1275/PR #1278 で導入、P0/P1 指摘は必須マージ
条件）は stale な `Cargo.lock`（依存先バージョンと不整合な lock）を P1 として
検知するため、「バンプ PR 内では lock を更新できない」「lock を更新しない
PR は ai-review が P1 でブロックする」という新たな構造的デッドロックが
PR #1304 で顕在化した。後続 PR への先送りは ai-review 導入前提では
機能しない。

### 10.2 許容するフロー

上記デッドロックの解消として、ユーザーは「バンプ PR が open のまま、当該 PR
ブランチの承認 SHA に固定した一時ブランチ（`release-pin/...`）を dispatch の ref として release.yml（`mode: publish`）で先行公開し、同一 PR 内で
`templates/app/wasm/Cargo.lock`（および `crates/cli/templates/` の同梱コピー）
を公開済みバージョンで再生成してから merge する」フロー（**同時公開フロー**）
を許容する 2026-08-10 に決定した。適用条件は以下のすべてを満たすこととする。

PR のコミットからの公開には環境 `crates-io-release` の一時許可が必要。手順は本節の「公開経路: 承認 SHA に固定した一時ブランチの一時許可」に従う（イシュー #3907、決定は #3916）。`fandhe-frontend-cli` はこのフローで先行公開せず、本節の「cli の公開順序」に従う。 cli も同じ一時ブランチ経路で、lock 再生成後にマージした `main` の SHA に固定して公開する。

1. **verify（dry-run）を先行実行して green を確認してから `mode: publish` を
   実行する**: release.yml の `mode: dry-run-only`（既定・安全側、§2）で
   `cargo package`/`cargo publish --dry-run` が通ることを確認する。ただし
   dry-run の green は `mode: publish` 実行の**必要条件の 1 つ**にすぎず、
   単独では十分条件にならない（次項参照）。
2. **`mode: publish` 実行前に、PR の CI・ai-review の状態を確認する**:
   公開は不可逆操作（yank のみ可能、取消不能）であるため、dry-run 成功のみを
   根拠に実行しない。実行前に次の両方を満たすことを確認する。
   - **CI**: 当該 PR の CI チェックのうち、「未公開バージョン起因で構造的に
     fail するもの」（`template_vendor_drift`・`template-app-wasm-smoke`・
     ai-review の stale lock 指摘。項目 4 で個別に扱う）を除く全チェックが
     green であること。**`version-bump-guard` はこの除外対象に含めない**:
     `version-bump-guard` は「対象クレートの `version` が crates.io の既公開
     バージョンと同じ」場合にのみ FAIL する設計であり、バンプ先バージョンが
     単に未公開であること自体では構造的に fail しない（`check_version_bump`
     の判定条件参照）。したがって公開前（`mode: publish` 実行前）の
     `version-bump-guard` は green であることを必須とする。公開前に fail
     している場合はバンプ漏れ・`version` 誤記・免除設定の不備を示す
     コード起因のシグナルであり、公開前の red を「公開すれば直る」と扱って
     素通りさせない（fail-closed の弱体化を避ける）。公開により当該
     バージョンが crates.io の既公開バージョンへ転じた**後**にのみ、
     `version-bump-guard` は再判定で FAIL へ転じ得る。この公開後の FAIL は
     項目 5 の免除手順で扱う。これらを除いた時点で red のチェックが 1 件でも
     あれば、その原因を解消してから公開する（未公開バージョン起因以外の
     red を「公開すれば直る」と誤認して素通りさせない）。
   - **ai-review**: 直近の ai-review 実行結果を確認し、findings が
     「template lock の未公開バージョン起因の stale 指摘」（§10.1 で説明した
     既知パターン。lock のチェックサムが未公開バージョンと整合しないことを
     指摘するもので、公開により解消される）**のみ**であることを確認する。
     それ以外の P0/P1 指摘が 1 件でも残っている場合は、修正 push → codex
     再実行で green 化するか、指摘が上記の既知パターンのみに収束するまで
     `mode: publish` を実行しない（未確認の P0/P1 を残したまま公開しない）。
3. **公開順序は依存グラフに従う**: workspace 内 `path + version` 併記依存
   （`xtask check-dep-versions`〔イシュー #657〕が構築するグラフと同じ）の
   トポロジカル順で公開する（例: `fandhe-frontend-wasm-client` を公開してから
   これに依存する `fandhe-frontend-wasm-full` を公開する）。依存先が sparse
   index へ反映される前に依存元を公開すると `cargo publish` 自体が失敗する
   ため、この順序は正しさの前提でもある。**`fandhe-frontend-cli` はこの順序の対象外とする。** cli は workspace 内依存を持たないためトポロジカル順では先頭になるが、同梱テンプレートが他クレートの公開版に依存するため、最後に公開する（本節「cli の公開順序」）。
4. **公開後は同一 PR 内で template lock を速やかに再生成する**:
   公開完了（sparse index への反映確認、`check_version_bump::query_index` 相当の
   照会で確認できる）後、次の 4 ファイルを公開済みバージョンで再生成する
   （`crates/cli/templates/` は `fw new --template app` 埋め込み用の同梱コピーで、
   `template_publish_copy_drift.rs` がバイト一致を検証する）。
   - `templates/app/Cargo.lock`
   - `templates/app/wasm/Cargo.lock`
   - `crates/cli/templates/app/Cargo.lock`
   - `crates/cli/templates/app/wasm/Cargo.lock`

   これにより `template_vendor_drift`・`template-app-wasm-smoke` を green 化する。
5. **`version-bump-guard` は、実際の公開完了を確認した後にのみ
   `version-bump-exempt` 宣言で免除する**:
   項目 1〜2 の確認を経て `mode: publish` を実行し、sparse index への反映
   （`check_version_bump::query_index` 相当の照会）で公開完了を確認した
   **後**に限り、本項目の免除を適用する。公開完了により `version-bump-guard`
   （`.github/workflows/ci.yml`・`crates/xtask/src/check_version_bump.rs`）
   の判定条件（「公開済みクレートの `src/`・`Cargo.toml`・`build.rs` に base
   比の差分がある」かつ「`version` が crates.io 既公開バージョン」）を PR
   ブランチ自身が満たすようになり、再実行のたびに FAIL へ転じる（§1 の
   PR #872「再バンプループ」と同型の検知。項目 7 の force-push 禁止だけでは
   防げない、push なしの再実行でも同じ判定になるため）。この経路は
   `.claude/rules/coding-rust.md`・`.claude/rules/ci.md` が定める既存の免除
   手段（PR 本文へ `version-bump-exempt: <crate-name>`（クレート名の完全一致・
   理由を同一行に記載）を宣言する）を使う。「公開は本 PR から実施済み
   （イシュー #1306 の同時公開フロー）」等、公開済みである旨を理由として明記
   する。包括免除（クレート名を伴わないマーカーのみ）は認めない
   （security.md A05）。公開完了前（項目 1〜2 の段階）はこの免除を適用せず、
   `version-bump-guard` の red はコード起因の問題として解消する（項目 2 の
   除外対象に含めない方針と整合させる）。免除の対象は PR ブランチから公開したクレートだけとし、マージ後に `main` から公開する cli には宣言しない。
6. **merge 前に green 化を確認する**: `template_vendor_drift`・
   `template-app-wasm-smoke`・`version-bump-guard`（免除適用込み）・
   ai-review のいずれも green であることを確認してから merge する
   （項目 2 は `mode: publish` 実行前の確認であり、本項目は lock 再生成
   （項目 4）・免除宣言（項目 5）の反映後、最終的に merge 可能な状態に
   なっていることを再確認するもの）。
7. **公開実行後の当該ブランチへの force-push・公開済みバージョンに影響する
   追加変更は禁止する**: crates.io は yank 以外で取り消せないため、`mode:
   publish` 実行時点のコード内容が当該バージョンとして確定する。公開後に
   同一バージョンのソース内容を変える追加コミット（force-push によるものを
   含む）は、公開物と PR 上のコードが乖離する事態を招くため行わない
   （lock 再生成・ドキュメント調整等、公開済みバージョンの実体に影響しない
   変更は対象外）。この制約は §1 の PR #872「再バンプループ」が示した問題
   （公開後の追加 push が version-bump-guard を再度発火させ再公開を招く）
   を回避する目的も兼ねる。
8. **`mode: publish` の明示選択という承認境界は不変とする**: 自動化しない。
   トークン供給経路（`CARGO_REGISTRY_TOKEN` の `mode: publish` ステップ限定
   注入、§2・`.claude/rules/ci.md`）もそのまま維持する。
   環境の一時許可は、公開のたびにユーザーの明示的な承認を得て、環境を変更できる管理者が行う。CI・hooks からは実行せず、エージェントが独断で実行しない。`CARGO_REGISTRY_TOKEN` は現在 Organization シークレットで、環境シークレットへの移行は方針決定のみで未完了（#3907）。このため環境の許可は誤操作を防ぐ境界であり、トークンの利用そのものを制限する境界ではない。

#### 公開経路: 承認 SHA に固定した一時ブランチの一時許可（イシュー #3907、決定 #3916、2026-11-23）

環境 `crates-io-release` の許可は通常 `main` ブランチのみ。`v*` タグの許可は 2026-11-23 に削除した。環境の保護ルールは branch policy のみで、required reviewers はない。PR ブランチから公開するには一時許可を追加し、次の前提と 5 つのガードを守る。

前提（承認ゲート、P0 対策）: 環境の許可はブランチ名に対して付与され、dispatch の実行者・承認済みクレート・版を検証しない。このため、一時許可の間に dispatch 権限を持つ別の操作者が個別承認のない公開を起こし得る。PR 経路は、環境 `crates-io-release` に required reviewers（公開承認者）が設定されている場合だけ使う。承認者は各 publish ジョブの承認時に、実行者・対象 SHA（一時ブランチ名の SHA 12 桁）・クレート・版を、ユーザーが承認した公開内容と照合してから承認する。設定は管理者がユーザーの承認を得て行い、エージェントは変更しない。未設定の間は PR 経路を使わず、スクリプトも失敗する（cli の `MODE=main` は対象外）。cli の PR 経路での除外は、スクリプトのほか、この承認者の照合でも確認する。

前提（P0 対策）: 環境の branch policy はブランチ名しか許可せず SHA を固定しない。このため、許可を追加する前に、一時ブランチ `release-pin/**` の更新・強制 push・削除をサーバー側で禁じる必要がある。リポジトリ ruleset `release-pin-protect`（対象 `refs/heads/release-pin/**`、enforcement `active`、ルール `update`・`non_fast_forward`・`deletion`、`creation` は禁じない、bypass はリポジトリ管理者のみ）を、ユーザーの承認を得て管理者が一度だけ作成する。bypass は作成者がスクリプトの cleanup で一時ブランチを削除するためだけに使う。ruleset の作成・変更はエージェントが行わず、スクリプトは作成しない。スクリプトは一時ブランチを作った直後に `rules/branches/<branch>` でこの 3 ルールが当該ブランチに適用されていることを確認し、さらに適用元 ruleset が名前 `release-pin-protect`・enforcement `active`・対象 `refs/heads/release-pin/**` のみ・bypass が空でなく、すべてリポジトリ管理者（RepositoryRole、actor_id 5）かつ `bypass_mode` が `always`（cleanup の直接削除に適用される。`pull_request` は不可）であることを取得して確認する。取得は `gh api --jq` で行い、スタンドアロンの `jq` には依存しない。満たさなければ、または確認できなければ許可を追加せずに失敗する。ruleset が無い間は PR ブランチからの公開経路を使わない。

1. 公開対象は更新可能な PR ブランチではなく、承認 SHA に固定した一時ブランチ（`release-pin/pr<番号>-<SHA 12 桁>-<時刻>-<乱数>`）とする。スクリプトが承認 SHA を指す一時ブランチを作り、その名前を完全一致で 1 件だけ許可に追加して policy id を控える。PR ブランチが公開中に進んでも、公開される ref は動かない。名前は一意なので、削除は自分が作った id・ブランチだけに限る。glob 文字を含む名前は使わない（`name` は `File.fnmatch` のパターンとして解釈される）。`type=branch` を明示する。
2. 公開前に、PR の head SHA が承認 SHA と一致し、`release.yml` が `main` と同一であることを確認する。実行されるワークフローは対象 ref の版で、`cargo publish` の検証ビルドはトークンがある環境で対象コミットのコードを実行するため、どちらも公開前の確認対象とする。dispatch の直前に一時ブランチが承認 SHA のままであることを再確認し、dispatch 後は各 run の `headSha` も照合する。ref は上記 ruleset で更新できず、dispatch が解決する SHA は承認 SHA に固定される。`headSha` の照合は追加の検知で、照合後のキャンセルには頼らない。
3. 依存順に公開する。クレート名・版は、許可の追加前にすべてのレベルを解析し、承認コミット上の公開対象クレートと版に一致することを検証する。各レベルは、前のレベルの公開と sparse index への反映を確認した後に、そのレベルの全クレートを承認 SHA 上で `mode: dry-run-only` で dispatch し、全 run の成功を確認してから `mode: publish` を dispatch する。先行 dry-run が成功していないクレートは公開しない。
4. dispatch の成否は、dispatch 応答の run ID（`return_run_details`）で確認する。ブランチ上の run 一覧に新規 run が 1 件現れたことは今回の run の根拠にしない（別操作者の run を取り違えるため）。その run ID の `headSha`・ブランチ・event を承認 SHA の一時ブランチと照合し、dry-run の成否もその run ID の結論で判定する。応答が不明（run ID を取得できない）な dispatch があれば、実公開へ進まない。
5. 成否にかかわらず、cleanup は次の順で行う。(1) 許可を解除する。(2) ロックを保持したまま、許可一覧が `main` のみに戻ったことを確認する。許可の検索・削除に失敗した場合や一覧を確認できない場合は、ブランチとロックを保持する（許可の存在確認で API エラーを空一覧として扱わない。名前は一意で、許可を追加する前に不存在を確認できたものだけを自分の許可として削除する）。許可を先に解除するため、公開中に中断すると verify 後の publish ジョブが環境の許可なしで失敗し得る。その場合は下記「再開」の項目 3 のとおり未公開のクレートだけを再実行する。(3) 今回の全 run の終了を、取得済み run ID の個別照合で確認する（ブランチ名で検索した一覧が空でも終了済みとは扱わない）。受理の有無や run ID を確認できない dispatch があれば、許可の解除を試みたうえで、ブランチとロックを保持して run ID・ブランチ名を表示し、失敗終了する。(4) (1)〜(3) がすべて確認できたときだけ、自分が作った一時ブランチを削除し、最後にロックを解放する。ブランチの削除に失敗し、ref の不存在（404）も確認できないときは、ロックを保持して非ゼロで終了する。一時ブランチ・ロック・許可は、作成の成功を確認したものだけを自動削除する。ブランチ作成の応答を確認できなかったときは削除せずに識別情報を表示し、下記「途中で失敗・中断したときの再開」に引き継ぐ。
6. cli は本節「cli の公開順序」に従い、マージ後の `main` の先端 SHA に対して同じスクリプトを `MODE=main` で実行して公開する。`--ref main` での dispatch は、dispatch 時点の先端を解決し dry-run 済みの SHA と別のコミットを公開し得るため使わない。

スクリプトは起動直後に復旧用ログ（`mktemp` が返す `crates-publish-recovery.*`）を作り、一時ブランチ名・ロック・policy id と、dispatch ごとの試行記録（crate・版・mode、API 呼び出しの前に追記）と、取得した run ID を追記する。run ID のない `attempt` 行は、受理の有無が未照合の試行として復旧時に確認する。trap が動かない強制終了の後も、このログと「再開」の項目 2 で今回の run を特定する。待機には上限を設け、run の待機は 1 run あたり 1 時間、sparse index の取得は接続 10 秒・全体 30 秒で打ち切る。dispatch 後の run 照合で取得に失敗しても、数回リトライし、取得できないままなら不一致とは扱わず（cancel せず）停止する。

環境の変更は `refs/release-lock/crates-io-release` の作成で直列化する。作成に成功した操作だけがロックを持ち、他の操作は失敗して何も変更しない。run は一時ブランチ上の run だけが自分のものなので、dispatch ごとに run ID を記録し、その ID で照合・監視する。監視は `gh run view` で状態を取得し、run の失敗と API エラーを区別する。状態を確認できないときは対象 run ID を表示して停止する。

手順: 次のスクリプトを、ユーザーの承認後にリポジトリの clone で実行する。引数 1 つが依存レベル 1 つ。

```bash
#!/usr/bin/env bash
# 使い方（cli 以外）: PR=<番号> APPROVED_SHA=<40 桁> bash guard.sh "crate:ver crate:ver" "crate:ver" ...
# 使い方（cli）: MODE=main APPROVED_SHA=<マージ後の origin/main の 40 桁> bash guard.sh "fandhe-frontend-cli:ver"
# 引数 1 つが依存レベル 1 つ。人が承認のうえ手元で実行する
set -euo pipefail
MODE=${MODE:-pr}
: "${APPROVED_SHA:?}"
REPO=Fandhe-AI/fandhe-frontend
API="repos/$REPO/environments/crates-io-release/deployment-branch-policies"
LOCK_REF=refs/release-lock/crates-io-release
fail() { echo "error: $*" >&2; exit 1; }

# --- 公開前の検証（環境・ブランチ・dispatch には一切触れない） ---
[[ $MODE == pr || $MODE == main ]] || fail "MODE must be pr or main"
[[ $APPROVED_SHA =~ ^[0-9a-f]{40}$ ]] || fail "APPROVED_SHA is malformed"
[[ $# -gt 0 ]] || fail "pass at least one level"
git fetch -q origin main
if [[ $MODE == pr ]]; then
  : "${PR:?}"
  [[ $PR =~ ^[0-9]+$ ]] || fail "PR is malformed"
  pr_info=$(gh pr view "$PR" -R "$REPO" --json headRefName,headRefOid,isCrossRepository,state --jq '[.headRefName,.headRefOid,.isCrossRepository,.state] | @tsv')
  IFS=$'\t' read -r BRANCH HEAD CROSS STATE <<<"$pr_info"
  [[ $STATE == OPEN && $CROSS == false && $HEAD == "$APPROVED_SHA" ]] || fail "PR head is not the approved commit"
  git fetch -q origin "$BRANCH"
  git cat-file -e "$APPROVED_SHA^{commit}" || fail "approved commit is not available locally"
  git diff --quiet origin/main "$APPROVED_SHA" -- .github/workflows/release.yml || fail "release.yml differs from main"
  TAG="pr${PR}"
else
  # cli: マージ後の main の先端そのものだけを公開対象にする（PR 経路と同じ一時ブランチで固定する）
  [[ $(git rev-parse origin/main) == "$APPROVED_SHA" ]] || fail "origin/main is not the approved commit"
  [[ $# -eq 1 && $1 =~ ^fandhe-frontend-cli:[0-9.]+$ ]] || fail "MODE=main takes exactly one level with the cli entry only"
  TAG="main"
fi
# 承認コミット上の公開対象クレートと版（publish = false を除く）
manifest_versions() {
  local f
  git ls-tree -r --name-only "$APPROVED_SHA" -- crates | grep -E '^crates/[^/]+/Cargo\.toml$' | while read -r f; do
    git show "$APPROVED_SHA:$f" | awk '/^\[/{p=($0=="[package]")} p&&/^name *=/{gsub(/"/,"",$3);n=$3} p&&/^version *=/{gsub(/"/,"",$3);v=$3} p&&/^publish *= *false/{x=1} END{if(n!=""&&v!=""&&!x)print n, v}'
  done
}
KNOWN=$(manifest_versions)
SEEN=""
for level in "$@"; do
  [[ -n ${level//[[:space:]]/} ]] || fail "empty level"
  for e in $level; do
    [[ $e =~ ^(fandhe-[a-z0-9-]+):([0-9]+\.[0-9]+\.[0-9]+)$ ]] || fail "malformed entry: $e"
    c=${BASH_REMATCH[1]} v=${BASH_REMATCH[2]}
    if [[ $MODE == pr ]]; then [[ $c != fandhe-frontend-cli ]] || fail "cli needs MODE=main"; else [[ $c == fandhe-frontend-cli ]] || fail "MODE=main is for cli only"; fi
    printf '%s\n' "$KNOWN" | grep -qxF "$c $v" || fail "$c $v does not match a publishable crate at the approved commit"
    [[ " $SEEN " != *" $c "* ]] || fail "duplicate crate: $c"
    SEEN="$SEEN $c"
  done
done

# --- 状態（cleanup が参照する。作成成功を確認したものだけを削除する） ---
REL_BRANCH="release-pin/${TAG}-${APPROVED_SHA:0:12}-$(date +%s)-$RANDOM"
LOCK_HELD=0 REL_CREATED=0 REL_AMBIGUOUS=0 POLICY_TRIED=0 POLICY_ID="" DISPATCHED=0 RUN_IDS="" UNCONFIRMED=0 DISPATCH_UNKNOWN=0
# 強制終了（trap が動かない場合）でも手動復旧に使えるよう、一時ブランチ名と dispatch ごとの run ID を追記専用のログへ残す
RECOVERY_LOG=$(mktemp "${TMPDIR:-/tmp}/crates-publish-recovery.XXXXXX") || fail "could not create the recovery log"
note() { printf '%s %s\n' "$(date -u +%FT%TZ)" "$*" | tee -a "$RECOVERY_LOG" >&2; }
note "recovery-log=$RECOVERY_LOG branch=$REL_BRANCH lock=$LOCK_REF approved_sha=$APPROVED_SHA"
policies() { gh api "$API" --paginate --jq '.branch_policies[] | "\(.type):\(.name)"' | sort | paste -sd, -; }
own_policy_id() { gh api "$API" --paginate --jq ".branch_policies[] | select(.type == \"branch\" and .name == \"$REL_BRANCH\") | .id"; }
# 取得済みの run ID を 1 件ずつ終端状態（completed）と照合する。一覧が空でも終了済みとは見なさない
all_ids_done() { local id; for id in $RUN_IDS; do [[ $(gh run view "$id" -R "$REPO" --json status --jq .status 2>/dev/null) == completed ]] || return 1; done; }
# ブランチ名で検索した未完了 run（取得済み ID 以外の run を検知する追加確認。空でも十分条件にはしない）
active_runs() { gh run list -R "$REPO" -w release.yml -b "$REL_BRANCH" -L 100 --json databaseId,status --jq '.[] | select(.status != "completed") | .databaseId'; }
pin_ok() { [[ $(gh api "repos/$REPO/git/ref/heads/$REL_BRANCH" --jq .object.sha) == "$APPROVED_SHA" ]]; }
# 一時ブランチの更新・強制 push・削除をサーバー側で禁じる ruleset が効いていること。
# 返却ルールの種別だけでなく、名前付き ruleset の有効状態・対象・バイパス主体（リポジトリ管理者のみ）まで確認する
rules_ok() {
  local ids id
  ids=$(gh api "repos/$REPO/rules/branches/${REL_BRANCH//\//%2F}" \
    --jq '[.[] | select(.type == "update" or .type == "non_fast_forward" or .type == "deletion") | .ruleset_id] | unique | .[]') || return 1
  [[ -n $ids ]] || return 1
  for id in $ids; do
    # bypass_actors は空・欠落を不可とし（all は空配列で真になるため length > 0 を併記）、cleanup の直接削除に効く bypass_mode "always" だけを許す
    [[ $(gh api "repos/$REPO/rulesets/$id" --jq '
      .name == "release-pin-protect" and .enforcement == "active"
      and ((.conditions.ref_name.include // []) == ["refs/heads/release-pin/**"])
      and ((.conditions.ref_name.exclude // []) == [])
      and ([.rules[].type] | (index("update") != null and index("non_fast_forward") != null and index("deletion") != null))
      and ((.bypass_actors // []) | (length > 0 and all(.actor_type == "RepositoryRole" and .actor_id == 5 and .bypass_mode == "always")))' 2>/dev/null) == true ]] && return 0
  done
  return 1
}

cleanup() {
  local rc=$? id now act out gone drained=1
  trap - EXIT INT TERM HUP
  # 1) 許可を先に解除する（開始済みの publish ジョブは止まらないが、新たな ref の公開経路を閉じる）。
  #    POST の結果が不明でも、試みた場合に限り一意名で自分の許可だけを探す
  id=$POLICY_ID
  if [[ -z $id && $POLICY_TRIED -eq 1 ]]; then id=$(own_policy_id 2>/dev/null) || { UNCONFIRMED=1; id=""; echo "error: could not search for our policy" >&2; }; fi
  if [[ -n $id ]]; then
    gh api --method DELETE "$API/$id" >/dev/null || { UNCONFIRMED=1; rc=1; echo "error: failed to delete policy $id" >&2; }
  fi
  # 2) ロックを保持したまま、許可一覧が main のみに戻ったことを確認する（確認できなければブランチとロックを保持する）
  now=$(policies 2>/dev/null) || now=unknown
  if [[ $now != "branch:main" ]]; then UNCONFIRMED=1; rc=1; echo "error: allow list is '$now', expected main only. Keeping the lock and the branch" >&2; fi
  # 3) 今回の全 run の終了を、取得済み run ID の個別照合で確認する。受理・run ID が不明な dispatch があれば確認不能として扱う
  if [[ $DISPATCH_UNKNOWN -eq 1 ]]; then
    UNCONFIRMED=1; rc=1
    echo "error: a dispatch was not confirmed to have a run ID. Keeping the lock and the branch (known run IDs:${RUN_IDS:- none}; check the Actions tab for runs on $REL_BRANCH; recovery log: $RECOVERY_LOG)" >&2
  elif [[ $DISPATCHED -eq 1 ]]; then
    drained=0
    for _ in {1..240}; do   # 最大約 1 時間
      if all_ids_done && act=$(active_runs 2>/dev/null) && [[ -z $act ]]; then drained=1; break; fi
      sleep 15
    done
    if [[ $drained -ne 1 ]]; then
      UNCONFIRMED=1; rc=1
      echo "error: could not confirm that every run on $REL_BRANCH has finished (known run IDs:$RUN_IDS). Keeping the lock and the branch" >&2
    fi
  fi
  [[ $REL_AMBIGUOUS -eq 0 ]] || { UNCONFIRMED=1; echo "error: could not confirm the creation of branch $REL_BRANCH (not deleted; keeping the lock). Check it and the lock in the recovery steps" >&2; rc=1; }
  # 4) 上の確認がすべて通ったときだけ、自分が作ったブランチ、続いてロックを削除する（ロック解放は最後）
  if [[ $UNCONFIRMED -eq 0 ]]; then
    if [[ $REL_CREATED -eq 1 ]]; then
      # 削除に成功したか、ref が存在しない（404）ことを確認できたときだけロックを解放する。確認できなければロックを保持して失敗終了する
      out=$(gh api --method DELETE "repos/$REPO/git/refs/heads/$REL_BRANCH" 2>&1) || {
        out=$(gh api "repos/$REPO/git/ref/heads/$REL_BRANCH" 2>&1) && gone=0 || { [[ $out == *"Not Found"* ]] && gone=1 || gone=0; }
        if [[ $gone -ne 1 ]]; then UNCONFIRMED=1; rc=1; echo "error: could not delete branch $REL_BRANCH. Keeping the lock" >&2; fi
      }
    fi
    if [[ $UNCONFIRMED -eq 0 && $LOCK_HELD -eq 1 ]]; then
      gh api --method DELETE "repos/$REPO/git/refs/${LOCK_REF#refs/}" >/dev/null || { echo "error: failed to delete lock $LOCK_REF" >&2; rc=1; }
    fi
  fi
  exit "$rc"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'exit 129' HUP

# P0 対策のサーバー側ゲート: 環境に required reviewers が無い間は PR 経路を使わない（承認者が実行者・SHA・クレート・版を run 画面で公開承認と照合する）
[[ $MODE == main ]] || [[ $(gh api "repos/$REPO/environments/crates-io-release" --jq '[.protection_rules[]? | select(.type == "required_reviewers")] | length') -ge 1 ]] \
  || fail "environment crates-io-release has no required reviewers: the PR path is not available"
# 環境の変更を直列化する（既存の ref の作成は失敗する。成功を確認した側だけが削除権を持つ）
gh api --method POST "repos/$REPO/git/refs" -f ref="$LOCK_REF" -f sha="$APPROVED_SHA" >/dev/null || fail "could not create $LOCK_REF (held by another publish, or the response was lost: check it)"
LOCK_HELD=1
[[ $(policies) == "branch:main" ]] || fail "allow list is not main only"
# 公開対象は更新可能な PR ブランチではなく、承認 SHA に固定した一時ブランチ
if gh api --method POST "repos/$REPO/git/refs" -f ref="refs/heads/$REL_BRANCH" -f sha="$APPROVED_SHA" >/dev/null; then
  REL_CREATED=1
else
  REL_AMBIGUOUS=1
  fail "branch creation was not confirmed: $REL_BRANCH"
fi
pin_ok || fail "pinned branch is not at the approved commit"
rules_ok || fail "the release-pin ruleset (update, non_fast_forward, deletion) does not apply to $REL_BRANCH"
existing=$(own_policy_id) || fail "could not list the environment policies (an API error is not an empty list)"
[[ -z $existing ]] || fail "a policy named $REL_BRANCH already exists"
POLICY_TRIED=1
POLICY_ID=$(gh api --method POST "$API" -f name="$REL_BRANCH" -f type=branch --jq .id)
note "policy-id=$POLICY_ID"

dispatch_one() { # $1=crate $2=version $3=mode。dispatch 応答の run ID を RUN_ID に入れる
  local resp info sha br ev i
  pin_ok || fail "pinned branch moved"
  DISPATCHED=1
  # 試行記録は API 呼び出しの前に残す（受理後〜run ID 追記前の強制終了でも、未照合の試行を復旧時に判定できる）
  note "attempt crate=$1 version=$2 mode=$3 branch=$REL_BRANCH (run ID pending)"
  # 応答から run ID を取得できない dispatch は、別操作者の run と区別できないため実公開へ進めない
  DISPATCH_UNKNOWN=1
  resp=$(gh api --method POST "repos/$REPO/actions/workflows/release.yml/dispatches" \
    -f ref="$REL_BRANCH" -f "inputs[crate]=$1" -f "inputs[version]=$2" -f "inputs[mode]=$3" -F return_run_details=true --jq .workflow_run_id) \
    || fail "dispatch for $1 was not confirmed (cleanup keeps the lock and the branch; check the Actions tab before retrying)"
  [[ $resp =~ ^[0-9]+$ ]] || fail "dispatch for $1 returned no run ID (cleanup keeps the lock and the branch; check the Actions tab before retrying)"
  RUN_ID=$resp
  RUN_IDS="$RUN_IDS $RUN_ID"
  DISPATCH_UNKNOWN=0
  note "dispatched crate=$1 version=$2 mode=$3 run=$RUN_ID"
  # その run ID の headSha・ブランチ・event を照合する（一覧に 1 件現れたことは根拠にしない）。
  # 一時的な取得失敗・空応答は数回リトライし、取得できないままなら不一致とは扱わず（cancel せず）停止する
  info=""
  for i in 1 2 3 4 5; do
    info=$(gh run view "$RUN_ID" -R "$REPO" --json headSha,headBranch,event --jq '[.headSha,.headBranch,.event] | @tsv' 2>/dev/null) && [[ -n $info ]] && break
    info=""; sleep 3
  done
  [[ -n $info ]] || fail "could not read run $RUN_ID to verify it (not cancelled; cleanup waits for it. Check it in the Actions tab)"
  IFS=$'\t' read -r sha br ev <<<"$info"
  [[ $sha == "$APPROVED_SHA" && $br == "$REL_BRANCH" && $ev == workflow_dispatch ]] || { gh run cancel "$RUN_ID" -R "$REPO" || true; fail "run $RUN_ID is not on the pinned branch at the approved commit"; }
}
wait_run() { # $1=run ID。0 成功 / 1 run が失敗 / 2 状態を確認できない
  local out errs=0 deadline=$((SECONDS + 3600))   # 全体の待機上限 1 時間
  while :; do
    [[ $SECONDS -lt $deadline ]] || { echo "error: timed out waiting for run $1" >&2; return 2; }
    if out=$(gh run view "$1" -R "$REPO" --json status,conclusion --jq '"\(.status) \(.conclusion)"' 2>/dev/null); then
      errs=0
      case $out in
        "completed success") return 0 ;;
        completed*) echo "error: run $1 finished as: $out" >&2; return 1 ;;
      esac
    else
      errs=$((errs+1))
      [[ $errs -lt 10 ]] || { echo "error: cannot confirm state of run $1" >&2; return 2; }
    fi
    sleep 15
  done
}
wait_all() { # $1=run ID の一覧。失敗があっても同じ組の run が終わるまで待つ
  local id rc worst=0
  for id in $1; do rc=0; wait_run "$id" || rc=$?; [[ $rc -le $worst ]] || worst=$rc; done
  [[ $worst -eq 0 ]] || fail "release runs were not confirmed successful (state $worst):$1"
}

for level in "$@"; do
  # 前のレベルの公開と index 反映を確認した後に、このレベルを承認 SHA 上で dry-run する
  ids=""
  for e in $level; do
    dispatch_one "${e%%:*}" "${e##*:}" dry-run-only
    ids="$ids $RUN_ID"
  done
  wait_all "$ids"
  ids=""
  for e in $level; do
    dispatch_one "${e%%:*}" "${e##*:}" publish
    ids="$ids $RUN_ID"
  done
  wait_all "$ids"
  for e in $level; do
    c=${e%%:*} v=${e##*:} ok=0
    for _ in {1..60}; do
      if curl -fsS --connect-timeout 10 --max-time 30 "https://index.crates.io/${c:0:2}/${c:2:2}/$c" | grep -F "\"vers\":\"$v\"" >/dev/null; then ok=1; break; fi
      sleep 10
    done
    [[ $ok -eq 1 ]] || fail "$c $v not in sparse index"
  done
done
```

実行後に必ず行う確認（成否・中断の有無にかかわらず）: trap は SIGKILL、端末の強制終了、マシン停止、ツールのタイムアウトでは動かない。実行後は毎回、次のコマンドの出力が `<id> branch:main` の 1 行だけであることを確認する。あわせて、一時ブランチ（`release-pin/*`）と `refs/release-lock/crates-io-release` が残っていないことも確認する。

```bash
gh api repos/Fandhe-AI/fandhe-frontend/environments/crates-io-release/deployment-branch-policies \
  --paginate --jq '.branch_policies[] | "\(.id) \(.type):\(.name)"'
gh api repos/Fandhe-AI/fandhe-frontend/git/matching-refs/heads/release-pin/ --jq '.[].ref'
gh api repos/Fandhe-AI/fandhe-frontend/git/matching-refs/release-lock/ --jq '.[].ref'
```

手動復旧は次の順で行う。(1) `main` 以外の許可が残っていたら、そのスクリプト実行で作った `release-pin/` の項目であることを確かめて、その id を `gh api --method DELETE .../deployment-branch-policies/<id>` で削除し、もう一度一覧を確認する（ロックは保持したまま）。(2) 今回の全 run の終了を run ID ごとに確認する（下記「再開」の項目 2）。(3) 終了を確認できたときだけ、自分が作った一時ブランチを削除し、最後にロックを削除する（`gh api --method DELETE repos/Fandhe-AI/fandhe-frontend/git/refs/<heads/release-pin/...|release-lock/...>`）。他の公開操作が実行中でないことも確かめる。run の終了を確認できないうちは、ブランチとロックを削除しない。

途中で失敗・中断したときの再開:

1. 許可を解除し、一覧が `main` のみに戻ったことを確認する（ロックは保持したまま）。ブランチとロックは、ここではまだ削除しない。
2. 今回の dispatch した run がすべて終了したことを確認する。許可を削除しても、すでに開始した publish ジョブは止まらない。スクリプトが表示した run ID、または復旧用ログ（`ls "${TMPDIR:-/tmp}"/crates-publish-recovery.*`）に残した run ID を `gh run view <id>` で 1 件ずつ確認する。run ID が表示されていない dispatch（応答不明）があるときは、`gh run list -w release.yml -b <一時ブランチ名>` で確認し、受理の有無を確認できない間は再実行しない。状態を取得できなかった run は終了が確認できるまで再実行しない。
   終了を確認できたら、自分が作った一時ブランチを削除し、最後にロックを削除する（ブランチ作成の応答を確認できなかった場合も、ブランチの指す SHA と作成時刻を確認し、自分の作成物と分かるときだけ削除する）。確認できないときは、ブランチとロックを保持する。
3. sparse index で公開済みのクレートを確認する。公開済みの版を再度渡すと verify が失敗するため、再開時は未公開のクレートだけを渡す。
4. 同じ `APPROVED_SHA` で再実行する。lock 再生成のコミットは、cli 以外の公開がすべて終わるまで push しない。

#### cli の公開順序（#3904 のレビュー指摘）

`fandhe-frontend-cli` は同梱テンプレートの依存が sparse index に反映され、lock を再生成したあとに公開する。先に公開すると、生成したアプリが依存を解決できない期間が生じる。cli は PR ブランチではなくマージ後の `main` の先端から公開する。ただし `--ref main` で dispatch すると、dispatch 時点の先端を解決するため、dry-run 済みの SHA と別のコミットを公開し得る。そこで cli も、マージ後の `main` の SHA に固定した一時ブランチへ公開経路を移し、同じ前提（ruleset）とガードを使う。順序は次のとおり。

1. cli 以外を一時ブランチから依存順に公開し、許可を削除する
2. 同梱テンプレートの依存がすべて sparse index に反映されたことを確認する
3. 項目 4 の 4 ファイルを再生成し、同じ PR へ push する
4. 項目 5 の免除を PR 本文へ宣言し、項目 6 の確認を経てマージする
5. `git fetch origin main` のうえ `origin/main` の SHA を `APPROVED_SHA` として控え、その `crates/cli/Cargo.toml` の版を確認する
6. ユーザーの承認後、`MODE=main APPROVED_SHA=<SHA> bash guard.sh "fandhe-frontend-cli:<版>"` を実行する。スクリプトは `origin/main` が `APPROVED_SHA` のままであることを確認し、その SHA に固定した一時ブランチ上で `mode=dry-run-only` を成功させてから同じ SHA で `mode=publish` を実行する。`main` が進んでいた場合は失敗するので、手順 5 からやり直す
7. sparse index で cli の版を確認する

実例は #3904。PR ブランチ `3eb9473` から cli 以外の 12 クレートを公開し、`404aa85` で lock を再生成してマージしたあと、`main` から cli を公開した（run 45099268483）。

### 10.3 残存リスク

マージされずに reject された PR であっても、`mode: publish` を実行済みで
あれば当該バージョンは crates.io 上に残る（crates.io の設計上、公開の取消は
yank のみで実体の削除ではない）。同時公開フローを適用する場合は、実行前に
「このバージョンは merge されなくても crates.io に残り続ける」ことを承知の
うえで判断する。この残存リスクは案 1（§3「マージ前ブランチ公開の正式化」）が
「(b) 最悪」と評価された理由と同根であり、同時公開フローはこのリスクを
解消するものではなく、ai-review 導入後のデッドロック回避のために限定的に
許容するものである。§6 の暫定運用（緊急手順）とは異なり、本フローは
ai-review 前提下での正式な選択肢の一つとして位置づける（§5 の
`patch-template-smoke` フォールバックで解消できない「lock 自体の再生成」
という残課題に対する対処であり、両者は排他ではなく併用され得る）。

### 10.4 従来フロー（後続 PR での lock 再生成）との関係

ai-review 導入前は「バンプ PR 内では lock を更新せず、公開後の後続 PR で
まとめて再生成する」運用（PR #1148 → #1150）が既定だった。ai-review が
stale lock を P1 として検知するようになったため、**同時公開フローを既定の
選択肢とする**。後続 PR への先送りは、ai-review の P1 判定が何らかの理由で
効かない場合（例: 一時的な ai-review 停止時）に限る例外的経路として残す。

## 11. 新規クレートの CI 組み込み・初回公開チェックリスト（イシュー #2372）

`fandhe-animation`（#2371/#2372）を初例として、新規クレート `<crate>`（ディレクトリ
`crates/<dir>/`）を CI・依存グラフ運用へ組み込み、crates.io へ初回公開するまでの
再利用可能な手順を記す。`fandhe-frontend-animation`（#2417）は本節をそのまま流用する。

### A. CI 組み込み（組み込み PR で行う）

1. **依存グラフ計測**: `<crate>` が REQ-3 対象（サーバー構成へ組み込まれ得るライブラリ
   crate）であれば `.github/workflows/deps-check.yml` の `check-deps`/`list-build-scripts`
   の `run:` へ `--package <crate>` を追加する。wasm クライアント crate は
   `docs/policy/dependency-graph-policy.md` §4「WASM クライアントクレートのスコープ」の
   対象外判断に従う。
2. **外部依存ゼロ契約**（該当する場合のみ）: `crates/xtask/src/check_deps.rs` の
   `ZERO_DEP_CRATES` へ `<crate>` を追加し、`crates/xtask/tests/cli_check_core_deps.rs` に
   `package=<crate>` かつ `result=PASS` の 1 行サマリ存在 assert を追加する（定数陳腐化の
   fail-closed 固定）。
3. **release.yml**: `crate` input の `options` へ `<crate>` を追加する。依存先を持つ場合は
   依存順の注意コメントを追記する（`fandhe-frontend-pre-styled-ui` の先例参照）。
4. **unsafe 境界**: `docs/policy/unsafe-boundary.md` §2 の表へ 1 行追加する。
   `#![forbid(unsafe_code)]`（外部依存ゼロ・FFI 境界なし）なら「`forbid-unsafe` ジョブが
   自動検証」と書けば足りる。wasm-bindgen 境界を持つ crate（deny 域候補）は
   `crates/core/tests/unsafe_boundary.rs` の `DENY_UNSAFE_FFI_MEMBERS` への登録が必要。
5. **依存グラフポリシー**: `docs/policy/dependency-graph-policy.md` §4 へ実測値付きで
   追加する。
6. **CLAUDE.md**: 公開状況（未公開／公開済み）を記載する。

### B. 自動的に対象へ入るため作業不要（確認のみ）

- `forbid-unsafe` ジョブ（`crates/core/tests/unsafe_boundary.rs` の `workspace_members()` が
  `crates/*` glob を展開するため、safe 域クレートは追加時点で自動検証対象）
- `cargo check`/`cargo test --workspace`・`fw gate`（`structure.toml` の `[directories.<name>]`
  有効化が前提）
- `version-bump-guard`・`dep-version-check`（いずれも `cargo metadata` からの動的導出）
- `deny.toml`（workspace 全体適用）
- `ci-complete`/ruleset（新規 CI ジョブを追加しない限り更新不要）

### C. 初回公開手順

1. 組み込み PR（A の変更）を main へマージする。
2. `release.yml` を `crate=<crate>` / `version=<Cargo.toml と一致>` / `mode=dry-run-only`
   で実行し green を確認する。
3. 依存順（`<crate>` の依存先がすべて sparse index に反映済みであること）を確認する。
4. `mode=publish` を明示選択して実行する（承認境界不変・自動化しない）。
5. `https://index.crates.io/<index-path>` で反映を確認する。
6. 以後 `version-bump-guard` が実効化するため、次回以降の実体変更 PR は
   `.claude/rules/coding-rust.md` の通常運用（+1 バンプ、必要なら
   `cargo run -p xtask -- check-dep-versions --fix`）へ移行する。
7. `CLAUDE.md` の公開状況を後続 PR で更新する。

**`fandhe-animation` の実施状況（#2372 時点）**: A は本 PR で完了。B は確認済み
（追加のジョブ・テスト変更は不要と確認した）。C は未実施（実公開は本 PR のスコープ外）。
**C の実施（2026-09-14）**: `release.yml` を `crate=fandhe-animation` /
`version=0.1.0` で dry-run（run 34797291618、green）→ publish（run 34797486805、
green）の順に実行し、
`https://index.crates.io/fa/nd/fandhe-animation` に 0.1.0 の反映を確認した。これにより
`fandhe-frontend-pre-styled-ui` 0.187.0 以降の公開ブロッカー（本節末尾）が解消し、同日
0.193.0 を公開した（0.186.0〜0.192.0 は未公開のまま欠番となる）。以後 `version-bump-guard`
が `fandhe-animation` に対して実効化する。

**`fandhe-frontend-animation` の実施状況（#2417 時点）**: A のうち、1（依存グラフ計測）は
wasm クライアント crate と同型のスコープ外判断のため追加せず
（`docs/policy/dependency-graph-policy.md` §11）、2（外部依存ゼロ契約）は本クレートが
wasm-bindgen/web-sys へ依存するため非該当、3（release.yml）・4（unsafe 境界。deny 域として
`DENY_UNSAFE_FFI_MEMBERS` へ登録）・5（依存グラフポリシーへの実測値記録）・6（CLAUDE.md）は
本 PR で完了。B は確認済み（追加のジョブ・テスト変更は不要）。C は未実施（実公開は本 PR の
スコープ外）。加えて `crates/wasm-full/Cargo.toml` へ optional 依存として追加したため、
`fandhe-frontend-wasm-full` の公開（0.20.11 以降）は `fandhe-animation`→
`fandhe-frontend-animation` の初回公開完了が前提となる（`release.yml` の依存順コメント参照）。

**C の実施（2026-09-24）**: `release.yml` を `crate=fandhe-frontend-wireframe-ui` /
`version=0.52.0` で dry-run（run 35947327779、green）→ publish（run 35953496575、
verify・publish とも green）の順に実行し、
`https://index.crates.io/fa/nd/fandhe-frontend-wireframe-ui` に 0.52.0 の反映を確認した。
依存先 `fandhe-frontend-core` 0.4.3 は sparse index 上で公開済みだった。版はイシュー案の
0.1.0 ではなく本節 C 手順 2 のとおり `Cargo.toml` と一致する main の現行版を用いた
（`fandhe-frontend-animation` 0.11.0 と同じ扱い）。以後 `version-bump-guard` が
`fandhe-frontend-wireframe-ui` に対して実効化する。

**`fandhe-frontend-pre-styled-ui` 0.187.0 以降の公開前提（イシュー #2416）**:
`crates/pre-styled-ui/Cargo.toml` へ `fandhe-animation` を Cargo feature
`motion`（既定 off）の optional 依存として追加した。`cargo publish` は
optional 依存であっても registry 上の解決を要求するため、
`fandhe-frontend-pre-styled-ui` 0.187.0 以降の公開は `fandhe-animation` の
初回公開（本節 C 手順）完了・sparse index への反映確認が前提となる
（`release.yml` の該当コメント参照。`fandhe-frontend-wasm-full` と同型の
制約だが、pre-styled-ui は publish 頻度が高いため個別に明記する）。

**`fandhe-frontend-wireframe-ui` の実施状況（#2604 時点）**: A のうち、
1（依存グラフ計測）・3（release.yml）・4（unsafe 境界。`forbid(unsafe_code)`
safe 域として §2 表へ追加）・5（依存グラフポリシー §12 への実測値記録）・6
（CLAUDE.md）は本 PR で完了。2（`ZERO_DEP_CRATES` への登録）は非該当と判断した
（`docs/policy/dependency-graph-policy.md` §12 参照。headless-ui と同じ判断軸で
`check-core-deps` へは載せず、依存契約は `structure.toml`/`deps-check` の実測
1/1 が機械検証する）。B は確認済み: `forbid-unsafe` ジョブ（`crates/*` glob の
自動展開対象）、`cargo test --workspace`、`fw gate`、`version-bump-guard`
（crates.io 未公開の間は `check-version-bump` が `NotPublished` → PASS を
返すため機械強制は初回公開まで発動しない）、`dep-version-check`
（`crate=fandhe-frontend-wireframe-ui dep=fandhe-frontend-core kind=normal
req=^0.4.3 actual=0.4.3 result=PASS`）、`deny.toml`（workspace 全体適用のため
差分なし）、`ci-complete`/ruleset（新規 CI ジョブを追加しないため更新不要）の
いずれも追加作業不要と確認した。C は未実施（実公開は #2668 のスコープ）。
依存先は `fandhe-frontend-core`（公開済み）のみのため、他クレートのような
依存順待ちはなく、sparse index 上の `fandhe-frontend-core` が
`version = "0.4.3"` 要求を満たすことのみを確認すれば公開できる
（`release.yml` の依存順コメント参照）。
