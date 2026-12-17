---
paths:
  - ".github/**"
  - "Cargo.toml"
  - "Cargo.lock"
  - "crates/cli/templates/app/tests/escape_regression.rs"
  - "crates/cli/embedded-examples/*/tests/**"
  - "crates/cli/tests/scenarios/bugfix_escape.rs"
  - "crates/cli/tests/new_gate_e2e.rs"
  - "crates/dist-server/tests/xss_via_embedded_binary.rs"
  - "crates/docs-site/tests/primitive_showcase_xss.rs"
  - "crates/pre-styled-ui/tests/**"
  - "crates/wasm-full/tests/xss_escape_wasm.rs"
  - "crates/xtask/tests/workflow_*.rs"
  - "tools/ci/**"
  - "docs/ci/hosted-runner-migration.md"
  - "clippy.toml"
  - "crates/interactive/tests/xss_escape.rs"
  - "crates/app/tests/document_xss.rs"
  - "crates/headless-ui/tests/checkbox_escape.rs"
  - "crates/headless-ui/tests/helpers_escape.rs"
  - "crates/cli/tests/xss_regression_link.rs"
---

# CI 規約（ワークフロー編集ガイド）

`ci.md` から分けた、ジョブ・ワークフローの追加・変更の共通手順の節。

## ワークフロー編集ガイド（2026-10-11 棚卸し）

`ci.md` と分割先（`ci.md` の索引）の個別規約を前提に、ジョブ・ワークフローを追加・変更するときの共通手順をまとめる。

### 発火条件の方針

