# Vercel 対応方式の比較と採用方式の決定

## 1. 背景・目的

親ツリー #3282（Vercel デプロイ対応）の Phase 1（#3283）の最終タスクとして、
Vercel 対応方式の比較と採用方式の決定を行う決定記録です。先行 2 件の調査は
完了・マージ済みで、成果物は次の 2 本のレポートです。

- `docs/reports/vercel-runtime-panic-repro-3284.md`（#3284 / PR #3311）:
  `vercel_runtime 1.1.6` は依存クレート `lambda_runtime 0.14.4` の
  `Config::from_env()` が `AWS_LAMBDA_FUNCTION_NAME`・`_MEMORY_SIZE`・
  `_VERSION` の 3 環境変数を `expect` で必須にしており、これらを持たない
  Vercel の Rust Function 実行環境では起動直後に panic して全リクエストが
  HTTP 500 になることをローカル・Vercel 本番の両方で実測しています。
  fandhe-frontend 側の実装は panic 経路に一切関与しません。
- `docs/reports/vercel-runtime-version-survey-3285.md`（#3285 / PR #3312）:
  `vercel_runtime 2.x`（crates.io 最新 `2.4.1`）は `lambda_runtime`・
  `lambda_http` に一切依存しない独立実装であり、Vercel 本番で HTTP 200 を
  実測済みです。`lambda_runtime` は git 最新（`1.4.0`）でも同じ 3 変数に加え
  `AWS_LAMBDA_RUNTIME_API` が必須なため、Vercel では構造的に動作しません
  （版を固定しても解決しない性質の不一致です）。`vercel-community/rust`
  （1.x を配布していたリポジトリ）は archived で、README に正式な
  Deprecation Notice があり、upstream への新規報告は不要と判定済みです。
- 親 #3282 の記述: SSG（`generate_pages`）の出力を Build Output API 形式で
  `vercel deploy --prebuilt` 配置する形態は既に成立しています。

本文書の目的は、上記の事実をもとに Vercel 対応の 4 案を比較し、採用方式と
不採用理由を決定記録として残すことです。Phase 2（#3287 配下の
#3288〜#3292）が前提として参照できる状態にします。

### 比較対象の 4 案

| 案 | 内容 |
|---|---|
| a | 動作する Vercel ランタイムクレートの版を固定して使う（`vercel_runtime = "=2.4.1"`） |
| b | `lambda_runtime` を使わない Vercel 向けアダプタを fandhe 側で自作する |
| c | SSG の出力を Build Output API 形式で `--prebuilt` 配置し、動的処理だけを別の関数にする |
| d | Docker（`examples/dist-server-docker` の単一バイナリ）で動かす |

## 2. 前提となる実測事実

