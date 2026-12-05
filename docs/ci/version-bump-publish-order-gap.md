# version バンプ PR と crates.io 公開の順序ギャップ是正方針（イシュー #884）

> **注記（#3943・#3946）:** `release.yml` の公開は Trusted Publishing（OIDC の短期トークン）に切り替わりました。§3〜§9 にある `CARGO_REGISTRY_TOKEN` のステップ限定注入・自動供給・トークン供給経路の記述は、決定当時のシークレット方式（Organization シークレット）に基づく記録であり、現行の手順ではありません。現行の手順は §10.2 項目 8・「この手順の限界」・§11 C です。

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
- **release.yml**（`workflow_dispatch` 起点）: `crate`（choice 型、選択肢の正は
  `release.yml`）・`version`（文字列、Cargo.toml の version と完全一致必須）・
  `mode`（`dry-run-only`（既定・安全側）/ `publish`）・`expected_sha`（承認コミットの完全 SHA。`mode: publish` では必須、`dry-run-only` では任意。dispatch が解決した `github.sha` と一致しなければトークン使用前に失敗する）の 4 入力を取る。
  既定値が `dry-run-only` である設計意図は「実公開は明示的な人間判断を必須
  とする」ことであり、これが不可逆操作（crates.io 公開、yank のみ可能）の
  承認境界になっている。PR ブランチから公開する場合は、`mode: publish` の
  明示選択に加えて、公開ごとの一時許可の承認が必要である（§10.2）。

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
   200・404 以外の status、応答本文の上限（16 MiB）超過〔404 を含む〕、HTTP 200 だが
   body 空/パース不能・UTF-8 不正）は `environment error: ` プレフィックスで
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
   から `mode: publish` で実行する。`expected_sha` にはレビュー・dry-run で
   確認したコミットの完全 SHA を指定する（手順は §C 参照）。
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
   `mode: publish` の明示選択を公開の承認境界としている（§2。PR ブランチからの公開は §10.2 の一時許可の承認も要する）。
   main push トリガーへ置き換える場合、fail-closed に定義するために
   最低限次の要素が必要になる: (a) バンプ検知の決定的判定
   （`check_version_bump` が既に持つロジックを流用可能）、(b) 対象クレート
   の許可リスト固定（release.yml の `crate` choice 型入力と同じ選択肢に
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
  固定選択肢をそのまま流用し、リスト外のクレートは対象にしない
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
ブランチについて、下記の一時許可を使って release.yml（`mode: publish`、`expected_sha` は dry-run で確認したコミットの SHA）で先行公開し、同一 PR 内で
`templates/app/wasm/Cargo.lock`（および `crates/cli/templates/` の同梱コピー）
を公開済みバージョンで再生成してから merge する」フロー（**同時公開フロー**）
を許容する 2026-08-10 に決定した。適用条件は以下のすべてを満たすこととする。

PR のコミットからの公開には環境 `crates-io-release` の一時許可が必要。手順は本節の「公開経路: PR ブランチの一時許可」に従う（イシュー #3907、決定は #3916）。`fandhe-frontend-cli` はこのフローで先行公開せず、本節の「cli の公開順序」に従う。cli は lock 再生成後にマージした `main` から公開する。`main` は環境で常時許可されているため、一時許可は使わない。

`workflow_dispatch` は指定した ref の `release.yml` を実行する。対象の PR
ブランチに `expected_sha` の入力と検証（イシュー #3922）が含まれていない場合は、
先に `main` を取り込み、取り込み後のコミットで以下の dry-run と CI・ai-review の
確認を行う。

1. **verify（dry-run）を先行実行して green を確認してから `mode: publish` を
   実行する**: release.yml の `mode: dry-run-only`（既定・安全側、§2）で
   `cargo package`/`cargo publish --dry-run` が通ることを確認する。ただし
   dry-run の green は `mode: publish` 実行の**必要条件の 1 つ**にすぎず、
   単独では十分条件にならない（次項参照）。
2. **`mode: publish` 実行前に、PR の CI・ai-review の状態を確認する**:
   公開は不可逆操作（yank のみ可能、取消不能）であるため、dry-run 成功のみを
   根拠に実行しない。項目 1 の dry-run の run ID を `DRY_RUN_ID`、バンプ PR の
   番号を `PR` として、次の 2 つの出力が一致することを確認する。

   ```bash
   REVIEWED_SHA=$(gh run view "$DRY_RUN_ID" -R Fandhe-AI/fandhe-frontend --json headSha --jq .headSha)
   echo "$REVIEWED_SHA"
   gh pr view "$PR" -R Fandhe-AI/fandhe-frontend --json headRefOid --jq .headRefOid
   ```

   この `REVIEWED_SHA` を `expected_sha` に指定する。次の CI・ai-review は、
   当該 PR に紐づき、`headSha` が `REVIEWED_SHA` である run だけを根拠にする。

   ```bash
   gh api "repos/Fandhe-AI/fandhe-frontend/actions/runs?head_sha=$REVIEWED_SHA&event=pull_request&per_page=100" \
     --jq ".workflow_runs[] | select(any(.pull_requests[]; .number == $PR)) | \"\(.name) \(.conclusion) \(.id)\""
   ```

   `pull_request` の run の `github.sha` は GitHub が生成するマージコミットで
   PR head と一致しないため、照合には run の `headSha` を使う。古い head の
   結果は根拠にしない。そのうえで、実行前に次の両方を満たすことを確認する。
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
   照会で確認できる）後、次の 2 ファイルを公開済みバージョンで再生成し、
   `crates/cli/templates/` の対応先へコピーする（`crates/cli/templates/` は
   `fw new --template app` 埋め込み用の同梱コピーで、マニフェストが
   `Cargo.toml.embed` のため直接再生成しない。`template_publish_copy_drift.rs`
   がバイト一致を検証する）。
   - `templates/app/Cargo.lock` → `crates/cli/templates/app/Cargo.lock`
   - `templates/app/wasm/Cargo.lock` → `crates/cli/templates/app/wasm/Cargo.lock`

   これにより `template_vendor_drift`・`template-app-wasm-smoke` を green 化する。
5. **`version-bump-guard` は、実際の公開完了を確認した後にのみ
   `version-bump-exempt` 宣言で免除する**:
   項目 1〜2 の確認を経て `mode: publish` を実行し（`expected_sha` は項目 1 の dry-run で確認したコミットの SHA）、sparse index への反映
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
   （security.md A05）。
   免除の行を PR 本文へ足したあとは、push せずに `version-bump-guard` だけを
   「Re-run jobs」で再実行すれば反映される（本文は実行時に API から取得する、
   #4125。項目 7 の公開後の push 禁止と両立する）。公開完了前（項目 1〜2 の段階）はこの免除を適用せず、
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
   トークン供給経路（`publish` ジョブが Trusted Publishing の OIDC で取得した
   短期トークンを `cargo publish` ステップにだけ渡す、#3943・
   `.claude/rules/ci.md`）に切り替えた。シークレットの参照と存在確認ステップは
   なく、トークンはジョブの post 処理で失効する。
   環境の一時許可は、公開のたびにユーザーの明示的な承認を得て、環境を変更できる管理者が行う。CI・hooks からは実行せず、エージェントが独断で実行しない。Trusted Publisher の登録値に環境 `crates-io-release` が含まれるため、環境の外のワークフローは公開用のトークンを取得できない。一方、環境に承認者はいないので、許可は誤操作を防ぐ境界であって、承認の強制ではない（残る限界は下記「この手順の限界」）。

#### 公開経路: PR ブランチの一時許可（イシュー #3907、決定 #3916、2026-11-23）

環境 `crates-io-release` の許可は通常 `main` ブランチのみです。PR ブランチから公開するときは、次の手順で一時的に許可を追加し、公開後に削除します。以下では `R=Fandhe-AI/fandhe-frontend`、`E=repos/$R/environments/crates-io-release/deployment-branch-policies` を使います。

