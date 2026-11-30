//! イシュー #1192「wasm-thin テストの共有 CARGO_TARGET_DIR キャッシュ誤命中に
//! よる flaky を根本対策する」の対策宣言をワークフロー YAML に対して
//! fail-closed に固定するドリフト検知テスト。
//!
//! イシュー #1226 でホステッドランナー移行（トラッキング #1220）を前提に
//! 契約の要否を再設計した。以下は再設計の記録である。
//!
//! ## 根本原因（runner 種別に依存しない。詳細はイシュー #1192 コメント参照）
//!
//! `crates/wasm-thin`（および wasm-full / wasm-client）は
//! `crate-type = ["cdylib", "rlib"]` のため、cargo はその rlib を
//! `<target>/debug/deps/libfandhe_frontend_wasm_thin.rlib` という**メタデータ
//! ハッシュサフィックスなしの固定ファイル名**で出力する（cdylib は動的
//! ライブラリ名を安定させる必要があり `-C extra-filename` が付かない cargo の
//! 仕様。この仕様自体は runner が self-hosted かホステッドかに依存しない）。
//! `.github/workflows/release.yml` の `cargo publish --dry-run` /
//! `cargo publish` は packaged コピー（path 依存が剥がされ crates.io
//! registry 版の依存に解決される）を検証ビルドするため、通常のワークスペース
//! ビルドと同一の `CARGO_TARGET_DIR` を共有すると、無ハッシュ rlib を
//! registry 依存の内容で上書きしてしまう。後続の `cargo test --workspace` 等が
//! fingerprint fresh 判定でこの汚染済み rlib をそのままリンクすると、
//! 「there are multiple different versions of crate
//! `fandhe_frontend_interactive` in the dependency graph」（E0277/E0599）の
//! flaky を引き起こす（PR #1164/#1180/#1186/#1187 で実際に観測）。
//!
//! ## ホステッド移行で消える前提・残る前提（イシュー #1226 の設計判断）
//!
//! ホステッドランナーはジョブごとにクリーンな使い捨て VM のため、旧
//! self-hosted 環境の「複数ジョブが同一ホストの共有 `/cargo-target` を
//! 恒常的に共有する」という前提は原理的に消える
//! （`docs/ci/hosted-runner-migration.md` §2.1(a)）。一方で、同文書 §3.3 が
//! 指摘するとおり `actions/cache` で `target/` を復元する構成を導入すると、
//! **復元されたキャッシュが同型の汚染源になり得る**（release 系検証ビルドが
//! 汚染した rlib がキャッシュへ保存され、別ジョブ・別実行のワークスペース
//! ビルドへ復元されると同じ症状が再発する）。ローカル開発（開発者が
//! `CARGO_TARGET_DIR` を共有設定している場合）でも同種の汚染は起こり得る。
//!
//! ## 設計判断（存続・強化。イシュー #1226）
//!
//! | 契約 | 判断 | 根拠 |
//! |------|------|------|
//! | release.yml の専用 `CARGO_TARGET_DIR` 隔離（2 テスト） | **維持** | packaged コピー検証ビルドとワークスペースビルドの分離は runner 種別に依存せず正しい。`actions/cache` 導入後は「汚染 rlib をキャッシュへ保存しない」保証としても機能する |
//! | ci.yml 5 ジョブのガードステップ（5 テスト、イシュー #2306 で `gate-self-apply` から分離した `gate-self-apply-lint-wasm32`/`gate-self-apply-test` の 2 件を追加） | **維持・強化** | ホステッドでは `CARGO_TARGET_DIR` 未設定のため no-op（条件分岐付きで残置、#1229）。`actions/cache` で `target/` を復元した場合の自己修復・ローカル開発での多層防御として引き続き必要。ガード検出をステップ名の完全一致に限定し、無関係なステップ内のコメント引用による vacuous PASS を防ぐ（イシュー #1226 レビュー指摘） |
//! | ci.yml で `target` をキャッシュするジョブへのガード必須契約 | **新設・強化** | `actions/cache` 導入時にガードステップを付け忘れると #1192 型 flaky がキャッシュ経由でサイレント再発する。単なるマーカー存在ではなく、(a) キャッシュ復元ステップより**後段**に置かれていること（`actions/cache` の復元はそのステップ実行時に起きるため、先行するガードは復元後の汚染を除去できない）、(b) キャッシュされたパスと**同一の参照**（環境変数名またはリテラルパス）を削除対象にしていること、の 2 点を検証する（イシュー #1226 レビュー指摘 High/Medium 各 1 件） |
//! | ci.yml/release.yml の `target` キャッシュ検出ヒューリスティック | **強化** | `path:` 値の走査を大小文字非依存にし、`${{ env.CARGO_TARGET_DIR }}` のような自然な env 参照形（`target` が `CARGO_TARGET_DIR` の一部として大文字でのみ現れる）を見逃さない（イシュー #1226 レビュー指摘 Medium） |
//! | release.yml での target キャッシュ禁止契約（新設） | **追加** | release.yml の検証ビルドは `RUNNER_TEMP` 配下の隔離 target を使うため、ワークスペース `target` のキャッシュ復元は無意味かつ汚染 rlib の供給源になり得る。§3.3 のジョブ系統分離を「release.yml では target 系パスをキャッシュしない」という最も単純で決定的な形で機械強制する（`~/.cargo/registry` 等の非 target キャッシュは許容） |
//!
//! この判断は既存契約の弱体化にあたらない（5 テストとも assert 意味論を
//! 変えず維持し、新契約 2 件を追加・強化した）。`ci.yml` の `clippy` ジョブ
//! （イシュー #1227）が `actions/cache` を実導入済みであり、新契約 2 件は
//! 実ワークフローに対して実効判定している（vacuous PASS ではない）。
//!
//! ## PR #1244 レビュー（Bugbot）指摘対応（イシュー #1226 追補）
//!
//! さらなるレビューで 3 件の検出漏れ・誤検知が指摘され、いずれも修正した:
//!
//! 1. **nameless `actions/cache` ステップの検知漏れ（High）**:
//!    `step_uses_actions_cache` が `uses:` 行の判定で行頭の `- ` プレフィックス
//!    を考慮しておらず、`name:` を持たず `- uses: actions/cache@...` から
//!    始まる GitHub 公式スタイルのステップを見逃していた。
//! 2. **`actions/cache/save` の誤マッチによる偽陽性（Medium）**:
//!    「キャッシュ復元ステップより後段にガードを置く」順序契約が、復元を
//!    行わない `actions/cache/save` ステップにもガード必須を課してしまい、
//!    「restore → guard → build → save」という正しい構成を FAIL させて
//!    いた。`step_is_cache_save_only` で save 専用ステップを判別し、
//!    ci.yml 側の順序契約からのみ除外した（release.yml の禁止契約は
//!    save 専用ステップも引き続き検出対象とし、弱体化しない）。
//! 3. **クォート付き `path:` リテラルの完全一致比較失敗（Medium）**:
//!    `target_ref_in_line` がクォートを剥がさないまま `Literal` トークン化
//!    しており、`path: "target/"` のようなクォート付き記法だと
//!    `guard_step_covers_target_ref` の完全一致比較が常に不一致になり、
//!    正しくカバーしているガードでも「カバーしていない」と誤判定して
//!    いた。
//!
//! ## 本契約の対象範囲（スコープ外の明示）
//!
//! `check_ci_jobs_caching_target_have_guard` は `.github/workflows/ci.yml`
//! のみを読む（`ci_workflow_path()`）。`.github/workflows/docs-site.yml`
//! の `docs-site` ジョブ（イシュー #1232）も `path: target` を
//! `actions/cache` で復元しているが、本契約はこのファイルを検証しない
//! （スコープ外）。docs-site.yml へガード必須契約を拡張するかどうかは
//! 本 3 findings の修正とは別の判断であり、本ファイルの変更範囲には
//! 含めない。
//!
//! 外部 YAML パーサは追加しない（REQ-3・xtask 外部依存ゼロ方針。
//! `template_deny_workflow.rs` と同じく行ベースの文字列一致に留める）。

use std::path::PathBuf;

/// workspace ルート（`xtask/` の親ディレクトリ）の絶対パスを返す。
fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("crates/xtask/ から 2 段上でワークスペースルートに到達する（イシュー #436）")
        .to_path_buf()
}

fn release_workflow_path() -> PathBuf {
    workspace_root().join(".github/workflows/release.yml")
}

fn ci_workflow_path() -> PathBuf {
    workspace_root().join(".github/workflows/ci.yml")
}

fn read_release_workflow() -> String {
    std::fs::read_to_string(release_workflow_path())
        .expect(".github/workflows/release.yml の読み込みに失敗した")
}

fn read_ci_workflow() -> String {
    std::fs::read_to_string(ci_workflow_path())
        .expect(".github/workflows/ci.yml の読み込みに失敗した")
}

/// `contents` を `jobs:` 直下のトップレベルジョブ名（行頭 2 スペース + 識別子 +
/// コロン、以降行頭スペースが増える構成）で分割し、`job_name` に対応する
/// ジョブブロック本文（次のトップレベルジョブ名の直前まで）を返す。
///
/// ワークフロー YAML の一般規約（`.claude/rules/ci.md` の
/// ステップ名クォート規約と同様の前提）に従い、トップレベルジョブは
/// 行頭からインデント 2 で始まる想定。
fn job_block<'a>(contents: &'a str, job_name: &str) -> &'a str {
    let marker = format!("\n  {job_name}:");
    let start = contents.find(&marker).unwrap_or_else(|| {
        panic!("ジョブ `{job_name}` が見つからない（ci.yml のジョブ構成が変わった可能性がある）")
    });
    let body_start = start + marker.len();
    let rest = &contents[body_start..];
    // 次のトップレベルジョブ（行頭 "\n  " + 非空白 + ":" で始まる行、かつ
    // インデントが本ジョブ本文（3 スペース以上）より浅い行）の直前までを
    // 本ジョブのブロックとみなす。行頭 "\n  " の直後が空白でない行を探す。
    let mut end = rest.len();
    let mut search_from = 0usize;
    while let Some(rel) = rest[search_from..].find("\n  ") {
        let idx = search_from + rel;
        let after = &rest[idx + 3..];
        // "\n  " の直後が空白（インデント 3 以上）なら、本ジョブ内のステップ行。
        // 空白でなければ次のトップレベルキー（次ジョブ）の開始とみなす。
        if !after.starts_with(' ') && !after.starts_with('\n') {
            end = idx;
            break;
        }
        search_from = idx + 3;
    }
    &rest[..end]
}

/// release.yml の `job_name` ジョブが専用 `CARGO_TARGET_DIR`（`RUNNER_TEMP`
/// 配下）を宣言していることを検証する純粋関数（ファイル I/O なし）。
///
/// `#[test]` から実ファイル読み込み経由で呼ばれるほか、下部の
/// フィクスチャ単体テストが PASS/FAIL 双方向を機械的に裏付ける。
fn check_release_job_isolates_cargo_target_dir(
    contents: &str,
    job_name: &str,
) -> Result<(), String> {
    let block = job_block(contents, job_name);
    if block.contains("CARGO_TARGET_DIR:") && block.contains("runner.temp") {
        Ok(())
    } else {
        Err(format!(
            "release.yml の `{job_name}` ジョブに専用 CARGO_TARGET_DIR（RUNNER_TEMP 配下）\
             の env 宣言が見つからない（イシュー #1192 の根本対策）。共有 \
             CARGO_TARGET_DIR 上で `cargo publish`/`cargo publish --dry-run` を実行すると \
             cdylib+rlib クレートの無ハッシュ rlib を registry 依存内容で \
             上書きし、後続のワークスペーステストが flaky になる"
        ))
    }
}

/// package ジョブ（イシュー #3943。`cargo package --no-verify` でダイジェストを確定する）も
/// cargo を実行するため、verify / publish と同じく専用 `CARGO_TARGET_DIR` を持つ。
#[test]
fn release_workflow_package_job_isolates_cargo_target_dir() {
    let contents = read_release_workflow();
    if let Err(msg) = check_release_job_isolates_cargo_target_dir(&contents, "package") {
        panic!("{msg}");
    }
}

/// build ジョブ（codex round 8 の P1。照合済みの .crate を展開して検証ビルドする）も cargo を実行し、
/// packaged コピー（registry 版の依存に解決される）をビルドするため、verify / publish と同じく専用
/// `CARGO_TARGET_DIR` を持つ。
#[test]
fn release_workflow_build_job_isolates_cargo_target_dir() {
    let contents = read_release_workflow();
    if let Err(msg) = check_release_job_isolates_cargo_target_dir(&contents, "build") {
        panic!("{msg}");
    }
}

#[test]
fn release_workflow_verify_job_isolates_cargo_target_dir() {
    let contents = read_release_workflow();
    if let Err(msg) = check_release_job_isolates_cargo_target_dir(&contents, "verify") {
        panic!("{msg}");
    }
}

#[test]
fn release_workflow_publish_job_isolates_cargo_target_dir() {
    let contents = read_release_workflow();
    if let Err(msg) = check_release_job_isolates_cargo_target_dir(&contents, "publish") {
        panic!("{msg}");
    }
}

