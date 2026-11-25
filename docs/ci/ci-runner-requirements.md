# self-hosted runner イメージの常設要件（イシュー #295、旧 self-hosted 方針時代の記録）

## 位置づけ

本ドキュメントは、旧 CI 方針（`runs-on: self-hosted` 既定、2026-07-18〜
2026-08-07）の時代に、CI が使う self-hosted runner プールの「イメージ側に
常設してほしい項目」をインフラ管理者へ依頼するための仕様書として書かれた
（イシュー #295: ci: self-hosted runner イメージの常設整備（libnss3/libnspr4 等）
と残骸クリーンアップ）。

CI runner 方針は 2026-08-07 に GitHub ホステッドランナー（`ubuntu-latest` 等）
既定へ反転した（トラッキング #1220、`.claude/rules/ci.md`「Runner 方針」節、
コミット 9a3ce65 / PR #1240）。移行の設計判断・ホステッド前提のツール導入方針の
正は `docs/ci/hosted-runner-migration.md`（イシュー #1225）であり、本ドキュメントの
役割はイシュー #1238 以降「旧 self-hosted 方針時代の要件・実測の記録」へ変わった。
ファイル名・見出し番号（他ファイルから `§5`/`§6`/`§8` 等で参照されている）は
リンク切れを避けるため変更しない。

移行は全ワークフロー完了済み（`ci.yml` の `forbid-unsafe`/`clippy-wasm32`〔イシュー #1228〕・
`release.yml` の `verify`/`publish`〔イシュー #1233〕を含む）。`runner-maintenance.yml` も
プール保守自体が不要になったためイシュー #1237 で廃止済み。以下は本ドキュメント各節の
現況（歴史的記録 = 過去の実測・経緯として保持／不変 = ホステッド移行後も引き続き有効）。

| 節 | 内容 | 現況 |
|----|------|------|
| §1（常設を依頼する項目） | libnss3/libnspr4 等・`curl`・`wasm32-unknown-unknown` 等の依頼仕様 | 歴史的記録。`forbid-unsafe`/`clippy-wasm32`（ci.yml）・`release.yml` の `verify`/`publish` は移行完了済み（イシュー #1228・#1233）であり、self-hosted プール前提の本節はどのジョブについても現在は有効ではない。ホステッド移行後の毎ジョブ導入方針（pin 元は不変）は `docs/ci/hosted-runner-migration.md` §4 を参照（二重管理回避のためツール一覧の再掲はしない） |
| §2（プール前提） | root 実行・apt-get 前提 | 歴史的記録（§1 と同様、残る self-hosted ジョブが存在しないため） |
| §3（確認手順） | `runner-maintenance.yml` dispatch 手順 | 歴史的記録（`runner-maintenance.yml` はイシュー #1237 で廃止済み） |
| §4（安全網の維持方針） | 存在チェック付きインストールを削除しない | 不変。ホステッドでは「毎ジョブ導入が主経路」になる形でむしろ重要度が上がる（`docs/ci/hosted-runner-migration.md` §4.2） |
| §5（Windows self-hosted runner の常設要件） | Windows runner 調達依頼・`windows-latest` 非採用判断 | **歴史的記録（判断は覆った）**。§5.3 の「`windows-latest` は ci.md 規約に反するため非採用」は runner 方針反転により根拠が失効し、実際に `fw-new-windows-verify.yml` は `windows-latest` へ移行済み（イシュー #1236、実績は `docs/ci/hosted-runner-migration.md` §4.3・`docs/reports/fw-new-windows-verification-report.md` §4.3 参照）。以下の §5.1〜§5.4 は self-hosted Windows runner を実際に一度も調達できなかった時代の記録として残す。**さらに 2026-08-10 のユーザー指示（`runs-on` は `ubuntu-latest` 単一）により `fw-new-windows-verify.yml` 自体が削除された**ため、本節の §5.1〜§5.4 に加え §5 全体（Windows runner 前提の要件・dispatch 手順）が歴史的記録となった |
| §6（Chrome `/dev/shm` 制約対策） | `--disable-dev-shm-usage` の実測記録 | 歴史的記録として保持。対策自体（`webdriver.json`）はホステッドでも維持する |
| §7（スコープ外・フォローアップ） | #295 の焼き込み完了待ち運用 | 歴史的記録。移行完了により #295 の「焼き込み完了までクローズしない」方針自体の意義が薄れているが、クローズ判断はユーザー承認事項のため本ドキュメントでは判断しない |
| §8（`template-app-wasm-smoke` の `/tmp` 固定 target の扱い） | `RUNNER_TEMP` 配置原則・旧パス回収運用 | §8.1/§8.2 の `RUNNER_TEMP` 配置原則は不変（ホステッドでも `.claude/rules/ci.md` 準拠）。§8.3 の runner-maintenance.yml dispatch 手順は歴史的記録（`runner-maintenance.yml` 廃止済み、イシュー #1237） |