| 事実 | 出典 |
|---|---|
| `vercel_runtime 1.1.6` は `lambda_runtime 0.14.4::Config::from_env()` の `expect` により、Vercel Rust Function 実行環境（`AWS_LAMBDA_*` 系環境変数が皆無）で起動時 panic し、全リクエストが HTTP 500 になる | #3284 §6・§8（ローカル・Vercel 本番実測） |
| Vercel の Rust Function 実行環境には `AWS_LAMBDA_*` 系の環境変数が一切存在しない（実測 43 個の環境変数名に該当なし） | #3284 §7 |
| `vercel_runtime 2.4.1`（crates.io 最新）は `lambda_runtime`/`lambda_http` に依存しない独立実装であり、`cargo tree -i lambda_runtime` で当該パッケージが存在しないことを確認済み。Vercel 本番で HTTP 200 を実測 | #3285 §6（セル B） |
| `lambda_runtime` は git 最新（`1.4.0`）でも 3 変数の `expect` に加え、`lambda_runtime_api_client` が `AWS_LAMBDA_RUNTIME_API`（AWS Lambda Runtime API のポーリングエンドポイント）を必須にする。Vercel はこの API 自体を提供しないため、版を固定しても解決しない | #3285 §7 |
| `vercel-community/rust`（1.x の配布元）は archived、README に「legacy な 1.x は非推奨、新規 issue は `vercel/vercel` へ」という明示的な Deprecation Notice がある。upstream への新規報告は不要と判定済み | #3285 §8・§9 |
| SSG（`generate_pages`）の出力を Build Output API 形式で `vercel deploy --prebuilt` 配置する形態は成立している | 親 #3282 issue 本文 |
| 新規 Vercel プロジェクトは既定で Deployment Protection（Vercel Authentication / SSO）が有効で、無効化しないと 302 でリダイレクトされる | 親 #3282 issue 本文 |
| ただし #3284 の検証では、この迂回操作は不要だった（本番エイリアス URL への直接アクセスで 401/302 を挟まず 500 が返り、Function ログにも到達できた） | #3284 §5 補足 |
| Vercel Rust ランタイム（`vercel_runtime`/`@vercel/rust`）は 2026-09-27 時点で公式に **Beta** と明記されている（"🔒 Permissions Required: The Rust runtime (Beta)"、変更履歴「Rust runtime now in public beta for Vercel Functions」） | 公式ドキュメント <https://vercel.com/docs/functions/runtimes/rust>（`last_updated: 2025-12-08`、2026-09-27 取得） |
| Vercel は Container Images（OCI 互換の任意コンテナイメージを Vercel Functions として実行する仕組み）を提供しており、2026-09-27 時点で公式に **Beta** と明記されている。プロジェクトルートに `Dockerfile.vercel` を置いて `vercel deploy`（または Git リポジトリへの push）を実行すると、Vercel の build step が `Dockerfile.vercel` を自動検出してイメージをビルドし、Vercel Container Registry（VCR）へ格納したうえで Fluid Compute 上で自動スケールする（原文: "Deploy your application using the Vercel CLI or by pushing to a Git repository. During the build step, the image will be built and pushed to VCR."）。ビルド自体は Vercel の build step 内で実行されるが、Vercel が用意する Rust ツールチェーンでコンパイルするわけではなく、`Dockerfile.vercel` のマルチステージビルドが自身の base image 内で `cargo build` を完結させる（Vercel 側に Rust ツールチェーンは不要）。要件は「`$PORT`（既定 80）で HTTP サーバーを待ち受ける」「スケールイン時に 30 秒の猶予付き `SIGTERM` を受け取り自身で終了処理する」の 2 点。なお `vercel vcr build`/`vercel vcr push`（ローカルの Docker/Podman/Buildah を使って明示的に VCR へイメージを登録する別コマンド群）も存在するが、Vercel Functions のデプロイ経路として文書化されているのは `Dockerfile.vercel` + `vercel deploy` の自動検出フローであり、本サンプルはこちらに従う | 公式ドキュメント <https://vercel.com/docs/functions/container-images>・<https://vercel.com/docs/container-registry>（`last_updated: 2026-07-07`・`2026-09-04`、2026-09-28 再取得） |
| `crates/dist-server/src/main.rs` の既定 bind は `FANDHE_FRONTEND_BIND_ADDR`（既定 `127.0.0.1` 系のループバック）であり、Vercel Container Images が要求する `$PORT` 環境変数の読み取りには対応済み（イシュー #3336 で実装。優先順位: `FANDHE_FRONTEND_BIND_ADDR` > `PORT`〔`0.0.0.0:$PORT`〕> 既定 `127.0.0.1:3100`） | `crates/dist-server/src/main.rs` 実装確認（2026-09-27、#3336） |
| Vercel Container Images の Port resolution（待受ポートの決定方法）は「既定ポートは `80`。Vercel プロジェクト設定で `PORT` 環境変数を設定すれば、その値で上書きできる（override）」と明記されている（原文: "The default port is 80, and it can be overridden by setting the `PORT` environment variable in the project settings."）。すなわち Vercel 側は非 root 実行等の理由でコンテナが `PORT` を 1024 以上へ上書きしても、その上書き後の値へ接続する仕様であり、§5「ポート 80 問題」の運用（`USER 65532:65532` を維持し `PORT` を 1024 以上へ設定）が Vercel 側の待受ポート決定と整合することを公式ドキュメントの当該節で確認済み | 公式ドキュメント <https://vercel.com/docs/functions/container-images>（`last_updated: 2026-07-07`、"Port resolution" 節、本 PR（#3335）のレビュー対応コミットで再取得。再取得日は当該コミットの日付を正とする） |

## 3. 比較表

観点は受入基準の 4 つ（成立性・保守負担・REQ-1/REQ-2 との整合・beta 依存
リスク）に、補助観点として REQ-3（依存上限）・REQ-4（cargo-deny）・Vercel
側で Rust ツールチェーンが必要かを加えます。

