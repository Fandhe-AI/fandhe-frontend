# CLAUDE.md

## Overview

Rust 製フロントエンドフレームワーク。AI 時代のセキュリティリスク低減を目的に、プレーンな HTML / JavaScript / CSS を尊重しつつ SSR / SPA / SSG / トランジションなどモダン機能を網羅する。部分埋め込みの最小構成からフル機能構成までのグラデーションを持ち、単一実行ファイルでのデプロイ（Docker 想定）を目標とする。

- 正式名称は `fandhe-frontend`（確定、2026-07-19）。決定記録・新旧マッピング表は `docs/design/framework-naming.md` を参照。crate 名は `fandhe-frontend-*`（アニメーション演算基幹のみ `fandhe-animation`）、リポジトリは `Fandhe-AI/fandhe-frontend`。`publish = false` の docs-site・xtask を除く全 14 クレートが crates.io 公開済みで、実体変更時の semver バンプは `version-bump-guard` が強制する（`.claude/rules/coding-rust.md`）。新規クレートの CI 組み込み・初回公開は `docs/ci/version-bump-publish-order-gap.md` §11 の手順に従う
- 仕様書は [Fandhe-AI/fandhe-frontend-spec](https://github.com/Fandhe-AI/fandhe-frontend-spec) を `docs/spec/` サブモジュールとして取り込み管理。匿名の `cargo install --git` を通すため `.gitmodules` は `update = none`（#3718）で、取得は `git submodule update --init --checkout docs/spec` を使う（`--recurse-submodules` や素の `update --init` はスキップする）。日次 `update-external` の submodule ジョブは wrapper が upstream（`Fandhe-AI/actions`）の `submodule-force-checkout: true` を渡して `update = none` を上書きし、`docs/spec` の pin を自動更新する（#3738）
- 開発は `docs/spec/06-roadmap.md` のマイルストーン MS-1〜MS-5 に従う（最初のタスクは TASK-1.1: `fandhe-frontend-core` 既定エスケープの製品化）
- クレート一覧は `crates/` と各 `Cargo.toml`、層構造と依存方向は `docs/spec/` と `structure.toml` を参照（`core` 外部依存ゼロ → `interactive` → `app` → `server` / `wasm-*` → `headless-ui` → `pre-styled-ui`。`wireframe-ui`・`animation` は独立した層）

## Repository Structure

構成は `ls`・`Cargo.toml`（`members = ["crates/*"]`）・`structure.toml` を参照。ディレクトリごとの用途は下記と各ディレクトリの README / `docs/` を正とし、ここには導出できない注意点だけを置く。

```
fandhe-frontend/
├── crates/        # 全メンバークレート（イシュー #436）。`fandhe-frontend-*` ほか
├── docs/          # design / api / guides / policy / ci / reports / internal / spec（サブモジュール）
├── site/          # docs サイト原稿（crates/docs-site が SSG でビルド）
├── examples/      # 正本サンプル（crates.io バージョン依存）
├── templates/     # `fw new --template` の正本（default / app / embed）
├── bench/         # フレームワーク横断ベンチ（正は bench/PROTOCOL.md）
├── scripts/       # Makefile から呼ぶ開発スクリプト（.claude/rules/makefile.md）
├── tools/         # CI ブートストラップ（tools/ci/）・Git hooks（tools/hooks/）
├── docker/dev/    # 開発ループ専用の Docker（製品配布用のルート Dockerfile とは別）
├── .github/       # ワークフロー・required-status-checks.json
└── .claude/       # agents / rules / skills / settings.json
```

導出できない注意点:

- **`docs/spec/`**: サブモジュール。取得方法と `update = none` の理由は Overview を参照
- **`docs/internal/`**: docs サイト（`site/nav.toml`）非掲載の内部設計記録。本リポジトリは public であり「サイト非掲載」は「非公開」を意味しない。分離基準の正は `docs/design/docs-site-api-reference-split.md`
- **`site/`**: ページの登録の正は `site/nav.toml`（旧 URL の互換は `site/redirects.toml`）、ページ数・三方突合は `crates/docs-site/tests/` の契約テストが固定する。Blocks 原稿の「Rust コード」節は `crates/docs-site/src/blocks/<section>/<category>/<snake>.rs` の `// blocks-code:begin`/`:end` 内容との一致を `blocks_code_drift.rs` が固定する。**block 追加時に `CLAUDE.md`・`.claude/rules/ci.md`・`.claude/rules/ci-docs-site.md` を編集する追記は行わない**（イシュー #2736。設計判断の索引は `docs/design/docs-site-blocks-section.md` §19）
- **`crates/cli/templates/`・`crates/cli/embedded-examples/`**: ルートの `templates/`・`examples/` の同梱コピー（正本はルート側。乖離は `tests/template_publish_copy_drift.rs`・`tests/example_publish_copy_drift.rs` が検知）。`templates/app/static/embed.html` と `templates/embed/embed.html` は同一内容、`templates/default/tools/npm-asset-build/` の正本は `tools/npm-asset-build/`
- **`.github/required-status-checks.json`**: ruleset `main-protection` の必須チェックの正のマニフェスト。`gh api rulesets/<id>` の出力から生成し、手書きしない（整合は `crates/xtask/tests/workflow_required_checks_manifest.rs` と `xtask check-ruleset-sync`。`.claude/rules/ci-required-checks.md` §「`ci-complete` 集約ジョブと ruleset 必須チェック」）
- **`tools/ci/`**: crates.io 公開の検査本体は `release.yml` が呼ぶ `Fandhe-AI/actions` の `crates-release.yml`（`@latest`）にあり、本リポジトリには置かない（Fandhe-AI/actions#411）
- **`bench/`**: 各比較・スパイクは独立 workspace（`--locked`・root の依存グラフへ入れない）。製品コードは不変で、npm 依存は `--ignore-scripts` + lockfile 固定・CI 非常設（REQ-12）。入口は `make bench-cross`、手順は各 README と `bench/PROTOCOL.md`
- **UI 3 層**: `headless-ui`（anatomy・WAI-ARIA）/ `pre-styled-ui`（スタイル済み）/ `wireframe-ui`（blocks.pm 参照のローファイ・SSR 専用・非インタラクティブ）。`wireframe-ui` は `core` のみに依存する独立した第 3 層で、実在ブランドのロゴ・商標を模した SVG は持ち込まない（規約は `docs/design/wireframe-ui-architecture.md`）
- **アニメーション**: `animation`（`fandhe-animation`: 外部依存ゼロ・`forbid(unsafe_code)`・プラットフォーム非依存の演算基幹。将来別リポジトリへ切り出す前提）← `frontend-animation`（Web アダプタ。wasm-bindgen / web-sys / js-sys のみに依存し `wasm-full` には依存しない）← `wasm-full`（optional 依存）。依存方向は `docs/design/animation-core-architecture.md`
- **`docs-site`**: `publish = false`・配布物に含めない開発者/CI 用ツール。無 JS 制約（JS ハイドレーションなし。外部 script による検索・テーマ・スクロールスパイ・コードコピーのプログレッシブエンハンスメントのみ、インライン `<script>`/`<style>` なし）とヘッダー・メガメニューの意味論の根拠は `src/nav.rs` の rustdoc と `docs/design/docs-site-styled-blocks-redesign.md` を正とし、各不変条件は `crates/docs-site/tests/` の契約テストが固定する
- **`crates/xtask`**: CI 計測用の開発者ツール（`publish = false`）
- **`structure.toml`**: 各 `[directories.<name>]` の `path = "crates/<name>"` が実配置を表す（依存宣言の論理名とは独立。`docs/design/structure-manifest.md` §2.2.0a）。`fw new` が生成するユーザープロジェクト（`templates/`）は `path` を使わないフラット配置のまま不変。`wasm-full` の `frontend-animation` 依存は `optional = true` だが、既定 on の `animation-driver` feature が `default` に列挙されているため、`fw structure` が突き合わせる `cargo metadata` の既定解決にも現れる（`directories.frontend-animation` の `allowed_dependents = ["wasm-full"]` と対）

## 委譲方針（必読）

main セッションは**指揮・統合・ユーザー対話に専念**し、調査・実装・テスト・レビューは sub-agent へ委譲して main のコンテキスト消費を抑える。詳細は `.claude/rules/delegation.md`（調査・設計）と `.claude/rules/delegation-impl.md`（作成・編集）を参照。

### パスベース切り替え表

対象パスと委譲先 Agent の対応は `.claude/rules/delegation-impl.md`（作成・編集）と `.claude/rules/delegation.md`（調査）を参照。

### model 配分表

| 用途 | model |
|------|-------|
| 複雑な横断判断・アーキテクチャ設計 | opus または fable（fable は特に大規模設計・横断判断の最上位 tier） |
| 調査・生成・実装・レビュー | sonnet |
| 機械的集計・lint・ドキュメント更新 | haiku |

## Sub-agents

`.claude/agents/<category>/<name>.md` に定義。

| カテゴリ | subagent_type | model | 役割 |
|---------|---------------|-------|------|
| research | explorer | sonnet | コードベース・`docs/spec/` 横断調査（読み取り専用） |
| research | reference-researcher | sonnet | 外部仕様（Rust / WASM / Web 標準 / 依存クレート）調査 |
| implement | core-builder | sonnet | `crates/core/` `crates/interactive/` `crates/animation/` `crates/wireframe-ui/` — 描画・状態管理・アニメーション演算・ワイヤーフレーム UI コア（`forbid(unsafe_code)` 域） |
| implement | server-builder | sonnet | `crates/app/` `crates/server/` — SSR / SSG / ルーティング |
| implement | wasm-builder | sonnet | `crates/wasm-client/` `crates/wasm-full/` `crates/wasm-thin/` `crates/frontend-animation/` `static/` — CSR / ハイドレーション / WASM / Web アニメーションアダプタ |
| implement | tooling-builder | sonnet | `crates/xtask/` / `crates/docs-site/`（docs サイトジェネレータ）/ `site/nav.toml`・`site/redirects.toml` / CI / Dockerfile / cargo-deny / 単一バイナリ配布 / AI 自己保守フック |
| testing | test-runner | sonnet | `cargo test` / XSS 回帰 / wasm テストの実行と失敗分析 |
| quality | reviewer | sonnet | 仕様準拠・アーキテクチャ整合・Rust イディオムのレビュー |
| quality | security-auditor | sonnet | OWASP・XSS エスケープ保証・`unsafe` 境界・依存監査 |
| quality | linter | haiku | rustfmt / clippy / frontmatter の機械的チェック |
| docs | docs-writer | haiku | README / CLAUDE.md / docs/（spec 除く）/ `site/` 原稿 `*.md` の更新 |

## Specialist Agents

`.claude/agents/specialists/<name>.md` に定義（`init-claude-specialist` が生成、1 agent 1 skill）。専門領域の相談は main が直接答えず該当 agent へ委譲する（`.claude/rules/specialist-delegation.md`）。

| subagent_type | model | effort | 対応 skill | 相談領域 |
|---------------|-------|--------|-----------|---------|
| engineer-architecture | sonnet | medium | engineer-architecture | モジュール境界・品質特性のトレードオフ・ADR・C4・段階的な移行・技術選定 |

## Rules

`.claude/rules/` に定義。

| ファイル | 内容 |
|---------|------|
| `delegation.md` | 調査・設計フェーズの委譲原則・パスベース切り替え |
| `delegation-impl.md` | 作成・編集フェーズの委譲マッピング |
| `coding-rust.md` | Rust 規約（既定エスケープ厳守・`forbid(unsafe_code)`・依存上限 60 件/深さ 6・core 外部依存ゼロ） |
| `security.md` | OWASP Top 10・秘密情報混入防止・サプライチェーン対策 |
| `japanese-style.md` | 日本語出力スタイル |
| `conventional-commits.md` | Conventional Commits 詳細規約（scope 一覧含む） |
| `code-comment-style.md` | コメント規約（役割・契約・理由を短く。経緯は書かない。frontmatter の `paths` によりソースコードを読んだときだけ読み込まれる） |
| `out-of-scope-tracking.md` | 実装対象外の追跡規約（スコープ外事項を Issue 化して放置しない） |
| `git-hooks.md` | Git hooks（lefthook）編集ルール（pre-commit は staged 限定で 1 秒未満・CI と重複する重い検査はフックに置かない。frontmatter の `paths` により `lefthook.yml`・`tools/hooks/**`・`.claude/settings.json` を読んだときだけ読み込まれる） |
| `makefile.md` | Makefile / scripts 編集ルール（Makefile は薄い入口・レシピは `scripts/*.sh` か言語ネイティブ 1 行・ターゲット追加時の `.PHONY` / `## ` / `scripts/help.sh` 同期。frontmatter の `paths` により `Makefile`・`scripts/**` を読んだときだけ読み込まれる） |
| `specialist-delegation.md` | スペシャリスト委譲規約（専門領域の相談は `.claude/agents/specialists/` の該当 agent へ委譲し、main は統合・報告のみ） |
| `ci.md` | CI 規約（runner 方針・一時領域・ツール前提の原則・YAML の規約と、分割先の索引。frontmatter の `paths` により `.github/**`・`tools/ci/**` 等を読んだときだけ読み込まれる） |
| `ci-workflow-guide.md`・`ci-required-checks.md`・`ci-docs-site.md`・`ci-gate.md`・`ci-examples-templates.md`・`ci-release.md`・`ci-wasm-dist.md` | `ci.md` から主題別に分けた CI 規約（索引は `ci.md`。各 `paths` は対象のワークフロー・クレート・テストを読んだときだけ読み込まれる） |
| `context-budget.md` | context 予算規約（常時ロードの予算・書き足すときの原則・読み方と出力の扱い） |

## Current Skills

`npx skills add Fandhe-AI/agent-cli-skills` で導入（`skills-lock.json` で追跡）。

- **コミット・PR**: create-commit / create-pr / implement-review / implement-review-pr
- **Issue**: create-issue / create-issue-tree / update-issue-tree / implement-issue / implement-issue-tree
- **計画・ドキュメント**: create-plan / update-docs / comment-code
- **Project v2**: project-init / project-add-items / project-create-issues / project-update-items / project-view-status / project-sync-issues / project-archive-done
- **.claude 体系**: init-claude / update-claude / sync-skills-lock / contribute-skill / update-reference / init-claude-specialist
- **リファレンス**: rust / github-docs / commitlint / lefthook / editorconfig / make
- **スペシャリスト**（`npx skills add Fandhe-AI/agent-specialist-skills`）: engineer-architecture

## Conventions

- **日本語**: やりとり・ドキュメント・コミット/PR 本文は日本語（`japanese-style.md`）
- **Conventional Commits**: create-commit スキルを使用。`--no-verify` 禁止（`conventional-commits.md`）。commit-msg フック（`tools/hooks/commit-msg-check.sh`）でローカル検証が自動実行される
- **ローカル hooks**: lefthook による pre-commit / commit-msg フック（`make setup` で導入、`--no-verify` 禁止は従来どおり）
- **開発タスク**: `make help` で全ターゲット一覧が見られる。Makefile は薄い入口で、複数行の処理は `scripts/*.sh` に置く（`.claude/rules/makefile.md`、Make 非依存の一覧は `scripts/help.sh`）（setup / build / test / fmt / lint / gate / bench / bench-cross / docs / docs-preview / docker-dev-build / docker-dev）
- **セキュリティレビュー**: コミット・PR 前に security-auditor による OWASP チェック必須（`security.md`）
- **ユーザー承認フロー**: 実装は計画承認後（implement-issue）。依存クレート追加・Issue 起票は事前承認必須
- **`docs/spec/` は編集禁止**: サブモジュール。仕様変更は fandhe-frontend-spec リポジトリで行う
- **スコープ外事項**: 放置せず Issue 化を提案（`out-of-scope-tracking.md`）

## hooks（settings.json）

- **SessionStart**: 日本語・委譲・Conventional Commits・`--no-verify` 禁止・core 厳守事項のリマインダーを表示
- **PostToolUse**（Edit|Write）: `.rs` ファイル編集後に `rustfmt --edition 2021` で自動整形（jq / rustfmt 不在時はスキップ、整形失敗時は stderr へ警告して exit 1〔非ブロッキング〕。edition は lefthook と揃える、`git-hooks.md`）