- 本ドキュメントによる常設要件の明文化（インフラ依頼仕様、旧方針時代のもの）
- `.github/workflows/runner-maintenance.yml`（`workflow_dispatch` 起点）による
  プール状態の検査・残骸クリーンアップは廃止済み（イシュー #1237）

イメージへのライブラリ焼き込み自体はインフラ側作業であり、本リポジトリの
コミットでは完了しない。#295 のクローズ判断（焼き込み完了を待つか、runner
方針反転を理由にクローズするか）はユーザー承認事項のため、本ドキュメントの
更新では判断しない。

## 1. 常設を依頼する項目

PR #291 で全 CI ジョブを `runs-on: self-hosted` へ移行した際、以下のツール・
ライブラリは runner イメージに常設されている保証が無いため、各ワークフロー内で
`command -v` 等の存在チェック付きで毎回インストールしている。イメージへの
焼き込みが完了すれば、これらのジョブの実行時間を削減できる。

| 項目 | 必要とするジョブ | `ci.yml` 該当ステップ |
|------|------------------|------------------------|
| `libnss3` / `libnspr4`（`libnssutil3`・`libsmime3` を含む）、`libatk1.0-0` / `libatk-bridge2.0-0` / `libatspi2.0-0` / `libcups2` / `libdbus-1-3` / `libx11-6` / `libxext6` / `libxcomposite1` / `libxdamage1` / `libxfixes3` / `libxrandr2` / `libxkbcommon0` / `libcairo2` / `libpango-1.0-0` / `libgbm1` / `libasound2`（PR #305・イシュー #292 の実 CI 実行で libnss3/libnspr4 のみでは不足と判明し追加。なお新しめの Ubuntu では `libasound2` が実体を持たない仮想パッケージ（実パッケージは `libasound2t64`）になっており `has no installation candidate` で導入に失敗するため、ワークフロー側では `apt-cache show`/`dpkg -s` で実体パッケージ名を解決してから指定している） | `browser-test` / `perf-harness` / `xss-wasm-test` | "Verify headless Chrome launches ..." （Chrome for Testing = Chromium 系実行に必要な共有ライブラリ一式） |
| `unzip` | `browser-test` / `perf-harness` / `xss-wasm-test` | "Ensure unzip is available (self-hosted minimal image)"（Chrome for Testing の zip 展開に使用） |
| `apt-get`（root 実行前提） | 上記全て | 上記いずれのステップも `apt-get` が使えない場合は fail-closed でエラーになる |

参考として、以下はワークフロー側が存在チェックしているが、常設の緊急度は
上記より低い項目（`.claude/rules/ci.md` の「ツール前提の明示」運用に従い
既に安全網が機能しているもの）。