1. **事前承認:** 一時許可は、対象のブランチ、head SHA、クレートと版を人が確認して承認してから行います。承認する SHA の差分全体（`build.rs`、`Cargo.toml`、`.cargo/config.toml`、依存の追加を含む）をレビュー対象にします。`publish` ジョブの `cargo publish` は `--no-verify` で実行し、検証ビルドは行いません。検証ビルドは、同じ run の `package`・`build`・`verify`・`publish` の 4 ジョブ構成のうち `build` が行い、`package`・`build`・`verify`・`publish` のヘッダと全ステップは契約テスト（`crates/xtask/tests/workflow_release_expected_sha_contract.rs`）で全文固定されます。検証済みの成果物と公開する成果物は、公開前のダイジェスト照合と、公開後の事後照合で結び付けます。
   - **`package`（表示名 `package: cargo package --no-verify (<crate>)`）:** 権限は `contents: read` だけで、`id-token` も environment も持ちません。承認 SHA の検証、checkout、設定ガード（4 ジョブ共通の `tools/ci/release-config-guard.sh` を呼ぶ 1 行）、runner 標準の rustup の直接呼び出しの順に実行し、最後のステップ「package: パッケージのダイジェスト」で `cargo package -p <crate> --locked --no-verify` を実行します。`--no-verify` なので展開もビルドもせず、`build.rs` も proc-macro も動きません。できた `.crate` の sha256 を、ジョブ出力 `crate_sha256` と、ログ行 `release-crate-sha256=<64 桁の 16 進>` に出します。
   - **`build`（表示名 `build: 照合済みパッケージの検証ビルド (<crate>)`）:** `package` に依存し、権限は `contents: read` だけで、ジョブ出力は持ちません（ビルドコードが動くジョブに、`publish` の照合値へ届く経路を持たせないためです）。承認 SHA の検証、checkout、設定ガード、rustup の順に進め、続けて 2 ステップを置きます。「build: パッケージのダイジェスト照合と展開」は、自分で `cargo package --locked --no-verify` を実行して `package` の値と照合し、照合したそのファイルを `tar` で展開して `chmod -R a-w` します。「build: 展開したパッケージの検証ビルド」は、展開した木を `cargo build --locked --manifest-path` でビルドします。ビルドを `verify` から分けたのは、ビルドコードが checkout と Cargo の設定を書き換えると、同じ runner で後に続く `--list` と dry-run を欺けるためです。ビルドはクリーンな別の runner で行います。
   - **`verify`:** 依存先はなく、`package` と並行して走ります。ジョブ出力も持ちません。実行するのは、ガード群、`cargo package --list`、`cargo publish --dry-run` です。ガード群には、checkout の直後・`Setup Rust toolchain` の前に置く、他の 3 ジョブと同じ設定ガードを含みます（`publish` は `--no-verify` で `verify` の dry-run の成功を前提にするため、その結果もリポジトリの設定に左右されないようにします）。
   - **`publish`:** `package`・`build`・`verify` のすべてに依存します。設定ガードの後、認証ステップ（トークン取得）の前に、まず事後照合が使う `curl` と `jq` の有無を確かめ、どちらか一方でも無ければ認証と公開の前に環境エラーで止まります（公開は取り消せないため、事後照合を実行できない runner では公開を始めません）。続けて、権限を使わず自分の `cargo package -p <crate> --locked --no-verify` で `.crate` を作り、その sha256 を `package` の値と照合します。不一致ならトークンを取得せずに止まり（ツールチェーンや Cargo の差で内容が変われば fail-closed）、一致したときだけ、最後のステップ「publish: cargo publish と公開物のダイジェストの事後照合」へ進みます。このステップは `cargo publish --no-verify` の終了コードを保持し、成否にかかわらず、sparse index にその版の `cksum`（アップロードされた `.crate` の sha256）が現れるまで 20 秒間隔で最大 15 回の再試行で待ち、`package` の値と照合します。公開と照合を 1 つのステップにまとめるのは、アップロードの受理後に応答が途切れて `cargo publish` が失敗を返しても、照合をスキップしないためです（codex round 10）。トークンは `cargo publish` の直後、`curl`・`jq` を呼ぶ前に `unset` で環境から消します。`cargo publish` には `timeout --kill-after=30s 600s` で上限を付け、時間切れ（終了コード 124・137）も失敗と同じく事後照合へ進みます。前段のステップ（Checkout・Setup・ダイジェスト照合・認証）にもステップの上限（`timeout-minutes`）を付け、ジョブの上限（45 分）の中に事後照合の最悪時間（約 730 秒）を残します。前段のステップが上限に達した場合は、公開前に失敗します（codex round 12。予算の内訳は `release.yml` のコメント、合計がジョブの上限に収まることは契約テストが検査します）。`timeout` が無い runner では、`curl`・`jq` と同じく公開前に止まります。結果は次のとおりです。一致して終了コードが 0 なら成功で、ログ行 `release-published-cksum=<hex>` を出します。一致したが終了コードが 0 以外なら、照合済みの内容で公開済みである旨のエラーで run を失敗させます（同じ版を公開し直しません）。不一致なら `expected-crate-sha256=` と `published-index-cksum=` を出して失敗させます。版が現れないまま時間切れになったら、公開結果が未確認である旨（終了コードの 0 / 0 以外で文を分けます）を出して失敗させます。`cargo publish` は作成済みの `.crate` を受け取れないため、送るバイト列を公開前に照合することはできず、事後照合は公開後の検知です。公開は取り消せません。

   そのため、`id-token: write` を持つ `publish` では、リポジトリと依存のコード（`build.rs`・proc-macro）を実行しません。また、リポジトリ直下の `.cargo/config.toml` と `rust-toolchain.toml` は、トークンを受け取る `cargo publish` だけでなく、ダイジェストを確定する `package` の rustup と `cargo package` にも作用します。そのため `package`・`build`・`verify`・`publish` の 4 ジョブすべてに、ダイジェスト照合とは別に設定ガードを置きます。本体は共通スクリプト `tools/ci/release-config-guard.sh` で、4 ジョブは同じ 1 行 `run: bash tools/ci/release-config-guard.sh` から呼びます（独自ロジックを YAML に複製しないため。codex round 14）。同じ理由で、各ジョブの「承認 SHA の検証」以外のステップも、run は `${{` を含まない固定の 1 行で `tools/ci/release-config-guard.sh`・`release-rustup-setup.sh`・`release-package-digest.sh`（`emit`・`extract`・`check`）・`release-package-build.sh`・`release-verify.sh`（`version-format`・`cargo-version`・`published`・`list`・`dry-run`）・`release-publish.sh` を呼びます（codex round 15）。入力はステップの `env:` から渡します。「承認 SHA の検証」は checkout より前に走り、スクリプトがまだ無いので YAML に残します。ビルドコードを実行するステップ（`build` の検証ビルド、`verify` の dry-run）はビルドコードが checkout ごとスクリプトを書き換え得るため、その後ろに `tools/ci/release-*.sh` を呼ぶステップを置かないことも契約テストが固定します。これらのスクリプトは承認 SHA の checkout の一部なので、信頼の範囲は同じコミットの `release.yml` と同じです。スクリプトの全文、git 上のモード（通常ファイル）、経路にシンボリックリンクが無いこと、4 ジョブの run 行が同じ 1 行であることは、契約テストが固定します。設定ガードは checkout の直後・`Setup Rust toolchain` の前で、bash と coreutils だけで実行します。この 2 ファイルが通常ファイル（シンボリックリンクでない）で sha256 が固定値と一致すること、レガシーの `.cargo/config` と `rust-toolchain` が存在しないこと、`crates/` 配下に `rust-toolchain`・`rust-toolchain.toml`・`.cargo/` が存在しないことを確かめ、外れればトークンを取得せずに止まります。固定値と実ファイルの一致は契約テスト（`crates/xtask/tests/release_cargo_config_contract.rs`）が固定します。ただし契約テストが効くのは main の CI です。この一時許可の経路ではワークフロー自体が PR ブランチのものなので、2 つのガード（設定ガードとダイジェスト照合）の内容も PR の内容に依存し、人の確認が前提になります。また、この経路では `release.yml` 自体は契約テストを実行しません。そのため、PR が `.cargo/config.toml`・`rust-toolchain.toml`・`tools/ci/release-*.sh`・`crates/xtask/tests/release_cargo_config_contract.rs` を変更していないことを、PR の required checks の成功と合わせて人が確認します（変更がある場合は差分を個別にレビューします）。`verify` の前段ステップ（`cargo pkgid`・`cargo package --list`・dry-run）もリポジトリの `.cargo/config.toml` と `rust-toolchain.toml` を読むので、この経路では `verify` の結果もこの確認に依存します。dry-run も PR ブランチの `release.yml` を実行するので、dry-run を dispatch する前にも手順 3 と同じ 2 点を確認し、`expected_sha` に承認した SHA を指定します。
2. **許可の追加:** ブランチ名は、英数字と `.` `_` `/` `-` だけのものに限ります（以降の API の URL へそのまま渡すため）。`printf '%s' "$BRANCH" | grep -Eq '^[A-Za-z0-9._/-]+$'` が失敗する名前では、この経路を使いません。追加の前に、今回公開するクレートと版について、承認した SHA の dry-run（§10.2 の項目 1）が green で、項目 2 の CI と ai-review の確認が済んでいることを確かめます。`ci-complete` は集約元の失敗で red になるので、red の場合は集約元のジョブを個別に確認し、失敗が項目 2 の例外だけに由来する場合に限って進みます。ai-review は、`codex / review` のログに `review_completed: true` が出ている完了済みのレビューだけを根拠にします。失敗を許容するのは、そのブロック理由が既知の stale lock 指摘だけの場合に限ります。依存先の公開後にしか dry-run できないクレートは、依存順の次の公開単位として、許可の追加からこの手順をやり直します。このとき dry-run は確認し直し、CI と ai-review は再実行せずに同じ SHA の最新の結果を確認します（再実行すると、公開済みのクレートを `version-bump-guard` が検知するため）。失敗があれば公開しません。ただし、公開済みのクレートに起因する `version-bump-guard` の失敗は項目 5 に従います。同じブランチへ許可を追加する前に、以前の `release.yml` の run がすべて完了またはキャンセル済みであることを `OPEN=$(gh api --paginate "repos/$R/actions/workflows/release.yml/runs?branch=$BRANCH&event=workflow_dispatch&per_page=100" --jq '.workflow_runs[]|select(.status!="completed")|.id') && test -z "$OPEN"` で確認します。失敗した場合は許可を追加しません。追加の直前に、手順 3 の照合（head SHA が承認したコミットと一致すること、`release.yml`、`tools/ci/release-*.sh` の 6 本、2 つの設定ファイル、`.gitattributes`、リリースの契約テストがすべて `main` と同一の通常ファイルであること）を公開先リポジトリの API で実行します。`crates-io-release` には承認者がいないため、許可を追加した時点で、対象ブランチの `release.yml` とスクリプトは OIDC 権限を持つジョブで実行され得ます（codex round 18）。取得に失敗した場合や一致しない場合は、許可を追加しません。確認できたら追加前の一覧を控え、対象ブランチ名を完全一致で 1 件だけ追加し、返った policy id を控えます。ワイルドカードは使いません。`main` は対象にしません。コマンドが失敗した場合や、同名の許可がすでにある場合は公開に進みません。一時許可の操作は同時に 1 人だけが行います。応答を取得できなかった場合は公開に進まず、一覧に現れた同名の許可を誰が追加したかを担当者間で確認します。

   ```bash
   gh api --paginate "$E" --jq '.branch_policies[]|"\(.id) \(.type):\(.name)"'
   test "$BRANCH" != main && POLICY_ID=$(gh api -X POST "$E" -f name="$BRANCH" -f type=branch --jq .id) && test -n "$POLICY_ID" && echo "$POLICY_ID"
   ```