- 現状: `ci.yml`・`deps-check.yml`・`image-size.yml`・`musl-smoke.yml` は `pull_request` + `push: branches: [main]`（push は default ブランチのみ。`ci.yml` の `pull_request` は `branches: [main]` に絞る。changed-paths の skip 結果が head の commit に付き、別の向き先の PR の結果が main の必須チェックを満たさないようにするため。`image-size.yml`・`musl-smoke.yml` は加えて `workflow_dispatch`）。`docs-site.yml` は main push + `paths` + `workflow_dispatch`（ガードで `main` 以外を拒否、#3927）、`ai-review.yml` は `pull_request`（`branches: [main]`）、`release.yml` は `workflow_dispatch` のみ、`update-external.yml` は日次 schedule（03:27 UTC）+ `workflow_dispatch`、`main-red-notify.yml` は `workflow_run`（`ci.yml`・`deps-check.yml`・`image-size.yml`・`musl-smoke.yml` の main での完了）のみ。新規ワークフローも push は default ブランチのみにし、`push` と `pull_request` を無条件に同一ブランチへ二重発火させない
- **main の赤の通知は `main-red-notify.yml`**（`Fandhe-AI/actions/main-red-issue@latest` を呼ぶ薄い wrapper）。監視する workflow ごとにジョブを分け、各ジョブの `if` と `workflow-id` に監視する workflow の ID を固定で書く（`workflows:` は名前で購読するため、同じ名前の別 workflow を除く）。判定は監視する workflow の main への push の最新の run で、success 以外（failure・cancelled・timed_out・skipped 等）なら Issue を 1 件にまとめ、success に戻ると close する。新しい push に置き換えられて cancel された run は通知しない。権限はトップ `permissions: {}`、ジョブに `actions: read`・`contents: read`・`issues: write`（`github.token` のみ。PAT は使わない）。`concurrency` は付けない（待機中の run の置き換えで完了通知を取りこぼす）。監視する workflow の `on.push` は `branches` で絞り `tags` を付けない（タグの push の run を main の run と見分けられないため）。監視する workflow の改名・作り直しで ID が変わったら、`if`・`workflow-id`・`workflows:` の名前を合わせて直す。検査ワークフローを追加したら、ここにもジョブを足す
- `concurrency` は `group: <名前>-${{ github.workflow }}-${{ github.ref }}` + `cancel-in-progress: true`（PR の新しい push で古い実行を止める）。push / PR の検査ワークフローに `workflow_dispatch` / `schedule` も付ける場合（現状は `image-size.yml`・`musl-smoke.yml`）は、その run を `format('run-{0}', github.run_id)` の group に分けて push / PR の run を止めず・止められないようにし、`cancel-in-progress` は `pull_request` と main の `push` だけ true にする。Pages デプロイ・日次同期・公開のように中断で中途半端な状態を残すもの（`docs-site.yml`・`update-external.yml`・`release.yml`）は run_id で分けず、各ワークフロー固有の group（`docs-site-pages` など）のまま `cancel-in-progress: false`
- **必須チェックを含むワークフローに workflow 単位の `paths` / `paths-ignore` を付けない**（フィルタで未起動になると required context が pending のまま永久にマージ不能になる）。変更検知はジョブ内（`image-size.yml`・`musl-smoke.yml`、下記の `ci.yml` の changed-paths が実例。非該当は数秒で成功終了する）で行い、`ci-complete` で扱う。`paths` を使ってよいのは `docs-site.yml` のような必須チェックを持たない main push 専用のもの
- **PR の変更が skip 対象のパスだけなら、`ci.yml` の重いジョブは step 単位で飛ばす**（`Fandhe-AI/actions/changed-paths@latest`）。対象のジョブは checkout を `fetch-depth: 2` にし（1 では親を読めず毎回全体実行になる）、その直後の `Detect changed paths`（`id: paths`）より後ろの step に `if: steps.paths.outputs.run != 'false'` を付ける（`== 'true'` にしない。判定できないときは `run=true` に倒れる）。ジョブは skipped にならず success で終わるので、必須チェックの context・`ci-complete` の `SKIPPED_ALLOWLIST`・`.github/required-status-checks.json` は変わらない。ジョブレベルの `if:`・判定用ジョブの `needs:`・workflow の `paths` は使わない（skipped の必須チェックがマージを通すため）。main の `push` では常に全体実行する（changed-paths は `pull_request` 以外では常に `run=true`）
  - skip-globs は `.agents/**`・`.claude/**`・`skills-lock.json`・`CLAUDE.md`・`AGENTS.md`、always-run-globs は `.claude/hooks/**`・`.claude/settings*.json`（テスト・ビルド・lint がこれらを読まないことを `git grep` で確認済み。読むようにしたら skip-globs から外す）。`.github/**`・`.gitmodules`・`.gitattributes`・`.gitignore` は changed-paths の組み込みで常に全体実行。`.claude/skills/*`（`.agents/skills/*` へのリンク）と `.claude/workflows/implement-issue-tree.js` は `.claude/**` が覆うため `symlink-in-tree` にならない
  - 対象外（PR でも常に実行）: **XSS 回帰は skip 対象のパスだけの PR でも常に実行する**（AGENTS.md の「XSS 回帰テストの削除・弱体化禁止」と「既定エスケープ（REQ-1）の迂回・弱体化」の P0 項目。REQ-2 の回帰テストも「`forbid(unsafe_code)` の破壊（REQ-2）」の P0 項目のため同じ）。XSS 回帰の step と、その step が依存する前提の step（toolchain・cargo-deny・wasm32 target・wasm-pack / wasm-bindgen-cli の導入・Chrome の検証など）には、`Detect changed paths` より後ろにあっても `if:` を付けない。ほかのテストと同じ step に XSS 回帰が混ざるときは、XSS 回帰だけを別 step に分け（`--test <名前>` か、テスト名の `xss` / `escape` のフィルタ）、分けられない step は `if:` を外す（例外は `gate-self-apply-test` の本体 step だけで、`ci-gate.md`「`gate-self-apply-test` の本体 step を PR で省く条件」を満たすときに限り `github.event_name != 'pull_request'` で PR では省いてよい）。現在の対象は次のとおり
    - ジョブ全体: `forbid-unsafe`（REQ-2）・`xss-wasm-test`（WASM 経路）・`gate-self-apply-lint-wasm32`・`clippy`・`clippy-wasm32`・`wasm-full-feature-matrix-baseline` / `-wiring` / `-scope`（`clippy.toml` の `raw_html` の disallowed-methods による既定エスケープ〔REQ-1〕の迂回検知を native と wasm32 の各 feature 構成で行う lint で、XSS 対策の検査のため XSS 回帰と同じ扱いにする。AGENTS.md「既定エスケープ（REQ-1）の迂回・弱体化」「`raw_html()` の不正使用」）
    - PR では省き main push でだけ実行するもの: `gate-self-apply-test` の本体 step（`fw gate` の `test` は XSS 回帰テストを含む `cargo test` だが、同じテストを同じ実行構成で、PR でも `test` の `Workspace tests`・`XSS regression tests (REQ-1)`・`test: pre-styled-ui motion feature の全テスト`、`test-docs-site`、`dist-server-embedded-mode` の既定 feature の dist-server の step が常に実行する。changed-paths ではなく `github.event_name != 'pull_request'` で省き、ジョブは success で終わる。`ci-gate.md`「`gate-self-apply-test` の本体 step を PR で省く条件」）
    - `test`: `XSS regression tests (REQ-1)`（core・headless-ui・pre-styled-ui の `xss_escape`〔と `xss_escape_styled`〕、wireframe-ui の `-- xss escape`、`crates/interactive/tests/xss_escape.rs`・`crates/app/tests/document_xss.rs`・`crates/headless-ui/tests/checkbox_escape.rs`・`crates/headless-ui/tests/helpers_escape.rs`）・`Gate linkage tests`（`crates/cli/tests/xss_regression_link.rs`）・`REQ-1 raw_html()` の lint e2e・`new_gate_e2e.rs` の 3 step（`default_escape_check` の注入検知と、生成プロジェクトの `fw gate` の `test` で動く `crates/cli/templates/app/tests/escape_regression.rs`・`crates/cli/embedded-examples/*/tests` の XSS 回帰）・`Workspace tests`（server・wasm-client・wasm-full・wasm-thin の SSR / SSG / CSR 経路の native 層、`crates/dist-server/tests/xss_via_embedded_binary.rs` の既定モード、`crates/cli/tests/scenarios/bugfix_escape.rs`、部品ごとのテストファイルの中の XSS 回帰等。テスト名に `xss` / `escape` を含まない XSS 回帰も多く、名前で漏れなく分けられないため step ごと常に実行する。wasm32 専用の `crates/wasm-full/tests/xss_escape_wasm.rs` は `xss-wasm-test` が実行する）・`test: wasm-thin demo feature の全テスト`（`cargo test -p fandhe-frontend-wasm-thin --features demo --locked`、既定 off の `demo` 境界のテストと XSS 回帰。#4256）と `test: pre-styled-ui motion feature の全テスト`（`cargo test -p fandhe-frontend-pre-styled-ui --features motion --locked`。`motion` feature 配下の lib の単体テストと `crates/pre-styled-ui/tests/` の全ファイルを実行し、`motion_text_reveal_css` の chars / words / typewriter・`motion_parallax_css` / `motion_sticky_progress_css`・`motion_stagger_css` のエスケープ経路・`stat_motion_css.rs` 等の motion 配下の XSS 回帰を含む。同じジョブで同じ `-p`・`--features motion`・`--locked` に `--test` でファイルを指定して実行する step は、この step の部分集合で検査を足さないため、motion のテストの常時実行はこの step で担う。この step の `run:` を `--test` の列挙に置き換えない〔列挙に無いファイルが PR から漏れる〕）と、それらの前提（`Setup Rust toolchain`・`Install cargo-deny`・`Add wasm32 target`・`Install wasm-bindgen-cli`）。vercel-ssg の Build Output API の 7 step（Basic 認証ミドルウェアの構造検査を含む）も常に実行し、`test` には changed-paths を置かない
    - `browser-test`: 実 DOM の XSS 回帰を含む step（wasm-client と、wasm-full の `three_mode_browser`・`nav_browser`・`headless_wiring_browser`・`keynav_browser`・`overlay_close_browser`・`tooltip_delay_browser`・`headless_avatar_browser`・`position_browser`・`command_browser`・`content_height_browser`・`questionnaire_browser`・`action_keydown_browser`・`owned_dom_browser`・`owned_dom_headless_browser`・`owned_dom_headless_xss_browser`）と、その前提（`Setup Rust toolchain` から `Install wasm-bindgen-cli` まで。`steps.check*.outputs.exists` の条件は残す）。browser テストに XSS 回帰を足したら、その step の `if:` から `steps.paths.outputs.run != 'false' &&` を外す
    - ほかのジョブで PR でも常に実行するもの: `crates/dist-server/tests/xss_via_embedded_binary.rs` の Embedded モード（`dist-server-embedded-mode`）・`crates/docs-site/tests/primitive_showcase_xss.rs`（`test-docs-site`）・`default_escape_check`（`gate-self-apply`）
    - XSS 回帰のテストを足すときは、テスト名に `xss` か `escape` を含める。skip する step の中に置くなら、上の規則どおり別 step に分けるか、その step の `if:` を外す
    - XSS 以外の理由で対象外のジョブ: `test-docs-site`（`crates/xtask/tests/workflow_docs_site_external_use.rs` がジョブ内の `if:` を禁じる）、`gate-self-apply`（`policy` が `cargo deny check` を含む。依存の監査に skip の条件を付けない）、`version-bump-guard`・`dep-version-check`、所要 30 秒前後以下のジョブ（`dist-server-embedded-mode`・`wasm-node-smoke`・`npm-asset-build`・`loc-check`・`template-negative-type-error`・`fmt`・`windows-target-check`）
    - changed-paths で step を飛ばすのは、`browser-test` の XSS を含まない step・`perf-harness`・`template-app-wasm-smoke`・`rebuild-latency`・`bundle-size`・`wasm-full-feature-matrix-readonly-guard` だけ。skip 対象だけの PR の待ち時間は、常に実行する `test-docs-site`・clippy 系と、`test`（常に全体を実行する）の所要で決まる（`gate-self-apply-test` の本体 step は PR では実行しない）
  - 対象のジョブへ step を足すときは `Detect changed paths` より後ろに置き、同じ `if:` を付ける（既存の条件と組み合わせるときは `steps.paths.outputs.run != 'false' && (...)`、`always()` は先頭に残す）。`guard:`（#1192）と main push 限定の `cache: save`、上記の対象外の XSS 回帰の step とその前提・REQ-2 の回帰テストには付けない（XSS 回帰を含む step を足すときも同じ）
  - ruleset は strict（最新の base への追従）でも merge queue でもないため、base が進んだ後も古い skip の結果でマージできる。base に入った変更が skip 対象のファイルを読むようになった場合の取りこぼしは、main の push の全体実行で検知する