| 項目 | 用途 |
|------|------|
| `cargo` / `rustup`（`dtolnay/rust-toolchain`） | Rust ビルド・テスト全般 |
| `cargo-deny`（バージョン固定 + SHA256 検証済みプリビルトバイナリ） | `fw gate` の `policy` チェック（TASK-13.3c） |
| `wasm-bindgen-cli` / `wasm-pack`（同上） | WASM ビルド・ブラウザテスト |
| `wasm32-unknown-unknown`（rustup target、stable toolchain へ `rustup target add` で導入） | `ci.yml` の `clippy-wasm32` ジョブ（イシュー #1160、計 9 ステップの「Add wasm32 target」）と、`fw gate` の `lint_wasm32` チェック（イシュー #1174）の前提（イシュー #1184。出典: PR #1168/#1179 の out-of-scope 節）。`ci.yml` 側は冪等な `rustup target add` を毎回実行し、`fw gate` 実行前は `tools/ci/ensure-gate-tools.sh` の `ensure_wasm32_target` が `rustup target list --installed` の行完全一致で判定してから導入する（`crates/cli/src/gate.rs` の `wasm32_target_environment_preflight` と同一判定条件）。導入は rustup 公式経路のみ（任意バイナリのダウンロードなし）。イメージ焼き込み時は runner の rustup 管理 toolchain（stable）に対して target を追加すること。常設有無は `runner-maintenance.yml` の再 dispatch で確認する（イシュー #1189。libnss3/libnspr4 系と同じ確認フローに載る） |
| `curl` | `version-bump-guard` / `dep-version-check` の間接呼び出し・`release.yml` の既公開バージョン検証、および `template-app-wasm-smoke` の `xtask patch-template-smoke` ステップ（イシュー #885。crates.io sparse index 照会、`check_version_bump::query_index` 経由）。未検出時はすべて `environment error: ` プレフィックス付きで fail-closed に明示停止するため（`ci.md` 参照）、自動インストールは行わない安全網のみ |
| `jq` | `release.yml` の既公開バージョン検証（HTTP 200 の sparse index の本文を、空白だけの行を除く全行について jq で解析して書き戻し、jq が読み取った行と文字列として一致する正規形の行だけから版の一覧を作って照合する。そうでない行が 1 行でもあれば停止する、イシュー #3959）。契約テスト（`crates/xtask/tests/workflow_release_version_single_line_contract.rs`）も jq を起動して挙動を確認するため、`cargo test -p xtask` / `cargo test --workspace` を実行する環境（ローカル開発を含む）でも jq が必須で、無いとスキップせず失敗する。ホステッドランナー（`ubuntu-latest`）には既定で導入済み。未検出時は `environment error: ` プレフィックス付きで fail-closed に明示停止するため、自動インストールは行わない安全網のみ |

## 2. プール前提

現行ワークフローは、全 runner インスタンスが以下を満たす前提で書かれている。

- root 実行であること（`apt-get install` に `sudo` を使わない）
- `apt-get` が利用可能であること（Debian/Ubuntu 系ベースイメージ）

この前提が崩れているインスタンスがプール内に混在する場合、該当インスタンスで
実行されたジョブは fail-closed（エラー終了）する。プール内に前提を満たさない
インスタンスが存在しないかは、下記「3. 確認手順」の保守ワークフローで確認する。

## 3. 確認手順

`.github/workflows/runner-maintenance.yml` を `workflow_dispatch` で実行し、
Step Summary で `RUNNER_NAME` ごとの検査結果（root 可否・apt-get 可否・
libnss3/libnspr4 の常設有無・wasm32-unknown-unknown target（rustup）の常設有無
〔イシュー #1189〕）を確認する。

```bash
gh workflow run runner-maintenance.yml -f parallelism=4 -f cleanup=false
```

- `parallelism`: matrix 展開数（1/2/4/8 から選択）。値を変えて複数回
  dispatch することで、プール内の異なるインスタンスに当たる可能性を上げる
- `cleanup`: `false` にすると削除対象の列挙のみ行う dry-run になる

### matrix 方式の限界

GitHub Actions には「self-hosted プール内の全インスタンスに対して 1 回ずつ
ジョブを実行する」機構が無い。本ワークフローの matrix 並列実行はスケジューラに
インスタンス割り当てを委ねる統計的なカバー方式であり、**全インスタンスの
網羅を保証しない**。プール全体の状態を把握したい場合は `parallelism` を
上げて複数回再 dispatch し、Step Summary に出力される `RUNNER_NAME` の
重複・欠落を確認しながら run を重ねる運用とする。

イメージへの libnss3/libnspr4 焼き込みが完了した後も、同じワークフローを
再 dispatch して `preinstalled` 表示に変わったことを全数に近い形で確認する
（#295 のクローズ判断材料とする）。

## 4. 安全網の維持方針

イメージ側への焼き込みが完了した後も、`ci.yml` 等の各ワークフローが持つ
存在チェック付きインストールステップ（`command -v` によるガード）は
**削除・弱体化しない**（`.claude/rules/ci.md` 準拠）。理由:

- プール入れ替え・イメージロールバック等でイメージ側の常設が失われた場合の
  安全網として機能する
- 存在チェック付きのため、常設済み環境では実質的にスキップされ実行コストは
  小さい

`ci.yml` 各ジョブの「Add wasm32 target」ステップ（冪等な `rustup target add`）
および `tools/ci/ensure-gate-tools.sh` の `ensure_wasm32_target` も同方針の
対象であり、イメージ側へ wasm32-unknown-unknown target が焼き込まれた後も
**削除・弱体化しない**（イシュー #1184）。プール入れ替え・イメージ
ロールバック・toolchain 更新で target が失われた場合の安全網であり、
常設済み環境では `rustup target list --installed` 判定・冪等実行により
実質スキップされコストは小さい。

## 5. Windows self-hosted runner の常設要件（イシュー #413）

`fw new`（`crates/cli/src/new.rs`）の非 Unix パーミッション挙動（`set_permissions` の
`#[cfg(not(unix))]` no-op、`docs/design/fw-new-design.md` §6.1）はこれまで
self-hosted **Linux** runner でしか検証されておらず、「設計上の想定」に留まって
いた（PR #389 out-of-scope 節・fw-new-design.md §9 旧 non-goal）。イシュー #413
はこれを実機検証するハーネス（`.github/workflows/fw-new-windows-verify.yml`）を
確立する。本節はその runner 調達要件を記録する。

> **本節全体の位置づけ（2026-08-10 追記）**: ユーザー指示により CI の
> `runs-on` は `ubuntu-latest` 単一へ限定され（`.claude/rules/ci.md`
> Runner 方針）、`.github/workflows/fw-new-windows-verify.yml` は削除された。
> したがって本節 §5.1〜§5.5 は runner 種別（self-hosted / ホステッド）を
> 問わず Windows 実機検証を行っていた時代の**歴史的記録**であり、現行の
> 要件ではない。`fw new` の非 Unix 分岐は、`ci.yml` の
> `windows-target-check` ジョブ（`ubuntu-latest` 上で
> `cargo check --target x86_64-pc-windows-msvc`）が**コンパイルレベルで**
> 担保する。Linux ホストの `cargo test` は `cfg(unix)` が有効なため当該
> 分岐をコンパイルすらしない（この点を誤って記していたのを PR #1301 の
> codex レビュー P1 指摘で是正した）。Windows 実機での実行時挙動は未担保
> である。過去の実測値は
> `docs/reports/fw-new-windows-verification-report.md` を参照。

### 5.1 ラベル規約

`runs-on: [self-hosted, Windows]`。既存 Linux ジョブの `runs-on: self-hosted`
（`Windows` ラベルを持たない）と衝突しないよう、Windows インスタンスには
`Windows` ラベルを付与した状態でプールへ登録する。

### 5.2 常設を依頼する項目

| 項目 | 用途 |
|------|------|
| rustup（stable toolchain 導入済み、または `dtolnay/rust-toolchain` が導入可能な状態） | `cargo build` / `cargo test` |
| MSVC Build Tools（`link.exe` を含む C++ ビルドツール） | Rust の既定ターゲット `*-pc-windows-msvc` のリンク |
| git | `actions/checkout` |
| PowerShell 7 系（`pwsh`） | 本ワークフローの既定シェル（`defaults.run.shell: pwsh`） |

`.github/workflows/fw-new-windows-verify.yml` は上記の存在チェック
（`Get-Command cargo` / `Get-Command git`）を冒頭で行い、欠落時は
`environment error: ` プレフィックス付きメッセージで fail-closed する
（`.claude/rules/ci.md` の「ツール前提の明示」運用、`docs/design/gate-design.md`
§2.3a のプリフライト検出方針と同型）。

### 5.3 調達方針の選択肢と判断（歴史的記録。判断は覆った）

- **当時の採用**: self-hosted Windows runner を新設し `Windows` ラベルを付与して
  プールへ登録する。
- **当時の非採用**: GitHub ホステッドの `windows-latest` は `.claude/rules/ci.md` の
  「self-hosted を既定とする」規約に反するため使わない
  （自社 runner 管理下での安全性・コスト最適化方針、ci.md 冒頭参照）。