3. **公開直前の確認:** 公開先リポジトリの API で確認します（手元の `origin` には依存しません）。`release.yml` の一致は補助確認で、対象コードの安全性は手順 1 のレビューで担保します。
   - head SHA が承認したコミット（`APPROVED_SHA`）と一致すること: `gh api "repos/$R/git/ref/heads/$BRANCH" --jq .object.sha`
   - 承認したコミットの `release.yml` と、各ステップの本体である `tools/ci/release-*.sh` の 6 本（`release-config-guard.sh`・`release-rustup-setup.sh`・`release-package-digest.sh`・`release-package-build.sh`・`release-verify.sh`・`release-publish.sh`）が、`main` と同一の通常ファイルであること: `main` のコミットを固定し、両コミットで Git Trees API を親からたどります。親の各要素が tree（`040000`）で、末尾が通常ファイル（blob、`100644` か `100755`）であることを確かめ、モードと blob SHA を比較します。設定ガードが照合する `.cargo/config.toml`・`rust-toolchain.toml` と、これらを固定する契約テスト 5 本と共有ヘルパー（`crates/xtask/tests/` の `workflow_release_expected_sha_contract.rs`・`workflow_release_version_single_line_contract.rs`・`release_cargo_config_contract.rs`・`workflow_required_checks_manifest.rs`・`workflow_shared_target_contract.rs`・`support/release_scripts.rs`）も同じく照合します。`release.yml` は契約テストを実行しないため、PR が契約テストを弱めていないことを `main` との一致で確かめます（codex round 20）。チェックアウト時の改行変換でこれらのバイト列が変わらないよう、`text eol=lf` を固定する `.gitattributes` も照合します。Contents API はシンボリックリンクに対して参照先の情報を返すことがあるため使いません（codex round 18）。
   - 下の照合は bash で、`if` や `&&` の条件にせず単独で実行します（条件の中では `set -e` が効かないため、各検査に `|| exit 1` も付けています。zsh の場合は `bash` を起動してから貼り付けます）。終了コードが 0 で `release files match main` が出た場合だけ合格です。取得に失敗した場合や一致しない場合は、サブシェルが非ゼロで止まります。そのときは公開せず、手順 5 へ進みます。

   ```bash
   (
     set -euo pipefail
     : "${R:?}" "${BRANCH:?}" "${APPROVED_SHA:?}"
     tree_blob() {
       local t p d
       t="$(gh api "repos/$R/git/commits/$1" --jq .tree.sha)" || return 1
       p="$2"
       while [ "${p#*/}" != "$p" ]; do
         d="${p%%/*}"
         p="${p#*/}"
         t="$(gh api "repos/$R/git/trees/$t" | jq -er --arg n "$d" '
           if .truncated then error("truncated tree") else [.tree[] | select(.path == $n)] end
           | if length == 1 and .[0].type == "tree" and .[0].mode == "040000"
             then .[0].sha else error("not a directory") end')" || return 1
       done
       gh api "repos/$R/git/trees/$t" | jq -er --arg n "$p" '
         if .truncated then error("truncated tree") else [.tree[] | select(.path == $n)] end
         | if length == 1 and .[0].type == "blob" and (.[0].mode == "100644" or .[0].mode == "100755")
           then .[0].mode + " " + .[0].sha else error("not a regular file") end'
     }
     test "$(gh api "repos/$R/git/ref/heads/$BRANCH" --jq .object.sha)" = "$APPROVED_SHA" || exit 1
     MAIN_SHA="$(gh api "repos/$R/commits/main" --jq .sha)" || exit 1
     [[ "$MAIN_SHA" =~ ^[0-9a-f]{40}$ ]] || exit 1
     for f in .github/workflows/release.yml .cargo/config.toml rust-toolchain.toml .gitattributes \
       tools/ci/release-config-guard.sh tools/ci/release-rustup-setup.sh \
       tools/ci/release-package-digest.sh tools/ci/release-package-build.sh \
       tools/ci/release-verify.sh tools/ci/release-publish.sh \
       crates/xtask/tests/workflow_release_expected_sha_contract.rs \
       crates/xtask/tests/workflow_release_version_single_line_contract.rs \
       crates/xtask/tests/release_cargo_config_contract.rs \
       crates/xtask/tests/workflow_required_checks_manifest.rs \
       crates/xtask/tests/workflow_shared_target_contract.rs \
       crates/xtask/tests/support/release_scripts.rs; do
       a="$(tree_blob "$MAIN_SHA" "$f")" || exit 1
       b="$(tree_blob "$APPROVED_SHA" "$f")" || exit 1
       test "$a" = "$b" || exit 1
     done
     echo "release files match main"
   )
   ```
4. **公開:** cli 以外を依存順に公開します。1 回の一時許可で公開できるのは、手順 1 で承認し、dry-run が済んだクレートと版の組だけです。次のレベルは sparse index に版が現れてから投入します。公開前に、対象クレートと版の dry-run（§10.2 の項目 1）が承認した SHA で green であること（run の `headSha` で確認）と、項目 2 で参照する CI と ai-review の結果も同じ SHA のものであることを確認します。承認した SHA を `APPROVED_SHA` として `expected_sha` に指定します。ブランチが進んでいても、進んだ先の `release.yml` が検証を保っていれば、トークンの使用前に失敗します。dispatch の直前に、手順 3 の照合をもう一度実行し、`release files match main` が出ることを確かめます（許可の追加から dispatch までの間にブランチが進んでいないことの確認。codex round 18）。dispatch の前に、手順 5 の `gh run list` で既存の run ID を控えます。一時許可中は、既存の `release.yml` の run を再実行しません（再実行は元の SHA と `expected_sha` を使うため、今回承認していないコミットを公開し得ます）。公開後に、run の `headSha` が承認した SHA と一致することを確認します。

   ```bash
   gh workflow run release.yml -R "$R" --ref "$BRANCH" -f crate="$CRATE" -f version="$VERSION" \
     -f mode=publish -f expected_sha="$APPROVED_SHA"
   ```
5. **許可の削除（成否にかかわらず必ず行う）:** 途中で失敗・中断しても、控えた policy id で削除し、その id が一覧から消えたことを確認します。id を失った場合は、追加前の一覧にない対象ブランチの許可が自分の追加したものだと確認できてから削除します。確認できない許可や他の担当者が追加した許可は削除せず、担当者に確認します。他に公開作業がなければ、一覧は `main` の 1 行だけになります。削除の前に、今回 dispatch した `release.yml` の run を dispatch 前の一覧にない run ID で特定し、キュー待ちも含めて完了またはキャンセルされたことを確認します。dispatch の出力から run ID を取得できなかった場合も、`gh run list -R "$R" --workflow release.yml --branch "$BRANCH" --event workflow_dispatch --limit 100 --json databaseId,status,conclusion,headSha,createdAt` の差分で照合します。run を特定できない場合は、待たずに自分の許可を先に削除して消失を確認し、そのあとで開始済みの可能性がある run と crates.io の公開結果を照合します。作業を中断して公開を取りやめる場合は、run を特定済みなら（dispatch の出力の run ID を優先します）`gh run cancel "$RUN_ID" -R "$R"` でキャンセルを要求し、その成否や終状態を待たずに許可を削除して消失を確認します。そのあとで、run の終状態と sparse index を確認します。dispatch の出力から run ID を取得できなかった場合は、候補が 1 件でも今回の run と断定せず、担当者間で自分の dispatch と照合します。照合できない場合は、run を特定できない場合として扱います。

   ```bash
   gh api -X DELETE "$E/$POLICY_ID"
   gh api --paginate "$E" --jq '.branch_policies[]|"\(.id) \(.type):\(.name)"'
   ```
6. **cli:** 対象 PR が未公開の cli の版を用意している場合は、下の「cli の公開順序」に従い、最後に公開します。

**この手順の限界**

- この手順は運用上のガードであり、アクセス境界ではありません。
- 環境 `crates-io-release` の現状（2026-11-26 時点）は、許可が `branch:main` だけ、承認者（required reviewers）なし、`can_admins_bypass` は 2026-11-24 UTC に `false` へ変更済みです。書き込み権限を持つ 6 人は全員 admin です。保護ルールは `branch_policy` だけです。確認には次を使います。
  - `gh api repos/Fandhe-AI/fandhe-frontend/environments/crates-io-release`
  - `gh api repos/Fandhe-AI/fandhe-frontend/environments/crates-io-release/deployment-branch-policies`