/// イシュー #1192 対策ガードステップの一意な識別マーカー。
/// `ci.yml` 側のステップ名文字列と完全一致させる契約。
const GUARD_STEP_MARKER: &str =
    "guard: 共有 CARGO_TARGET_DIR の無ハッシュ cdylib rlib を除去（イシュー #1192）";

/// `jobs:` セクション本文（`jobs:` 行の直後から）を返す。トップレベル
/// キーの探索対象を `jobs:` 配下に限定し、`on:`/`env:` 等の他セクションに
/// 現れる同型インデントの行を誤ってジョブ境界と誤認しないための前処理。
fn jobs_section(contents: &str) -> &str {
    let marker = "\njobs:\n";
    let start = contents.find(marker).unwrap_or_else(|| {
        panic!("`jobs:` セクションが見つからない（ワークフロー YAML の構成が変わった可能性がある）")
    });
    &contents[start + marker.len()..]
}

/// `jobs:` セクション本文をトップレベルジョブ（行頭インデント 2 スペース +
/// 識別子 + コロン）ごとに分割し、`(ジョブ名, ジョブブロック本文)` の列を
/// 返す。既存 `job_block` と異なりジョブ名を事前に知らずに全ジョブを
/// 網羅的に走査できる（新設契約は「target をキャッシュする全ジョブ」を
/// 横断検査する必要があるため）。
fn split_top_level_jobs(section: &str) -> Vec<(String, String)> {
    let mut jobs = Vec::new();
    let mut current_name: Option<String> = None;
    let mut current_lines: Vec<&str> = Vec::new();

    for line in section.lines() {
        let is_top_level_job_line =
            line.starts_with("  ") && !line.starts_with("   ") && line.trim_end().ends_with(':');
        if is_top_level_job_line {
            if let Some(name) = current_name.take() {
                jobs.push((name, current_lines.join("\n")));
                current_lines = Vec::new();
            }
            let name = line.trim().trim_end_matches(':').to_string();
            current_name = Some(name);
        } else if current_name.is_some() {
            current_lines.push(line);
        }
    }
    if let Some(name) = current_name.take() {
        jobs.push((name, current_lines.join("\n")));
    }
    jobs
}

/// ジョブブロック本文をステップ（行頭インデント 6 スペース + `- `）単位で
/// 分割する。`- name:` と `- uses:` のどちらでステップが始まっていても
/// 境界として検出できるよう、キー名を問わず `"\n      - "` のみで分割する。
///
/// 返る各要素は「ジョブ内での出現順」を保持する（新設の順序契約——ガード
/// ステップがキャッシュ復元ステップより後段にあることの検証——が
/// この順序に依存する、イシュー #1226）。
fn split_steps(job_block: &str) -> Vec<&str> {
    let marker = "\n      - ";
    let mut positions = Vec::new();
    let mut search_from = 0usize;
    while let Some(rel) = job_block[search_from..].find(marker) {
        let idx = search_from + rel;
        positions.push(idx);
        search_from = idx + marker.len();
    }
    let mut steps = Vec::with_capacity(positions.len());
    for (i, &start) in positions.iter().enumerate() {
        let step_start = start + 1; // 先頭の "\n" を除き "      - ..." から開始
        let end = positions.get(i + 1).copied().unwrap_or(job_block.len());
        steps.push(&job_block[step_start..end]);
    }
    steps
}

/// ステップ本文の**先頭行**（`- name: "..."` または `- uses: ...`）が
/// `#1192` ガードステップの名前と完全一致するかを判定する。
///
/// イシュー #1226 レビュー指摘（vacuous PASS の一種）: 旧実装は
/// `job.find(GUARD_STEP_MARKER)`（ジョブ本文全体に対する部分文字列探索）を
/// 使っており、無関係なステップのコメント中にマーカー文字列が引用されて
/// いるだけでも「ガードあり」と誤判定し得た。ステップの `name:` 行に
/// 限定して完全一致させることで、この種の vacuous PASS を防ぐ。
fn step_is_guard_step(step: &str) -> bool {
    let Some(first_line) = step.lines().next() else {
        return false;
    };
    let trimmed = first_line.trim();
    let trimmed = trimmed.strip_prefix("- ").unwrap_or(trimmed);
    let Some(rest) = trimmed.strip_prefix("name:") else {
        return false;
    };
    rest.trim().trim_matches('"') == GUARD_STEP_MARKER
}

/// ガードステップ本文が、無ハッシュ cdylib rlib 3 種（wasm-thin/wasm-full/
/// wasm-client）すべてを削除し、かつ広域削除（`rm -rf`）を持ち込んでいない
/// ことを検証する共通ロジック。`check_job_has_guard_step`（既知 5 ジョブ）と
/// `check_ci_jobs_caching_target_have_guard`（`actions/cache` を横断検査する
/// 汎用契約）の双方から呼ぶ。1 種類でも欠けると当該クレートの flaky を
/// 見逃すため、3 種すべてを個別に確認する（部分的な対策で「対策済み」と
/// 誤認しないため）。
///
/// イシュー #1226 レビュー追補: 完全性チェックを `forbid-unsafe`/`test`/
/// `gate-self-apply` の 3 ジョブ専用にしていると、Phase 2 で新設される
/// キャッシュ利用ジョブが「ステップ名はガードマーカーと一致するが 1 種類
/// しか削除しない」ガードでも `check_ci_jobs_caching_target_have_guard` を
/// すり抜けてしまう（同種の vacuous PASS の再発）。両契約が同じ完全性を
/// 要求するよう共通化した。
fn check_guard_step_completeness(step: &str, context_label: &str) -> Result<(), String> {
    for crate_name in [
        "libfandhe_frontend_wasm_thin.rlib",
        "libfandhe_frontend_wasm_full.rlib",
        "libfandhe_frontend_wasm_client.rlib",
    ] {
        if !step.contains(crate_name) {
            return Err(format!(
                "{context_label} のガードステップが `{crate_name}` \
                 の削除を含んでいない（3 種すべてを削除しないと当該クレートの \
                 flaky を見逃す）"
            ));
        }
    }
    // 広域削除（glob・rm -rf）を持ち込んでいないことも合わせて確認する
    // （A01 パストラバーサル・意図しない広域削除の防止、security.md 参照）。
    if step.contains("rm -rf") {
        return Err(format!(
            "{context_label} のガードステップに `rm -rf` が含まれて \
             いる（固定ファイル名のみの `rm -f` に限定する設計から逸脱している）"
        ));
    }
    Ok(())
}

/// ci.yml の `job_name` ジョブが、無ハッシュ cdylib rlib 3 種（wasm-thin/
/// wasm-full/wasm-client）すべてを削除するガードステップを持つことを検証する
/// 純粋関数（ファイル I/O なし）。
fn check_job_has_guard_step(contents: &str, job_name: &str) -> Result<(), String> {
    let job = job_block(contents, job_name);
    let step = split_steps(job)
        .into_iter()
        .find(|s| step_is_guard_step(s))
        .ok_or_else(|| {
            format!(
                "ci.yml の `{job_name}` ジョブに、イシュー #1192 対策のガード \
                 ステップ（共有 CARGO_TARGET_DIR の無ハッシュ cdylib rlib \
                 除去）が見つからない（ステップ名がガードマーカーと完全一致する \
                 ことを要求する。他ステップ内のコメント言及のみでは満たさない）"
            )
        })?;

    check_guard_step_completeness(step, &format!("ci.yml の `{job_name}` ジョブ"))
}

/// Rust 1.100 以降の build-dir 対応（`debug/build/<pkg>/<hash>/out/` 内の固定名の
/// 削除）が含むべき 3 クレートのパッケージ名。
const BUILD_DIR_CLEANUP_PKGS: [&str; 3] = [
    "fandhe-frontend-wasm-thin",
    "fandhe-frontend-wasm-full",
    "fandhe-frontend-wasm-client",
];

/// build-dir 対応の `rm -f` が削除すべき固定名（`out` と `crate` はシェル変数）。
const BUILD_DIR_CLEANUP_RM_TARGETS: [&str; 4] = [
    "${out}/lib${crate}.rlib",
    "${out}/lib${crate}.so",
    "${out}/lib${crate}.dylib",
    "${out}/${crate}.d",
];

/// `ci.yml` に存在するガードステップ数の下限（イシュー #1192 のガードは 10 ジョブにある）。
/// ガードステップが静かに減って検査対象が空振りすることを防ぐ。
const MIN_GUARD_STEPS_IN_CI: usize = 10;

/// ガードステップが、Rust 1.100 以降の build-dir（`debug/build/<pkg>/<hash>/out/`）内の
/// 固定名を `for` ループで個別に `rm -f` する処理を持つことを検証する純粋関数。
///
/// 1.100 では `debug/deps/` が作られず、旧 `deps/` の削除リストだけが残っても
/// 3 種の rlib 名の存在検査（`check_guard_step_completeness`）は通ってしまう。
/// そのため `for` ループ本体を、コメント行を除いた行から順序つきで確かめる
/// （ループ内の説明コメントに識別子が現れても満たさない）:
/// 1. `for pkg in` が 3 クレートすべてを列挙する
/// 2. 後続の `for out in` が `build/${pkg}` 配下の `*/out` を走査する
/// 3. その後に `rm -f` が 4 種の固定名（rlib・so・dylib・d）をすべて削除する
fn check_guard_step_build_dir_cleanup(step: &str, context_label: &str) -> Result<(), String> {
    let lines: Vec<&str> = step
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect();

    let pkg_idx = lines
        .iter()
        .position(|l| {
            let t = l.trim();
            t.starts_with("for pkg in ") && BUILD_DIR_CLEANUP_PKGS.iter().all(|p| t.contains(p))
        })
        .ok_or_else(|| {
            format!(
                "{context_label} のガードステップに、Rust 1.100 の build-dir 用の \
                 `for pkg in` ループ（wasm-thin / wasm-full / wasm-client の 3 クレート列挙）が \
                 見つからない"
            )
        })?;

    let out_idx = lines
        .iter()
        .enumerate()
        .skip(pkg_idx + 1)
        .find(|(_, l)| {
            let t = l.trim();
            t.starts_with("for out in ") && t.contains("/build/${pkg}") && t.contains("/*/out")
        })
        .map(|(i, _)| i)
        .ok_or_else(|| {
            format!(
                "{context_label} のガードステップに、`build/${{pkg}}` 配下の `*/out` を走査する \
                 `for out in` ループが見つからない"
            )
        })?;

    let body = lines[out_idx + 1..].join("\n");
    if !body.contains("rm -f") {
        return Err(format!(
            "{context_label} のガードステップの `for out in` ループに `rm -f` が無い"
        ));
    }
    for target in BUILD_DIR_CLEANUP_RM_TARGETS {
        if !body.contains(target) {
            return Err(format!(
                "{context_label} のガードステップの build-dir 用ループが `{target}` の削除を \
                 含んでいない（4 種すべてを削除しないと 1.100 で固定名の残りを見逃す）"
            ));
        }
    }
    Ok(())
}

/// `ci.yml` の全ジョブの全ガードステップが `check_guard_step_build_dir_cleanup` を満たす
/// ことを検証し、検査したガードステップ数を返す。ジョブ名を列挙せず全ジョブを走査する
/// ため、ガードを持つジョブが増えても自動で対象になる。
fn check_all_guard_steps_have_build_dir_cleanup(contents: &str) -> Result<usize, String> {
    let mut checked = 0usize;
    for (job_name, job) in split_top_level_jobs(jobs_section(contents)) {
        for (i, step) in split_steps(&job).into_iter().enumerate() {
            if step_is_guard_step(step) {
                check_guard_step_build_dir_cleanup(
                    step,
                    &format!("ci.yml の `{job_name}` ジョブ（ステップ位置 {}）", i + 1),
                )?;
                checked += 1;
            }
        }
    }
    if checked < MIN_GUARD_STEPS_IN_CI {
        return Err(format!(
            "ci.yml のガードステップが {checked} 件しか見つからない（{MIN_GUARD_STEPS_IN_CI} 件以上を要求する。\
             ガードの削除やステップ名の変更で検査対象が空振りしていないか確認する）"
        ));
    }
    Ok(checked)
}

#[test]
fn ci_workflow_all_guard_steps_clean_rust_1_100_build_dir() {
    let contents = read_ci_workflow();
    if let Err(msg) = check_all_guard_steps_have_build_dir_cleanup(&contents) {
        panic!("{msg}");
    }
}

fn assert_job_has_guard_step(job_name: &str) {
    let contents = read_ci_workflow();
    if let Err(msg) = check_job_has_guard_step(&contents, job_name) {
        panic!("{msg}");
    }
}

#[test]
fn ci_workflow_forbid_unsafe_job_has_shared_target_guard() {
    assert_job_has_guard_step("forbid-unsafe");
}

#[test]
fn ci_workflow_test_job_has_shared_target_guard() {
    assert_job_has_guard_step("test");
}

#[test]
fn ci_workflow_gate_self_apply_job_has_shared_target_guard() {
    assert_job_has_guard_step("gate-self-apply");
}