- draft PR は必須チェックが pending にならないよう、ジョブ単位でも `if: draft == false` によるスキップをしない（現行は全ジョブ常時実行）
- schedule / 手動ワークフローの頻度は最小限にする（現状は日次 1 本のみ）。`merge_group` は使っていない（merge queue 未使用）

### 新規ジョブ・ワークフロー追加のチェックリスト

- [ ] 既存ワークフロー（`ci.yml`）へのジョブ追加を優先し、ワークフロー数を増やさない（ただし必須チェックの追加は ruleset 更新が前提。`ci-required-checks.md`「ruleset 更新の運用手順」）。例外は起動条件が `ci.yml` と両立しないもの（`main-red-notify.yml` は `workflow_run` で動き、`ci.yml` に置くと PR の必須チェックに混ざる）。新規ファイルは `workflow_required_checks_manifest.rs` の分類表に追加する
- [ ] `ci-complete` の `needs:` と `.github/required-status-checks.json` に追加する（ジョブ名を変える場合も ruleset 側の更新が必要）
- [ ] `runs-on: ubuntu-latest` のみ（軽量 job は単独の `gha-light-public` 可。`ci.md`「Runner 方針」）
- [ ] 不要な `needs:` を作らない（現行の `ci.yml` はジョブ間依存が無く全ジョブ並列で、壁時計は最長ジョブで決まる）
- [ ] `actions/checkout` は `submodules: false`・`persist-credentials: false`。必要なら `fetch-depth` を最小にする（changed-paths で step を飛ばすジョブは `fetch-depth: 2`。上記「発火条件の方針」）
- [ ] キャッシュは `docs/ci/hosted-runner-migration.md` §3 に従う（`actions/cache` + フル SHA ピン、target を復元するジョブには #1192 ガードステップ）。PR でも走るジョブは `actions/cache/restore` + main push 限定の `actions/cache/save` に分割する（下記「キャッシュ」）。サードパーティのキャッシュ action は追加しない。キャッシュを追加・変更する場合は下記「キャッシュ」の効果測定・キー設計・サイズを確認し、PR 本文に書く
- [ ] 第三者 action はフル commit SHA（`# vX.Y.Z` コメント付き）でピン止めする。自組織の `Fandhe-AI/actions` は優先して使い、`@latest` で参照する（AGENTS.md「Fandhe-AI/actions の参照方式」）。`release.yml` が公開処理を委ねる `crates-release.yml`（Fandhe-AI/actions#411）も同じく `@latest` で参照する（2026-12-11 に SHA 固定の例外を撤回）。参照と呼び出し側の形（権限・入力・`secrets:` を渡さないこと）は `crates/xtask/tests/workflow_release_caller_contract.rs` が全文照合する。公開処理の検査（トークンを持つ publish ジョブのガード・ダイジェスト照合・ビルドコードの隔離）は actions 側の仕様と、そのテストを正とする。
- [ ] 独自ロジックを YAML に書かず、`tools/ci/*.sh` や `make` ターゲット（`.claude/rules/makefile.md`）の共通コマンドを呼ぶ
- [ ] lefthook と重複させない（`git-hooks.md`。CI 側が正）
- [ ] `cargo test -p xtask` のワークフロー契約テスト（`crates/xtask/tests/workflow_*.rs`）を通す。`actionlint` も通す