| 観点 | a. ランタイム版固定（2.x） | b. 自作アダプタ | c. SSG + Build Output API | d. Docker（単一バイナリ） |
|---|---|---|---|---|
| **成立性** | 成立（実測: Vercel 本番 HTTP 200、#3285 §6 セル B）。ただし SSR/動的処理限定 | 未検証・未実装。Vercel Functions の内部プロトコル（`VERCEL_IPC_PATH` 等）は非公開のため設計から不確実 | 成立（実測、親 #3282 issue 本文）。静的出力限定 | 部分的に成立し得る（推定）。Vercel Container Images（Beta、2026-07-07 確認）は任意 OCI イメージを Functions として実行できるが、`$PORT` 待受・`SIGTERM` 対応の追加実装が現状の `dist-server` に必要（未実装、上表参照） |
| **保守負担** | 中。crates.io 版を `=2.4.1` で固定し API 変更（`run(handler)` → `run(service_fn(handler))`）に追随する程度 | 高。文書化されていない Vercel 内部プロトコルの再実装をフレームワーク側で抱え込む | 低。既存の `ssg::generate_pages`（外部依存ゼロ）のみで完結 | 中〜高。REQ-9 の配布形態を Vercel Container Images の要件（`$PORT`/`SIGTERM`）へ適合させる追加アダプタ作業が必要 |
| **REQ-1/REQ-2 との整合** | 整合可能。ハンドラで `fandhe_frontend_server::ssr::respond`/`respond_with`（既定エスケープ経由、外部依存ゼロ）を呼ぶ限り既定エスケープは保たれる | 設計次第。自作アダプタ自体は `fandhe-frontend-core`/`-server` の外側（example）に置く前提のため既定エスケープ自体には影響しないが、独自プロトコル実装が `unsafe` 境界を増やすリスクは残る | 整合。`generate_pages` は既定エスケープ経由の出力をそのままファイル化するのみ | 整合。`fandhe-frontend-dist-server` は既存の REQ-1/REQ-2 準拠実装をそのまま使う |
| **beta 依存リスク** | あり。Rust ランタイム自体が公式に Beta（上表参照）。加えて [vercel/vercel#14532](https://github.com/vercel/vercel/issues/14532)（Rust runtime v2 の「address already in use」、2026-09-27 時点で open）が既知の留意点 | **該当なしではない**。案 b も `@vercel/rust` ビルダー（下表「Vercel 側で Rust ツールチェーンが必要か」参照）を前提とするため、Rust ランタイム自体が公式に Beta である点は案 a と共有するリスクである。これに加えて、文書化されていない Vercel Functions 内部プロトコルを自前実装する非公開プロトコル再実装リスクを独自に負う（案 a より広いリスク面） | 低。Build Output API・`--prebuilt` は Vercel の基盤機能であり Rust 固有の beta 機能に依存しない | あり。Container Images 自体が公式に Beta（2026-07-07 確認） |
| REQ-3（依存 60 件/深さ 6） | 未確認。`vercel_runtime 2.4.1` 単体の依存木の件数・深さは #3285 で未計測（`lambda_runtime` が消えたことのみ確認済み）。Phase 2（#3288）の前提条件とする | 該当なし（依存追加なし） | 影響なし（既存クレートのみ） | 影響なし（既存 `dist-server` の構成のまま） |
| REQ-4（cargo-deny） | 未確認。`=2.4.1` の advisories は example ローカルの `deny.toml` で確認する（Phase 2 前提条件） | 該当なし | 影響なし | 影響なし |
| Vercel 側で Rust ツールチェーンが必要か | 必要（`@vercel/rust` ビルダーが Vercel 側でコンパイル） | 必要（同上、自作でも Rust ハンドラをビルドする以上不可避） | 不要（ローカル/CI でビルド済みの静的出力を配置するのみ） | 不要（`vercel deploy` の build step が `Dockerfile.vercel` を検出してイメージをビルドし VCR へ格納するが、Rust のコンパイルは Dockerfile 自身のマルチステージビルドが担い、Vercel 側の専用ビルダーは介さない） |

## 4. 採否判定

### 採用: 案 c（SSG + Build Output API + `--prebuilt`）を**静的配置の既定方式**とする

実測で成立しており（§2）、Vercel 側に Rust ツールチェーンが不要で、beta の
ランタイムにも依存しません。レンダリングは
`fandhe_frontend_server::ssg::generate_pages`（外部依存ゼロ・既定エスケープ
経由）だけで行います。**静的配置においては引き続き唯一の既定方式**です。
SSR が必要な場合の並置方式は、下記のとおり案 d（Container Images）を
追加で採用します。

### 取り下げ: 案 a（`vercel_runtime = "=2.4.1"`）の動的処理・SSR 用併用

当初は「動的処理・SSR 用に条件付きで併用する」という判断でした（当初の
条件・判断根拠は本節末尾「（当初判断の経緯）」に残します）。しかし
#3288 の実測（`docs/reports/vercel-runtime-2x-dependency-audit-3288.md`）に
より、§7 の再評価トリガー（案 a 併用の前提条件として自ら設定した
「`vercel_runtime 2.x` の依存木が上限（60 件/深さ 6）を超える」
「`build.rs` を持つ依存が見つかる」）がいずれも発火したため、
**案 a の併用を取り下げ、案 c 単独を Vercel 上の既定方式として確定します**
（2026-09-27）。

- 一時クレートでの実測: パッケージ数 66〜71 件（上限 60 件を超過）・最大
  深さ 11（上限 6 を超過）。`vercel_runtime` 単体のサブツリーだけでも 62〜
  67 件・深さ 10 で単独で上限超過です。`vercel_runtime` の feature（`axum`/
  `actix` のみが optional）では依存を削減できません。
- `build.rs` を持つ依存が 9〜10 件（`httparse`・`libc`・
  `parking_lot_core`・`proc-macro2`・`quote`・`serde`・`serde_core`・
  `serde_json`・`zmij`、macOS では `system-configuration-sys` も追加）
  見つかりました。
- 一方で cargo-deny（bans/licenses/sources/advisories）はすべて PASS して
  おり、ライセンス・既知脆弱性の観点では問題ありませんでした。
- **適用範囲についての明記**: 案 a は当初から `crates/*`（標準サーバー
  構成）へ `vercel_runtime` を追加しない設計でした（下記「（当初判断の
  経緯）」参照）。アダプタは `examples/vercel-ssr` という独立 workspace に
  閉じ、`fandhe-frontend-dist-server` の依存グラフには一切入りません。
  したがって、この一時クレートでの実測は「`fandhe-frontend-dist-server`
  等の標準サーバー構成へ実際に組み込んだ場合の依存グラフ」の代理計測
  **ではなく**、REQ-3 が本来対象とする「標準サーバー構成」の定義
  （`docs/spec/archive/04-requirements.pre-behavior.md` REQ-3、`docs/policy/dependency-graph-policy.md`
  §2）にも当てはまりません。`docs/policy/dependency-graph-policy.md` §4
  はこの点を明確化しており、本ポリシー・REQ-3 の適用範囲を examples へ
  拡張するものではありません
- **それでも取り下げに至る根拠**: 60 件/深さ 6 という数値は、案 a を
  当初条件付きで併用すると決めた PR #3315（マージ済み）の決定記録
  §7「再評価トリガー」自身が、2.x を使う前提条件として自ら設定した
  もので、REQ-3 の適用範囲を examples へ拡張した結果ではなく、この
  決定記録が自らに課した受け入れ基準です。今回の実測（66〜71 件・
  深さ 11、`vercel_runtime` 単体でも 62〜67 件・深さ 10）はこの
  自己設定した基準を満たしませんでした。加えて次の独立した根拠も
  併せて取り下げの判断材料とします。
  - `build.rs` を持つ依存が 9〜10 件（`-sys` クレートを含む）追加される
    ことは、`.claude/rules/security.md`「依存追加は脅威面の拡大」の
    観点で、単体クレートとしても軽微とは言えません
  - Vercel Rust ランタイム自体が公式に Beta（§3「beta 依存リスク」参照）
    であり、[vercel/vercel#14532](https://github.com/vercel/vercel/issues/14532)
    が open のままです
- 以上により、案 a は §7 の再評価トリガー（決定記録自身が設定した
  依存木基準）を満たせず、`build.rs`・beta 依存という独立した懸念も
  残るため、Vercel 上の SSR/動的処理をアダプタ方式で実現する経路は
  現時点ではありません（下記「再評価トリガー」を満たさない限り、この
  判断は変わりません）。

**#3288 の受入基準（「Vercel 上で HTTP 200 / 404 を返す SSR/動的処理」）は
この取り下げにより、アダプタ方式では達成していません。** 静的配信の
404 は案 c（Build Output API の `routes`）が別途担います（#3290）。

#### （当初判断の経緯: 2026-09-27 撤回済み）

「案 a」は `vercel_runtime = "=2.4.1"`（2.x 系の完全一致固定）という意味に
**限定**していました。「`lambda_runtime` の版を固定する」という読み方は
#3285 §7 のとおり構造的に成立しないため、この意味では不採用のままです。

当初の配置案は次のとおりでした（依存木計測前の想定）。

- `vercel_runtime` は `crates/*`（公開クレート）の依存に入れず、アダプタ
  （ハンドラ）は `examples/vercel-ssr`（`examples/ssr-routing` と同様に
  独立 workspace として root から切り離す）の中に置く想定でした。
- ラップする対象は #3288 のタイトルにある `route_request`
  （`fandhe-frontend-dist-server`）ではなく、HTTP に依存しない面として
  `fandhe_frontend_server::ssr::respond` / `respond_with`（外部依存ゼロ、
  `crates/server/src/ssr.rs`）を推奨対象としていました。
- 2.x を使う前提条件として、依存木の件数・深さの計測と `build.rs` の
  有無・advisories の確認を #3288 の完了条件としていました。今回の実測は
  この前提条件の実施そのものであり、結果として条件を満たさなかったため
  上記のとおり取り下げに至りました。

### 不採用: 案 b（自作アダプタ）

2.x は `VERCEL_IPC_PATH` 等を使う Vercel 内部の IPC 規約で動いていると
見られます（実装ソースの公開状況からの推定であり、Vercel 自身が仕様を
公開しているわけではありません）。また、案 b も `@vercel/rust` ビルダーを
前提とする以上、Rust ランタイム自体が公式に Beta である点は案 a と共有する
リスクです。自作アダプタは、この文書化されていない規約を fandhe 側で
再実装することになり、案 a と共有する beta リスクに加えて非公開プロトコル
再実装という独自リスクを重ねて抱え込む形になります。保守負担が最も大きい
ことを理由に不採用とします。

### 採用（SSR 用、Beta 依存）: 案 d（Docker / Vercel Container Images）

**2026-09-28 のユーザー判断（イシュー #3335、親 #3334／#3282 Phase 3）により、
Vercel で SSR を利用できるよう案 d を追加機能として採用します。** 案 c
（§4 上記）は静的配置の既定方式として維持したまま変更せず、案 d は
**SSR が必要な場合の並置方式**として位置付けます。「案 c 単独が唯一の
既定方式」という当初判断（下記「（当初判断の経緯）」参照）は、静的配置に
限定した既定方式の話としては変わりませんが、SSR 用途については案 d が
新たに成立します。

新判断の柱は次の 3 点です。

1. `$PORT` 対応は Phase 3 の #3336 で実装完了しました（`SIGTERM` 対応は同
   Phase の #3337 が別途担当）。下記「当初判断の経緯」で不採用理由として
   いた技術的制約のうち `$PORT` 分は充足済みです（本イシュー自体は docs
   のみで、実装は #3336・#3337 に切り出し済みです）。
2. Container Images の Beta 依存リスク（§3「beta 依存リスク」参照）は
   ユーザー判断により許容します。案 c を静的配置の既定のまま維持しつつ、
   SSR が必要な場合にのみ案 d を選択する構成とすることで、beta 依存の
   影響範囲を SSR 用途に限定します。
3. REQ-9（単一バイナリ配布）の Vercel 適合を Phase 3/Phase 4 のスコープへ
   正式に組み込みます（§6 の引き継ぎ表参照）。

#### （当初判断の経緯: 2026-09-27 時点の判断、SSR 用途では 2026-09-28 に上書き）

**#2 節の実測事実を踏まえ、当初想定より成立性の見通しは改善していました。**
Vercel は Container Images（Beta、2026-07-07 確認）により、`Dockerfile.vercel`
を検出した `vercel deploy`（または Git push）の build step が任意の OCI
イメージをビルドし、Vercel Container Registry（VCR）へ格納したうえで
Vercel Functions として実行できます。これは
「Vercel は任意のコンテナイメージの実行を一切サポートしない」という単純な
不成立ではなく、「Vercel Functions の一形態として、`$PORT` 待受・
`SIGTERM` 対応というアプリケーション側の追加要件を満たせばコンテナイメージ
を実行できる」という条件付きの成立性でした。

当時は次の理由により Phase 2 の対象には含めず、Vercel 上の既定方式とし
ては不採用（保留）と判断していました。

1. `fandhe-frontend-dist-server`（`crates/dist-server/src/main.rs`）は当時
   `FANDHE_FRONTEND_BIND_ADDR`（既定ループバック）で bind しており、
   Vercel Container Images が要求する `$PORT` 環境変数の読み取りに対応して
   いませんでした（適合には追加のアダプタ実装が必要、未実装）。
2. Container Images 自体が Beta であり、案 a と同種の beta 依存リスクを
   負う点。
3. REQ-9 の単一バイナリ配布（Docker 想定）はフレームワーク本来の配布経路
   として Vercel 以外のホスティング（コンテナ実行基盤全般）向けに変わらず
   有効であり、Vercel 固有の適合作業を Phase 2 のスコープへ含める必要性は
   薄いという判断でした。

この判断は「Vercel はコンテナ実行をサポートしない」という誤った前提に
基づくものではなく、「サポートはあるが beta かつ追加適合作業が要る」と
いう事実に基づく優先順位判断でした。2026-09-28 のユーザー判断により、
SSR 用途に限りこの優先順位判断を上書きし、上記「採用（SSR 用、Beta
依存）」へ改訂しています。

#### 未確定事項（要検証）

以下は Phase 4 の実機検証で埋める事項であり、**マージを阻む受け入れ条件
ではありません**。

- Vercel Functions の 250MB バンドル上限がコンテナイメージにも適用される
  か
- 実行時アーキテクチャ（amd64/arm64）
- ファイルシステムが読み取り専用か
- ヘルスチェックの有無
- コールドスタート時間

出典: <https://vercel.com/docs/functions/container-images>（2026-09-28
取得）

## 5. 実装上の決定事項

- **`vercel_runtime` はリポジトリへ一切追加しません**（`crates/*` にも
  `examples/*` にも）。#3288 の実測（§4「取り下げ」参照）により、案 a
  併用の前提条件として自ら設定した依存木基準（60 件/深さ 6）を構造的に
  超えることが判明したためです。
- Vercel 上の動的処理・SSR をアダプタ方式（`fandhe_frontend_server::ssr::
  respond` / `respond_with` を Vercel ハンドラから呼ぶ設計）で実現する
  経路は、現時点では存在しません。**静的配置**では案 c（SSG + Build
  Output API）が唯一の既定方式です。**SSR**では案 d（Container Images）を
  §4 のとおり追加採用しています。
- `vercel.json` の `functions.*.runtime` 明示指定は、案 c（静的出力の
  `--prebuilt` 配置）では不要です（Build Output API は Rust ツールチェーン
  を Vercel 側に要求しないため）。
- 2.x の依存木計測（`cargo tree`/`cargo metadata`）・`build.rs` の有無確認・
  example ローカル `deny.toml` による advisories 確認は #3288 で実施
  完了しました。結果は
  `docs/reports/vercel-runtime-2x-dependency-audit-3288.md` を参照して
  ください。
- **案 d（Container Images）の bind 先優先順位**: `FANDHE_FRONTEND_BIND_ADDR`
  が設定されていれば最優先でそれを使う → 未設定で `PORT` が設定されて
  いれば `0.0.0.0:$PORT` を使う → どちらも未設定なら既定の
  `127.0.0.1:3100` を使う。既存のループバック既定・環境変数名
  （`FANDHE_FRONTEND_BIND_ADDR`）は変更せず、Vercel 向けに `PORT` 読み取り
  を追加する設計です（実装は #3336）。
- **`Dockerfile.vercel` は `ENV FANDHE_FRONTEND_BIND_ADDR` を設定しません**:
  ルート `Dockerfile`（単一バイナリ配布の既定サンプル、REQ-9）は
  `ENV FANDHE_FRONTEND_BIND_ADDR=0.0.0.0:3100` を固定で設定しています。
  上記の優先順位（`FANDHE_FRONTEND_BIND_ADDR` が最優先）のもとでこの行を
  そのまま Vercel 用イメージへ持ち込むと、`FANDHE_FRONTEND_BIND_ADDR` が
  常に設定済みのため `PORT` 側の分岐に到達せず、Vercel プロジェクト設定で
  `PORT` を変更してもサーバーは常に `3100` で待ち受け続け、Vercel の
  接続先ポートと一致しなくなります（値がたまたま `3100` で揃っている
  間だけ動作する状態で、`PORT` を別値へ変更すると壊れます）。このため
  Phase 4（#3289）で作成する `Dockerfile.vercel` は、ルート `Dockerfile`
  をベースにしつつ `ENV FANDHE_FRONTEND_BIND_ADDR=...` の行のみ持ち込まず、
  `USER 65532:65532`（非 root）はそのまま維持します。これにより
  `FANDHE_FRONTEND_BIND_ADDR` は未設定のまま `PORT` 分岐が有効になり、
  Vercel プロジェクト設定の `PORT` 変更がそのまま反映されます。
- **ポート 80 問題**: ルート `Dockerfile` は `FROM scratch` +
  `USER 65532:65532`（非 root）でビルドしており、1024 未満のポートを
  bind できない可能性があります。root 実行に切り替える対応はせず、
  Vercel プロジェクトの環境変数 `PORT` に 1024 以上の値（例: `3100`）を
  設定して運用することを既定とします（前項のとおり `Dockerfile.vercel`
  では `FANDHE_FRONTEND_BIND_ADDR` を設定しないため、この `PORT` 設定が
  実際に待受ポートへ反映されます）。この運用が成立する根拠は、Vercel
  公式ドキュメントの Port resolution 節（§2 表内の該当行参照）が
  「既定ポートは 80 だが、プロジェクト設定で `PORT` を上書きすればその値へ
  接続する」と明記していることです。Vercel 側は `PORT` の値を読んで
  接続先を決定するため、非 root 実行のまま `PORT` を 1024 以上へ設定する
  運用と Vercel 側の待受ポート決定は整合します。
- **graceful shutdown**: Vercel はスケールイン時に 30 秒の猶予付き
  `SIGTERM` を送ります（§2）。この猶予内に処理中のリクエストを完了して
  終了する SIGTERM ハンドラを `dist-server` に実装する方針とします
  （実装は #3337）。
- 上記いずれも本イシューでは方針の記録のみであり、`dist-server` 本体の
  実装は伴いません（#3336・#3337 のスコープ）。

## 6. Phase 2〜Phase 4 への引き継ぎ表

**表題は当初「Phase 2 への引き継ぎ表」でしたが、2026-09-28 の案 d 採用
（#3335）に伴い Phase 3（#3336・#3337、親 #3334）・Phase 4（#3289/#3341
等）の情報も含むため「Phase 2〜Phase 4 への引き継ぎ表」へ改称しました。**
#3289 は当初 Phase 2 の子として起票されましたが、案 d 採用に伴い Phase 4
へ再スコープされました。

| Issue | 引き継ぐ前提 |
|---|---|
| #3288（feat: `route_request` を Vercel Functions で動かすアダプタを実装する） | **完了・取り下げ**: #3288 で実測した結果、`vercel_runtime 2.4.1` の依存木は案 a 併用の前提条件として自ら設定した基準（60 件/深さ 6）を構造的に超過することが判明し（`docs/reports/vercel-runtime-2x-dependency-audit-3288.md`）、案 a の併用を取り下げました。本イシューの成果物は計測レポートと本文書の改訂（docs のみ）に限られ、「Vercel 上で HTTP 200/404」の受入基準はアダプタ方式では達成していません。issue タイトルの `route_request`（`fandhe-frontend-dist-server`）自体も、この取り下げにより対象外になりました |
| #3289（feat: `examples/vercel-ssr` を追加し `fw new --example` で取得可能にする） | **実装済み（本 PR）**。案 d（Container Images）ベースの SSR サンプルとして Phase 4 で再スコープ済みの内容どおり実装。`fandhe-frontend-dist-server = "0.3.4"`（#3336/#3337 双方の対応を含む）への crates.io バージョン依存で完結し、`Dockerfile.vercel` は `FANDHE_FRONTEND_BIND_ADDR` を設定せず `PORT` を優先させる。`fw new --example vercel-ssr` に登録済み |
| #3290（feat: `examples/vercel-ssg`〔`generate_pages` → Build Output API → `--prebuilt`〕を追加する） | **実装済み（本 PR）**。案 c が静的配置の既定方式（案 a 併用の取り下げにより唯一の静的配置方式）。Vercel 側に Rust ツールチェーンは不要 |
| #3291（docs: デプロイガイドに Vercel の節を追加する） | **実装済み（`docs/guides/deployment.md`）**。現行は SSG（案 c）のみを推奨方式として明記し、「SSR は Rust ランタイムでは非対応」の理由も記載している。この「SSR 非対応」記述の更新は Phase 4（#3341）のスコープ（本イシュー #3335 では触れない）。Deployment Protection（既定 SSO 有効、302 リダイレクト）・fail-closed の Basic 認証（Routing Middleware）も範囲どおり記載済み |
| #3292（ci: Build Output API 出力構造のスモークテストを追加する） | 案 c の出力（`.vercel/output` ディレクトリ構造、`config.json` の `version` フィールド等）を対象とする（変更なし） |
| #3336（Phase 3。`dist-server` の `$PORT` 対応） | 案 d 採用の前提条件。§5「bind 先優先順位」を実装する |
| #3337（Phase 3。`dist-server` の graceful shutdown / `SIGTERM` 対応） | 案 d 採用の前提条件。§5「graceful shutdown」を実装する |
| #3341（Phase 4。`docs/guides/deployment.md` の SSR 非対応記述の更新） | #3291 の「SSR は非対応」記述を、案 d 採用を踏まえて更新する |

## 7. 再評価トリガー

- Vercel Rust ランタイム（`vercel_runtime`/`@vercel/rust`）の GA 化、または
  破壊的変更（`vercel_runtime` 3.x 以降の非 alpha リリース等）
- [vercel/vercel#14532](https://github.com/vercel/vercel/issues/14532) の
  クローズ、または fandhe-frontend 構成での再現の有無が判明したとき
- 案 a を条件付き併用と決めた際（PR #3315）に自ら設定した前提条件
  （`vercel_runtime 2.x` の依存木が 60 件/深さ 6 を超える、`build.rs` を
  持つ依存が見つかる、cargo-deny の advisories に違反する、のいずれか）
  が判明したとき（→ 案 a の併用を取り下げて案 c 単独にする）。この
  60 件/深さ 6 という数値は REQ-3 と同一の値を決定記録が自ら借用した
  ものであり、REQ-3 の適用範囲（標準サーバー構成）を examples へ拡張
  した結果ではありません（`docs/policy/dependency-graph-policy.md` §4
  参照）。
  **2026-09-27 #3288 で発火済み**: 依存木が 66〜71 件・深さ 11（借用した
  上限 60 件/深さ 6 を超過）、`build.rs` を持つ依存が 9〜10 件見つかりました
  （advisories は PASS）。詳細は
  `docs/reports/vercel-runtime-2x-dependency-audit-3288.md`、反映は本文書
  §4「取り下げ」節を参照してください。この判断を再評価する条件は次の
  いずれかです: (a) `vercel_runtime` が `tokio/full`・`hyper/full` 等を
  optional 化し、依存木が 60 件/深さ 6 に収まる新版を crates.io へ公開
  したとき。`build.rs` を持つ依存の発見という条件も独立に発火済みですが、
  これは「解消が必須の追加条件」ではありません。`docs/policy/
  dependency-graph-policy.md` §6・§7 のとおり `build.rs` の存在自体は
  違反ではなく（監査可能性を担保する対象であって禁止事項ではない）、
  Cargo エコシステムに共通する構造的リスクとして本フレームワーク単体
  では解消できないためです。したがって、新版が (a) の依存木条件を
  満たせば、その新版に `build.rs` を持つ依存が残っていても、それだけ
  を理由に案 a の再採用を妨げません。ただし再採用の判断時には、新版
  に対して `cargo run --locked -p xtask -- list-build-scripts` を再実行
  して `build.rs` を持つ依存の一覧を更新し、実行内容が既知のビルド
  スクリプト以上の任意コード実行を伴わないかを個別に確認したうえで
  判断してください（新規に増えた `build.rs` 保有依存があれば、その
  監査結果を再評価の記録に含めます）。
- **`$PORT` 対応: 充足済み（#3336）。`SIGTERM` 対応: 未充足（実装待ち）**:
  `fandhe-frontend-dist-server` の `$PORT`/`SIGTERM` 対応は Phase 3
  （#3336・#3337、同 Phase 内）で対応予定でした。このうち `$PORT` 対応は
  #3336 で実装完了し、この条件は充足しました（`crates/dist-server/
  src/main.rs` の `resolve_bind_addr`、優先順位: `FANDHE_FRONTEND_BIND_ADDR` >
  `PORT`〔`0.0.0.0:$PORT`〕> 既定 `127.0.0.1:3100`）。`SIGTERM` 対応
  （#3337）は本文書更新時点で未実装（open）であり、この条件はまだ
  充足していません。§4 の案 d 採用は、当時この条件が Phase 3 の実装に
  より満たされる見込みであることを前提としたユーザー判断でした。
  #3337 が実装・マージされ次第、`SIGTERM` 分の再評価トリガーを
  「充足済み」へ更新してください。以下は案 d 採用後も引き続き監視
  すべき新規トリガーです。
  - Vercel Container Images の GA 化（Beta 終了）
  - Beta 終了に伴う料金・利用制限の変更（バンドルサイズ上限・実行時間
    上限等）
  - §4「未確定事項（要検証）」に列挙した項目（250MB 上限の適用有無・
    実行時アーキテクチャ・ファイルシステムの読み取り専用性・ヘルス
    チェックの有無・コールドスタート時間）が Phase 4 の実機検証で判明
    したとき、想定と異なる結果であれば方式自体を再評価する
- Vercel の Functions 内部プロトコル（`VERCEL_IPC_PATH` 等）が公式に文書化
  されたとき（→ 案 b を再評価する）

## 8. セキュリティ考慮事項（OWASP Top 10 観点）

- **A03 インジェクション / XSS**: 静的配置の既定方式（案 c。案 a は §4 の
  とおり取り下げ済み）は、レンダリングを `ssg::generate_pages`（既定
  エスケープ経由）に限定します。SSR 用に追加採用した案 d（Container
  Images、§4）は `fandhe-frontend-dist-server` の既存実装をそのまま使う
  ため、そこで呼ばれる `ssr::respond`/`respond_with`（既定エスケープ経由、
  比較表 §3「REQ-1/REQ-2 との整合」参照）が引き続きレンダリング経路の
  唯一の窓口です。`format!` による HTML 文字列の直接組み立てや
  `raw_html()` の不当な使用をしないことは、両方式に共通する既定エスケープ
  経由のレンダリングに限定する方針の不変条件として引き続き有効です。
  案 a（`vercel_runtime` アダプタ方式）は §4「取り下げ」のとおり現時点では
  存在しません。
- **REQ-2（`forbid(unsafe_code)`）**: 本決定は `crates/core`/`crates/interactive`
  に影響しません。`vercel_runtime` はリポジトリへ一切追加しない（§5）ため、
  公開クレートの `unsafe` 境界（`docs/policy/unsafe-boundary.md`）も変わり
  ません。
- **A06 脆弱・古いコンポーネント / サプライチェーン**: #3288 で実測した
  結果（`docs/reports/vercel-runtime-2x-dependency-audit-3288.md`）、
  `vercel_runtime 2.4.1` は依存木が 66〜71 件・深さ 11 と、PR #3315 の
  決定記録が案 a 併用の前提条件として自ら借用した基準（60 件・深さ 6、
  §4「それでも取り下げに至る根拠」参照。REQ-3 の適用範囲を examples へ
  拡張したものではありません）を大幅に超え、`build.rs` を持つ依存
  （`-sys` クレートを含む）も 9〜10 件追加されることが判明したため、
  案 a の併用を取り下げました（§4）。これによりリポジトリへ
  `vercel_runtime` を一切追加しないため、この依存に起因する脅威面の
  拡大自体が発生しません。cargo-deny（bans/licenses/sources/advisories）
  は計測時点で全て PASS でしたが、上記の依存木基準・`build.rs` 件数・
  beta 依存という別の受入基準で不採用となりました。beta の上流の変化を
  再評価トリガー（§7）として引き続き監視します。案 b の不採用理由として、
  文書化されていない内部プロトコルを自前実装する脅威面の拡大も挙げます。
- **A05 セキュリティ設定ミス / A01 アクセス制御**: 新規 Vercel プロジェクト
  では Deployment Protection が既定で有効であること（§2）、SSG に Basic
  認証をかける場合は環境変数で管理し未設定なら拒否する（fail-closed）こと
  は #3291 の範囲として参照し、本文書では重複記述しません。案 d（Container
  Images）採用に伴い、`Dockerfile.vercel`（ルート `Dockerfile` をベースに
  `ENV FANDHE_FRONTEND_BIND_ADDR` のみ持ち込まない構成、§5 参照）でも
  非 root 実行（`USER 65532:65532`）は維持し、root 実行への切り替えは
  行いません。1024 未満のポートは非 root では bind できない可能性がある
  ため、Vercel 環境変数 `PORT` は 1024 以上を既定運用とします（§5）。
  案 d は Container Images
  （Beta）への依存を継続する判断であり、beta 依存リスクは §4・§7 の
  枠組みで引き続き監視します。Deployment Protection の既定有効という
  アクセス制御方針自体は案 d 採用によって変更しません。
- **A02 / 機微情報の露出**: 本決定記録には環境変数の名前だけを載せ、値・
  プロジェクト ID・デプロイ URL のトークン類は一切載せていません（#3284・
  #3285 の方針を踏襲）。404 やエラーの本文に内部情報を含めない既存方針
  （`ssr::respond`/`respond_with` の固定文言、`crates/server/src/ssr.rs` の
  セキュリティ不変条件節）を、#3288 で引き継ぐべき不変条件として明記し
  ます。
- **A10 SSRF / パストラバーサル**: 案 c の静的配信は Build Output API の
  `static/` に任せ、アダプタではリクエストパスからファイルシステムの
  パスを組み立てない方針とします。

## 9. スコープ外

- upstream（`vercel-community/rust`・`vercel/vercel`・
  `aws/aws-lambda-rust-runtime`）への報告は #3285 で不要と判定済みであり、
  本文書ではこの判断を変更しません。
- Vercel 以外のサーバーレス基盤（Cloudflare Workers・AWS Lambda 直接利用
  等）は本決定記録の対象外です。
- Phase 2（#3288〜#3292）の実装自体は本文書に含みません。
- `vercel_runtime 2.4.1` の依存木計測・`build.rs` 確認・advisories 確認は
  #3288 の完了条件として引き継いでいました。**2026-09-27 に #3288 で実施
  完了**し、結果は
  `docs/reports/vercel-runtime-2x-dependency-audit-3288.md` と本文書 §4・
  §5・§6・§7・§8 の改訂に反映済みです（当初の見送り記載は本項目のまま
  履歴として残します）。
- #3288 の issue タイトル（`route_request`）自体の修正は本イシューの
  作業範囲外でした。#3288 は依存木超過により案 a を取り下げたため、
  タイトルの `route_request` 自体を実装対象にする作業は今後も発生しません
  （§6 参照）。

## 10. 参照

- 親ツリー: #3282（feat(global): Vercel デプロイ対応）
- Phase 1: #3283（feat(phase-1): Vercel SSR 不成立の原因特定と方式決定）
- 本 Phase 内: #3284（chore: panic 再現・環境変数採取）・#3285（chore: 新版・
  git 版調査）・#3286（本イシュー）
- Phase 2: #3287（feat(phase-2): Vercel 向けアダプタ・example・ドキュメント
  整備）配下の #3288〜#3292
- Phase 3: #3334（feat(phase-3): dist-server を Vercel Container Images で
  動かせるようにする）配下の #3335（本イシュー）〜#3337
- レポート: `docs/reports/vercel-runtime-panic-repro-3284.md`（PR #3311）・
  `docs/reports/vercel-runtime-version-survey-3285.md`（PR #3312）・
  `docs/reports/vercel-runtime-2x-dependency-audit-3288.md`（#3288。依存木
  計測により案 a の併用取り下げを確定）
- 外部ドキュメント（Rust ランタイム・Build Output API・upstream 既知課題は
  本イシュー〔#3335〕の当初コミットで取得、Container Images は本イシュー
  のレビュー対応コミットで再取得。各取得日は対応するコミットの日付を
  正とする）:
  - Rust ランタイム（Beta）: <https://vercel.com/docs/functions/runtimes/rust>
    （`last_updated: 2025-12-08`）
  - Container Images（Beta）: <https://vercel.com/docs/functions/container-images>
    （`last_updated: 2026-07-07`、レビュー対応コミットで再取得。「Port
    resolution」節でポート 80 問題（§5）の運用根拠を確認済み、§2 表参照）
  - Build Output API 概要: <https://vercel.com/docs/build-output-api>
    （`last_updated: 2026-08-11`。`config.json` の `version` フィールドの
    詳細仕様は本文書では未確認、#3292 で確認する）
  - Docker で Rust を Vercel へデプロイするガイド（Container Images 経由、
    任意コンテナの汎用実行ではなく Vercel Functions の一形態であることを
    確認）: <https://vercel.com/kb/guide/deploy-rust-on-vercel-with-docker>
  - upstream 既知課題: [vercel/vercel#14532](https://github.com/vercel/vercel/issues/14532)