**その後の経緯（2026-08-07 以降）**: CI runner 方針がホステッドランナー既定へ
反転した（トラッキング #1220）ことで上記の非採用根拠は失効し、self-hosted
Windows runner は本節に記録した経緯上、一度も実際に調達されないまま
`fw-new-windows-verify.yml` は `windows-latest` へ直接移行した（イシュー #1236）。
差分検証・実測は `docs/ci/hosted-runner-migration.md` §4.3・
`docs/reports/fw-new-windows-verification-report.md` §4.3 を参照。上記
5.1〜5.4 は「self-hosted Windows runner 調達を試みていた時代の要件記録」として
保持する。

### 5.4 確認手順

Windows runner が登録されているかどうかは以下で確認できる（要 Actions API
read 権限）。

```bash
gh api repos/Fandhe-AI/fandhe-frontend/actions/runners \
  --jq '.runners[] | {name, os, labels: [.labels[].name]}'
```

登録が確認できたら、以下で検証ワークフローを手動起動する。

```bash
gh workflow run fw-new-windows-verify.yml
gh run watch
```

実行結果（Step Summary）は `docs/reports/fw-new-windows-verification-report.md`
へ転記する。

### 5.5 クローズ方針（歴史的記録。#413 は §5.3 の経緯変化を経て別経路で解決済み）

runner イメージ・インスタンスの調達自体はインフラ側作業であり、本リポジトリの
コミットでは完了しない。#295 と同じ運用として、当時は Windows runner の調達
（登録）が完了し `fw-new-windows-verify.yml` の実行結果が
`docs/reports/fw-new-windows-verification-report.md` に実測値として記録される
までイシュー #413 をクローズしない方針としていた。実際には self-hosted Windows
runner の調達自体を経ずに `windows-latest`（イシュー #1236）へ移行し、
実測値は `docs/reports/fw-new-windows-verification-report.md` §4.3 へ記録済みで
ある。#413 のクローズ判断はユーザー承認事項のため、本ドキュメントでは判断しない。

## 6. Chrome for Testing の `/dev/shm` 制約対策（イシュー #404 実 CI 実行で判明）

PR #420（イシュー #404、View Transitions 連携ブランチ）の `browser-test`
ジョブで、`wasm-pack test --headless --chrome wasm-full --test nav_browser`
実行中に `chromedriver` が `driver stderr: [SEVERE]: Unable to receive message
from renderer` の後 `signal: 9 (SIGKILL)` で強制終了し、ジョブが
`cancelled`（20 分タイムアウト）になる事象が発生した。

原因調査（コード側の不具合切り分け）:

- 既定エスケープ（`fandhe-frontend-core`/`fandhe-frontend-app` の XSS 回帰ユニットテスト）は native
  実行で全て通過しており、クライアント遷移経路（`fandhe_frontend_wasm_client::build_dom_node`）
  も `createElement`/`createTextNode` のみで `set_inner_html` を使わないことを
  確認済み。ペイロード内容起因のエスケープ回帰ではない
- `wasm-bindgen-test` のブラウザ内実行順は `Vec::pop`（LIFO）で決まり、失敗した
  テストは「特定のテスト内容」ではなく単に「そのジョブで 10 番目に実行された
  テスト」であることをランタイム実装（`wasm-bindgen-test` crate の
  `rt/mod.rs::ExecuteTests::poll`）から確認済み。テスト内容（View Transitions
  スタブ・XSS ペイロード）と症状の因果関係は否定される
- `Unable to receive message from renderer` + `SIGKILL` はコンテナ内 root 実行の
  Chromium でよく知られる `/dev/shm` 枯渇の兆候であり、`wasm-full` の
  browser-test ステップ群の中で `nav_browser`（同一ジョブ内で最後に実行される
  ステップ）に達した時点で先行ステップ（`wasm-client`/`runtime_browser`/
  `hydration_browser`/`three_mode_browser`）が起動した Chrome インスタンスの
  共有メモリ使用が蓄積し、閾値を超えた可能性が高い