### キャッシュ（2026-10-11 棚卸し）

- 方針（採用 action・キー設計・fail-open・ツールバイナリ非対象）の正は `docs/ci/hosted-runner-migration.md` §3 で、ここでは運用上の要点だけを置く
- 上限はリポジトリあたり 10GB（Org 設定も 10GB。超えると最終アクセスの古い順に追い出し、7 日間アクセスが無いものは削除）。Org の Actions 予算は $0（超過で停止）のため、10GB を超える上限は使えない（上限を上げると 10GB を超えた時点でキャッシュが読み取り専用になる）。上限・予算の変更はユーザー判断。上限の中でヒット率を保つ
- **入れる前に効果を測る**: キャッシュを足す・残す前に、ジョブログで効果（restore にかかった秒数、依存 crate の `Compiling` の有無、exact / partial / miss 別のジョブ時間）を確かめ、復元時間に見合わないものは入れない。本リポジトリのジョブは GitHub ホステッドランナー（毎回空の環境）で動くが、self-hosted runner ではツールチェーンや `CARGO_TARGET_DIR` 等がジョブをまたいで残り、GitHub のキャッシュが無意味になることがある（Org の実例: mirror-ui の pnpm キャッシュは復元に 1 ジョブ平均 75 秒かけて `downloaded 0`、team-hub の `Swatinem/rust-cache` は registry しか保存しておらず後処理が共有 `CARGO_HOME` の crate を消していたため、いずれも撤去）
- **保存は main push だけ**: PR の merge ref（`refs/pull/N/merge`）に保存したキャッシュは当該 PR からしか使えないのに上限を共有し、main のキャッシュを追い出す。`ci.yml` の `clippy`・`clippy-wasm32`・`wasm-full-feature-matrix-baseline`/`-wiring`/`-scope` は `actions/cache/restore`（`id: cache`）とジョブ末尾の `actions/cache/save`（`if: github.event_name == 'push' && github.ref == 'refs/heads/main' && steps.cache.outputs.cache-hit != 'true'`、`key: ${{ steps.cache.outputs.cache-primary-key }}`、`continue-on-error: true`）に分けている。save の `path` は restore と完全に一致させる。main push 専用の `docs-site.yml` は一体型の `actions/cache` のままでよい
- キーにはジョブ系統の prefix を付け、系統をまたいで共有しない（#1192 の rlib 汚染対策、§3.3）。SHA や run_id などの一意値をキーに入れない
- キーのハッシュ対象はワークスペースルートの `Cargo.lock` だけ（`hashFiles('Cargo.lock')`）。`**/Cargo.lock` は `examples/`・`templates/`・`.agents/skills/*/samples/` 等の入れ子の Cargo.lock（ジョブがビルドしない独立プロジェクト）まで拾い、スキル同期などの無関係な変更でキーが変わる。toolchain 世代（`rustc -vV` の commit-hash 先頭 12 文字）は必ずキーに入れる（§3.3）。入れないと runner image 更新後も古い toolchain の成果物に exact hit し続け、exact hit では再保存されないため依存を毎回ビルドし直す
- `restore-keys` は `<系統>-v<N>-${{ runner.os }}-<toolchain 世代>-` までの前方一致にし、`Cargo.lock` が変わっても cold にしない（toolchain 世代・版セグメントをまたいだ部分一致はさせない）
- **保存内容（ルート `Cargo.toml` の `[profile]`・ビルドコマンド・path）を変えたらキーの版セグメント（`<系統>-v<N>-`）を上げる**。key と restore-keys を同時に、`ci.yml` の 5 系統と `docs-site.yml` を揃えて上げる。上げないと既存キーに exact hit したまま依存を毎回再ビルドし、exact hit では保存がスキップされるため新しい内容が永久に保存されない。旧版への restore-keys フォールバックは付けない。現行は `v2`（`[profile.dev.package."*"]` の追加による bump、`docs/ci/hosted-runner-migration.md` §3.3）
- runner image の更新で rustc が変わるとキー（toolchain 世代）が変わり、旧世代のキャッシュは 7 日後に消えるまで上限を占有する。10-07〜10-08 は旧世代 9 件・約 6.5GB が残り、現行世代の main キャッシュが追い出されて miss が出た
- **サイズ**: 1 世代の合計（現行は lockfile hash 1 つあたり 6 系統で約 0.5GB）が 10GB に余裕をもって収まるようにする。キャッシュ系統を増やすときは 1 件のサイズ × 系統数を見積もる。runner image 更新で 1 件のサイズが急増した例がある（`docs/ci/hosted-runner-migration.md` §5.9「未解決」）
- **追い出されても hit する設計**: 毎回読まれる main の最新キャッシュは LRU で最後まで残る。キー切替で古い世代が追い出されても、新しい世代が保存済みならミスにならない。この状態を保てていれば上限を上げる必要はない
- 計測: `gh api repos/Fandhe-AI/fandhe-frontend/actions/cache/usage`、`gh cache list -R Fandhe-AI/fandhe-frontend -L 100`（key・サイズ・ref）、`gh api --paginate "repos/Fandhe-AI/fandhe-frontend/actions/caches?per_page=100"`、ジョブログの `Cache restored from key:`（primary key と一致なら exact、そうでなければ partial）/ `Cache not found` / `Cache saved with key:`
- 実測（変更前、直近 27 run）: 使用量 9.55GB / 36 件。10-09 以降のヒットは exact 81%・partial 16%・miss 3%。系統ごとのジョブ時間とトレードオフは `docs/ci/hosted-runner-migration.md` §5.9
- 現状（2026-10-11、#3788 マージ後）: 10.1GB / 43 件。大半は旧 toolchain 世代 `48a229ceaefd`（10-07〜10-08 作成、1 件最大約 2GB）と、保存を main に限る前の PR merge ref の保存で、7 日間アクセスが無ければ削除される。現行世代（`b940084d7eb6`）の main キャッシュは lockfile hash 1 つあたり 6 系統で約 0.5GB
- 不要になったキャッシュの削除は `gh cache delete <id> -R Fandhe-AI/fandhe-frontend`。全 PR・main で共有する状態のため、一覧で対象（key・ref・最終アクセス）を確認してから行う
- **PR チェックリスト**: ワークフローのキャッシュを追加・変更する PR では、効果の計測・保存は main push のみ・キー設計（ルートの `Cargo.lock`・toolchain 世代・版セグメント・一意値なし・`restore-keys`）・1 世代のサイズ見積もりを確認したことを PR 本文に書く