- 公開のトークンは Trusted Publishing の短期トークンで、登録値に環境 `crates-io-release` が含まれます。環境の外のワークフローは、このトークンを取得できません。ただし承認者がいないため、許可中は dispatch できる人が対象ブランチから公開できます。
- 切り替え前の旧トークン（Organization シークレット `CARGO_REGISTRY_TOKEN`）は、切り替えの PR のマージ直後に、次の公開を待たずに revoke・削除します（下記「Trusted Publishing への切り替え前提と旧トークンの失効」）。旧トークンの経路が残るのは、マージから失効までの短い間だけです。
- `publish` ジョブの `cargo publish` は `--no-verify` で、検証ビルドは `build` ジョブが、`cargo publish --dry-run` は `verify` ジョブが行います（全文固定は契約テストが担います）。`package`・`build`・`verify` の `Setup Rust toolchain` も `publish` と同じく、共通 action の `@latest` ではなく runner 標準の rustup を直接呼び、`package`・`build`・`verify` の直接の `uses:` は 40 桁 SHA 固定です（`publish` が `--no-verify` で `package` のダイジェストと `build`・`verify` の検証結果に依存するため。#3925 の方式を広げています）。`package` ジョブは `id-token` も environment も持たず、`cargo package --locked --no-verify` で `.crate` を作ってその sha256 を確定します（ビルドコードは動きません）。`build` は自分で同じ `--no-verify` のパッケージを作って `package` の値と照合し、照合したそのファイルを展開して検証ビルドします。`build` と `verify` はジョブ出力を持たないので、ビルドコードが動くジョブから `publish` の照合値へ届く経路はありません。ビルドを `verify` と別の runner に分けているため、ビルドコードが checkout や Cargo の設定を書き換えても、`verify` の `--list` と dry-run は欺かれません。`publish` も認証前に、同じ SHA・`--locked` で作った `--no-verify` のパッケージの sha256 を `package` の値と照合します（不一致なら止めます）。展開した木への `chmod -R a-w` はアクセス境界ではなく、保証できるのは「照合した `.crate` を展開した木からビルドを始めた」ことまでです。
  - **残る限界と事後照合:** `cargo publish` は作成済みの `.crate` を受け取れません。`verify` の dry-run と `publish` の `cargo publish` は、照合した `.crate` と同じ入力から `.crate` を決定的に作り直して送ります。そのため、送るバイト列を公開前に照合することはできません（`cargo package` の `.crate` はファイルの mtime が違っても sha256 が一致することを、cargo 1.100.0 の手元の実験で確認しています。同じ入力ならダイジェストが再現する、というのが公開前の照合の成り立つ根拠です）。そこで `publish` は、最後のステップ「publish: cargo publish と公開物のダイジェストの事後照合」の中で、`cargo publish` の後に（終了コードにかかわらず）sparse index の当該版の `cksum`（アップロードされた `.crate` の sha256）を `package` の値と照合します。これは公開後の検知であり、防止ではありません。公開は取り消せないので、不一致のときは所有者が yank を判断します。
  - **事後照合が失敗したときの所有者の手順:** 事後照合が不一致になった場合や、版が現れないまま時間切れになった場合（ログに「publish result is unconfirmed」系の文が出ます）は、同じ版の `cargo publish` が失敗するため、`publish` を再実行しても照合できません。`cargo publish` が失敗を返しても、同じステップの中で事後照合まで進みます（アップロードの受理後に応答が途切れると、公開は済んでいるのに失敗になり得るためです）。照合が一致して `cargo publish` だけが失敗した場合は、照合済みの内容で公開済みなので、同じ版を公開し直さず、`cargo publish` のログで原因を確かめます。所有者は次の順で確認します。(1) 失敗した run の `package` ジョブのログから `release-crate-sha256=<hex>` を読みます（`publish` ジョブのログの `expected-crate-sha256=` と `published-index-cksum=` の 2 行が出ていれば、そこにも値があります）。(2) sparse index の cksum を取得します。`<index path>` は crates.io の sparse index の規則に従い、1〜2 文字の名前は `<len>/<name>`、3 文字は `3/<先頭 1 文字>/<name>`、4 文字以上は `<先頭 2 文字>/<3〜4 文字目>/<name>` です。
    ```bash
    curl -fsS "https://index.crates.io/<index path>" | jq -rs --arg v "$VERSION" '[.[] | select(.vers == $v)] | if length == 0 then "" elif length == 1 and (.[0].cksum | type) == "string" and (.[0].cksum | length) == 64 and (.[0].cksum | explode | all(.[]; (. >= 48 and . <= 57) or (. >= 97 and . <= 102))) then .[0].cksum else "invalid" end'
    ```
    出力は、版のレコードが無ければ空、ちょうど 1 件で cksum が 64 桁の小文字 16 進ならその値、それ以外（同じ版のレコードが複数ある、cksum の形が違う等）は `invalid` です（`publish` の事後照合と同じ判定。codex round 16）。`invalid` の場合は照合できないので、不一致と同じく所有者が判断します。
    (3) 2 つの値を比べます。一致していれば公開物は照合済みの `.crate` と同じなので、対応は不要です。一致しない場合は、公開物が検証した成果物と異なる可能性があるため、所有者が差分の原因（ツールチェーンや Cargo のずれ、設定の改変など）を調べたうえで、その版を yank するかどうかを判断します。版の行が index にまだ現れない場合は、時間をおいて取得し直します。照合の不一致で公開前の `publish` が止まった場合（認証前の照合）は、公開されていないので、同じ承認 SHA で `release.yml` を最初から実行し直します。
  - 照合はジョブ間のずれ（ツールチェーンや Cargo の更新など）を検出するもので、一時許可の経路ではワークフロー自体が PR ブランチのものなので、設定ガードとダイジェスト照合・事後照合を含むすべてのガードが PR の内容に依存し、人の確認が前提になります。初回のローカル公開では、`release-crate-sha256` のログ行を §11 C 手順 4 でローカルの `.crate` と照合し、公開後にも同じ事後照合を行います。
- リポジトリ直下の `.cargo/config.toml` と `rust-toolchain.toml` は、トークンを受け取る `cargo publish` にも作用します（`[env]`、`[build]`、alias 等）。この 2 ファイルは `.gitattributes` で `text eol=lf` に固定し（`core.autocrlf` の設定でチェックアウトのバイト列とダイジェストが変わらないようにするため。codex round 12。内容を生バイトで照合する `.gitattributes` 自身と、契約テストが `\r` を拒否して読む `release.yml`・`tools/ci/release-*.sh` も同じ指定で固定します）、内容は契約テストで全文一致に固定し、レガシーの `.cargo/config` と `rust-toolchain` が存在しないこと、`crates/` 配下に `rust-toolchain`・`rust-toolchain.toml`・`.cargo/` が存在しないことも検査します。実行環境を信頼済みの値に限るためです。ファイルを変更する PR は、契約テストの期待値の更新が必要になり、レビューの対象になります。この 2 ファイルの検査は `package`・`build`・`verify`・`publish` の 4 ジョブの設定ガード（checkout の直後・rustup の前。本体は共通スクリプト `tools/ci/release-config-guard.sh`）が実行します。ただし契約テストは main の CI で効く検査で、PR ブランチの一時許可で公開する経路ではワークフロー自体が PR ブランチのものなので、設定ガードの固定値もダイジェスト照合も PR の内容に依存し、その PR がこれらのファイル・ガード・契約テストを変更していないことは人の確認に依存します。
- 許可中は dispatch できる人が対象ブランチから公開できます。`expected_sha` は確認後にブランチが進んだ誤操作を止める検証で、dispatch する人が別の SHA を指定することは防げません。
- `workflow_dispatch` は dispatch 時のブランチ先端の `release.yml` を実行し、`expected_sha` の検証もその定義の中にあります。手順 3 の確認後に検証を外した `release.yml`（または `tools/ci/release-*.sh`）がブランチへ push されると、この検証では止まりません。dispatch の直前の再照合で窓は縮みますが、なくなりはしません。実行する定義を承認したコミットへ固定する仕組みはありません。dry-run の dispatch と cli の `main` からの公開にも同じ競合があります。公開後の `headSha` 照合は検知であり、公開を取り消せません。この制約は 2026-11-23 のユーザー判断で、#3922 の対応まで受け入れています。
- 手順 5 で run を特定できないまま許可を削除すると、環境に到達していない公開ジョブは失敗し、すでに開始したジョブは止まりません。どちらになったかは run と crates.io で照合します。
- 一時許可中の過去の run の再実行は、手順 5 の run ID の差分に現れず、機械的にも止められません。許可の追加前の未完了 run の確認は、API が返す範囲（最大 1,000 件）に限られます。
- 保護の強化のうち、トークンの Trusted Publishing への移行（#3943）と admin バイパスの無効化は済んでいます。残るのは required reviewers、自己承認の禁止、実行する定義の固定で、#3922 で追跡します。required reviewers を入れると `main` からの公開にも承認待ちが入ります。

#### Trusted Publishing への切り替え前提と旧トークンの失効（#3946）

`release.yml` の公開は Trusted Publishing（OIDC）に切り替わりました。切り替えの前提と、旧トークンの失効は次の順で行います。

1. **登録の確認（切り替えの前提）:** 公開済みの全対象クレート（`release.yml` の `crate` の選択肢にある 14 件。一覧は #3942）に Trusted Publisher が登録されていることを、所有者が crates.io の各クレートの Settings → Trusted Publishing で確認します。確認する値は owner `Fandhe-AI`・repo `fandhe-frontend`・workflow `release.yml`・environment `crates-io-release` です。
2. **`dry-run-only` では検出できません。** `dry-run-only` は `publish` ジョブと認証ステップを通らないため、未登録のクレートがあっても green になります。登録の有無は手順 1 の確認だけが担保します。
3. **未登録のクレートは公開されません（fail-closed）。** 認証ステップは対象クレートを指定せず、公開元（リポジトリ・ワークフロー・環境）に紐づく登録でトークンを取得します。そのため、対象クレートが未登録でも、同じ公開元に別のクレートが登録済みなら認証は成功し、公開は `cargo publish` の段階で拒否されます。どちらの段階でも失敗し、公開はされません。ただし失敗の段階が変わるだけなので、登録は対象クレートごとに確認する必要があります。
4. **旧トークンの失効（切り替え時、公開の成否に依存させない）:** 切り替えの PR を `main` へマージしたら、その日のうちに（次の `mode: publish` を待たずに）所有者が crates.io の API トークンを revoke し、Organization シークレット `CARGO_REGISTRY_TOKEN` を削除します（#3922）。マージ後の `release.yml` は旧トークンを参照しないため、失効しても公開の経路は変わりません。次の公開が無い場合や、アップロードは受理されたのに事後照合で run が失敗した場合も、旧トークンを残しません。失効の後は、crates.io の API Tokens 画面で当該トークンが無いことと、`gh api orgs/Fandhe-AI/actions/secrets --jq '.secrets[].name'` に `CARGO_REGISTRY_TOKEN` が無いことを確かめ、#3922 に記録します。
   - **ロールバックの扱い:** Trusted Publishing の公開が失敗しても、旧トークンを復活させて使いません。原因（登録値の誤り等）を直して Trusted Publishing で再実行します。長期トークンの方式へ戻す必要がある場合は、`release.yml` を戻す PR と同時に、所有者が新しいトークンを有効期限付き（最長でも作業日の終わりまで）で発行し、公開の後に成否にかかわらず revoke・削除します。