対策として `crates/wasm-full/webdriver.json` に `--disable-dev-shm-usage`
（`goog:chromeOptions.args`）を追加した。`wasm-bindgen-test-runner` は
`--no-sandbox` を常に自動付与する実装のため（`wasm-bindgen-cli` crate
`src/wasm_bindgen_test_runner/headless.rs`）、本設定は両フラグが併存する形で
マージされる。本対策は `wasm-full` の browser-test ステップ全体（`nav_browser`
以外の `runtime_browser`/`hydration_browser`/`three_mode_browser`/
`xss_escape_wasm`/`perf_browser` も含む）へ適用される。

本事象はコード（`crates/wasm-full/src/nav.rs`）側の View Transitions 実装の不具合では
なく CI 実行環境（self-hosted・コンテナ・root 実行）起因と判断し、
アプリケーションコードは変更していない。本対策適用後の CI 再実行で解消しない
場合は `/dev/shm` 以外の要因（コンテナ全体のメモリ上限等）を追加調査する。

### 6.1 再発と根本原因の特定（`--disable-dev-shm-usage` 適用後も再発、PR #420）

`crates/wasm-full/webdriver.json` の `disable-dev-shm-usage` に `--` プレフィックスが
欠落していた不備を修正した（コミット `c22e9eb`）後の CI 再実行（run
29696865573・job 88219045218）でも、`nav_browser` が同一の症状
（`Unable to receive message from renderer` → `signal: 9 (SIGKILL)`）で
失敗した。§6 の「10 番目に実行されたテストが症状を示すに過ぎない」という
実行順の切り分け（`Vec::pop` LIFO）は今回も成立したが、今回はコード側に
具体的な原因を特定できた。

**根本原因**: `crates/wasm-full/tests/nav_browser.rs::non_matching_clicks_are_not_
intercepted` の Ctrl+クリック検証ケースが、`prevent_default` が呼ばれない
ことを確認した後もブラウザの既定動作（新規タブで開く等）を止めていなかった。
検証対象は実 `href="/items/1"` を持つ実 DOM `<a>` 要素であり、合成
`dispatchEvent`（`isTrusted: false`）であっても `preventDefault` されない
`<a href>` の既定動作は実行され得る。headless Chrome のテスト実行ページ
自身が新規タブ生成・フォーカス遷移に巻き込まれると
`document.visibilityState` がバックグラウンド化し、以後のテストが依存する
`requestAnimationFrame`（バックグラウンドタブでは抑制されうる）ベースの
`wait_until` ポーリングが無期限に停止しうる。`wasm-bindgen-test` の LIFO
実行順で当該テストの直後に来る、最初に `wait_until`（rAF ポーリング）を
使うテストが `navigating_to_xss_payload_item_keeps_payload_as_text_not_
element` であったことが、症状の局在と整合する。

**修正**（詳細は `crates/wasm-full/tests/nav_browser.rs` 冒頭のドキュメンテーション
コメント参照）:

1. `non_matching_clicks_are_not_intercepted` で、検証用アサーション確定後に
   `ctrl_event.prevent_default()` をテスト側から明示的に呼び、実ブラウザの
   既定動作そのものを発生させないようにした（検証意図は弱めない）
2. `next_animation_frame`（`wait_until` の内部実装）へ壁時計ベースの
   `setTimeout` フォールバック（`FRAME_FALLBACK_TIMEOUT_MS = 100`）を追加し、
   1. で根本原因を解消した後も rAF が発火しない未知の環境要因が残る場合に
   「原因不明の無限ハング」ではなく「診断可能な `assert!` 失敗」へ確実に
   変換する多層防御とした（既存の `max_frames` 上限との組み合わせでも
   `wasm-bindgen-test` の既定タイムアウト 20 秒に対し十分な余裕を残す）

本事象は `crates/wasm-full/src/nav.rs`（View Transitions 実装本体）の不具合ではなく
テストコード（`crates/wasm-full/tests/nav_browser.rs`）側の副作用管理の不備であり、
アプリケーションコードは変更していない。

## 7. スコープ外・フォローアップ

- **runner イメージへの libnss3/libnspr4 焼き込み本体**: インフラ側作業。
  #295 をトラッキングとして継続する
- **焼き込み完了後の毎ジョブ apt-get ステップの簡素化**: 安全網維持方針の
  ため本イシューでは行わない。イメージ側整備の完了確認後に別イシューで検討する