/// イシュー #2306: `gate-self-apply` から `lint_wasm32` チェックを分離した
/// `gate-self-apply-lint-wasm32` ジョブも `-p fandhe-frontend-dist-server`
/// を含む型チェック依存や cdylib+rlib クレートのビルドを行うため、
/// 既知 3 ジョブと同じガードステップ完全性を要求する。
#[test]
fn ci_workflow_gate_self_apply_lint_wasm32_job_has_shared_target_guard() {
    assert_job_has_guard_step("gate-self-apply-lint-wasm32");
}

/// イシュー #2306: `gate-self-apply` から `test` チェックを分離した
/// `gate-self-apply-test` ジョブ（分割後の CI 最長ジョブ想定）も同様に
/// ガードステップ完全性を要求する。
#[test]
fn ci_workflow_gate_self_apply_test_job_has_shared_target_guard() {
    assert_job_has_guard_step("gate-self-apply-test");
}

// ---------------------------------------------------------------------
// イシュー #2306: `fw gate --only` による CI 分割の網羅契約
//
// `gate-self-apply`/`gate-self-apply-lint-wasm32`/`gate-self-apply-test` の
// 3 ジョブは `crates/cli/src/gate.rs` の `CHECK_NAMES`（7 チェック）を群分け
// して分担する。gate.rs にチェックが追加・削除されたのに ci.yml 側の
// `--only` 引数が追随し忘れると、当該チェックが CI から静かに脱落する
// （PASS 常時保証が「実は 1 チェック分だけ検証していない」状態に劣化する）。
// これを構造的に防ぐため、CHECK_NAMES をハードコードで複製せず gate.rs の
// ソーステキストから機械抽出し、ci.yml の `--only` 群の和集合と突合する。
// 2026-11-30 から `gate-self-apply-test` の本体 step は main push でだけ実行し、
// 3 ジョブの論理積は main push で成り立つ（実行条件の契約は後述）。
// ---------------------------------------------------------------------

fn gate_source_path() -> PathBuf {
    workspace_root().join("crates/cli/src/gate.rs")
}

fn read_gate_source() -> String {
    std::fs::read_to_string(gate_source_path())
        .expect("crates/cli/src/gate.rs の読み込みに失敗した")
}

/// `crates/cli/src/gate.rs` のソーステキストから
/// `const CHECK_NAMES: [&str; N] = [ ... ];` の配列リテラルを行ベースで
/// 抽出する（`wasm_bindgen_version_sync.rs` が Dockerfile を走査するのと
/// 同じ方式。外部 Rust パーサは追加しない、REQ-3・xtask 外部依存ゼロ方針）。
///
/// 抽出できない場合は `Err` を返す（呼び出し側で panic させ fail-closed に
/// する。gate.rs の定数名・書式が変わった場合に本テストが静かに vacuous
/// PASS することを防ぐ）。
fn extract_check_names_from_gate_source(gate_source: &str) -> Result<Vec<String>, String> {
    // 宣言全体（型注釈の `[&str; 7]` を含む）を先に固定文字列で探し、
    // その直後に続く `= [` を境に値本体の配列リテラルへ進む。型注釈側の
    // `[`/`]` を値本体側の探索に混同させないため、2 段階の固定文字列一致で
    // 進める（正規表現・外部 Rust パーサは追加しない、REQ-3）。
    let start_marker = "const CHECK_NAMES: [&str;";
    let start = gate_source
        .find(start_marker)
        .ok_or_else(|| format!("gate.rs に `{start_marker}` が見つからない"))?;
    let after_marker = &gate_source[start + start_marker.len()..];

    let assign_marker = "= [";
    let assign_rel = after_marker
        .find(assign_marker)
        .ok_or_else(|| "CHECK_NAMES の `= [` が見つからない".to_string())?;
    let body_start = assign_rel + assign_marker.len();
    let after_assign = &after_marker[body_start..];

    let body_end = after_assign
        .find(']')
        .ok_or_else(|| "CHECK_NAMES の値本体を閉じる `]` が見つからない".to_string())?;
    let body = &after_assign[..body_end];

    let names: Vec<String> = body
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.trim_matches('"').to_string())
        .collect();
    if names.is_empty() {
        return Err("CHECK_NAMES の抽出結果が空だった".to_string());
    }
    Ok(names)
}

/// ci.yml の `run:` 本文から `cargo run ... -- gate --project .` 系の呼び出し
/// 行を集め、各行の `--only <value>` 引数値（カンマ区切り）を集める。
/// `--only` を持たない `gate --project .` 呼び出しが 1 件でもあれば
/// フル実行経路の意図しない残置とみなし `Err` を返す。
fn collect_only_groups_from_ci(ci_contents: &str) -> Result<Vec<Vec<String>>, String> {
    let mut groups = Vec::new();
    for line in ci_contents.lines() {
        let trimmed = line.trim();
        // `gate --project .` を含む cargo run 行のみを対象にする。JSON 出力の
        // grep（`gate_result`）やコメント中の言及は `-- gate --project .` の
        // 完全な部分列を含まないため誤マッチしない。
        if !trimmed.contains("-- gate --project .") {
            continue;
        }
        let Some(only_idx) = trimmed.find("--only ") else {
            return Err(format!(
                "ci.yml に `--only` を伴わない `gate --project .` 呼び出しが \
                 見つかった（フル実行経路が CI へ残置されている）: {trimmed}"
            ));
        };
        let after_only = &trimmed[only_idx + "--only ".len()..];
        // 値はパイプ `|` （tee への接続）または行末までの空白なしトークン。
        let value_end = after_only
            .find(|c: char| c.is_whitespace())
            .unwrap_or(after_only.len());
        let value = &after_only[..value_end];
        let names: Vec<String> = value.split(',').map(|s| s.trim().to_string()).collect();
        groups.push(names);
    }
    if groups.is_empty() {
        return Err("ci.yml に `gate --project .` 呼び出しが 1 件も見つからない".to_string());
    }
    Ok(groups)
}

/// ci.yml の `gate --only` 群の和集合が `crates/cli/src/gate.rs` の
/// `CHECK_NAMES` と過不足なく・重複なく一致することを検証する純粋関数
/// （ファイル I/O なし。実ファイル読み込みは呼び出し側の `#[test]` が行う）。
fn check_gate_only_coverage(ci_contents: &str, gate_source: &str) -> Result<(), String> {
    let check_names = extract_check_names_from_gate_source(gate_source)?;
    let groups = collect_only_groups_from_ci(ci_contents)?;

    let mut seen: Vec<&str> = Vec::new();
    for group in &groups {
        for name in group {
            if !check_names.iter().any(|n| n == name) {
                return Err(format!(
                    "ci.yml の `--only` に CHECK_NAMES 未知のチェック名 \
                     `{name}` が含まれている"
                ));
            }
            if seen.contains(&name.as_str()) {
                return Err(format!(
                    "ci.yml の複数ジョブが同じチェック `{name}` を \
                     `--only` に含んでいる（重複実行、保証形の論理積の前提が崩れる）"
                ));
            }
            seen.push(name);
        }
    }

    let missing: Vec<&String> = check_names
        .iter()
        .filter(|n| !seen.contains(&n.as_str()))
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "gate.rs の CHECK_NAMES にあるが ci.yml のどの `--only` にも \
             含まれていないチェックがある（CI から脱落している）: {missing:?}"
        ));
    }

    Ok(())
}

/// イシュー #2306: ci.yml の `gate-self-apply`/`gate-self-apply-lint-wasm32`/
/// `gate-self-apply-test` の `--only` 群が `crates/cli/src/gate.rs` の
/// `CHECK_NAMES`（7 チェック）を過不足なく分担していることを検証する。
/// gate.rs にチェックが追加・削除されたのに CI 側の `--only` 引数が
/// 追随し忘れると本テストが fail-closed に検知する。
#[test]
fn ci_workflow_gate_self_apply_jobs_cover_all_checks_exactly_once() {
    let ci_contents = read_ci_workflow();
    let gate_source = read_gate_source();
    if let Err(msg) = check_gate_only_coverage(&ci_contents, &gate_source) {
        panic!("{msg}");
    }
}

// ---------------------------------------------------------------------
// 2026-11-30（Fandhe-AI/actions#227 の置き換え）: `gate-self-apply-test` の本体 step を PR では省く
//
// `gate-self-apply-test` の本体 step（`fw gate --project . --only test`）は
// step の `if: github.event_name != 'pull_request'` で PR では省き、main push
// でだけ実行する（AGENTS.md「PR で検査を省く例外」(3)・`.claude/rules/ci.md`
// 「`gate-self-apply-test` の本体 step を PR で省く条件」）。上の
// 網羅契約は `--only` 群の分担しか見ないため、条件を広げて main push でも
// 省く・ほかの 2 ジョブや前置の step まで省く・ジョブ単位の `if:` に変える
// といった変更を素通りさせる。これを fail-closed に防ぐため、3 ジョブの
// `if:` の位置と値を固定する。
// ---------------------------------------------------------------------

/// `gate-self-apply-test` の本体 step だけに許す `if:` の値（唯一の正規形）。
/// `${{ }}` で囲む・条件を足す・クォートを変えるなど、これと完全一致しない
/// 表記はすべて違反として扱う。
const GATE_TEST_BODY_STEP_IF: &str = "github.event_name != 'pull_request'";

/// 実行条件を固定する `fw gate` 自己適用の 3 ジョブ。2 番目の要素は本体 step
/// に `GATE_TEST_BODY_STEP_IF` を要求するか（`true` は `gate-self-apply-test`
/// だけ）。
const GATE_SELF_APPLY_JOBS: [(&str, bool); 3] = [
    ("gate-self-apply", false),
    ("gate-self-apply-lint-wasm32", false),
    ("gate-self-apply-test", true),
];

/// `line` が、インデント `indent` ちょうどの `if` キー（クォート付き
/// `"if"` / `'if'` を含む）なら、その値（前後の空白を除く）を返す。
/// クォート付きのキーは正規形ではないため、値の前に `"if":` 等を残して返し、
/// `GATE_TEST_BODY_STEP_IF` との完全一致から外す。
fn if_value_at_indent(line: &str, indent: usize) -> Option<String> {
    let leading = line.len() - line.trim_start_matches(' ').len();
    if leading != indent {
        return None;
    }
    let rest = &line[indent..];
    if let Some(value) = rest.strip_prefix("if:") {
        return Some(value.trim().to_string());
    }
    for key in ["\"if\":", "'if':"] {
        if let Some(value) = rest.strip_prefix(key) {
            return Some(format!("{key} {}", value.trim()));
        }
    }
    None
}

/// ステップ本文（`split_steps` の 1 要素）から、ステップ単位の `if:` の値を
/// すべて集める。先頭行が `- if: ...` の形（`- ` の直後のキー）と、ステップ
/// 本文のキー（インデント 8）の両方を拾う。`run: |` の中身（インデント 10
/// 以上）は対象にしない。
fn step_if_values(step: &str) -> Vec<String> {
    let mut values = Vec::new();
    for (i, line) in step.lines().enumerate() {
        if i == 0 {
            if let Some(rest) = line.strip_prefix("      - ") {
                if let Some(v) = if_value_at_indent(rest, 0) {
                    values.push(v);
                }
            }
            continue;
        }
        if let Some(v) = if_value_at_indent(line, 8) {
            values.push(v);
        }
    }
    values
}