5. 新規クレートは登録できないため、初回公開は §11 C の手順（所有者のローカル公開）に従い、公開後に登録します。

#### cli の公開順序（#3904 のレビュー指摘）

`fandhe-frontend-cli` は同梱テンプレートの依存が sparse index に反映され、lock を再生成したあとに公開する。先に公開すると、生成したアプリが依存を解決できない期間が生じる。cli は PR ブランチではなくマージ後の `main` の先端から公開する。ただし `--ref main` で dispatch すると、dispatch 時点の先端を解決するため、dry-run 済みの SHA と別のコミットを公開し得る。そこで控えた SHA を `expected_sha` に指定する。`main` が進んでいても、進んだ先の `release.yml` が検証を保っていれば、トークンの使用前に失敗する（限界は §10.2「この手順の限界」）。公開後に run の `headSha` とも照合する。`main` は環境で常時許可されているため、cli の公開では一時許可の追加と削除を行わない。**`main` を対象に「公開経路」の手順 2・5 を実行しない。** `main` の許可を削除するおそれがある。cli を公開するのは、対象 PR が未公開の cli の版を用意した場合に限る。既公開の版のままでは `release.yml` の既公開チェックで dry-run が止まるので、cli の配布物も更新する場合はマージ前に cli の版を上げる。順序は次のとおり。

1. cli 以外を PR ブランチから依存順に公開し、一時許可を削除する
2. 同梱テンプレートの依存がすべて sparse index に反映されたことを確認する
3. 項目 4 のとおり 2 つの lock を再生成して同梱先へコピーし、同じ PR へ push する
4. 項目 5 の免除を PR 本文へ宣言し、項目 6 の確認を経てマージする
5. 公開する cli の版を `VERSION`、手順 4 でマージした PR のレビュー済み最終 head を `REVIEWED_HEAD`、マージコミットを `MERGE_SHA` として控える。`APPROVED_SHA=$(gh api "repos/$R/commits/main" --jq .sha)` で `main` の SHA を承認対象として控え、次をすべて確認する。満たさない場合は公開しない
   - `gh api "repos/$R/compare/$MERGE_SHA...$APPROVED_SHA" --jq .status` が `identical` または `ahead` であること（`main` が対象 PR のマージを含む）
   - `git fetch "https://github.com/$R.git" "$REVIEWED_HEAD" "$APPROVED_SHA" && git diff --name-status "$REVIEWED_HEAD" "$APPROVED_SHA"` で、レビュー済みの head と公開するツリーを比較すること。差分があれば、マージ時に取り込まれた変更も含めて全体をレビューし、承認を得てから進む（`release.yml` や `README.md` のように `crates/cli/` の外でも、公開の処理や内容に影響するファイルがある）
   - `gh api -H 'Accept: application/vnd.github.raw+json' "repos/$R/contents/crates/cli/Cargo.toml?ref=$APPROVED_SHA" | grep -m1 '^version'` の出力（`version = "0.5.4"` の形式）の右辺の値が `VERSION` と一致すること
   - `gh run list -R "$R" --workflow ci.yml --commit "$APPROVED_SHA" --event push --json status,conclusion` で、`APPROVED_SHA` の `main` の CI が完了して成功していること（`cargo publish --dry-run` では、同梱テンプレートを使う `fw new` の検証などは実行されない）
6. `gh workflow run release.yml -R "$R" --ref main -f crate=fandhe-frontend-cli -f version="$VERSION" -f mode=dry-run-only -f expected_sha="$APPROVED_SHA"` を実行し、run が green で `headSha` が控えた SHA と一致することを確認する
7. ユーザーの承認後、dispatch の直前に `gh api "repos/$R/commits/main" --jq .sha` が `APPROVED_SHA` と一致することを確認する。取得に失敗した場合や一致しない場合は公開せず、手順 5 からやり直す。一致したら `gh workflow run release.yml -R "$R" --ref main -f crate=fandhe-frontend-cli -f version="$VERSION" -f mode=publish -f expected_sha="$APPROVED_SHA"` で公開する。この確認の後に `main` が進んだ場合は、進んだ先の `release.yml` が検証を保っていればこの run が失敗するので、手順 5 からやり直す
8. run が `conclusion: success` で完了し、`headSha` が控えた SHA と一致することと、sparse index で cli の版を確認する。run が失敗したのに版が存在する場合は、どの run が公開したかを照合する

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

未公開のクレートの初回公開は `release.yml` の `mode=publish` では行えません。Trusted Publishing は公開済みのクレートにしか設定できず、`release.yml` の `publish` ジョブは認証ステップ（OIDC）を必ず通るためです（#3943）。初回公開だけは、所有者がローカルで公開します。公開後に Trusted Publisher を登録し、2 回目以降は `release.yml` を使います。

1. 組み込み PR（A の変更）を main へマージする。
2. `release.yml` を `main` から `workflow_dispatch` で起動し（`--ref main`。手順 4 の照合が run の `headBranch == "main"` を必須にするため、他のブランチからの dry-run は使えない）、`crate=<crate>` / `version=<Cargo.toml と一致>` / `mode=dry-run-only`
   で実行し green を確認する（`expected_sha` に確認するコミットの SHA を指定すると、dry-run とローカル公開を同一 SHA に結び付けられる）。`dry-run-only` は認証ステップを通らないため、未公開のクレートでも使える。