### 計測方法

```bash
gh run list --workflow ci.yml --limit 30 --json databaseId,conclusion,createdAt,updatedAt,event
gh run view <run-id> --json jobs   # ジョブ・ステップ別の startedAt / completedAt
```

### 棚卸し結果（2026-10-11、直近 30 件・success/failure のみ、壁時計）

| ワークフロー | 発火 | 中央値 | 最大 |
| --- | --- | --- | --- |
| `ci.yml`（26 ジョブ + `ci-complete`） | PR | 691 秒 | 2720 秒 |
| `ci.yml` | main push | 697 秒 | 814 秒 |
| `deps-check.yml` | PR / push | 35 秒 / 29 秒 | 95 秒 |
| `image-size.yml` | PR / push | 15 秒 / 100 秒 | 151 秒 |
| `musl-smoke.yml` | PR / push | 18 秒 / 80 秒 | 88 秒 |
| `docs-site.yml` | main push | 110 秒 | 296 秒 |
| `ai-review.yml` | PR | 66 秒 | 149 秒 |
| `update-external.yml` | schedule | 115 秒 | 158 秒 |

`ci.yml` のクリティカルパスは `fw gate --project . self-apply: test`（約 670 秒）と `test-docs-site`（約 560 秒、うち `cargo test -p fandhe-frontend-docs-site` が約 490 秒）。両者は docs-site のテストを重複して実行している。解消にはジョブの統合・削除が必要で、必須チェック名の変更（ruleset 更新）を伴うため、行う場合は`ci-required-checks.md`「ruleset 更新の運用手順」に従う。 2026-11-30 から `gate-self-apply-test` の本体 step は PR では実行しないため（`ci-gate.md`「`gate-self-apply-test` の本体 step を PR で省く条件」）、この重複は main push にだけ残り、PR のクリティカルパスは `test-docs-site` になる。