- **`$HOME/.local/share/<tool>/` 配下の旧バージョンディレクトリの容量整理**:
  旧ブランチ CI との競合リスクがあるため対象外。必要になった時点で別イシュー化を
  提案する

## 8. `template-app-wasm-smoke` の `/tmp` 固定 target の扱い（イシュー #659）

### 8.1 経緯

`.github/workflows/ci.yml` の `template-app-wasm-smoke` ジョブ（イシュー #411）
は、self-hosted runner の共有 `CARGO_TARGET_DIR=/cargo-target` との衝突回避の
ため、フィクスチャ専用 `CARGO_TARGET_DIR` と生成プロジェクトを `/tmp` 直下の
固定パスへ明示指定していた。PR #648（イシュー #637、マージ済み）はテストコード
側（`crates/cli/tests/*`）の `/tmp` リークを `env!("CARGO_TARGET_TMPDIR")` 固定
＋ stale sweep で是正したが、このワークフロー側明示指定は「ジョブ終了後に
削除されず runner インスタンスへ恒久蓄積する」問題を残したまま out-of-scope
として記録されていた。本節はイシュー #659 でのその是正内容と判断根拠を記録する。

### 8.2 選択肢と採用理由

検討した選択肢は次の 3 案。

1. **ci.yml 側の自前クリーンアップ**（`if: always()` の `rm -rf` ステップ追加）:
   ジョブ cancel・runner 強制終了時に走らない穴が残るため単独では不十分
2. **runner-maintenance.yml への掃除追加のみ**: `workflow_dispatch` 起点の
   統計的カバーに留まり、保証としては弱い
3. **`RUNNER_TEMP`（`${{ runner.temp }}`）配下へのパス移設 + runner-maintenance.yml
   への旧パス掃除追加**（**採用**）: `RUNNER_TEMP` は GitHub Actions がジョブ
   開始・終了時に自動清掃する領域のため、掃除コードなしで残置ゼロを構造的に
   保証できる。「掃除を足す」より「残らない場所に置く」方が決定的であり、
   本リポジトリの fail-closed 方針と整合する。リポジトリ内に既に先例がある
   （`docs-site.yml`・`fw-new-windows-verify.yml`〔2026-08-10 に削除済み。
   当時の先例としてのみ記録〕・`release.yml`）

3 を主対策として採用し、補助対策として runner-maintenance.yml に旧 `/tmp`
固定パス（`fandhe-frontend-template-app-wasm-smoke-target` /
`fandhe-frontend-template-app-wasm-smoke`）の掃除ステップを追加した。これは
(a) 過去実行が残した残骸、(b) 移設前の ci.yml のままの open ブランチ CI が
引き続き旧パスへ書く分、の回収経路として維持する。

トレードオフ: 移設前は `/tmp` の target が同一 runner インスタンス上で偶発的に
ビルドキャッシュとして機能する場合があったが、移設後は毎ジョブ cold build に
なる。新規インスタンスでは元々 cold build であり、`timeout-minutes: 15` は
その前提で成立しているため、悪化しても既存の cold ケースと同等と判断した。

### 8.3 旧パス回収の運用

- 対象は固定パス 2 件のみ（ワイルドカード削除はしない）
- 削除前に `du -sh` でサイズを Step Summary へ報告する
- 直前の stale tmp ステップと同じく mtime 24 時間ガードを適用する（実行中の
  他 CI ジョブが旧パスを使用中の場合の誤削除防止）
- サイズ実績・残置有無の確認は以下の dry-run dispatch で行う。

```bash
gh workflow run runner-maintenance.yml -f parallelism=8 -f cleanup=false
gh run watch
```

Step Summary に残置サイズ・削除見込みが表示される。統計的カバー方式のため
1 回の dispatch で全インスタンスに到達するとは限らない点は `docs/ci/
ci-runner-requirements.md` 冒頭（`parallelism` 入力の説明）と同様の限界を持つ。

- 旧パスを書くブランチが消滅した後もステップ自体は固定パス限定・冪等のため
  維持コストが無視できる。恒久的に残す運用とする（別途削除する場合は本節を
  更新すること）。
