---
paths:
  - ".github/workflows/docs-site.yml"
  - ".github/workflows/ci.yml"
  - "Cargo.toml"
  - "crates/docs-site/**"
  - "crates/pre-styled-ui/**"
  - "crates/headless-ui/**"
  - "crates/interactive/**"
  - "crates/xtask/tests/workflow_docs_site_external_use.rs"
  - "site/**"
  - "examples/vercel-ssg/**"
  - "tools/ci/ensure-gate-tools.sh"
  - "docs/ci/actions-new-feature-adoption-evaluation.md"
  - "tools/ci/docs-site-external-use-smoke.sh"
---

# CI 規約（docs サイト）

`ci.md`「ツール前提の明示」から分けた、docs サイト（`docs-site.yml`・`test-docs-site`）の項目。

## ツール前提の明示

- **`docs-site.yml` の paths フィルタ契約（イシュー #899/#913）**: docs サイトの
  骨格 CSS（`assets/site.css`）は #905 以降ビルド生成物であり、生成元は
  `crates/docs-site/src/site_theme.rs` と `crates/pre-styled-ui`（`Theme::to_css`）。
  このため `crates/pre-styled-ui/**` / `crates/headless-ui/**` /
  `crates/interactive/**` は showcase 限定の例外ではなく**全ページに影響する
  paths 必須項目**である。レンダラ側（core / app / server）は従来どおり
  paths 対象外（反映が必要なときは `main` からの `workflow_dispatch`。`main` 以外の ref は
  `build` 先頭のガードが fail-closed で拒否する〔誤操作防止と多層防御。ガードを含む版の ref にしか効かず、
  配信の境界は環境 `github-pages` の `branch:main` 制限〕、イシュー #3927）。
- **block 追加時に `CLAUDE.md`・`ci.md`・`ci-docs-site.md` を編集しない（イシュー #2736）**:
  `crates/docs-site/src/blocks/` への block 追加のたびに `CLAUDE.md`・本
  ファイルへ経緯を長文追記する運用は、約 300 件規模の蓄積でいずれも
  可読性を失い全 PR の競合点になっていたため廃止した。block の説明は
  `site/blocks/<kebab>.md` と `crates/docs-site/src/blocks/mod.rs` レジスト
  リが正、個別の設計判断の索引は `docs/design/docs-site-blocks-section.md`
  §19 を参照する。block 追加時に本ファイルへ加える変更は次項「verify ス
  テップ契約」内の `test -f` 対象パスへの 1 行追加のみであり、この
  `test -f` 群（`.github/workflows/docs-site.yml`）および
  `crates/docs-site/tests/blocks_nav.rs`/`blocks_code_drift.rs`/
  `blocks_contract.rs` の契約テストは削除・弱体化しない。