/// `fw gate` 自己適用の 3 ジョブの実行条件を検証する純粋関数（ファイル I/O
/// なし）。
///
/// - 3 ジョブともジョブ単位の `if:`（インデント 4）を持たない（ジョブを
///   skipped にすると必須 context と `ci-complete` の skipped の許容に響く）。
/// - 各ジョブの本体 step（`-- gate --project .` を含む step）はちょうど 1 つ。
/// - `gate-self-apply-test` の本体 step は `if:` をちょうど 1 つ持ち、その値は
///   `GATE_TEST_BODY_STEP_IF` と完全一致する。
/// - それ以外の step（3 ジョブの前置の step、`gate-self-apply`・
///   `gate-self-apply-lint-wasm32` の本体 step）は `if:` を持たない。
fn check_gate_self_apply_step_conditions(ci_contents: &str) -> Result<(), String> {
    let jobs = split_top_level_jobs(jobs_section(ci_contents));
    let mut errors = Vec::new();
    for (job_name, require_pr_skip) in GATE_SELF_APPLY_JOBS {
        let Some((_, block)) = jobs.iter().find(|(name, _)| name == job_name) else {
            errors.push(format!("ジョブ `{job_name}` が見つからない"));
            continue;
        };
        for line in block.lines() {
            if let Some(v) = if_value_at_indent(line, 4) {
                errors.push(format!(
                    "`{job_name}` がジョブ単位の `if:` を持つ（step の `if:` だけを使う）: {v}"
                ));
            }
        }
        let block_with_lead = format!("\n{block}");
        let steps = split_steps(&block_with_lead);
        let body_count = steps
            .iter()
            .filter(|step| step.contains("-- gate --project ."))
            .count();
        if body_count != 1 {
            errors.push(format!(
                "`{job_name}` の本体 step（`-- gate --project .` を含む step）が \
                 1 つではない: {body_count} 件"
            ));
        }
        for step in &steps {
            let first_line = step.lines().next().unwrap_or("").trim();
            let is_body = step.contains("-- gate --project .");
            let values = step_if_values(step);
            if is_body && require_pr_skip {
                if values.len() != 1 || values[0] != GATE_TEST_BODY_STEP_IF {
                    errors.push(format!(
                        "`{job_name}` の本体 step の `if:` は \
                         `{GATE_TEST_BODY_STEP_IF}` ちょうど 1 つでなければならない\
                         （pull_request 以外の run で省かない）: {values:?}（{first_line}）"
                    ));
                }
            } else if !values.is_empty() {
                errors.push(format!(
                    "`{job_name}` の step が `if:` を持つ（PR で省いてよいのは \
                     gate-self-apply-test の本体 step だけ）: {values:?}（{first_line}）"
                ));
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

/// 2026-11-30（Fandhe-AI/actions#227 の置き換え）: ci.yml の `fw gate` 自己適用の 3 ジョブのうち、
/// PR で省くのが `gate-self-apply-test` の本体 step だけで、その条件が
/// `github.event_name != 'pull_request'` ちょうどであることを検証する。
#[test]
fn ci_workflow_gate_self_apply_only_test_body_step_skips_on_pull_request() {
    let ci_contents = read_ci_workflow();
    if let Err(msg) = check_gate_self_apply_step_conditions(&ci_contents) {
        panic!("{msg}");
    }
}

/// `gate-self-apply-test` の本体 step を PR で省く代わりに、同じテストを PR でも
/// 実行する置き換え先の step（Fandhe-AI/actions#227 の「同じ検査項目を網羅する
/// 置き換え」、AGENTS.md「PR で検査を省く例外」(3)）。`(ジョブ, step の識別行)`
/// の組で、識別行は step 内の行（前後の空白を除く）と完全一致で探す。
const GATE_TEST_REPLACEMENT_STEPS: [(&str, &str); 5] = [
    (
        "test",
        "run: cargo test --workspace --exclude fandhe-frontend-docs-site --locked",
    ),
    ("test", "- name: XSS regression tests (REQ-1)"),
    (
        "test",
        "run: cargo test -p fandhe-frontend-pre-styled-ui --features motion --locked",
    ),
    (
        "test-docs-site",
        "run: cargo test -p fandhe-frontend-docs-site --locked",
    ),
    (
        "dist-server-embedded-mode",
        "run: cargo test -p fandhe-frontend-dist-server --locked",
    ),
];

/// 置き換え先のジョブのうち、ジョブの `env:` に `FANDHE_FRONTEND_WASM_BUILD: "0"`
/// を要求するもの。`fw gate` の `test` チェックと同じ実行構成で、既定 feature の
/// dist-server のテストを PR でも実行するため。
const GATE_TEST_REPLACEMENT_WASM_BUILD_OFF_JOB: &str = "dist-server-embedded-mode";

/// `line` が、インデント `indent` ちょうどの `continue-on-error` キー（クォート
/// 付きを含む）かを判定する。
fn is_continue_on_error_at_indent(line: &str, indent: usize) -> bool {
    let leading = line.len() - line.trim_start_matches(' ').len();
    if leading != indent {
        return false;
    }
    let rest = &line[indent..];
    [
        "continue-on-error:",
        "\"continue-on-error\":",
        "'continue-on-error':",
    ]
    .iter()
    .any(|key| rest.starts_with(key))
}

/// 置き換え先の step が弱められていないことを検証する純粋関数（ファイル I/O
/// なし）。
///
/// - 置き換え先のジョブ（`test`・`test-docs-site`・`dist-server-embedded-mode`）は
///   ジョブ単位の `if:`・`continue-on-error:`（インデント 4）を持たない。
/// - `GATE_TEST_REPLACEMENT_STEPS` の各 step はちょうど 1 つ存在し、step の
///   `if:`・`continue-on-error:` を持たない（PR で changed-paths の skip を付ける
///   変更もここで止まる。skip は step の `if:` で書くため）。
/// - `dist-server-embedded-mode` のジョブの `env:` は
///   `FANDHE_FRONTEND_WASM_BUILD: "0"` を持つ（`test` チェックと同じ実行構成）。
fn check_gate_test_replacement_steps(ci_contents: &str) -> Result<(), String> {
    let jobs = split_top_level_jobs(jobs_section(ci_contents));
    let mut errors = Vec::new();
    let mut checked_jobs: Vec<&str> = Vec::new();
    for (job_name, marker) in GATE_TEST_REPLACEMENT_STEPS {
        let Some((_, block)) = jobs.iter().find(|(name, _)| name == job_name) else {
            errors.push(format!("ジョブ `{job_name}` が見つからない"));
            continue;
        };
        if !checked_jobs.contains(&job_name) {
            checked_jobs.push(job_name);
            for line in block.lines() {
                if let Some(v) = if_value_at_indent(line, 4) {
                    errors.push(format!(
                        "置き換え先のジョブ `{job_name}` がジョブ単位の `if:` を持つ: {v}"
                    ));
                }
                if is_continue_on_error_at_indent(line, 4) {
                    errors.push(format!(
                        "置き換え先のジョブ `{job_name}` がジョブ単位の \
                         `continue-on-error:` を持つ"
                    ));
                }
            }
        }
        let block_with_lead = format!("\n{block}");
        let steps = split_steps(&block_with_lead);
        let matched: Vec<&&str> = steps
            .iter()
            .filter(|step| step.lines().any(|l| l.trim() == marker))
            .collect();
        if matched.len() != 1 {
            errors.push(format!(
                "`{job_name}` の置き換え先の step（`{marker}`）が 1 つではない: {} 件",
                matched.len()
            ));
            continue;
        }
        let step = matched[0];
        let values = step_if_values(step);
        if !values.is_empty() {
            errors.push(format!(
                "`{job_name}` の置き換え先の step（`{marker}`）が `if:` を持つ: {values:?}"
            ));
        }
        let has_coe = step.lines().enumerate().any(|(i, line)| {
            if i == 0 {
                line.strip_prefix("      - ")
                    .is_some_and(|rest| is_continue_on_error_at_indent(rest, 0))
            } else {
                is_continue_on_error_at_indent(line, 8)
            }
        });
        if has_coe {
            errors.push(format!(
                "`{job_name}` の置き換え先の step（`{marker}`）が `continue-on-error:` を持つ"
            ));
        }
    }
    match jobs
        .iter()
        .find(|(name, _)| name == GATE_TEST_REPLACEMENT_WASM_BUILD_OFF_JOB)
    {
        Some((_, block)) => {
            let env_pos = block.lines().position(|l| l == "    env:");
            let has_off = env_pos.is_some_and(|pos| {
                block
                    .lines()
                    .skip(pos + 1)
                    .take_while(|l| l.starts_with("      ") || l.trim().is_empty())
                    .any(|l| l.trim() == "FANDHE_FRONTEND_WASM_BUILD: \"0\"")
            });
            if !has_off {
                errors.push(format!(
                    "`{GATE_TEST_REPLACEMENT_WASM_BUILD_OFF_JOB}` のジョブの `env:` に \
                     `FANDHE_FRONTEND_WASM_BUILD: \"0\"` が無い（`fw gate` の `test` \
                     チェックと同じ実行構成で dist-server をテストする）"
                ));
            }
        }
        None => errors.push(format!(
            "ジョブ `{GATE_TEST_REPLACEMENT_WASM_BUILD_OFF_JOB}` が見つからない"
        )),
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

/// ci.yml の `gate-self-apply-test` の本体 step を PR で省く代わりの step が、
/// PR でも必ず実行される形のまま残っていることを検証する。
#[test]
fn ci_workflow_gate_test_replacement_steps_always_run() {
    let ci_contents = read_ci_workflow();
    if let Err(msg) = check_gate_test_replacement_steps(&ci_contents) {
        panic!("{msg}");
    }
}

// ---------------------------------------------------------------------
// イシュー #1226: actions/cache 導入を先取りする fail-closed 契約
//
// 現時点（`actions/cache` 未導入）ではいずれの新契約も対象ジョブ 0 件で
// vacuous に PASS するが、Phase 2 以降のキャッシュ導入 PR がガードステップの
// 付与・順序・対象パスの一致を怠ると即座に FAIL する。
// ---------------------------------------------------------------------

/// ステップ本文が `actions/cache` 系アクション（`actions/cache` 本体・
/// `actions/cache/restore`・`actions/cache/save` のいずれか）を使用する
/// `uses:` 行を持つかを判定する。
///
/// `uses:` 行の直前に `- `（ステップ境界マーカー）が付く nameless 形式
/// （`name:` を持たず `- uses: actions/cache@...` から始まるステップ定義。
/// GitHub 公式の cache 利用例が用いる書き方）にも対応するため、行頭の
/// `- ` プレフィックスを剥がしてから `uses:` を判定する（イシュー #1226
/// Bugbot 指摘 High: 旧実装は `l.trim_start().starts_with("uses:")` のみで、
/// nameless 形式の 1 行目 `- uses: ...` は `-` が残るため一致せず、
/// target キャッシュ導入が本契約を素通りする vacuous PASS を招いていた）。
fn step_uses_actions_cache(step: &str) -> bool {
    step.lines().any(|l| {
        let trimmed = l.trim_start();
        let trimmed = trimmed.strip_prefix("- ").unwrap_or(trimmed).trim_start();
        let Some(rest) = trimmed.strip_prefix("uses:") else {
            return false;
        };
        rest.trim().contains("actions/cache")
    })
}

/// `actions/cache/save`（復元を一切行わない書き込み専用アクション）を
/// 使用する `uses:` 行を持つかを判定する。`step_uses_actions_cache` と同じ
/// nameless 形式対応の抽出ロジックを共有する。
///
/// `check_ci_jobs_caching_target_have_guard` の「キャッシュ復元ステップより
/// 後段にガードを置く」順序契約は、復元を伴うステップ（`actions/cache` 本体・
/// `actions/cache/restore`）にのみ適用すべきである。save 専用ステップは
/// 復元を行わないため、その直後にもガードを要求すると「restore → guard →
/// build → save」という正しく汚染除去済みの構成まで偽陽性で FAIL させて
/// しまう（イシュー #1226 Bugbot 指摘 Medium）。`check_release_jobs_must_not_cache_target`
/// 側は `step_uses_actions_cache`（save 含む）をそのまま使い続ける（save
/// 専用ステップで target をキャッシュする行為自体は release.yml の隔離設計と
/// 矛盾するため、検出対象から除外しない）。
fn step_is_cache_save_only(step: &str) -> bool {
    step.lines().any(|l| {
        let trimmed = l.trim_start();
        let trimmed = trimmed.strip_prefix("- ").unwrap_or(trimmed).trim_start();
        let Some(rest) = trimmed.strip_prefix("uses:") else {
            return false;
        };
        rest.trim().contains("actions/cache/save")
    })
}

/// `actions/cache` ステップが復元する「target 系ディレクトリ」の参照形を
/// 表す。ガード側が削除対象とする参照（環境変数名またはリテラルパス）と
/// 突き合わせるために区別する（イシュー #1226 finding 1）。
#[derive(Debug, Clone, PartialEq, Eq)]
enum CacheTargetRef {
    /// `${{ env.CARGO_TARGET_DIR }}` 等、環境変数参照経由。値は変数名
    /// （例: `"CARGO_TARGET_DIR"`）。
    EnvVar(String),
    /// `target/` 等、環境変数を介さないリテラルパス。値は末尾 `/` を
    /// 除いたトークン（例: `"target"`）。
    Literal(String),
}

/// GitHub Actions 式 `${{ env.NAME }}` またはシェル風変数参照 `$NAME` /
/// `${NAME}` から変数名を抽出する。
fn extract_env_var_name(text: &str) -> Option<String> {
    if let Some(idx) = text.find("env.") {
        let rest = &text[idx + 4..];
        let name: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if !name.is_empty() {
            return Some(name);
        }
    }
    if let Some(idx) = text.find('$') {
        let rest = &text[idx + 1..];
        let rest = rest.strip_prefix('{').unwrap_or(rest);
        let name: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if !name.is_empty() {
            return Some(name);
        }
    }
    None
}

/// 1 行の `path:` 値（または block scalar の 1 要素）が target 系ディレクトリを
/// 指しているかを判定し、指していれば参照形を返す。
///
/// 大小文字を区別しない（イシュー #1226 finding 3）: `${{ env.CARGO_TARGET_DIR }}`
/// のような自然な env 参照形は `target` という語が `CARGO_TARGET_DIR` の一部と
/// して**大文字でのみ**現れるため、大文字小文字を区別する部分文字列一致では
/// 見逃す。このヒューリスティックは意図的に over-detect 側へ倒す
/// （fail-closed）: 誤検知の代償はガード要求 1 件だが、見逃しの代償は
/// キャッシュ経由の flaky 再発であるため。
fn target_ref_in_line(line: &str) -> Option<CacheTargetRef> {
    let trimmed = line.trim();
    if !trimmed.to_lowercase().contains("target") {
        return None;
    }
    if let Some(name) = extract_env_var_name(trimmed) {
        return Some(CacheTargetRef::EnvVar(name));
    }
    // YAML の `path: "target/"` のようなクォート付きリテラルにも対応する
    // （イシュー #1226 Bugbot 指摘 Medium）: クォートを剥がさずに
    // `trim_end_matches('/')` すると、末尾がクォート文字（`"target/"` の
    // 最終文字は `/` ではなく `"`）のため何も除去されず `"target/"` の
    // ままトークン化されてしまう。一方 `guard_deleted_path_prefixes` が
    // 抽出するパスプレフィックスはクォートで囲まれた**内側**の文字列
    // （クォート自体を含まない）であるため、クォート付きリテラルは
    // `guard_step_covers_target_ref` の完全一致比較で常に不一致となり、
    // 正しくカバーしているガードでも「カバーしていない」と誤判定していた。
    let unquoted = trimmed.trim_matches(|c| c == '"' || c == '\'');
    Some(CacheTargetRef::Literal(
        unquoted.trim_end_matches('/').to_string(),
    ))
}

/// `actions/cache` ステップの `path:` 値（単一行・複数行ブロックスカラーの
/// いずれも対応）から target 系ディレクトリの参照形を抽出する。
///
/// `path:` キーと同じかそれより浅いインデントの次の行（典型的には兄弟キー
/// `key:`）に到達したところで走査を打ち切る（YAML の `with:` ブロック内で
/// `path:` の値だけを見るための簡易境界判定。フルパーサは導入しない
/// REQ-3 方針に従う）。
fn cache_step_target_reference(step: &str) -> Option<CacheTargetRef> {
    let mut in_path = false;
    let mut path_indent = 0usize;
    for line in step.lines() {
        let indent = line.len() - line.trim_start().len();
        let trimmed = line.trim();
        if !in_path {
            if let Some(rest) = trimmed.strip_prefix("path:") {
                in_path = true;
                path_indent = indent;
                if let Some(r) = target_ref_in_line(rest) {
                    return Some(r);
                }
            }
            continue;
        }
        if trimmed.is_empty() {
            continue;
        }
        if indent <= path_indent {
            // path: と同じかそれより浅いインデント＝兄弟キー（key: 等）に到達。
            break;
        }
        if let Some(r) = target_ref_in_line(trimmed) {
            return Some(r);
        }
    }
    None
}

/// `actions/cache` ステップの `path:` 値が target という語を含むかを判定する
/// （`cache_step_target_reference` の bool ラッパー。既存呼び出し箇所との
/// 互換のため残す）。
fn cache_step_path_contains_target(step: &str) -> bool {
    cache_step_target_reference(step).is_some()
}

/// ガードステップ（`run:` ブロック中の `rm -f` 対象）が削除しているファイル
/// パスの「ルートディレクトリ部分」（`/debug/deps/` より前の部分）を抽出する。
///
/// 例: `"${CARGO_TARGET_DIR}/debug/deps/libfandhe_frontend_wasm_thin.rlib" \`
/// → `"${CARGO_TARGET_DIR}"`。この抽出結果を `CacheTargetRef` と突き合わせる
/// ことで、「ガードは存在するが実際には別ディレクトリを掃除している」
/// （イシュー #1226 finding 1）を検知する。
///
/// 各行中の**クォート囲みトークンをすべて**走査する（行頭がクォートである
/// ことは要求しない）。既存 ci.yml のガードは 1 行 1 パスの継続行形式
/// （`"…" \`）だが、`rm -f "a" "b" "c"` のように複数パスを 1 行へまとめる
/// 書き方でも見逃さないようにするため（行頭限定の実装だと、そのような
/// 単一行ガードは「削除対象なし」と誤判定され、実際には正しいガードが
/// 本契約を FAIL してしまう vacuous-FAIL の温床になる）。
fn guard_deleted_path_prefixes(guard_step: &str) -> Vec<String> {
    let mut prefixes = Vec::new();
    for line in guard_step.lines() {
        // `line.split('"')` は「クォート外, クォート内, クォート外, クォート内, ...」
        // の順で交互にフィールドを返す。先頭（クォート外）を読み捨てたのち、
        // 交互に「クォート内トークン・クォート外テキスト」を消費する。
        let mut fields = line.split('"');
        let _ = fields.next();
        while let Some(quoted) = fields.next() {
            if quoted.ends_with(".rlib") || quoted.ends_with(".so") || quoted.ends_with(".d") {
                if let Some(prefix) = quoted.split("/debug/deps/").next() {
                    prefixes.push(prefix.to_string());
                }
            }
            let _ = fields.next();
        }
    }
    prefixes
}

/// ガードステップが `target_ref` と同じディレクトリを削除対象としているかを
/// 判定する。環境変数参照は変数名の完全一致、リテラルパスはトークンの完全
/// 一致で照合する（単純な部分文字列一致にすると `CARGO_TARGET_DIR` という
/// 変数名自体が小文字化後に `target` を含んでしまい、リテラル `target/` との
/// 誤マッチを生む。イシュー #1226 finding 1 の再発防止のため完全一致に
/// 限定する）。
fn guard_step_covers_target_ref(guard_step: &str, target_ref: &CacheTargetRef) -> bool {
    let prefixes = guard_deleted_path_prefixes(guard_step);
    match target_ref {
        CacheTargetRef::EnvVar(name) => {
            let braced = format!("${{{name}}}");
            let bare = format!("${name}");
            prefixes.iter().any(|p| p == &braced || p == &bare)
        }
        CacheTargetRef::Literal(token) => prefixes.iter().any(|p| p == token),
    }
}

/// ci.yml 相当の内容を受け取り、「`target` をキャッシュする `actions/cache`
/// ステップを持つジョブは、そのステップより**後段**に、**同じ参照先**を
/// 削除する #1192 ガードステップ（`step_is_guard_step`）を持つ」契約を
/// 検証する。
///
/// 順序を見る理由（イシュー #1226 finding 2）: `actions/cache` の復元は
/// そのステップの実行時に起きるため、それより前段のガードは復元後に
/// 持ち込まれた汚染 rlib を除去できない。対象先を見る理由（finding 1）:
/// ガードステップが存在してもキャッシュと異なるディレクトリ（例:
/// 環境変数未設定時の既定 `target/`）を掃除しているだけでは無意味な
/// no-op になり得る。`docs/ci/hosted-runner-migration.md` §3.3 の
/// ジョブ系統分離を補完する。
///
/// 一致したガードステップには `check_guard_step_completeness`（3 クレート
/// 網羅・`rm -rf` 不使用）も適用する。完全性チェックを既知 5 ジョブ
/// （`check_job_has_guard_step`）専用のままにしておくと、Phase 2 で新設
/// されるキャッシュ利用ジョブが「ステップ名はガードマーカーと一致するが
/// 1 種類しか削除しない」不完全なガードでも本契約をすり抜けてしまう
/// （同種の vacuous PASS の再発、イシュー #1226 レビュー追補）。
fn check_ci_jobs_caching_target_have_guard(contents: &str) -> Result<(), String> {
    let jobs = split_top_level_jobs(jobs_section(contents));
    for (name, block) in &jobs {
        let steps = split_steps(block);
        let cache_targets: Vec<(usize, CacheTargetRef)> = steps
            .iter()
            .enumerate()
            // `actions/cache/save`（復元を行わない書き込み専用アクション）は
            // 除外する。本契約の「ガードはキャッシュ復元ステップより後段に
            // 置く」順序要求は復元を伴うステップにのみ意味があり、save 専用
            // ステップの後段にまでガードを要求すると「restore → guard →
            // build → save」という正しい構成を偽陽性で FAIL させてしまう
            // （イシュー #1226 Bugbot 指摘 Medium）。
            .filter(|(_, step)| step_uses_actions_cache(step) && !step_is_cache_save_only(step))
            .filter_map(|(idx, step)| cache_step_target_reference(step).map(|r| (idx, r)))
            .collect();
        for (cache_idx, target_ref) in &cache_targets {
            let matched_guard = steps
                .iter()
                .enumerate()
                .skip(cache_idx + 1)
                .find(|(_, step)| {
                    step_is_guard_step(step) && guard_step_covers_target_ref(step, target_ref)
                })
                .map(|(_, step)| *step);
            let Some(guard_step) = matched_guard else {
                return Err(format!(
                    "ci.yml の `{name}` ジョブが target を含む actions/cache ステップを持つが、\
                     それより後段に、同じ参照先（環境変数名またはパス）を削除するイシュー #1192 \
                     のガードステップが見つからない。actions/cache のキャッシュ復元はそのステップ \
                     実行時に起きるため、ガードはキャッシュ復元より後の順序に置き、かつ復元される \
                     ディレクトリと同じ参照を削除対象にすること（イシュー #1226、\
                     docs/ci/hosted-runner-migration.md §3.3 参照）"
                ));
            };
            check_guard_step_completeness(guard_step, &format!("ci.yml の `{name}` ジョブ"))?;
        }
    }
    Ok(())
}

/// release.yml 相当の内容を受け取り、「いかなるジョブも `target` を
/// `actions/cache` でキャッシュしない」契約を検証する（`~/.cargo/registry`
/// 等の非 target キャッシュは許容）。
///
/// release.yml の検証ビルド（`build`/`verify`/`publish`）は専用 `CARGO_TARGET_DIR`
/// （`RUNNER_TEMP` 配下）で隔離される設計（イシュー #1192 根本対策）であり、
/// ワークスペース `target` のキャッシュ復元は隔離の意図と矛盾し、かつ
/// 汚染 rlib の供給源になり得る（`docs/ci/hosted-runner-migration.md` §3.3）。
fn check_release_jobs_must_not_cache_target(contents: &str) -> Result<(), String> {
    let jobs = split_top_level_jobs(jobs_section(contents));
    for (name, block) in &jobs {
        for step in split_steps(block) {
            if step_uses_actions_cache(step) && cache_step_path_contains_target(step) {
                return Err(format!(
                    "release.yml の `{name}` ジョブが target ディレクトリを actions/cache で \
                     キャッシュしている。release.yml の検証ビルドは専用 CARGO_TARGET_DIR \
                     （RUNNER_TEMP 配下）で隔離される設計（イシュー #1192 根本対策）であり、\
                     ワークスペース target のキャッシュ復元は隔離の意図と矛盾し汚染 rlib の \
                     供給源になり得る（イシュー #1226、docs/ci/hosted-runner-migration.md §3.3）。\
                     ~/.cargo/registry 等の非 target キャッシュは許容される"
                ));
            }
        }
    }
    Ok(())
}

#[test]
fn ci_workflow_jobs_caching_target_must_have_guard_step() {
    let contents = read_ci_workflow();
    if let Err(msg) = check_ci_jobs_caching_target_have_guard(&contents) {
        panic!("{msg}");
    }
}

#[test]
fn release_workflow_must_not_cache_target_dir() {
    let contents = read_release_workflow();
    if let Err(msg) = check_release_jobs_must_not_cache_target(&contents) {
        panic!("{msg}");
    }
}

// ---------------------------------------------------------------------
// フィクスチャ単体テスト: 上記判定関数が PASS/FAIL 双方向で意図どおりに
// 動くことを、実ワークフローを変異させずインライン YAML 断片で確認する。
// ---------------------------------------------------------------------

#[cfg(test)]
mod fixture_tests {
    use super::*;

    // -------------------------------------------------------------
    // イシュー #2306: check_gate_only_coverage のフィクスチャテスト
    // -------------------------------------------------------------

    const FIXTURE_GATE_SOURCE_7_CHECKS: &str = "const CHECK_NAMES: [&str; 7] = [\n    \"type_check\",\n    \"default_escape_check\",\n    \"url_validation_check\",\n    \"lint\",\n    \"lint_wasm32\",\n    \"test\",\n    \"policy\",\n];\n";

    fn fixture_ci_three_jobs_full_coverage() -> String {
        "\njobs:\n  gate-self-apply:\n    steps:\n      - name: gate\n        run: |\n          if cargo run -p fandhe-frontend-cli --locked -- gate --project . --only type_check,default_escape_check,url_validation_check,lint,policy | tee gate-report.json; then\n            exit 0\n          fi\n  gate-self-apply-lint-wasm32:\n    steps:\n      - name: gate\n        run: |\n          if cargo run -p fandhe-frontend-cli --locked -- gate --project . --only lint_wasm32 | tee gate-report.json; then\n            exit 0\n          fi\n  gate-self-apply-test:\n    steps:\n      - name: gate\n        run: |\n          if cargo run -p fandhe-frontend-cli --locked -- gate --project . --only test | tee gate-report.json; then\n            exit 0\n          fi\n".to_string()
    }

    /// (2306-a) 3 ジョブが 7 チェックを過不足なく分担していれば PASS する。
    #[test]
    fn fixture_gate_only_coverage_full_split_passes() {
        let ci = fixture_ci_three_jobs_full_coverage();
        assert!(check_gate_only_coverage(&ci, FIXTURE_GATE_SOURCE_7_CHECKS).is_ok());
    }

    /// (2306-b) 1 チェック（`policy`）が CI 側のどの `--only` にも含まれて
    /// いない場合は FAIL する（CI からの脱落を検知）。
    #[test]
    fn fixture_gate_only_coverage_missing_check_fails() {
        let ci = fixture_ci_three_jobs_full_coverage().replace(",policy", "");
        let err = check_gate_only_coverage(&ci, FIXTURE_GATE_SOURCE_7_CHECKS).unwrap_err();
        assert!(
            err.contains("policy"),
            "エラーメッセージに欠落チェック名が含まれるべき: {err}"
        );
    }

    /// (2306-c) 同じチェック（`test`）が 2 ジョブの `--only` に重複して
    /// 含まれている場合は FAIL する（論理積の前提である「相互排他な分担」
    /// が崩れているため）。
    #[test]
    fn fixture_gate_only_coverage_duplicate_check_fails() {
        let ci = fixture_ci_three_jobs_full_coverage()
            .replace("--only lint_wasm32 |", "--only lint_wasm32,test |");
        let err = check_gate_only_coverage(&ci, FIXTURE_GATE_SOURCE_7_CHECKS).unwrap_err();
        assert!(
            err.contains("test"),
            "エラーメッセージに重複チェック名が含まれるべき: {err}"
        );
    }

    /// (2306-d) `--only` を伴わない `gate --project .` 呼び出しが混在して
    /// いる場合は FAIL する（フル実行経路の意図しない残置を検知）。
    #[test]
    fn fixture_gate_only_coverage_full_run_without_only_fails() {
        let ci = format!(
            "{}\n  extra:\n    steps:\n      - name: gate\n        run: cargo run -p fandhe-frontend-cli --locked -- gate --project . | tee gate-report.json\n",
            fixture_ci_three_jobs_full_coverage()
        );
        let err = check_gate_only_coverage(&ci, FIXTURE_GATE_SOURCE_7_CHECKS).unwrap_err();
        assert!(
            err.contains("--only"),
            "エラーメッセージが `--only` 欠落を指摘すべき: {err}"
        );
    }

    /// (2306-e) CHECK_NAMES に存在しない未知のチェック名が `--only` に
    /// 含まれている場合は FAIL する。
    #[test]
    fn fixture_gate_only_coverage_unknown_check_fails() {
        let ci = fixture_ci_three_jobs_full_coverage()
            .replace("--only test |", "--only test,bogus_check |");
        let err = check_gate_only_coverage(&ci, FIXTURE_GATE_SOURCE_7_CHECKS).unwrap_err();
        assert!(
            err.contains("bogus_check"),
            "エラーメッセージに未知チェック名が含まれるべき: {err}"
        );
    }

    /// (2306-f) `extract_check_names_from_gate_source` は実 gate.rs 形式
    /// （型注釈込みの `[&str; N]`）から 7 チェックを順序通り抽出できる。
    #[test]
    fn fixture_extract_check_names_parses_real_shape() {
        let names = extract_check_names_from_gate_source(FIXTURE_GATE_SOURCE_7_CHECKS).unwrap();
        assert_eq!(
            names,
            vec![
                "type_check",
                "default_escape_check",
                "url_validation_check",
                "lint",
                "lint_wasm32",
                "test",
                "policy",
            ]
        );
    }

    const NO_CACHE: &str = "\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - name: Checkout\n        uses: actions/checkout@v4\n      - name: Build\n        run: cargo build\n";

    /// ガードステップの実体（3 クレート分の rm -f）を持つ共通ブロック。
    /// 実 ci.yml のガードステップと同じ `${CARGO_TARGET_DIR}/debug/deps/...`
    /// 参照形を使う。
    const GUARD_STEP_YAML: &str = "      - name: \"guard: 共有 CARGO_TARGET_DIR の無ハッシュ cdylib rlib を除去（イシュー #1192）\"\n        run: |\n          set -euo pipefail\n          if [ -n \"${CARGO_TARGET_DIR:-}\" ] && [ -d \"${CARGO_TARGET_DIR}/debug/deps\" ]; then\n            rm -f \\\n              \"${CARGO_TARGET_DIR}/debug/deps/libfandhe_frontend_wasm_thin.rlib\" \\\n              \"${CARGO_TARGET_DIR}/debug/deps/libfandhe_frontend_wasm_thin.so\" \\\n              \"${CARGO_TARGET_DIR}/debug/deps/fandhe_frontend_wasm_thin.d\" \\\n              \"${CARGO_TARGET_DIR}/debug/deps/libfandhe_frontend_wasm_full.rlib\" \\\n              \"${CARGO_TARGET_DIR}/debug/deps/libfandhe_frontend_wasm_full.so\" \\\n              \"${CARGO_TARGET_DIR}/debug/deps/fandhe_frontend_wasm_full.d\" \\\n              \"${CARGO_TARGET_DIR}/debug/deps/libfandhe_frontend_wasm_client.rlib\" \\\n              \"${CARGO_TARGET_DIR}/debug/deps/libfandhe_frontend_wasm_client.so\" \\\n              \"${CARGO_TARGET_DIR}/debug/deps/fandhe_frontend_wasm_client.d\"\n          fi\n";

    const CACHE_STEP_ENV_VAR_FORM: &str = "      - name: Cache cargo target\n        uses: actions/cache@v4\n        with:\n          path: |\n            ~/.cargo/registry\n            ${{ env.CARGO_TARGET_DIR }}\n          key: cargo-${{ hashFiles('**/Cargo.lock') }}\n";

    const CACHE_STEP_LITERAL_TARGET: &str = "      - name: Cache cargo target\n        uses: actions/cache@v4\n        with:\n          path: |\n            ~/.cargo/registry\n            target/\n          key: cargo-${{ hashFiles('**/Cargo.lock') }}\n";

    /// キャッシュ（env var 形）→ ガード（同一変数を削除）の順。唯一の
    /// 正常系: 復元後にガードが走り、かつ同じディレクトリを掃除する。
    fn target_cache_with_guard_after() -> String {
        format!("\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n{CACHE_STEP_ENV_VAR_FORM}{GUARD_STEP_YAML}")
    }

    /// ガード（キャッシュより前段）→ キャッシュの順。ガードはキャッシュ
    /// 復元後の汚染を除去できないため FAIL する必要がある
    /// （イシュー #1226 finding 2）。
    fn target_cache_with_guard_before_only() -> String {
        format!("\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n{GUARD_STEP_YAML}{CACHE_STEP_ENV_VAR_FORM}")
    }

    const TARGET_CACHE_WITHOUT_GUARD: &str = "\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - name: Cache cargo target\n        uses: actions/cache@v4\n        with:\n          path: |\n            ~/.cargo/registry\n            target/\n          key: cargo-${{ hashFiles('**/Cargo.lock') }}\n";

    /// `GUARD_STEP_YAML` と等価な削除内容を、継続行ではなく単一行の
    /// `rm -f "a" "b" "c"` 形式で書いたガードステップ。`guard_deleted_path_prefixes`
    /// が行頭クォート限定だと「削除対象なし」と誤判定し、正しいガードを
    /// 本契約が FAIL させてしまう vacuous-FAIL を防止できているかを確認する
    /// （advisor 指摘: 1 行 `rm -f` 形式のフォーマット依存を潰す）。
    const GUARD_STEP_SINGLE_LINE_YAML: &str = "      - name: \"guard: 共有 CARGO_TARGET_DIR の無ハッシュ cdylib rlib を除去（イシュー #1192）\"\n        run: rm -f \"${CARGO_TARGET_DIR}/debug/deps/libfandhe_frontend_wasm_thin.rlib\" \"${CARGO_TARGET_DIR}/debug/deps/libfandhe_frontend_wasm_full.rlib\" \"${CARGO_TARGET_DIR}/debug/deps/libfandhe_frontend_wasm_client.rlib\"\n";

    /// 3 クレートのうち 1 種類（wasm_thin）しか削除しない不完全なガード。
    /// ステップ名・順序・参照先はすべて正しいため、完全性チェック
    /// （`check_guard_step_completeness`）が本契約側にも適用されていないと
    /// すり抜けてしまう（イシュー #1226 レビュー追補）。
    const GUARD_STEP_PARTIAL_YAML: &str = "      - name: \"guard: 共有 CARGO_TARGET_DIR の無ハッシュ cdylib rlib を除去（イシュー #1192）\"\n        run: rm -f \"${CARGO_TARGET_DIR}/debug/deps/libfandhe_frontend_wasm_thin.rlib\"\n";

    const REGISTRY_ONLY_CACHE: &str = "\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - name: Cache cargo registry\n        uses: actions/cache@v4\n        with:\n          path: ~/.cargo/registry\n          key: cargo-registry-${{ hashFiles('**/Cargo.lock') }}\n";

    // (a) キャッシュなし → ci/release ともに PASS
    #[test]
    fn fixture_no_cache_passes_both_contracts() {
        assert!(check_ci_jobs_caching_target_have_guard(NO_CACHE).is_ok());
        assert!(check_release_jobs_must_not_cache_target(NO_CACHE).is_ok());
    }

    // (b) target キャッシュ（env var 形）+ ガードが後段にあり同一参照を
    //     削除 → ci contract は PASS。
    #[test]
    fn fixture_target_cache_with_guard_after_passes_ci_contract() {
        let yaml = target_cache_with_guard_after();
        assert!(check_ci_jobs_caching_target_have_guard(&yaml).is_ok());
    }

    // (c) target キャッシュ + ガードなし → ci contract は FAIL
    #[test]
    fn fixture_target_cache_without_guard_fails_ci_contract() {
        let result = check_ci_jobs_caching_target_have_guard(TARGET_CACHE_WITHOUT_GUARD);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("ガードステップ"));
    }

    // (c') ガードがキャッシュより前段にしかない → ci contract は FAIL
    //      （イシュー #1226 finding 2: 順序を無視した vacuous PASS の防止）。
    #[test]
    fn fixture_guard_before_cache_only_fails_ci_contract() {
        let yaml = target_cache_with_guard_before_only();
        let result = check_ci_jobs_caching_target_have_guard(&yaml);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("後段"));
    }

    // (c''') ガード本体が「1 行 rm -f "a" "b" "c"」形式でも、継続行形式と
    //        同様に PASS する（advisor 指摘: 行頭クォート限定の抽出だと
    //        正しいガードを誤って FAIL させる vacuous-FAIL の防止）。
    #[test]
    fn fixture_single_line_guard_form_passes_ci_contract() {
        let yaml = format!(
            "\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n{CACHE_STEP_ENV_VAR_FORM}{GUARD_STEP_SINGLE_LINE_YAML}"
        );
        assert!(check_ci_jobs_caching_target_have_guard(&yaml).is_ok());
    }

    // (c'''') ステップ名・順序・参照先はすべて正しいが 1 種類のクレートしか
    //         削除しない不完全なガード → ci contract は FAIL する（完全性
    //         チェックを本契約にも適用したことの確認、イシュー #1226
    //         レビュー追補）。
    #[test]
    fn fixture_partial_guard_fails_ci_contract() {
        let yaml = format!(
            "\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n{CACHE_STEP_ENV_VAR_FORM}{GUARD_STEP_PARTIAL_YAML}"
        );
        let result = check_ci_jobs_caching_target_have_guard(&yaml);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("含んでいない"));
    }

    // (c'') target をリテラルパス（`target/`）でキャッシュしているのに
    //       ガードが環境変数参照 `${CARGO_TARGET_DIR}` しか削除しない →
    //       実際には別ディレクトリを掃除しているだけで no-op のため
    //       ci contract は FAIL（イシュー #1226 finding 1）。
    #[test]
    fn fixture_literal_target_cache_with_env_var_guard_fails_ci_contract() {
        let yaml = format!(
            "\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n{CACHE_STEP_LITERAL_TARGET}{GUARD_STEP_YAML}"
        );
        let result = check_ci_jobs_caching_target_have_guard(&yaml);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("同じ参照先"));
    }

    // (d) registry のみキャッシュ → ci/release ともに PASS
    #[test]
    fn fixture_registry_only_cache_passes_both_contracts() {
        assert!(check_ci_jobs_caching_target_have_guard(REGISTRY_ONLY_CACHE).is_ok());
        assert!(check_release_jobs_must_not_cache_target(REGISTRY_ONLY_CACHE).is_ok());
    }

    // (e) release.yml で target をキャッシュ（ガード有無・順序に関わらず）
    //     → FAIL（release.yml はそもそも target キャッシュ自体を禁止する）。
    #[test]
    fn fixture_target_cache_fails_release_contract_regardless_of_guard() {
        let with_guard = target_cache_with_guard_after();
        assert!(check_release_jobs_must_not_cache_target(&with_guard).is_err());
        assert!(check_release_jobs_must_not_cache_target(TARGET_CACHE_WITHOUT_GUARD).is_err());
    }

    // (f) `path:` が `${{ env.CARGO_TARGET_DIR }}` のように `target` という
    //     語を大文字でしか含まない env 参照形でも検出できる
    //     （イシュー #1226 finding 3: 大小文字非依存ヒューリスティック）。
    #[test]
    fn fixture_env_var_form_cache_path_detected_case_insensitively() {
        assert!(cache_step_path_contains_target(CACHE_STEP_ENV_VAR_FORM));
        assert_eq!(
            cache_step_target_reference(CACHE_STEP_ENV_VAR_FORM),
            Some(CacheTargetRef::EnvVar("CARGO_TARGET_DIR".to_string()))
        );
    }

    // (f') 同 env 参照形でガードが存在しない場合は ci contract が FAIL する
    //      ことも合わせて確認する（検出漏れがないことの終端確認）。
    #[test]
    fn fixture_env_var_form_cache_without_guard_fails_ci_contract() {
        let yaml = format!(
            "\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n{CACHE_STEP_ENV_VAR_FORM}"
        );
        assert!(check_ci_jobs_caching_target_have_guard(&yaml).is_err());
    }

    // split_top_level_jobs / split_steps が複数ジョブ・複数ステップを
    // 正しく分離できることの確認（境界誤判定によるすり抜け防止）。
    #[test]
    fn fixture_multiple_jobs_are_isolated_from_each_other() {
        let multi = "\njobs:\n  clean:\n    steps:\n      - name: Checkout\n        uses: actions/checkout@v4\n  cached:\n    steps:\n      - name: Cache cargo target\n        uses: actions/cache@v4\n        with:\n          path: target/\n          key: k\n";
        // clean ジョブは target キャッシュを持たないためガード不要で全体 PASS
        // にはならない（cached ジョブがガードを欠くため FAIL する）ことを
        // 確認し、ジョブ間の走査が相互に独立していることを裏付ける。
        let result = check_ci_jobs_caching_target_have_guard(multi);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("`cached`"));
    }

    /// `CACHE_STEP_ENV_VAR_FORM` と同一パスを復元する nameless 形式
    /// （`name:` を持たず `- uses: actions/cache@...` から始まる）の
    /// cache ステップ。GitHub 公式の cache 利用例が用いる書き方
    /// （イシュー #1226 Bugbot 指摘 High）。
    const CACHE_STEP_NAMELESS: &str = "      - uses: actions/cache@v4\n        with:\n          path: |\n            ~/.cargo/registry\n            ${{ env.CARGO_TARGET_DIR }}\n          key: cargo-${{ hashFiles('**/Cargo.lock') }}\n";

    // (g) nameless 形式の cache ステップも検出され、ガードなしなら ci
    //     contract が FAIL する（イシュー #1226 Bugbot 指摘 High: 旧実装は
    //     `- uses:` の `-` を剥がさず判定していたため検知漏れだった）。
    #[test]
    fn fixture_nameless_cache_step_is_detected() {
        assert!(step_uses_actions_cache(CACHE_STEP_NAMELESS));
        let yaml = format!(
            "\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n{CACHE_STEP_NAMELESS}"
        );
        let result = check_ci_jobs_caching_target_have_guard(&yaml);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("ガードステップ"));
    }

    // (g') nameless 形式の cache ステップの後段にガードがあれば PASS する
    //      （検知漏れの修正が過検知（誤って FAIL させる）側へ倒れていない
    //      ことも合わせて確認する）。
    #[test]
    fn fixture_nameless_cache_step_with_guard_after_passes_ci_contract() {
        let yaml =
            format!("\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n{CACHE_STEP_NAMELESS}{GUARD_STEP_YAML}");
        assert!(check_ci_jobs_caching_target_have_guard(&yaml).is_ok());
    }

    /// `CACHE_STEP_ENV_VAR_FORM` と同一パスを対象にした `actions/cache/restore`
    /// （save を伴わない復元専用アクション）ステップ。
    const CACHE_STEP_RESTORE_ENV_VAR_FORM: &str = "      - name: Restore cargo target\n        uses: actions/cache/restore@v4\n        with:\n          path: |\n            ~/.cargo/registry\n            ${{ env.CARGO_TARGET_DIR }}\n          key: cargo-${{ hashFiles('**/Cargo.lock') }}\n";

    /// `CACHE_STEP_ENV_VAR_FORM` と同一パスを対象にした `actions/cache/save`
    /// （復元を伴わない書き込み専用アクション）ステップ。
    const CACHE_STEP_SAVE_ENV_VAR_FORM: &str = "      - name: Save cargo target\n        uses: actions/cache/save@v4\n        with:\n          path: |\n            ~/.cargo/registry\n            ${{ env.CARGO_TARGET_DIR }}\n          key: cargo-${{ hashFiles('**/Cargo.lock') }}\n";

    // (h) 「restore → guard → build → save」の正しい構成は ci contract を
    //     PASS する（イシュー #1226 Bugbot 指摘 Medium: save ステップが
    //     誤って「後段にガード必須」の対象に含まれ、正しい構成まで FAIL
    //     させていた）。restore と save を同じ env var 参照形で揃え、
    //     GUARD_STEP_YAML（`${CARGO_TARGET_DIR}/...` を削除）と参照が一致する
    //     ようにする（advisor 指摘: path を `target/` にすると参照不一致の
    //     別理由で FAIL し、誤って別のバグを追いかけることになる）。
    #[test]
    fn fixture_restore_guard_build_save_sequence_passes_ci_contract() {
        let yaml = format!(
            "\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n{CACHE_STEP_RESTORE_ENV_VAR_FORM}{GUARD_STEP_YAML}      - name: Build\n        run: cargo build\n{CACHE_STEP_SAVE_ENV_VAR_FORM}"
        );
        assert!(check_ci_jobs_caching_target_have_guard(&yaml).is_ok());
    }

    // (h') save 専用ステップ単体（復元ステップなし）は「後段にガード必須」
    //      の対象外なので、ガードを伴わなくても ci contract は PASS する
    //      （save は復元を行わないため汚染除去の意味を持たない）。
    #[test]
    fn fixture_save_only_step_without_following_guard_passes_ci_contract() {
        let yaml = format!(
            "\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n{CACHE_STEP_SAVE_ENV_VAR_FORM}"
        );
        assert!(check_ci_jobs_caching_target_have_guard(&yaml).is_ok());
    }

    // (h'') release.yml 側の禁止契約は save 専用ステップも引き続き検出する
    //       （ci.yml の順序契約からの除外が release.yml の検出範囲まで
    //       弱めていないことの確認）。
    #[test]
    fn fixture_release_contract_still_flags_save_only_target_cache() {
        let yaml = format!(
            "\njobs:\n  publish:\n    runs-on: ubuntu-latest\n    steps:\n{CACHE_STEP_SAVE_ENV_VAR_FORM}"
        );
        assert!(check_release_jobs_must_not_cache_target(&yaml).is_err());
    }

    // (h''') release.yml 側の禁止契約は nameless 形式の cache ステップも
    //        引き続き検出する（finding 1 の修正（`- ` プレフィックスを
    //        剥がす）は release.yml 側の検出経路にもそのまま流れ込むため、
    //        widen 方向であることを確認する）。
    #[test]
    fn fixture_release_contract_flags_nameless_target_cache() {
        let yaml = format!(
            "\njobs:\n  publish:\n    runs-on: ubuntu-latest\n    steps:\n{CACHE_STEP_NAMELESS}"
        );
        assert!(check_release_jobs_must_not_cache_target(&yaml).is_err());
    }

    /// `target/` をクォート付きリテラル（`path: "target/"`）でキャッシュする
    /// ステップ（イシュー #1226 Bugbot 指摘 Medium）。
    const CACHE_STEP_QUOTED_LITERAL_TARGET: &str = "      - name: Cache cargo target\n        uses: actions/cache@v4\n        with:\n          path: |\n            ~/.cargo/registry\n            \"target/\"\n          key: cargo-${{ hashFiles('**/Cargo.lock') }}\n";

    /// `GUARD_STEP_YAML` と同じ 3 クレート分の rm -f を、`${CARGO_TARGET_DIR}`
    /// ではなくクォート無しリテラル `target/...` 参照で行うガードステップ
    /// （実 ci.yml の `clippy` ジョブと同じ参照形）。
    const GUARD_STEP_LITERAL_TARGET_YAML: &str = "      - name: \"guard: 共有 CARGO_TARGET_DIR の無ハッシュ cdylib rlib を除去（イシュー #1192）\"\n        run: |\n          set -euo pipefail\n          if [ -d \"target/debug/deps\" ]; then\n            rm -f \\\n              \"target/debug/deps/libfandhe_frontend_wasm_thin.rlib\" \\\n              \"target/debug/deps/libfandhe_frontend_wasm_thin.so\" \\\n              \"target/debug/deps/fandhe_frontend_wasm_thin.d\" \\\n              \"target/debug/deps/libfandhe_frontend_wasm_full.rlib\" \\\n              \"target/debug/deps/libfandhe_frontend_wasm_full.so\" \\\n              \"target/debug/deps/fandhe_frontend_wasm_full.d\" \\\n              \"target/debug/deps/libfandhe_frontend_wasm_client.rlib\" \\\n              \"target/debug/deps/libfandhe_frontend_wasm_client.so\" \\\n              \"target/debug/deps/fandhe_frontend_wasm_client.d\"\n          fi\n";

    // (i) クォート付きリテラル `path: "target/"` でキャッシュしていても、
    //     クォート無しリテラル `target/...` を削除するガードが後段にあれば
    //     ci contract は PASS する（イシュー #1226 Bugbot 指摘 Medium:
    //     旧実装はクォートを剥がさず `Literal("\"target/\"".to_string())`
    //     のようなトークン化をしていたため、クォート無しの `guard_deleted_path_prefixes`
    //     との完全一致比較が常に失敗し、正しくカバーしているガードを
    //     誤って FAIL させていた）。
    #[test]
    fn fixture_quoted_literal_target_cache_with_guard_after_passes_ci_contract() {
        let yaml = format!(
            "\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n{CACHE_STEP_QUOTED_LITERAL_TARGET}{GUARD_STEP_LITERAL_TARGET_YAML}"
        );
        assert!(check_ci_jobs_caching_target_have_guard(&yaml).is_ok());
    }

    // (i') 同じクォート付きリテラルのキャッシュにガードが伴わなければ、
    //      引き続き ci contract は FAIL する（クォート対応が検知そのものを
    //      無効化していないことの終端確認）。
    #[test]
    fn fixture_quoted_literal_target_cache_without_guard_fails_ci_contract() {
        let yaml = format!(
            "\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n{CACHE_STEP_QUOTED_LITERAL_TARGET}"
        );
        assert!(check_ci_jobs_caching_target_have_guard(&yaml).is_err());
    }

    // step_is_guard_step: ステップ名の完全一致のみを「ガードあり」と
    // 認め、無関係なステップ本文中のコメント引用では満たさないことを確認
    // する（イシュー #1226 レビュー指摘、vacuous PASS の再発防止）。
    #[test]
    fn fixture_step_is_guard_step_requires_exact_name_match() {
        assert!(step_is_guard_step(GUARD_STEP_YAML));
        let decoy = "      - name: Some other step\n        run: |\n          echo \"guard: 共有 CARGO_TARGET_DIR の無ハッシュ cdylib rlib を除去（イシュー #1192）\"\n";
        assert!(!step_is_guard_step(decoy));
    }

    // -------------------------------------------------------------
    // Rust 1.100 build-dir 用ループ（check_guard_step_build_dir_cleanup）
    // -------------------------------------------------------------

    const BUILD_DIR_LOOP_YAML: &str = "          # Rust 1.100: debug/build/${pkg}/*/out の固定名を消す（コメント）\n          for pkg in fandhe-frontend-wasm-thin fandhe-frontend-wasm-full fandhe-frontend-wasm-client; do\n            for out in \"target/debug/build/${pkg}\"/*/out; do\n              [ -d \"${out}\" ] || continue\n              crate=\"${pkg//-/_}\"\n              rm -f \\\n                \"${out}/lib${crate}.rlib\" \\\n                \"${out}/lib${crate}.so\" \\\n                \"${out}/lib${crate}.dylib\" \\\n                \"${out}/${crate}.d\"\n            done\n          done\n";

    fn guard_with_build_dir_loop() -> String {
        format!("{GUARD_STEP_YAML}{BUILD_DIR_LOOP_YAML}")
    }

    #[test]
    fn fixture_build_dir_cleanup_present_passes() {
        assert!(
            check_guard_step_build_dir_cleanup(&guard_with_build_dir_loop(), "fixture").is_ok()
        );
    }

    /// 旧 `deps/` の削除リストだけ（1.100 のループが無い）なら FAIL する。
    /// 既存の完全性検査（3 種の rlib 名）はこの状態でも通る点を合わせて固定する。
    #[test]
    fn fixture_build_dir_cleanup_missing_loop_fails() {
        assert!(check_guard_step_completeness(GUARD_STEP_YAML, "fixture").is_ok());
        assert!(check_guard_step_build_dir_cleanup(GUARD_STEP_YAML, "fixture").is_err());
    }

    /// ループを消し、説明コメントにだけ識別子が残る場合も FAIL する。
    #[test]
    fn fixture_build_dir_cleanup_comment_only_fails() {
        let step = format!(
            "{GUARD_STEP_YAML}          # for pkg in fandhe-frontend-wasm-thin fandhe-frontend-wasm-full fandhe-frontend-wasm-client; do\n          # for out in \"target/debug/build/${{pkg}}\"/*/out; do rm -f \"${{out}}/lib${{crate}}.rlib\" \"${{out}}/lib${{crate}}.so\" \"${{out}}/lib${{crate}}.dylib\" \"${{out}}/${{crate}}.d\"\n"
        );
        assert!(check_guard_step_build_dir_cleanup(&step, "fixture").is_err());
    }

    #[test]
    fn fixture_build_dir_cleanup_missing_pkg_fails() {
        let step = format!(
            "{GUARD_STEP_YAML}{}",
            BUILD_DIR_LOOP_YAML.replace(" fandhe-frontend-wasm-client; do", "; do")
        );
        assert!(check_guard_step_build_dir_cleanup(&step, "fixture").is_err());
    }

    #[test]
    fn fixture_build_dir_cleanup_missing_each_target_fails() {
        for target in BUILD_DIR_CLEANUP_RM_TARGETS {
            let line = format!("\"{target}\"");
            assert!(BUILD_DIR_LOOP_YAML.contains(&line), "{target}");
            let step = format!(
                "{GUARD_STEP_YAML}{}",
                BUILD_DIR_LOOP_YAML.replacen(&line, "\"${out}/unrelated\"", 1)
            );
            assert!(
                check_guard_step_build_dir_cleanup(&step, "fixture").is_err(),
                "{target} を欠いても通ってしまう"
            );
        }
    }

    /// `for out in` が `build/${pkg}` を見ていない（別ディレクトリを掃除する no-op）なら FAIL する。
    #[test]
    fn fixture_build_dir_cleanup_wrong_directory_fails() {
        let step = format!(
            "{GUARD_STEP_YAML}{}",
            BUILD_DIR_LOOP_YAML.replace("/build/${pkg}", "/other/${pkg}")
        );
        assert!(check_guard_step_build_dir_cleanup(&step, "fixture").is_err());
    }

    /// 全ジョブ走査: 1 つのガードだけループが無ければ、そのジョブ名つきで FAIL する。
    #[test]
    fn fixture_all_guards_scan_flags_single_job_without_loop() {
        let guard_ok = guard_with_build_dir_loop();
        let mut yaml = String::from("\njobs:\n");
        for i in 0..MIN_GUARD_STEPS_IN_CI {
            let guard = if i == 3 {
                GUARD_STEP_YAML
            } else {
                guard_ok.as_str()
            };
            yaml.push_str(&format!(
                "  job{i}:\n    runs-on: ubuntu-latest\n    steps:\n{guard}"
            ));
        }
        let err = check_all_guard_steps_have_build_dir_cleanup(&yaml).unwrap_err();
        assert!(
            err.contains("job3"),
            "失敗したジョブ名が含まれるべき: {err}"
        );

        // 全ガードにループがあれば、検査件数つきで PASS する（positive control）。
        let mut yaml_ok = String::from("\njobs:\n");
        for i in 0..MIN_GUARD_STEPS_IN_CI {
            yaml_ok.push_str(&format!(
                "  job{i}:\n    runs-on: ubuntu-latest\n    steps:\n{guard_ok}"
            ));
        }
        assert_eq!(
            check_all_guard_steps_have_build_dir_cleanup(&yaml_ok),
            Ok(MIN_GUARD_STEPS_IN_CI)
        );
    }

    /// ガードが下限未満（検査対象の空振り）なら FAIL する。
    #[test]
    fn fixture_all_guards_scan_requires_minimum_count() {
        let yaml = format!(
            "\njobs:\n  only:\n    runs-on: ubuntu-latest\n    steps:\n{}",
            guard_with_build_dir_loop()
        );
        assert!(check_all_guard_steps_have_build_dir_cleanup(&yaml).is_err());
    }

    // -------------------------------------------------------------
    // 2026-11-30: check_gate_self_apply_step_conditions のフィクスチャテスト
    // -------------------------------------------------------------

    fn fixture_ci_gate_conditions() -> String {
        "\njobs:\n  gate-self-apply:\n    runs-on: ubuntu-latest\n    steps:\n      - name: Checkout\n        uses: actions/checkout@v0\n      - name: gate\n        run: |\n          if cargo run -p fandhe-frontend-cli --locked -- gate --project . --only type_check | tee gate-report.json; then\n            exit 0\n          fi\n  gate-self-apply-lint-wasm32:\n    runs-on: ubuntu-latest\n    steps:\n      - name: gate\n        run: |\n          if cargo run -p fandhe-frontend-cli --locked -- gate --project . --only lint_wasm32 | tee gate-report.json; then\n            exit 0\n          fi\n  gate-self-apply-test:\n    runs-on: ubuntu-latest\n    steps:\n      - name: Install\n        run: tools/ci/ensure-gate-tools.sh\n      - name: gate\n        if: github.event_name != 'pull_request'\n        run: |\n          if cargo run -p fandhe-frontend-cli --locked -- gate --project . --only test | tee gate-report.json; then\n            exit 0\n          fi\n  next-job:\n    steps:\n      - name: other\n        if: always()\n        run: \"true\"\n".to_string()
    }

    /// (gate-cond-a) test の本体 step だけが正規形の `if:` を持てば PASS する
    /// （ほかのジョブの step の `if:` は対象外）。
    #[test]
    fn fixture_gate_step_conditions_canonical_passes() {
        assert!(check_gate_self_apply_step_conditions(&fixture_ci_gate_conditions()).is_ok());
    }

    /// (gate-cond-b) test の本体 step の `if:` が無ければ FAIL する。
    #[test]
    fn fixture_gate_step_conditions_missing_if_fails() {
        let ci = fixture_ci_gate_conditions()
            .replace("        if: github.event_name != 'pull_request'\n", "");
        assert!(check_gate_self_apply_step_conditions(&ci).is_err());
    }

    /// (gate-cond-c) 条件を広げて push でも省く形は FAIL する。
    #[test]
    fn fixture_gate_step_conditions_widened_if_fails() {
        for widened in [
            "        if: github.event_name != 'pull_request' && github.event_name != 'push'\n",
            "        if: ${{ github.event_name != 'pull_request' }}\n",
            "        if: false\n",
            "        \"if\": github.event_name != 'pull_request'\n",
        ] {
            let ci = fixture_ci_gate_conditions()
                .replace("        if: github.event_name != 'pull_request'\n", widened);
            assert!(
                check_gate_self_apply_step_conditions(&ci).is_err(),
                "正規形でない条件を通してはならない: {widened}"
            );
        }
    }

    /// (gate-cond-d) 前置の step に `if:` を足すと FAIL する。
    #[test]
    fn fixture_gate_step_conditions_prerequisite_if_fails() {
        let ci = fixture_ci_gate_conditions().replace(
            "      - name: Install\n        run: tools/ci/ensure-gate-tools.sh\n",
            "      - name: Install\n        if: github.event_name != 'pull_request'\n        run: tools/ci/ensure-gate-tools.sh\n",
        );
        assert!(check_gate_self_apply_step_conditions(&ci).is_err());
    }

    /// (gate-cond-e) ほかの 2 ジョブの本体 step に `if:` を足すと FAIL する
    /// （`- if:` で始まる step の形も拾う）。
    #[test]
    fn fixture_gate_step_conditions_other_job_body_if_fails() {
        let ci = fixture_ci_gate_conditions().replace(
            "      - name: gate\n        run: |\n          if cargo run -p fandhe-frontend-cli --locked -- gate --project . --only lint_wasm32",
            "      - if: github.event_name != 'pull_request'\n        name: gate\n        run: |\n          if cargo run -p fandhe-frontend-cli --locked -- gate --project . --only lint_wasm32",
        );
        assert!(check_gate_self_apply_step_conditions(&ci).is_err());
    }

    /// (gate-cond-f) ジョブ単位の `if:` に変えると FAIL する。
    #[test]
    fn fixture_gate_step_conditions_job_level_if_fails() {
        let ci = fixture_ci_gate_conditions()
            .replace("        if: github.event_name != 'pull_request'\n", "")
            .replace(
                "  gate-self-apply-test:\n    runs-on: ubuntu-latest\n",
                "  gate-self-apply-test:\n    if: github.event_name != 'pull_request'\n    runs-on: ubuntu-latest\n",
            );
        assert!(check_gate_self_apply_step_conditions(&ci).is_err());
    }

    // -------------------------------------------------------------
    // 2026-11-30: check_gate_test_replacement_steps のフィクスチャテスト
    // -------------------------------------------------------------

    fn fixture_ci_gate_replacements() -> String {
        "\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - name: XSS regression tests (REQ-1)\n        run: |\n          cargo test -p fandhe-frontend-core --test xss_escape --locked\n      - name: Workspace tests\n        run: cargo test --workspace --exclude fandhe-frontend-docs-site --locked\n      - name: \"test: pre-styled-ui motion feature の全テスト\"\n        run: cargo test -p fandhe-frontend-pre-styled-ui --features motion --locked\n  test-docs-site:\n    runs-on: ubuntu-latest\n    steps:\n      - name: docs-site\n        run: cargo test -p fandhe-frontend-docs-site --locked\n  dist-server-embedded-mode:\n    runs-on: ubuntu-latest\n    env:\n      FANDHE_FRONTEND_WASM_BUILD: \"0\"\n    steps:\n      - name: embedded\n        run: cargo test -p fandhe-frontend-dist-server --features force-embed --locked\n      - name: default\n        run: cargo test -p fandhe-frontend-dist-server --locked\n".to_string()
    }

    /// (gate-repl-a) 置き換え先の 5 step が条件なしで揃えば PASS する。
    #[test]
    fn fixture_gate_replacements_canonical_passes() {
        assert!(check_gate_test_replacement_steps(&fixture_ci_gate_replacements()).is_ok());
    }

    /// (gate-repl-b) 置き換え先の step に `if:`（changed-paths の skip を含む）を
    /// 付けると FAIL する（`- if:` の形も含む）。
    #[test]
    fn fixture_gate_replacements_step_if_fails() {
        let base = fixture_ci_gate_replacements();
        for (from, to) in [
            (
                "        run: cargo test -p fandhe-frontend-pre-styled-ui --features motion --locked\n",
                "        if: steps.paths.outputs.run != 'false'\n        run: cargo test -p fandhe-frontend-pre-styled-ui --features motion --locked\n",
            ),
            (
                "      - name: XSS regression tests (REQ-1)\n",
                "      - if: github.event_name != 'pull_request'\n        name: XSS regression tests (REQ-1)\n",
            ),
            (
                "        run: cargo test -p fandhe-frontend-dist-server --locked\n",
                "        if: false\n        run: cargo test -p fandhe-frontend-dist-server --locked\n",
            ),
        ] {
            let ci = base.replace(from, to);
            assert_ne!(ci, base);
            assert!(check_gate_test_replacement_steps(&ci).is_err(), "{to}");
        }
    }

    /// (gate-repl-c) 置き換え先の step・ジョブに `continue-on-error:` を付けると
    /// FAIL する。
    #[test]
    fn fixture_gate_replacements_continue_on_error_fails() {
        let base = fixture_ci_gate_replacements();
        for (from, to) in [
            (
                "        run: cargo test --workspace --exclude fandhe-frontend-docs-site --locked\n",
                "        continue-on-error: true\n        run: cargo test --workspace --exclude fandhe-frontend-docs-site --locked\n",
            ),
            (
                "  test-docs-site:\n    runs-on: ubuntu-latest\n",
                "  test-docs-site:\n    continue-on-error: true\n    runs-on: ubuntu-latest\n",
            ),
        ] {
            let ci = base.replace(from, to);
            assert_ne!(ci, base);
            assert!(check_gate_test_replacement_steps(&ci).is_err(), "{to}");
        }
    }

    /// (gate-repl-d) 置き換え先のジョブにジョブ単位の `if:` を付けると FAIL する。
    #[test]
    fn fixture_gate_replacements_job_level_if_fails() {
        let base = fixture_ci_gate_replacements();
        let ci = base.replace(
            "  test:\n    runs-on: ubuntu-latest\n",
            "  test:\n    if: github.event_name != 'pull_request'\n    runs-on: ubuntu-latest\n",
        );
        assert_ne!(ci, base);
        assert!(check_gate_test_replacement_steps(&ci).is_err());
    }

    /// (gate-repl-e) 置き換え先の step が消える・コマンドを変える（`--exclude` を
    /// 増やす等）と FAIL する。
    #[test]
    fn fixture_gate_replacements_missing_step_fails() {
        let base = fixture_ci_gate_replacements();
        for (from, to) in [
            (
                "      - name: \"test: pre-styled-ui motion feature の全テスト\"\n        run: cargo test -p fandhe-frontend-pre-styled-ui --features motion --locked\n",
                "",
            ),
            (
                "--exclude fandhe-frontend-docs-site --locked",
                "--exclude fandhe-frontend-docs-site --exclude fandhe-frontend-server --locked",
            ),
            (
                "      - name: default\n        run: cargo test -p fandhe-frontend-dist-server --locked\n",
                "",
            ),
        ] {
            let ci = base.replace(from, to);
            assert_ne!(ci, base);
            assert!(check_gate_test_replacement_steps(&ci).is_err(), "{from}");
        }
    }

    /// (gate-repl-f) dist-server のジョブから `FANDHE_FRONTEND_WASM_BUILD: "0"` を
    /// 外すと FAIL する（`fw gate` の `test` チェックと実行構成がずれる）。
    #[test]
    fn fixture_gate_replacements_wasm_build_env_missing_fails() {
        let base = fixture_ci_gate_replacements();
        let ci = base.replace(
            "      FANDHE_FRONTEND_WASM_BUILD: \"0\"\n",
            "      OTHER: \"1\"\n",
        );
        assert_ne!(ci, base);
        assert!(check_gate_test_replacement_steps(&ci).is_err());
    }
}