3. 依存順（`<crate>` の依存先がすべて sparse index に反映済みであること）を確認する。
4. **所有者がローカルで公開する（承認を伴う初回公開。自動化しない）。** 手順 1 で main にマージしたレビュー済みのコミットを `APPROVED_SHA`（40 桁の小文字 16 進）として独立に入力し、承認 SHA 専用の新しい作業ツリー（`git worktree add --detach`）へ checkout して公開する。checkout する SHA は run から読んだ値ではなく `APPROVED_SHA` を使う（次の照合で run の `headSha` との一致を確認済みの値である）。既存の作業ツリーは使わない。無視対象の Cargo 設定が残っていると、所有者のトークンを渡した公開に作用するためである。下のコマンドは bash 前提で、全体を 1 つのサブシェル（`set -euo pipefail`）にまとめてあり、次のどれかが失敗すると、トークンの入力にも公開にも進まない。
   - `CRATE`・`VERSION`・`DRY_RUN_ID`・`APPROVED_SHA` がすべて入力されており、`APPROVED_SHA` が `^[0-9a-f]{40}$` に一致すること。
   - `gh run view` で読んだ dry-run の run について、`workflowDatabaseId` が `release.yml` の workflow ID（`gh api` で取得。表示名の `workflowName` ではなく ID で照合する）と一致し、`event` が `workflow_dispatch`、`headBranch` が `main`、`headSha` が `APPROVED_SHA` と一致し、`conclusion` が `success` であること。
   - その run に、名前が `package: cargo package --no-verify (<CRATE>)` で成功した package ジョブと、名前が `build: 照合済みパッケージの検証ビルド (<CRATE>)` で成功した build ジョブと、名前が `verify: guards + cargo publish --dry-run (<CRATE>)` で成功した verify ジョブが、それぞれちょうど 1 件あること（dry-run-only の run でも、package・build・verify は走り、publish だけがスキップされる）。同じ SHA で別クレートを検証した run や、失敗した run、別ブランチ・別ワークフローの run では進まない。
   - 作業ツリーの `HEAD` が `APPROVED_SHA` と一致し、`git status --porcelain --ignored` が空であること。
   - 作業ツリーの親ディレクトリを `/` までたどって、`.cargo/config` または `.cargo/config.toml` が見つからないこと（`CARGO_HOME`、未設定なら `$HOME/.cargo` は除外。所有者が別に確認する）。Cargo は作業ディレクトリから親をたどって設定を読むため、一時ディレクトリは `/tmp` ではなく所有者のホーム配下（`$HOME/.fandhe-release.XXXXXX`）に作る。作業ツリー自身の `.cargo/config.toml` は承認 SHA の内容（契約テストで固定済み）なので対象外である。
   - checkout した SHA の `cargo metadata --no-deps --locked --format-version 1` から読んだ対象クレートの `version` が、公開する `VERSION` と一致すること。verify ジョブは入力の版と `Cargo.toml` の一致を検査するので、クレートと SHA が一致する run であれば版も一致する。ここでは、所有者が渡す `VERSION` の取り違えを止める。

   - CI の検証対象とローカルの `.crate` が一致すること。dry-run の run の package ジョブのログ（ジョブ ID を絞った `gh run view -R Fandhe-AI/fandhe-frontend --job "$PKG_JOB_ID" --log`。ジョブ名・行の形でも絞る）から `release-crate-sha256=` の値をちょうど 1 件、64 桁の小文字 16 進として読み、作業ツリーで `CARGO_TARGET_DIR="$TMP/target" cargo package -p "$CRATE" --locked --no-verify` を実行してできた `$TMP/target/package/$CRATE-$VERSION.crate` の sha256 と照合する。照合はトークンの入力の前に行い、不一致なら止まる。`CARGO_TARGET_DIR` を作業ツリーの外にするので、`git status --ignored` の再確認に影響せず、その再確認は照合の後にも行う。公開も同じ `CARGO_TARGET_DIR` で行う。所有者の stable が CI と違えばダイジェストが変わって止まる（fail-closed）。その場合は `rustup update stable` などで CI と同じ版にそろえてから、やり直す。

   公開の直前に `main` の先端を取り直して使ってはならない。未確認のコミットを公開することになるためである。所有者自身の `~/.cargo/config.toml`（CARGO_HOME）はこの作業ツリーの外にあり、機械的には確認できない。所有者の責任で、公開に影響する設定がないことを確認する。`[registry] credential-provider` と `[registry] global-credential-providers` も確認対象である。`cargo:token` を含まない設定では、手順 4 で `CARGO_REGISTRY_TOKEN` に渡した短期トークンではなく、キーチェーンなどに保存された別のトークンで公開され得るためである。手順 4 のブロックは、設定ファイルより優先される環境変数で `http.ssl-verify` を `true` に、`[registry] credential-provider`・`[registry] global-credential-providers`・crates.io 専用の `[registries.crates-io] credential-provider` を `cargo:token` に固定するため、この 4 つは設定ファイルにあっても上書きされる（codex round 21・22）。`http.proxy`・`http.cainfo`・`http.ssl-version`・`http.check-revoke` などは上書きしないので、設定ファイルにあれば確認する。所有者のシェル環境変数のうち、手順 4 のブロックが消すもの（`RUSTC_WRAPPER` などの wrapper・`RUSTUP_TOOLCHAIN`・`CARGO_HTTP_*`・`CARGO_REGISTRY_*`・`CARGO_REGISTRIES_*`・`CARGO_SOURCE_*`・CA とプロキシの指定）以外の `CARGO_*`・`RUSTUP_*` も確認対象である。`--no-verify` を付けても、cargo は `rustc -vV` の取得で wrapper を起動し得るためである。

   公開には所有者本人の crates.io API トークンを使う。これは 2 回目以降に使う Trusted Publishing の短期トークン（`publish-update` 相当）とは別物である。
   - スコープは `publish-new` とする。`publish-new` は新規クレートを作る権限で、新しい名前は事前に指定できないため、対象クレートへの限定は効かない。そのため次の 2 点を必須とする。
   - 有効期限は 1 時間以内にする。
   - 公開直後に、crates.io の API Tokens 画面でトークンを revoke する。
   - トークンを扱う間はシェルのトレース（`set -x`）を無効にする。親シェルで有効だとトークンがトレースへ出るため、コマンド内で `read` の直前に `set +x` を置く。
   - トークンは 1 回の `cargo publish` にだけ渡す。`export` せず（サブシェルを抜ければ変数は消える）、`read` の前に `set +a` と `unset T` で親シェルの allexport や既存の export 属性を引き継がないようにし（codex round 15）、ファイル・シェル履歴・画面・ログへ残さない（`read -s` で入力を表示しない）。
   - このローカル公開には `--no-verify` を付ける（`release.yml` の `publish` ジョブも `--no-verify` で、検証ビルドは `build` ジョブが、dry-run は `verify` ジョブが行い、ダイジェストは `package` ジョブが確定する）。ローカル公開の検証ビルドは、手順 2 の CI の dry-run が同じ SHA・同じクレートで済ませている。省かないと、検証ビルドの間に依存クレートの `build.rs` や proc-macro が所有者のトークンを読めるためである。
   - 承認 SHA の作業ツリーで、最初の `cargo` より前に CI と同じ設定ガード `tools/ci/release-config-guard.sh` を実行する。`git status` が空でも、ローカルの Git 属性やフィルターで `.cargo/config.toml`・`rust-toolchain.toml` のバイト列が変わり得るためである（codex round 17）。同じ経路でガード自身が変わらないよう、実行の前にガード本体と 2 つの設定ファイルの作業ツリー上のバイト列を `git hash-object --no-filters` で承認 SHA の blob と照合する。
   - `cargo publish` は CI と同じく `timeout --kill-after=30s 600s` で上限を設け（ローカルでは Ctrl-C が `cargo publish` へ届くよう `--foreground` も付ける）、時間切れの終了コードでも事後照合へ進む。`timeout`（GNU coreutils。macOS の既定には無い）と `sha256sum` の有無は、トークンの入力より前に確かめる（codex round 17）。
   - 照合の根拠にする run は、手順 2 の `dry-run-only` の run に限る。`package`・`build`・`verify` は `mode: publish` の run でも成功するため、`publish` ジョブがちょうど 1 件あり、`skipped` であることも確かめる（codex round 17）。
   - 送信先は `cargo publish --registry crates-io` で明示する。所有者の `CARGO_REGISTRY_DEFAULT` や Cargo 設定の既定レジストリ（`[registry] default`）に左右されず、`[source.crates-io] replace-with` による置換も使わずに crates.io へ送り、公開後の事後照合が見る crates.io の index と送信先を一致させるためである。
   - 版の形式は `release.yml` と同じく prerelease（`-alpha.1` 等）と build（`+meta` 等）の部を許す。ただし build の部を付けた版は、index の `vers` が build の部を残すかどうかを確認していない。残さない場合は事後照合で版が見つからず「unconfirmed」で止まる（安全側の失敗）。その場合は §10.2「この手順の限界」の手順で index を確認する。

   ```bash
   # 全体を 1 つのサブシェルにまとめる。途中のどのコマンドが失敗しても
   # （set -e）、トークンの入力と公開には進まない。トークンは export せず、
   # サブシェルを抜ければ変数も消える。
   # bash 前提（[[ =~ ]] を使う）。一時ディレクトリはサブシェルの前に作り、
   # 親シェルの変数 TMP に保持する（公開後の片付けで使う。トークンとは無関係）。
   # 一時ディレクトリは所有者のホーム配下に作る。/tmp 配下だと、Cargo が作業
   # ディレクトリから親をたどって読む /tmp/.cargo/config.toml が公開に作用し得る。
   TMP="$(mktemp -d "$HOME/.fandhe-release.XXXXXX")"
   (
     set -euo pipefail
     set +x   # トークンを扱う前にトレースを無効にする（親シェルの set -x を引き継がない）
     # 所有者の環境に残る、cargo の実行ファイルや送信経路を変える環境変数を消す
     # （ラッパーや差し替えた rustc・プロキシ・CA・source 置換へトークンや公開物が渡らないように）。
     # CARGO_HTTP_*（SSL_VERIFY による証明書検証の無効化・CHECK_REVOKE・DEBUG 等）、
     # CARGO_REGISTRY_* と CARGO_REGISTRIES_*（既定レジストリ・index・credential provider・トークン）、
     # CARGO_SOURCE_* はすべて消す。libcurl と curl が読む CA・プロキシの指定も消す（codex round 21）。
     unset RUSTC RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER RUSTUP_TOOLCHAIN \
       CARGO_BUILD_RUSTC CARGO_BUILD_RUSTC_WRAPPER CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER \
       SSL_CERT_FILE SSL_CERT_DIR CURL_CA_BUNDLE \
       HTTPS_PROXY https_proxy HTTP_PROXY http_proxy ALL_PROXY all_proxy
     for v in $(compgen -e); do
       case "$v" in
         CARGO_SOURCE_* | CARGO_HTTP_* | CARGO_REGISTRY_* | CARGO_REGISTRIES_*) unset "$v" ;;
       esac
     done
     # 環境変数は設定ファイルより優先される。所有者の ~/.cargo/config.toml に
     # http.ssl-verify = false や credential provider の指定があっても、以降のすべての
     # cargo で証明書を検証し、トークンは下で渡す CARGO_REGISTRY_TOKEN だけを使う
     # （cargo:token。キーチェーン等の別のトークンや外部の provider へ渡さない）。
     export CARGO_HTTP_SSL_VERIFY=true
     export CARGO_REGISTRY_CREDENTIAL_PROVIDER=cargo:token
     export CARGO_REGISTRY_GLOBAL_CREDENTIAL_PROVIDERS=cargo:token
     # crates.io 専用の [registries.crates-io] credential-provider も上書きする（codex round 22）。
     export CARGO_REGISTRIES_CRATES_IO_CREDENTIAL_PROVIDER=cargo:token
     # TMP が空・未設定、またはディレクトリでなければここで止まる（mktemp の失敗対策）。
     : "${TMP:?}"
     test -d "$TMP"
     # 入力: CRATE（公開するクレート名）、VERSION（公開する版）、
     #       DRY_RUN_ID（手順 2 の dry-run の run ID）、
     #       APPROVED_SHA（手順 1 で main にマージした、レビュー済みのコミット）
     : "${CRATE:?}" "${VERSION:?}" "${DRY_RUN_ID:?}" "${APPROVED_SHA:?}"
     # if なしで書くと、不一致のとき set -e で止まる。
     [[ "$APPROVED_SHA" =~ ^[0-9a-f]{40}$ ]]
     # クレート名と版の形式も確かめる（ジョブ名・ファイル名・awk の変数に使うため）。
     # 版の形式は release.yml の「guard: 入力バージョン形式の検証」と同じ正規表現で、
     # prerelease（-alpha.1 等）と build（+meta 等）の部を許す。checkout した版との
     # 完全一致は下の cargo metadata で確かめる。文字クラスの範囲がロケールに左右され
     # ないよう、release.yml と同じく LC_ALL=C にしてから判定する（サブシェルの中だけ）。
     export LC_ALL=C
     [[ "$CRATE" =~ ^[a-z0-9-]+$ ]]
     VERSION_RE='^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?(\+[0-9A-Za-z.-]+)?$'
     [[ "$VERSION" =~ $VERSION_RE ]]
     # 公開後の事後照合に使う curl と jq が無ければ、トークンの入力より前にここで止まる
     # （公開は取り消せないため、照合できない環境では公開を始めない）。
     command -v curl >/dev/null
     command -v jq >/dev/null
     # 公開コマンドに実行時間の上限を設ける timeout（GNU coreutils）と、設定ガードと .crate の
     # 照合が使う sha256sum も、トークンの入力より前に確かめる（codex round 17）。macOS の既定に
     # timeout は無いので、GNU coreutils を入れて timeout の名前で PATH に置く。
     command -v timeout >/dev/null
     command -v sha256sum >/dev/null
     # PATH 上の timeout はトークンを環境に持つので、実体のパスを表示して所有者が確かめる。
     command -v timeout
     # dry-run の run を、ワークフロー（ID で照合）・イベント・ブランチ・SHA・
     # 結論・対象クレートの package ジョブと build ジョブと verify ジョブまで全部照合する。
     # package・build・verify は mode=publish の run でも成功するので、publish ジョブが
     # ちょうど 1 件あって skipped であること（手順 2 の dry-run-only の run であること）も
     # 確かめる（codex round 17）。skipped のジョブ名は式が展開されず `(${{ inputs.crate }})`
     # のまま残る（2026-11-26 に既存の dry-run の run で確認）ため、名前は前方一致で見る。
     WF_ID=$(gh api repos/Fandhe-AI/fandhe-frontend/actions/workflows/release.yml --jq .id)
     RUN_JSON=$(gh run view "$DRY_RUN_ID" -R Fandhe-AI/fandhe-frontend \
       --json workflowDatabaseId,event,headBranch,headSha,conclusion,jobs)
     printf '%s' "$RUN_JSON" | jq -e \
       --argjson wf "$WF_ID" --arg sha "$APPROVED_SHA" --arg crate "$CRATE" '
       .workflowDatabaseId == $wf and
       .event == "workflow_dispatch" and
       .headBranch == "main" and
       .headSha == $sha and
       .conclusion == "success" and
       ([.jobs[] | select(.name == ("package: cargo package --no-verify (" + $crate + ")")
                          and .conclusion == "success")] | length) == 1 and
       ([.jobs[] | select(.name == ("build: 照合済みパッケージの検証ビルド (" + $crate + ")")
                          and .conclusion == "success")] | length) == 1 and
       ([.jobs[] | select(.name == ("verify: guards + cargo publish --dry-run (" + $crate + ")")
                          and .conclusion == "success")] | length) == 1 and
       ([.jobs[] | select(.name | startswith("publish: cargo publish ("))] | length) == 1 and
       ([.jobs[] | select(.name | startswith("publish: cargo publish ("))
                 | select(.conclusion == "skipped")] | length) == 1' >/dev/null
     # 承認 SHA 専用の新しい作業ツリーを使う（既存の作業ツリーの無視対象ファイルを避ける）。
     # checkout するのは run から読んだ値ではなく APPROVED_SHA（上で run と一致を確認済み）。
     git fetch https://github.com/Fandhe-AI/fandhe-frontend.git "$APPROVED_SHA"
     WT="$TMP/wt"
     git worktree add --detach "$WT" "$APPROVED_SHA"
     cd "$WT"
     # Cargo は物理パスで親をたどるので、親階層の検査も物理パスで行う。
     WT="$(pwd -P)"
     test "$(git rev-parse HEAD)" = "$APPROVED_SHA"
     # 状態は変数へ代入して取得する（git status 自体の失敗を set -e で検出する）。
     st="$(git status --porcelain --ignored)"
     test -z "$st"
     # 作業ツリーの親を / までたどり、Cargo 設定（.cargo/config・.cargo/config.toml）が
     # あれば止める。CARGO_HOME（未設定なら $HOME/.cargo）は所有者が別に確認する対象なので
     # 除外する。作業ツリー自身の .cargo/config.toml は承認 SHA の内容なので対象外。
     ch="${CARGO_HOME:-$HOME/.cargo}"
     # 末尾の / やシンボリックリンクを含む $HOME でも除外が効くよう、物理パスへ正規化する。
     if [ -d "$ch" ]; then ch="$(CDPATH= cd -- "$ch" && pwd -P)"; fi
     d="$WT"
     while [ "$d" != "/" ]; do
       d="$(dirname "$d")"
       # 比較する側も物理パスにそろえる（$HOME/.cargo 自体がシンボリックリンクの場合）。
       dc="$d/.cargo"
       if [ -d "$dc" ]; then dc="$(CDPATH= cd -- "$dc" && pwd -P)"; fi
       if [ "$dc" != "$ch" ] && { [ -e "$d/.cargo/config" ] || [ -e "$d/.cargo/config.toml" ]; }; then
         echo "Cargo config found in parent: $d/.cargo" >&2
         exit 1
       fi
     done
     # CI と同じ設定ガードを、最初の cargo（cargo metadata）より前に実行する（codex round 17）。
     # git status が空でも、ローカルの Git 属性やフィルターで checkout したバイト列が
     # 変わり得る。Cargo と rustup が読む .cargo/config.toml・rust-toolchain.toml の sha256 を
     # 固定値と照合し、レガシー設定や crates/ 配下の設定が無いことを確かめる。
     # スクリプトは承認 SHA の作業ツリーのもの（main にマージ済みでレビュー済み）。
     # 同じ経路でガード自身が書き換えられていないよう、実行の前に、ガード本体と 2 つの
     # 設定ファイルの作業ツリー上のバイト列（フィルターを通さない）が承認 SHA の blob と
     # 一致することを確かめる。
     for f in tools/ci/release-config-guard.sh .cargo/config.toml rust-toolchain.toml; do
       test "$(git hash-object --no-filters -- "$f")" = "$(git rev-parse "$APPROVED_SHA:$f")"
     done
     bash tools/ci/release-config-guard.sh
     # checkout した SHA の対象クレートの版が、公開する VERSION と一致すること。
     ACTUAL=$(cargo metadata --no-deps --locked --format-version 1 |
       jq -er --arg crate "$CRATE" '.packages[] | select(.name == $crate) | .version')
     test "$ACTUAL" = "$VERSION"
     # cargo metadata が作業ツリーへ何も書いていないことを再確認する。
     st="$(git status --porcelain --ignored)"
     test -z "$st"
     # CI の検証対象とローカルの .crate を、トークンの入力の前に照合する。
     # dry-run の run の package ジョブのログだけから、ダイジェストを読む（run 全体のログは
     # 読まない。ビルドコードが動く verify ジョブのログの行を拾わないため）。
     # 上の jq で、成功した package ジョブがちょうど 1 件あることは確認済み。
     PKG_JOB_NAME="package: cargo package --no-verify ($CRATE)"
     PKG_JOB_ID=$(printf '%s' "$RUN_JSON" | jq -er --arg n "$PKG_JOB_NAME" \
       '[.jobs[] | select(.name == $n and .conclusion == "success")]
        | if length == 1 then .[0].databaseId else error("expected exactly one package job") end')
     LOG="$(gh run view -R Fandhe-AI/fandhe-frontend --job "$PKG_JOB_ID" --log)"
     # --log の行は「ジョブ名<TAB>UNKNOWN STEP<TAB>時刻 本文」の形で、ステップ名は入らない
     # （2026-11-26 に既存の run で確認）。そのためステップ名では絞れず、ジョブ名（$1）と
     # 行の形（時刻の直後が release-crate-sha256=）で絞る。ステップのデバッグログを有効に
     # すると出る echo のトレース行（`+ echo ...`）は時刻の直後が `+` なので除外される。
     # 正規表現に回数指定（{64}）は使わない（macOS の awk でも動かすため）。64 桁の
     # 検査は下の bash の =~ で行う。
     CI_SHA="$(printf '%s\n' "$LOG" | tr -d '\r' |
       awk -F '\t' -v job="$PKG_JOB_NAME" '$1 == job && $3 ~ /^[0-9TZ:.-]+ release-crate-sha256=[0-9a-f]+$/ { sub(/^.* release-crate-sha256=/, "", $3); print $3 }' |
       sort -u)"
     # 同じ値は 1 件に畳む（同じ値が複数行に出ても 1 件になる）。
     # 異なる値が 1 件だけであること、64 桁の小文字 16 進であること（0 件・複数の値は止まる）。
     test "$(printf '%s\n' "$CI_SHA" | grep -c .)" = 1
     [[ "$CI_SHA" =~ ^[0-9a-f]{64}$ ]]
     # 作業ツリーの外（$TMP/target）へ出力し、git status --ignored に影響させない。
     # 公開も同じ CARGO_TARGET_DIR で行う（export はサブシェルの中だけ）。
     CARGO_TARGET_DIR="$TMP/target"
     export CARGO_TARGET_DIR
     cargo package -p "$CRATE" --locked --no-verify
     CRATE_FILE="$CARGO_TARGET_DIR/package/$CRATE-$VERSION.crate"
     test -f "$CRATE_FILE"
     # sha256sum は上で存在を確かめ済み（設定ガードも使うため必須）。
     LOCAL_SHA="$(sha256sum -- "$CRATE_FILE" | cut -d' ' -f1)"
     # 不一致なら止まる（所有者の stable が CI と違う場合もここで止まる）。
     test "$LOCAL_SHA" = "$CI_SHA"
     # cargo package が作業ツリーへ何も書いていないことを、照合の後にも再確認する。
     st="$(git status --porcelain --ignored)"
     test -z "$st"
     # ここまで全部成功した場合だけ、トークンを非表示で受けて公開する。
     set +x   # read の直前にもう一度、トレースを無効にする
     # 親シェルの set -a（allexport）や、既に export された T を引き継ぐと、読み取った
     # トークンが T のまま子プロセスの環境へ入る。読み取りの前に allexport を切り、
     # T を unset して export 属性ごと消す（unset できない場合は set -e で止まる）。
     set +a
     unset T
     # 親シェルに別の crates.io トークンの環境変数があると、cargo が入力したトークンの
     # 代わりにそれを使い得る。公開に使うのは下で渡す 1 つだけにする。
     unset CARGO_REGISTRY_TOKEN CARGO_REGISTRIES_CRATES_IO_TOKEN
     IFS= read -rs T
     test -n "$T"   # 空入力で所有者の credentials.toml 等へフォールバックさせない
     # アップロードが受理された後でも、応答の受信中などの通信エラーで cargo publish が
     # 非ゼロで終わり得る。そのため終了コードは if の形で保持し（set -e で止めない）、
     # 成否にかかわらず下の事後照合まで進む。受理の後に cargo publish が止まり続けても
     # 事後照合へ進めるよう、CI と同じく 600 秒で打ち切り、止まらなければ 30 秒後に KILL
     # する（codex round 17）。時間切れの終了コード（124・137）も同じく保持して照合へ進む。
     # CI と違い --foreground を付ける。付けないと timeout が別のプロセスグループへ移り、
     # 所有者の Ctrl-C が cargo publish へ届かず、トークンを持ったまま背景で動き続ける。
     if CARGO_REGISTRY_TOKEN="$T" timeout --foreground --kill-after=30s 600s cargo publish --registry crates-io -p "$CRATE" --locked --no-verify; then
       PUBLISH_RC=0
     else
       PUBLISH_RC=$?
     fi
     # 公開を試したらトークンの変数を消す（以降の事後照合では使わない）。
     unset T
     # 公開後の事後照合。cargo publish は作成済みの .crate を受け取れないため、
     # 送ったバイト列は公開前に照合できない。sparse index の cksum（アップロード
     # された .crate の sha256）を CI_SHA と照合する（検知であり、公開は取り消せない）。
     # トークンの変数 T には触れない。
     LEN=${#CRATE}
     if [ "$LEN" -le 2 ]; then
       IDX="$LEN/$CRATE"
     elif [ "$LEN" -eq 3 ]; then
       IDX="3/${CRATE:0:1}/$CRATE"
     else
       IDX="${CRATE:0:2}/${CRATE:2:2}/$CRATE"
     fi
     # 版の行が index に現れるまで、20 秒間隔で最大 30 回待つ。ループ内の curl が
     # 失敗しても set -e で止まらないよう、if の条件にする。
     PUB_SHA=""
     N=1
     while [ "$N" -le 30 ]; do
       if BODY="$(curl -q --proto '=https' --fail --silent --show-error --connect-timeout 10 --max-time 30 "https://index.crates.io/$IDX")"; then
         # 応答が不完全で jq が解析に失敗しても止まらず、次の取得へ進む（if の条件にする）。
         # jq の側で版のレコードを数える（コマンド置換は末尾の改行を落とすため、複数件の
         # 出力を bash で数えると見落とし得る。codex round 16）。0 件は空、ちょうど 1 件で
         # cksum が 64 桁の小文字 16 進ならその値、それ以外は invalid を返し、下の検査で止まる。
         if PUB_SHA="$(printf '%s\n' "$BODY" | jq -rs --arg v "$VERSION" '[.[] | select(.vers == $v)] | if length == 0 then "" elif length == 1 and (.[0].cksum | type) == "string" and (.[0].cksum | length) == 64 and (.[0].cksum | explode | all(.[]; (. >= 48 and . <= 57) or (. >= 97 and . <= 102))) then .[0].cksum else "invalid" end')"; then
           if [ -n "$PUB_SHA" ]; then
             break
           fi
         else
           PUB_SHA=""
         fi
       fi
       if [ "$N" -lt 30 ]; then
         sleep 20
       fi
       N=$((N + 1))
     done
     # 時間切れで版が見つからなければ、公開結果は未確認として止まる。
     if [ -z "$PUB_SHA" ]; then
       echo "publish result is unconfirmed: the version was not found in the index (cargo publish exit status: $PUBLISH_RC)" >&2
       exit 1
     fi
     # cksum がちょうど 1 件で、64 桁の小文字 16 進であること。
     test "$(printf '%s\n' "$PUB_SHA" | grep -c .)" = 1
     [[ "$PUB_SHA" =~ ^[0-9a-f]{64}$ ]]
     # 照合の値は秘密ではないので表示してよい（形式を確かめてから表示する）。不一致では
     # 下の test で止まる（公開は済んでいる。所有者が cksum を比べて yank を判断する）。
     echo "expected-crate-sha256=$CI_SHA"
     echo "published-index-cksum=$PUB_SHA"
     test "$PUB_SHA" = "$CI_SHA"
     # 照合は一致したが cargo publish が失敗を返した場合も、0 以外で終える。
     if [ "$PUBLISH_RC" -ne 0 ]; then
       echo "cargo publish failed (exit status: $PUBLISH_RC), but the index lists the version with the verified cksum" >&2
       exit 1
     fi
   )
   # サブシェルの終了コードを、後片付けの前に保持する。
   rc=$?
   # 公開後（失敗した場合も）は作業ツリーを片付ける。TMP は親シェルの変数なので
   # サブシェルの後でも使える。$TMP 直下の固定名 target を消し、作業ツリーの
   # 削除が成功したときだけ、空になった親ディレクトリを rmdir で消す。
   # 片付けの失敗は公開の終了コードとは別に表示する（rc は上書きしない。codex round 22）。
   # target の削除と作業ツリーの削除は、互いの成否にかかわらず両方試す。
   cleanup_ok=1
   rm -rf "${TMP:?}/target" || cleanup_ok=0
   if git worktree remove --force "${TMP:?}/wt"; then
     rmdir "${TMP:?}" || cleanup_ok=0
   else
     cleanup_ok=0
   fi
   if [ "$cleanup_ok" = 1 ]; then
     echo "cleanup: ok"
   else
     echo "cleanup FAILED: remove $TMP manually (rm -rf \"$TMP\"; git worktree prune)" >&2
   fi
   # 公開（または照合）の結果を表示し、呼び出し元へ返す。対話シェルを exit で閉じない。
   echo "publish exit status: $rc"
   ( exit "$rc" )
   ```

   サブシェルの終了コードは `( ... ); rc=$?` で受ける。`( ... ) || rc=$?` と書くと、`||` の左辺では `set -e` が無効になり、サブシェル内の照合の失敗で止まらずトークンの入力まで進んでしまうため使わない。この形は、親シェルで `set -e` を有効にしていないことが前提である（対話シェルの既定は無効）。版の照合や `cargo publish` が失敗しても、後片付けの成功で終了コードが 0 に上書きされず、`publish exit status` が 0 以外になる。`publish exit status: 0` を確認してから手順 5 へ進む。片付けの成否は `publish exit status` とは別の行に出る。`cleanup FAILED` が出た場合は、公開の結果とは関係なく、表示されたパスの作業ツリーを `rm -rf` で消し、`git worktree prune` で Git の登録を消す（`git worktree list` に残っていないことを確かめる）。

   `cargo publish` の後の事後照合は、同じサブシェルの中で行う。sparse index にその版の `cksum` が現れるまで 20 秒間隔で最大 30 回待ち、`CI_SHA` と一致することを確かめる。不一致や時間切れなら止まり、`publish exit status` が 0 以外になる（後片付けは従来どおり行われる）。不一致の場合、公開はすでに済んでいて取り消せない。所有者は表示された `expected-crate-sha256=` と `published-index-cksum=` を比べ、不一致なら yank を判断する（確認方法は §10.2「この手順の限界」）。再試行ループ内の `curl` の失敗で止まらないよう `if BODY="$(curl ...)"; then` の形にし、最後の照合は単独の `test` で行う。

   `cargo publish` は、アップロードが受理された後でも、応答の受信中などの通信エラーで 0 以外を返すことがある。そのため終了コードは `if ...; then PUBLISH_RC=0; else PUBLISH_RC=$?; fi` で保持し、成否にかかわらず事後照合まで進む。結果は次の 3 通りになる。

   - 照合が一致し、`PUBLISH_RC` が 0: 成功。
   - 照合は一致したが、`PUBLISH_RC` が 0 以外: `cargo publish failed ... but the index lists the version with the verified cksum` を表示して止まる。照合済みの内容で公開されているので、`publish exit status` は 0 以外でも、この表示を確かめたうえで手順 5 以降へ進んでよい（この場合に限る）。
   - 時間切れで版が見つからない: `publish result is unconfirmed` を表示して止まる。公開されたかどうかは未確認なので、§10.2「この手順の限界」の手順で index を確認する。同じ版の `cargo publish` を再実行してはならない（公開済みなら失敗するだけで、照合もできない）。

   `curl` と `jq` の有無は、トークンを入力する前（入力の形式検査の直後）に確かめる。

   `TMP="$(mktemp -d "$HOME/.fandhe-release.XXXXXX")"` が失敗して `TMP` が空のときは、サブシェル先頭の `: "${TMP:?}"` で止まり、以降は実行されない（片付けの `${TMP:?}` も同様に止まる）。親の対話シェルは落とさない書き方にしてあるので、`TMP` が空のままであることを確認してから手順 4 をやり直す。

   片付けの `rm -rf` は `${TMP:?}/target` の固定名だけを対象にする（`CARGO_TARGET_DIR` の置き場で、`$TMP` が空なら `:?` で止まる）。それ以外は `rm -rf` を使わない。`target` と `git worktree remove` が済んだ後の `TMP` は空なので、`rmdir` は空のディレクトリしか消せず、誤って他のデータを消すことがない。サブシェルが作業ツリーの作成前に失敗した場合は `git worktree remove` が失敗して `rmdir` に進まない。そのときは `TMP` が空であることを確認してから `rmdir "$TMP"` を実行する。
5. `https://index.crates.io/<index-path>` で反映を確認する。
6. **Trusted Publisher を登録する。** 所有者が crates.io の対象クレートの Settings → Trusted Publishing で、次の 4 値を登録する（#3942）。
   - owner `Fandhe-AI`
   - repo `fandhe-frontend`
   - workflow `release.yml`
   - environment `crates-io-release`

   登録が済むまで、そのクレートは `release.yml` の `mode=publish` で公開できない。
7. 以後 `version-bump-guard` が実効化するため、次回以降の実体変更 PR は
   `.claude/rules/coding-rust.md` の通常運用（+1 バンプ、必要なら
   `cargo run -p xtask -- check-dep-versions --fix`）へ移行する。公開は `release.yml` の `mode=publish`（`expected_sha` 必須）で行う。
8. `CLAUDE.md` の公開状況を後続 PR で更新する。

**以下の実施状況は #3943 より前の旧手順（`release.yml` の `mode=publish` による初回公開）の記録です。** 現行の手順は上記です。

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