- **`docs-site.yml` の verify ステップ契約**: `site/**` の glob は `site/themes/*.md`・`site/primitives/*.md`・`site/blocks.md`/`site/blocks/*.md`・`site/wireframes.md`/`site/wireframes/*.md`・`site/redirects.toml` を包含するため、ページ追加時に paths への個別エントリ追加は不要。`docs/**` は `docs/internal/` も包含する（`site/nav.toml` 未登録でサイトへは出力されないが再ビルドは走る。無害な過剰トリガーなので paths から除外しない）。`verify: dist sanity check` ステップの `test -f` 群（`index.html`・生成アセット〔`assets/site.css`/`site.js`/`search-index.json`/`search-index/blocks.json`/`pre-styled-ui.css`/`primitives-showcase.css`/`blocks.css`/`wireframes.css`/`image-demo.svg`/`blocks-demo-*.svg`〕・各セクションの索引と代表ページ・代表リダイレクトページ・各 block/wireframe ページ）は fail-closed で、欠落時にジョブを落として空サイト・アセット欠落の公開を防ぐ。削除・弱体化しない。対象ページの一覧は `docs-site.yml` 自体を正とし、ページや部品を追加しても本節・CLAUDE.md は編集せず `test -f` 行の追加のみを行う（Blocks は #2736 で個別記述を撤去済み、部品ごとの設計判断は各部品のモジュール doc と `docs/design/` の該当文書に置く）。生成物の内容検証（CSS トークン網羅性・検索インデックスの決定性/エスケープ/サイズ上限・ページ総数・リダイレクトの網羅と fail-closed 検証・Primitives の Anatomy/`data-*` 表・nav.toml ⇔ レジストリ ⇔ 原稿の三方突合・Blocks/Wireframes の節順序と非対話制約・XSS 回帰）は `crates/docs-site/tests/` が担い、yml・ci.md では二重管理しない（ページ件数・部品数を ci.md へ書かないのはこの二重管理回避のため）
- **`forbid-unsafe`/`test` ジョブの workspace テスト重複排除と docs-site 分離（イシュー #2299）**: `forbid-unsafe` ジョブは unsafe 境界回帰テストと `cargo check --workspace`（forbid 属性の三重防御）のみを担う軽量ジョブとし、`gate-self-apply` ジョブの `fw gate` `test` チェックと重複する `cargo test --workspace` は持たない（`ensure-gate-tools.sh` の前置も不要）。`test` ジョブは `fandhe-frontend-docs-site` のテスト（workspace テスト所要時間の大半を占める）を `--exclude fandhe-frontend-docs-site` で除外し、並列ジョブ `test-docs-site`（`cargo test -p fandhe-frontend-docs-site`、wasm ツール・cargo-deny 不要）へ分離する（`ci-complete` の `needs:` に追加済み）。docs-site テストの実行時間自体は、実サイトビルドのテストバイナリ内共有（`crates/docs-site/tests/support/shared_site.rs`、`LazyLock` で 1 バイナリ 1 回）と、ルート `Cargo.toml` の `[profile.dev.package.*] opt-level = 1`（docs-site と描画チェーン 7 クレートのみ、`ci-wasm-dist.md`「ルート `Cargo.toml` に `[profile.test.*]` 節を置かない」参照）で短縮する。
- **`test-docs-site` の外部利用経路ステップ（イシュー #3725）**: docs-site を外部リポジトリから使う経路（匿名の `cargo install --git` → `--no-page-sections` での最小サイト生成 → 生成物の検査）を、`test-docs-site` ジョブの 3 ステップ（`tools/ci/docs-site-external-use-smoke.sh install|generate|inspect`）が毎回実行する。**新規ジョブにしない**: ジョブを足すと ruleset `main-protection` への required context 追加（マージ前の手動 PUT）が必要になり、未登録 context が PR HEAD に出て autoMerge G0 が辞退するため（`examples/vercel-ssg` の #3292 と同じ判断）。`test-docs-site` は既に required で paths フィルタ・ジョブレベル `if:` を持たないので PR で必ず走り、`ci-complete` の `needs:`・マニフェスト・ruleset は変更不要。匿名性はスクリプトが作る（`env -i` の許可リスト・HOME/CARGO_HOME の隔離・git 設定の無効化・`GIT_TERMINAL_PROMPT=0`）。ジョブに `secrets.*`・`GITHUB_TOKEN`・`actions/cache`・`if:`・`continue-on-error:` を足さず、checkout は `persist-credentials: false` を維持する（`actions/cache` を足さないので #1192 ガード契約の対象外のまま）。対象 rev は PR では head SHA、main push では `github.sha`。失敗の段階は 1 行サマリ `docs-site-external-use: stage=<fetch|build|generate|inspect> result=<PASS|FAIL>` で判別し、取得とビルドは cargo の `Installing fandhe-frontend-docs-site ` 行の有無で分ける（取得を終えてから出る行のため）。`install` 成功時は cargo の `Skipping git submodule ... due to update strategy in .gitmodules` 行の存在も要求し、無ければ `stage=fetch result=FAIL` になる（`update = none` が実挙動として効いていることの固定、#3741。文言は cargo の版依存で、実測版はスクリプトのコメントを正とする）。生成物の内容検証の正は `crates/docs-site/tests/external_site_contract.rs` で、スクリプトの検査は存在確認と帰属表記の最小確認に留め、重複させない（検査対象の一覧もスクリプトを正とし、ここへ書かない）。配線と匿名性は `crates/xtask/tests/workflow_docs_site_external_use.rs` が固定する。既知の制約: PR では fixture がマージコミット側・バイナリが head 側のため、base が古いブランチではずれ得る（main を取り込む）。fork PR の head SHA の匿名取得は未確認。専用ジョブへの分離は ruleset PUT（人間の作業）が前提で、必要になったら`ci-required-checks.md`「ruleset 更新の運用手順」に従う
- **Fandhe-AI/actions 新規 15 コミット分の機能の採用可否評価（イシュー #1288）**: `docs-site.yml` の deploy ジョブは `Fandhe-AI/actions/.github/workflows/pages-deploy.yml`（reusable workflow）呼び出しへ置換済み。`rust-base-ci.yml`（本リポジトリの `ci.yml` カスタム構成・cargo-deny 導入パターン非整合）・`lint-docs.yml`（npm 経路、REQ-12 非整合）・`cargo-tool-install`（適用先なし）・`idempotent-issue`（自動起票ジョブ現存せず）の 4 件は見送り。判断根拠・比較評価・再評価トリガーの詳細は `docs/ci/actions-new-feature-adoption-evaluation.md` 参照
