---
paths:
  - ".github/**"
  - "tools/ci/**"
  - "templates/**/.github/workflows/**"
  - "crates/xtask/tests/workflow_runner_policy.rs"
  - "crates/cli/tests/negative_cases.rs"
  - "crates/cli/tests/raw_html_lint_e2e.rs"
  - "docs/ci/ci-runner-requirements.md"
  - "docs/ci/hosted-runner-migration.md"
---

# CI 規約

## Runner 方針

- GitHub Actions の CI ジョブは `runs-on: ubuntu-latest` 等の GitHub ホステッドランナー（標準スペック）を既定とする（ユーザー指示 2026-08-07。public リポジトリのため標準ホステッドランナーは無料・分数消費なし）。本方針は組織 runner 方針（[Fandhe-AI/actions `docs/runner-policy.md`](https://github.com/Fandhe-AI/actions/blob/main/docs/runner-policy.md)、ユーザー決定 2026-08-07: public リポジトリは GitHub ホステッド〔ubuntu〕・private は self-hosted。2026-12-10 から public でも軽量の job に限り組織の軽量ランナーの public 用 `gha-light-public` 可。後述の別枠）の本リポジトリ（public）への適用である。組織方針の詳細は同文書を正とし、本節では書き写さず参照する（ドリフト防止）
- **`runs-on` は `ubuntu-latest` のみを使う（ユーザー指示 2026-08-10。軽量ジョブの単独の `gha-light-public` は次々項の別枠）**: `windows-latest` / `macos-latest` 等の他 OS ランナー、`ubuntu-24.04` のようなイメージ固定、`ubuntu-24.04-arm` 等の arm 変種、`${{ matrix.os }}` のような非リテラル指定（matrix による複数 OS 展開を含む）はいずれも使わない。`fw new` の非 Unix（`#[cfg(not(unix))]`）分岐は、`ci.yml` の `windows-target-check` ジョブ（`ubuntu-latest` 上で `cargo check -p fandhe-frontend-cli --all-targets --target x86_64-pc-windows-msvc`）がコンパイルレベルで検証する。`cargo check` はリンクしないため MSVC Build Tools のないホステッド Linux でも成立する。host target の `cargo test`/`clippy` では `cfg(unix)` が有効なためこの分岐はコンパイルされず、代わりにはならない。本ジョブが担保するのはコンパイル可能性までで、Windows 実機での実行時挙動（生成物のバイト決定性・パーミッション no-op の無害性等）は担保しない既知のトレードオフである（過去の実測は `docs/reports/fw-new-windows-verification-report.md`）。機械強制の対象は `.github/workflows/` のみで、`templates/**/.github/workflows/`（`fw new` が生成するユーザープロジェクト向け）はスコープ外とする
- 新規ジョブ追加時もホステッドランナーを使用し（軽量ジョブは `gha-light-public` 可。次々項）、`runs-on: self-hosted` を使わない。larger runner（有料の大型ホステッドランナー）も使わない
- **review ジョブの例外（ai-review の review ジョブのみ、ユーザー承認済み。codex は 2026-08-07、antigravity は 2026-12-05）**: `ai-review`（`.github/workflows/ai-review.yml`、イシュー #1275/PR #1278 で導入済み。旧 `codex-review` から移行し、現在は `Fandhe-AI/actions` の `ai-review-multi.yml` を呼ぶ）が呼び出す reusable workflow の review ジョブ（provider: codex・antigravity・local LLM）のみ、self-hosted な sudo なし専用 runner（ラベルは provider 名。local LLM は `llm`）の使用を認める。適用条件（fork PR での実行拒否・sudo 不在の fail-closed 検証等）・wrapper の書き方・例外が及ばない範囲は [Fandhe-AI/actions `ai-review/docs/runner-exception.md`](https://github.com/Fandhe-AI/actions/blob/main/ai-review/docs/runner-exception.md) に従い、本節では詳細を書き写さない。この例外は review ジョブに閉じ、`preflight`・`post_feedback`・`ai-review-gate` と軽量ジョブには及ばない（これらは次項の別枠）。この例外を根拠に他ジョブ・他ワークフローを self-hosted 化しない。上記と次項以外で self-hosted が必要になった場合は `docs/runner-policy.md` の更新から始める
- **別枠の限定的な許可（AI レビューの gate / preflight / post_feedback は 2026-12-09、軽量の job は 2026-12-10 に、light-public〔`gha-light-public`〕可。ユーザー承認済み）**: 上記の review ジョブの例外（provider 専用 runner）とは別枠で、資格情報を持たず PR のコードを checkout・実行しない `preflight`・`post_feedback` と集約の判定 `ai-review-gate` に限り、wrapper（`.github/workflows/ai-review.yml`）で組織のセルフホスト軽量ランナーの public 用（ラベル `gha-light-public`）を明示してよい（既定は `ubuntu-latest`。移行は wrapper を直す別 PR）。条件・仕組み（ランナーグループの public repo 限定・呼び出し先ワークフローの制限・PR の作成権限）は [Fandhe-AI/actions `docs/runner-policy.md`](https://github.com/Fandhe-AI/actions/blob/main/docs/runner-policy.md) §3 と上記 `runner-exception.md` に従い、本節では書き写さない。wrapper に書く値は `post-feedback-runner: gha-light-public`（`preflight` と `post_feedback`）と `gate-runner: gha-light-public`（`ai-review-gate`）の 2 つだけで、`runner`・`runner-label` など wrapper のほかの runner 宣言は従来どおりホステッド（`ubuntu-latest`）だけ。これとは別に、軽量の job（条件は Fandhe-AI/actions の `docs/runner-policy.md` §3 に従い、本節では書き写さない。要点はビルド・テスト・Docker・sudo・apt と `GITHUB_TOKEN` 以外の secrets と影響の大きい書き込みを使わないこと）は、`ci.yml` などの `runs-on: gha-light-public` と**単独のラベル**で書いてよい（承認済み 2026-12-10。`[self-hosted, gha-light-public]` のような配列は割り当たらず、`self-hosted` などほかのセルフホストのラベルは禁止のまま。軽量にできない job は `ubuntu-latest` のまま）。この許可は review ジョブの例外（provider 専用 runner）を広げず、review ジョブには及ばない
- 旧方針（`runs-on: self-hosted` 既定、ユーザー指示 2026-07-18）は本指示で廃止。既存ワークフロー YAML の `runs-on: self-hosted` はホステッドランナーへ順次移行済み（`ci.yml` の `forbid-unsafe`/`clippy-wasm32`〔イシュー #1228〕・`release.yml`（イシュー #1233 で移行。現在は `Fandhe-AI/actions` の `crates-release.yml` を呼ぶ形、Fandhe-AI/actions#411）は移行完了、`runner-maintenance.yml` はプール保守自体が不要になったため廃止〔イシュー #1237〕。全ワークフロー移行完了済み、詳細は `docs/ci/hosted-runner-migration.md` §6）
- self-hosted 前提だった箇所（ツールの事前導入・共有 `CARGO_TARGET_DIR`・runner イメージ常設要件）は移行時に「クリーンな使い捨て VM（ジョブごとに初期化、共有キャッシュなし）」前提へ読み替える。ホステッドランナーではツールは毎ジョブ導入が必要になるため、各ワークフローの存在チェック付きインストール（安全網）は移行後むしろ主経路となる。削除・弱体化しない
- キャッシュ戦略（`actions/cache` 採否・キャッシュキー設計）・ツール導入方針・移行順序の正は `docs/ci/hosted-runner-migration.md`（イシュー #1225）とし、詳細は同文書へ譲り本節では二重管理しない
- 本方針（`runs-on` は `ubuntu-latest` リテラルか、軽量ジョブ用の単独の `gha-light-public`）は `crates/xtask/tests/workflow_runner_policy.rs`（`workflows_run_only_on_ubuntu_latest`）が `.github/workflows/*.yml` に対して fail-closed に機械強制する。判定は許容形の列挙ではなく反転判定とする: コメント除去後に `runs-on` の文字列が現れる行は、許容形 `runs-on: ubuntu-latest` と `runs-on: gha-light-public`（キーのクォート・キーと `:` の間の空白・値のクォートのみ表記揺れとして許容）に一致しない限り違反とし、認識器が知らない表記（block sequence・`labels:` mapping・flow mapping・アンカー/エイリアス・tag 指定等）は自動的に違反側へ倒れる。検知側の一致判定は、YAML double-quoted scalar のエスケープ（`\x2d` 等）をデコードし、行末 `\` による行継続を回数上限なしで連結した正規化済みプローブに対して行う（固定回数で打ち切ると、上限を超える行継続でキーを分割する迂回に対して fail-open になる）。許容判定は生の行に対して行うため、エスケープや行継続で綴ったキーは値が `ubuntu-latest` でも違反になる（runner 指定は平文で書けば足りるので、この非対称性は意図的）。`run:` スクリプト中に `runs-on` と書いた行も違反になるが、歴史的経緯の言及はコメントへ書けば足りる。外部 YAML パーサは xtask 外部依存ゼロ方針（REQ-3）のため使わず、正規化で表現できない迂回が見つかった場合はパーサ導入の是非（依存追加＝ユーザー承認事項）から検討する。reusable workflow の呼び出しジョブ（job-level `uses:`）は `runs-on` を持たず本テストの射程外で、下記 ai-review 例外はその射程外で成立している
- 本方針（`runs-on: self-hosted` の禁止）は `crates/xtask/tests/workflow_runner_policy.rs` が `.github/workflows/*.yml` のコメント除去後全文に対して fail-closed に機械強制する（イシュー #1239）。歴史記録としての言及はコメントでのみ許容される。ai-review 例外と本テストは両立する: wrapper（`.github/workflows/ai-review.yml`）は `runner` を reusable workflow 側の既定値経由で参照するのみで、YAML の非コメント行に `self-hosted` の文字列が現れないため、除外リスト追加・テスト弱体化なしに例外が成立している。将来 wrapper へ `self-hosted` リテラルを書く変更（例: `post-feedback-runner: self-hosted`）はこのテストが FAIL させるが、それは方針違反の検知として正しい挙動であり、テスト側へ除外を追加して回避しない。上記の light-public の許可は、`self-hosted` を含まないため上の `self-hosted` 契約には掛からず、緩和・除外なしに成立する（`runs-on` 契約は単独の `gha-light-public` だけを許容形に足してある）。許可の範囲は専用の契約 `light_public_label_only_in_allowed_places` が機械強制する: `gha-light` で始まるラベルの非コメント出現は、(1) `.github/workflows/ai-review.yml` の `post-feedback-runner` / `gate-runner` の値 `gha-light-public`（1 行の `キー: 値`。表記揺れは値のクォートとコロン前の空白のみ）、(2) 任意のワークフローの単独の `runs-on: gha-light-public`（1 行の `キー: 値`。表記揺れはキーのクォート・コロン前の空白・値のクォートのみ）以外ではすべて違反で、`runner`・`runner-label` など他のキー、`ai-review.yml` 以外の `post-feedback-runner` / `gate-runner`、配列・式・private 用の `gha-light`・大文字小文字違い、キーと値が別行の形、エスケープ・行継続で綴った形は FAIL する。ジョブが軽量の条件（`docs/runner-policy.md` §3）を満たすかはテストでは検証せず、`runs-on: gha-light-public` を足す・変える変更のレビューで確かめる（ジョブの中身の機械判定は YAML パーサ不採用の方針と両立しない）

## Runner 環境と一時領域の前提

- 旧 self-hosted 環境では共有 `CARGO_TARGET_DIR=/cargo-target` が使われ、テストフィクスチャのクレート名衝突・キャッシュ誤命中への対策が必要だった。ホステッドランナーはジョブごとにクリーンな VM だが、ローカル開発・`actions/cache` 等でのキャッシュ再利用でも同種の問題は起こり得るため、以下の防御策は削除・弱体化しない
- フィクスチャ専用 `CARGO_TARGET_DIR` を明示指定する（例: `crates/cli/tests/negative_cases.rs` / `crates/cli/tests/raw_html_lint_e2e.rs`、PR #264）
- **ワークフロー YAML 側で明示指定するフィクスチャ専用 `CARGO_TARGET_DIR`・生成物パスは `/tmp` 固定パスではなく `RUNNER_TEMP`（`${{ runner.temp }}`）配下に置く**（イシュー #659）。`RUNNER_TEMP` はジョブ開始・終了時に runner が自動清掃するため、`/tmp` 固定パスのようにジョブ間残置が恒久蓄積しない（`template-app-wasm-smoke` ジョブの是正が先例、`docs/ci/ci-runner-requirements.md` §8 参照）。テストコード側の `env!("CARGO_TARGET_TMPDIR")` 固定方針（イシュー #637）と対をなす。ホステッドランナーでも `RUNNER_TEMP` は提供されるため本原則は不変

## ツール前提の明示

- runner に常設が保証されないツール（wasm-bindgen-cli / wasm-pack / cargo-deny / clippy component / Chrome 等）に依存するステップは以下のいずれかを実行する
  - 存在チェック付きインストール（`command -v` / `where` 等で確認してから `cargo install` 等を実行）
  - ワークフロー YAML に明示的な前提コメント（例: `# 要: wasm-pack がインストール済み`）

上の原則に続く個別の項目は、主題ごとに次のファイルの「ツール前提の明示」へ分けた。

- docs サイト（`docs-site.yml`・`test-docs-site`）の項目は `.claude/rules/ci-docs-site.md` を読む: 「`docs-site.yml` の paths フィルタ契約（イシュー #899/#913）」・「block 追加時に `CLAUDE.md`・`ci.md`・`ci-docs-site.md` を編集しない（イシュー #2736）」・「`docs-site.yml` の verify ステップ契約」・「`forbid-unsafe`/`test` ジョブの workspace テスト重複排除と docs-site 分離（イシュー #2299）」・「`test-docs-site` の外部利用経路ステップ（イシュー #3725）」・「Fandhe-AI/actions 新規 15 コミット分の機能の採用可否評価（イシュー #1288）」
- `fw gate` の自己適用と検査ツールの項目は `.claude/rules/ci-gate.md` を読む: 「`fw gate`（`crates/cli/src/gate.rs`）系のツール（clippy component / cargo-deny / wasm32-unknown-unknown rustup target）」・「`fw gate --project .` の自己適用常時実行（イシュー #400・#1116・#2306）」・「`gate-self-apply-test` の本体 step を PR で省く条件（2026-11-30。Fandhe-AI/actions#227 の「同じ検査項目を網羅する置き換え」、AGENTS.md「PR で検査を省く例外」(3)）」・「cargo-deny 導入パターンの統一（イシュー #314）」・「横断 a11y 自動検証（axe-core 相当）導入評価（イシュー #1076）」
- `examples/`・`templates/` の crates.io 依存と e2e の項目は `.claude/rules/ci-examples-templates.md` を読む: 「`templates/app`（`fw new --template app`）の crates.io バージョン依存化（イシュー #412/#493）」・「`examples/ssr-routing`（`fw new --example ssr-routing`）の crates.io バージョン依存前提（イシュー #499/#500）」・「`examples/dist-server-docker`（`fw new --example dist-server-docker`）の crates.io バージョン依存前提（イシュー #502）」・「examples e2e の実行時間計測と `CARGO_TARGET_DIR` 共有（イシュー #505）」・「`examples/vercel-ssg`（`fw new --example vercel-ssg`）の crates.io バージョン依存前提（イシュー #3290）」・「`examples/vercel-ssg` の Build Output API 構造スモーク（イシュー #3292、Basic 認証ミドルウェア出力は #3344）」・「`examples/vercel-ssr`（`fw new --example vercel-ssr`）の crates.io バージョン依存前提（イシュー #3289）」・「`examples/headless-pre-styled-ui`（`fw new --example headless-pre-styled-ui`）の crates.io バージョン依存前提（イシュー #609）」・「`examples/wireframe-ui`（`fw new --example wireframe-ui`）の crates.io バージョン依存前提（イシュー #2667）」・「一時領域の配置固定・自動クリーンアップ（イシュー #637）」・「example オーバーレイのブラウザ実インタラクションテスト常設 CI 化評価（イシュー #1210）」
- crates.io 公開・version バンプ・依存バージョン検査の項目は `.claude/rules/ci-release.md` を読む: 「crates.io 公開用 release ワークフロー（イシュー #514/#513）」・「`version-bump-guard` ジョブ（イシュー #638）」・「`dep-version-check` ジョブ（イシュー #657）」・「version バンプ PR と crates.io 公開の順序ギャップ（イシュー #884、実装 #885）」
- WASM ビルド・bundle-size・共有 `CARGO_TARGET_DIR`・Docker の項目は `.claude/rules/ci-wasm-dist.md` を読む: 「REQ-11 の計測経路（dist-server / `bundle-size` ジョブ）への wasm-opt（binaryen）非導入は意図的（イシュー #1972）」・「`bundle-size` ジョブの計測 feature 集合は配布物と単一定義を共有する（イシュー #2329）」・「共有 `CARGO_TARGET_DIR` と `cargo package`/`cargo publish` 検証ビルドの分離（イシュー #1192）」・「ルート `Cargo.toml` に `[profile.test.*]` 節を置かない（イシュー #2308）」・「aarch64 実機での Docker WASM 再ビルド検証の CI 常設化は見送り（イシュー #1216）」・「`clippy-wasm32` ジョブ（イシュー #1160、#2417 で 4 クレートへ拡張）」・「`wasm-full` の feature matrix ジョブ 4 件（イシュー #2328）」
- paths フィルタ付きチェックの required 化の項目は `.claude/rules/ci-required-checks.md` を読む: 「paths フィルタ付きチェックの required 化（`musl-smoke.yml` / `image-size.yml`、implement-issue-tree autoMerge G0 対応）」

## `ci-complete` 集約ジョブと ruleset 必須チェック

必須チェック（ruleset）・`ci-complete`・ruleset 更新の運用手順は `.claude/rules/ci-required-checks.md` を読む。

## ワークフロー YAML の規約

- ステップ名（`name:` フィールド）に「: 」を含める場合はクォートで囲む（例: `name: "test: verify escaping"` ）
- 理由: 過去に構文エラーで CI 全滅の実績（PR #264 で修正）
- YAML の仕様上、構造化された値（コロン含む）はクォート必須


## ワークフロー編集ガイド（2026-10-11 棚卸し）

ジョブ・ワークフローを追加・変更するときは `.claude/rules/ci-workflow-guide.md` を読む（「発火条件の方針」「新規ジョブ・ワークフロー追加のチェックリスト」「キャッシュ（2026-10-11 棚卸し）」「計測方法」「棚卸し結果（2026-10-11、直近 30 件・success/failure のみ、壁時計）」）。
