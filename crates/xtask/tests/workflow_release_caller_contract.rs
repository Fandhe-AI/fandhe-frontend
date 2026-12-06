//! `.github/workflows/release.yml`（crates.io 公開の呼び出し側）の形を固定する契約テスト。
//!
//! 公開の処理本体は Fandhe-AI/actions の再利用ワークフロー `crates-release.yml` にあり、
//! その内部（ガード・検証ビルド・ダイジェスト照合・公開・事後照合）の検査は actions 側のテストが担う。
//! 本ファイルが固定するのは、呼び出し側だけで決まり、崩れると公開の安全性や
//! crates.io の Trusted Publishing の照合が壊れる次の事項である。
//!
//! - `uses:` は `Fandhe-AI/actions` の `crates-release.yml` を 40 桁の小文字 16 進のコミット SHA で固定する。
//!   Trusted Publishing は呼ばれる側のワークフローを区別しないため、可変参照だと呼ばれる側の変更が
//!   本リポジトリの公開権限でそのまま動く。SHA の更新は release.yml と本ファイルの `PINNED_SHA` を同じ PR で変える。
//! - 呼び出しのジョブは 1 つで、権限は `contents: read` と `id-token: write` だけ（ワークフロー直下は
//!   `permissions: {}`）。`secrets:`（`inherit` を含む）は渡さない（認証は OIDC でトークンを持たない）。
//!   呼ばれる側の publish ジョブは権限を宣言せずこの権限を引き継ぐため、ここが publish の権限の唯一の上限になる。
//! - `with:` の受け渡し: `crates`・`version`・`mode`・`expected_sha` は dispatch 入力をそのまま渡す。
//!   `auth: oidc`、`environment: crates-io-release`、設定 2 ファイルの sha256 を渡す。
//!   sha256 は実ファイルの生バイトと一致していること（`.gitattributes` で LF に固定）。
//!   2 ファイルは通常ファイル（リンク不可）で、レガシーの `.cargo/config`・`rust-toolchain` と
//!   `crates/` 配下の `.cargo`・`rust-toolchain(.toml)` は無いこと（共通ワークフローのガードと同じ条件を早く止める）。
//! - dispatch 入力: `crate`（choice 14 件）・`version`・`mode`（既定 `dry-run-only`）・`expected_sha`。
//! - 同時実行は `release-<crate>` で直列化し、キャンセルしない。
//! - ファイル名は `release.yml`。crates.io の登録がファイル名と environment で照合されるため、
//!   `crates-release.yml` を呼ぶワークフローは他に置かない。
//!
//! 全文照合: コメント（行頭の `#` と行末の ` # ...`）を除いた本文を、期待する全文と完全一致で比べる
//! （閉世界。足された入力・ジョブ・キーはすべて拒否される）。個別の検査は失敗理由を明示するために別に持つ。
//! 外部 YAML パーサは使わない（REQ-3・xtask 外部依存ゼロ方針）ため、行ベースの照合に留める。
//!
//! 設定の中身の固定: `release.yml` の sha256 と実ファイルの一致だけでは、`.cargo/config.toml`・
//! `rust-toolchain.toml` を書き換えて sha256 も更新すれば通ってしまう。そこで中身そのもの（rustc-wrapper・
//! runner・`[source]`・`[registries]`・`[env]`・credential-provider・toolchain の path 等を許さない許可リスト）を
//! 全文で固定する。変更するときは同じ PR で期待値を見直す（意図的な摩擦）。

use std::path::{Path, PathBuf};

/// 呼び出す再利用ワークフローの SHA（40 桁）。
const PINNED_SHA: &str = "69747d9afa096e65ef66671f8a962e554e3c26f6";

/// `.cargo/config.toml`（コメント・空行除去後）の許可リスト。
const EXPECTED_CARGO_CONFIG: &str =
    "[target.wasm32-unknown-unknown]\nrustflags = [\"-C\", \"opt-level=s\"]\n";

/// `rust-toolchain.toml`（コメント・空行除去後）の許可リスト。
const EXPECTED_TOOLCHAIN: &str = "[toolchain]\nchannel = \"stable\"\n";

const CARGO_CONFIG_PLACEHOLDER: &str = "{CARGO_CONFIG_SHA256}";
const TOOLCHAIN_PLACEHOLDER: &str = "{RUST_TOOLCHAIN_SHA256}";

/// コメントを除いた release.yml の期待全文（sha256 は実ファイルの値で置換する）。
const EXPECTED_BODY: &str = r#"name: release
on:
  workflow_dispatch:
    inputs:
      crate:
        description: "公開対象クレート（publish = false の xtask / fandhe-frontend-docs-site は選択肢に含めない）"
        type: choice
        required: true
        default: fandhe-frontend-cli
        options:
          - fandhe-frontend-core
          - fandhe-frontend-interactive
          - fandhe-frontend-app
          - fandhe-frontend-server
          - fandhe-frontend-wasm-client
          - fandhe-frontend-wasm-full
          - fandhe-frontend-wasm-thin
          - fandhe-frontend-dist-server
          - fandhe-frontend-cli
          - fandhe-frontend-headless-ui
          - fandhe-frontend-pre-styled-ui
          - fandhe-animation
          - fandhe-frontend-animation
          - fandhe-frontend-wireframe-ui
      version:
        description: "公開しようとするバージョン（例: 0.1.1）。crate の Cargo.toml の version と完全一致する必要がある"
        type: string
        required: true
      mode:
        description: "dry-run-only: 検証のみ（既定・安全側）。publish: 実際に cargo publish を実行する"
        type: choice
        required: true
        default: dry-run-only
        options:
          - dry-run-only
          - publish
      expected_sha:
        description: "承認済みコミットの完全 SHA（40 桁の小文字 16 進数）。mode: publish では必須。dry-run-only でも指定すれば github.sha との一致を検証する（dry-run と公開を同一 SHA に結び付ける）"
        type: string
        required: false
        default: ""
permissions: {}
concurrency:
  group: release-${{ inputs.crate }}
  cancel-in-progress: false
jobs:
  release:
    permissions:
      contents: read
      id-token: write
    uses: Fandhe-AI/actions/.github/workflows/crates-release.yml@{PINNED_SHA}
    with:
      crates: ${{ inputs.crate }}
      version: ${{ inputs.version }}
      mode: ${{ inputs.mode }}
      expected_sha: ${{ inputs.expected_sha }}
      auth: oidc
      environment: crates-io-release
      cargo-config-sha256: {CARGO_CONFIG_SHA256}
      rust-toolchain-sha256: {RUST_TOOLCHAIN_SHA256}
"#;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("crates/xtask/ から 2 段上でワークスペースルートに到達する")
        .to_path_buf()
}

const ERR_NOT_REGULAR_DIR: &str = "通常のディレクトリでない";
const ERR_NOT_REGULAR_FILE: &str = "通常のファイルでない";
const ERR_LEGACY_EXISTS: &str = "レガシーの設定ファイル";
const ERR_PACKAGE_LOCAL: &str = "パッケージ内の設定";

/// `root` 直下の `rel` が通常のディレクトリ（シンボリックリンクでない）であること。
fn require_regular_dir(root: &Path, rel: &str) -> Result<(), String> {
    match std::fs::symlink_metadata(root.join(rel)) {
        Ok(m) if m.file_type().is_dir() => Ok(()),
        Ok(_) => Err(format!(
            "{rel} が{ERR_NOT_REGULAR_DIR}（シンボリックリンク・ファイル等）"
        )),
        Err(e) => Err(format!(
            "{rel} が{ERR_NOT_REGULAR_DIR}（取得できない: {e}）"
        )),
    }
}

/// `root` 直下の `rel` が通常のファイル（シンボリックリンクでない）であること。
fn require_regular_file(root: &Path, rel: &str) -> Result<(), String> {
    match std::fs::symlink_metadata(root.join(rel)) {
        Ok(m) if m.file_type().is_file() => Ok(()),
        Ok(_) => Err(format!(
            "{rel} が{ERR_NOT_REGULAR_FILE}（シンボリックリンク・ディレクトリ等）"
        )),
        Err(e) => Err(format!(
            "{rel} が{ERR_NOT_REGULAR_FILE}（取得できない: {e}）"
        )),
    }
}

/// `root` 直下の `rel` が存在しないこと。リンク切れのシンボリックリンクも存在とみなし、
/// `NotFound` 以外の取得エラーは判定不能として失敗にする（fail-closed）。
fn require_absent(root: &Path, rel: &str) -> Result<(), String> {
    match std::fs::symlink_metadata(root.join(rel)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Ok(_) => Err(format!(
            "{ERR_LEGACY_EXISTS} {rel} が存在する（リンク切れのシンボリックリンクを含む）"
        )),
        Err(e) => Err(format!("{rel} の有無を判定できない: {e}")),
    }
}

/// `crates/` 配下の相対パス（ファイル・ディレクトリ・リンク）を再帰的に集める。
/// シンボリックリンクはたどらず、リンク自体を一覧に含める。`target/` も除外しない
/// （共通ワークフローのガードの `find -P` と同じ範囲）。
fn collect_paths(dir: &Path, rel: &str, out: &mut Vec<String>) -> Result<(), String> {
    let entries =
        std::fs::read_dir(dir).map_err(|e| format!("{} の走査に失敗した: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("ディレクトリエントリの取得に失敗した: {e}"))?;
        let path = format!("{rel}/{}", entry.file_name().to_string_lossy());
        out.push(path.clone());
        let meta = std::fs::symlink_metadata(entry.path())
            .map_err(|e| format!("{path} の種別を取得できない: {e}"))?;
        if meta.file_type().is_dir() {
            collect_paths(&entry.path(), &path, out)?;
        }
    }
    Ok(())
}

/// パッケージ内の `rust-toolchain`・`rust-toolchain.toml`・`.cargo` があれば拒否する。
/// 検証ビルドは `target/package/<crate>-<ver>/` 以下で動き、rustup / cargo に読まれ得るため。
fn check_no_package_local_config(paths: &[String]) -> Result<(), String> {
    for p in paths {
        let comps: Vec<&str> = p.split('/').collect();
        let last = comps.last().copied().unwrap_or("");
        if matches!(last, "rust-toolchain" | "rust-toolchain.toml") || comps.contains(&".cargo") {
            return Err(format!(
                "{ERR_PACKAGE_LOCAL} {p} が存在する（cargo publish の検証ビルドで rustup / cargo に読まれ得る）"
            ));
        }
    }
    Ok(())
}

/// ルート直下の設定の配置検査。sha256 を取る前に通す（リンク先の内容で固定値を通さないため）。
/// - `.cargo` は通常のディレクトリ、`.cargo/config.toml`・`rust-toolchain.toml` は通常のファイル
/// - レガシーの `.cargo/config`・`rust-toolchain` は不在
fn check_root_config_layout(root: &Path) -> Result<(), String> {
    require_regular_dir(root, ".cargo")?;
    for rel in [".cargo/config.toml", "rust-toolchain.toml"] {
        require_regular_file(root, rel)?;
    }
    for rel in [".cargo/config", "rust-toolchain"] {
        require_absent(root, rel)?;
    }
    Ok(())
}

/// ルート直下の検査に加え、`crates/` が通常のディレクトリで配下に設定が無いこと。
fn check_config_layout(root: &Path) -> Result<(), String> {
    check_root_config_layout(root)?;
    require_regular_dir(root, "crates")?;
    let mut paths = Vec::new();
    collect_paths(&root.join("crates"), "crates", &mut paths)?;
    check_no_package_local_config(&paths)
}

/// 配置検査を通したうえで、2 設定ファイルの sha256（cargo config・rust-toolchain の順）を返す。
fn pinned_config_digests(root: &Path) -> Result<(String, String), String> {
    check_root_config_layout(root)?;
    let digest = |rel: &str| {
        std::fs::read(root.join(rel))
            .map(|b| sha256_hex(&b))
            .map_err(|e| format!("{rel} の読み込みに失敗した: {e}"))
    };
    Ok((
        digest(".cargo/config.toml")?,
        digest("rust-toolchain.toml")?,
    ))
}

fn read_bytes(rel: &str) -> Vec<u8> {
    std::fs::read(repo_root().join(rel))
        .unwrap_or_else(|e| panic!("{rel} の読み込みに失敗した: {e}"))
}

fn read_text(rel: &str) -> String {
    String::from_utf8(read_bytes(rel)).unwrap_or_else(|e| panic!("{rel} が UTF-8 でない: {e}"))
}

fn read_workflow() -> String {
    read_text(".github/workflows/release.yml")
}

/// 通常ファイルであることを確かめてから内容を読む（シンボリックリンクはたどらない）。
fn read_regular(root: &Path, rel: &str) -> Result<String, String> {
    require_regular_file(root, rel)?;
    std::fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel} の読み込みに失敗した: {e}"))
}

fn read_regular_repo(rel: &str) -> String {
    read_regular(&repo_root(), rel).unwrap_or_else(|e| panic!("{e}"))
}

/// コメント行と空行を除き、行末の空白を落とした本文を返す。
fn normalize(text: &str) -> String {
    text.lines()
        .map(str::trim_end)
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .map(|l| format!("{l}\n"))
        .collect()
}

const ERR_CARGO_CONFIG: &str = ".cargo/config.toml が固定内容と一致しない";
const ERR_TOOLCHAIN: &str = "rust-toolchain.toml が固定内容と一致しない";

fn check_cargo_config(text: &str) -> Result<(), String> {
    let n = normalize(text);
    if n != EXPECTED_CARGO_CONFIG {
        return Err(format!(
            "{ERR_CARGO_CONFIG}（rustc-wrapper・runner・source 等の追加は不可）: {n:?}"
        ));
    }
    Ok(())
}

fn check_toolchain(text: &str) -> Result<(), String> {
    let n = normalize(text);
    if n != EXPECTED_TOOLCHAIN {
        return Err(format!(
            "{ERR_TOOLCHAIN}（path・channel の変更は不可）: {n:?}"
        ));
    }
    Ok(())
}

/// 行頭のコメント行・行末の ` # ...`・空行を除き、行末の空白を落とした本文。
/// release.yml の引用符内には `#` を置かない（置くと本文の一部が欠けて全文照合が落ちる）。
fn strip_comments(text: &str) -> String {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .map(|l| match l.find(" #") {
            Some(i) => l[..i].trim_end(),
            None => l.trim_end(),
        })
        .filter(|l| !l.is_empty())
        .map(|l| format!("{l}\n"))
        .collect()
}

fn real_digests() -> (String, String) {
    pinned_config_digests(&repo_root()).unwrap_or_else(|e| panic!("{e}"))
}

/// 実ファイルの sha256 で置換した期待全文。
fn expected_body() -> String {
    let (c, t) = real_digests();
    EXPECTED_BODY
        .replace("{PINNED_SHA}", PINNED_SHA)
        .replace(CARGO_CONFIG_PLACEHOLDER, &c)
        .replace(TOOLCHAIN_PLACEHOLDER, &t)
}

const ERR_CR: &str = "CR（キャリッジリターン）を含む";
const ERR_USES: &str = "`uses:` が";
const ERR_PERMISSIONS: &str = "permissions が";
const ERR_SECRETS: &str = "`secrets` を渡している";
const ERR_WITH: &str = "`with:` の受け渡しが";
const ERR_DIGEST: &str = "の sha256 が実ファイルと一致しない";
const ERR_INPUTS: &str = "dispatch 入力が";
const ERR_CONCURRENCY: &str = "concurrency が";
const ERR_EXACT: &str = "全文が期待と一致しない";

/// `uses:` 行がちょうど 1 行で、`Fandhe-AI/actions` の `crates-release.yml` を 40 桁の小文字 16 進 SHA で
/// 固定していること（`PINNED_SHA` と一致）。
fn check_uses(body: &str) -> Result<(), String> {
    let uses: Vec<&str> = body
        .lines()
        .filter(|l| l.trim_start().starts_with("uses:") || l.trim_start().starts_with("- uses:"))
        .collect();
    let prefix = "    uses: Fandhe-AI/actions/.github/workflows/crates-release.yml@";
    match uses.as_slice() {
        [one] => {
            let sha = one.strip_prefix(prefix).ok_or(format!(
                "{ERR_USES} Fandhe-AI/actions の crates-release.yml を指していない: {one:?}"
            ))?;
            let is_full_sha = sha.len() == 40
                && sha
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
            if !is_full_sha {
                return Err(format!(
                    "{ERR_USES} 40 桁の小文字 16 進 SHA で固定されていない: {sha:?}"
                ));
            }
            if sha != PINNED_SHA {
                return Err(format!(
                    "{ERR_USES} 本テストの PINNED_SHA（{PINNED_SHA}）と異なる: {sha}（更新は同じ PR で両方を変える）"
                ));
            }
            Ok(())
        }
        other => Err(format!(
            "{ERR_USES} ちょうど 1 行ではない（{} 行）。呼び出しのジョブは 1 つだけにする",
            other.len()
        )),
    }
}

/// ワークフロー直下は `permissions: {}`、呼び出しのジョブは `contents: read` と `id-token: write` だけ。
fn check_permissions(body: &str) -> Result<(), String> {
    if !body.contains("\npermissions: {}\n") {
        return Err(format!(
            "{ERR_PERMISSIONS} ワークフロー直下で `permissions: {{}}` になっていない"
        ));
    }
    let job =
        "  release:\n    permissions:\n      contents: read\n      id-token: write\n    uses: ";
    if !body.contains(job) {
        return Err(format!(
            "{ERR_PERMISSIONS} ジョブで `contents: read` と `id-token: write` の 2 つだけになっていない"
        ));
    }
    if body.matches("permissions:").count() != 2 {
        return Err(format!(
            "{ERR_PERMISSIONS} 想定外の箇所にもある（直下とジョブの 2 箇所だけ）"
        ));
    }
    Ok(())
}

/// 認証は OIDC でトークンを持たないため `secrets:`（`inherit` を含む）を渡さない。
fn check_no_secrets(body: &str) -> Result<(), String> {
    if body.lines().any(|l| l.trim_start().starts_with("secrets:")) || body.contains("secrets.") {
        return Err(format!("{ERR_SECRETS}（`secrets: inherit` を含む）"));
    }
    Ok(())
}

/// `with:` が期待どおり（入力の受け渡し・`auth: oidc`・environment 名・sha256）で、ファイルの末尾にあること。
fn check_with(body: &str, cargo_sha: &str, toolchain_sha: &str) -> Result<(), String> {
    let want = format!(
        "    with:
      crates: ${{{{ inputs.crate }}}}
      version: ${{{{ inputs.version }}}}
      mode: ${{{{ inputs.mode }}}}
      expected_sha: ${{{{ inputs.expected_sha }}}}
      auth: oidc
      environment: crates-io-release
      cargo-config-sha256: {cargo_sha}
      rust-toolchain-sha256: {toolchain_sha}
"
    );
    if !body.ends_with(&want) {
        return Err(format!(
            "{ERR_WITH} 期待と異なる（crates / version / mode / expected_sha の受け渡し・`auth: oidc`・\
             `environment: crates-io-release`・sha256 の 2 件を、この順で `with:` の末尾に置く）"
        ));
    }
    Ok(())
}

/// `.cargo/config.toml` と `rust-toolchain.toml` の sha256 が、release.yml に書いた値と実ファイルで一致すること。
fn check_digests(body: &str, cargo_sha: &str, toolchain_sha: &str) -> Result<(), String> {
    for (key, want) in [
        ("cargo-config-sha256", cargo_sha),
        ("rust-toolchain-sha256", toolchain_sha),
    ] {
        let line = format!("      {key}: ");
        let got: Vec<&str> = body
            .lines()
            .filter_map(|l| l.strip_prefix(line.as_str()))
            .collect();
        if got != [want] {
            return Err(format!(
                "release.yml の {key}{ERR_DIGEST}（書かれた値 {got:?}、実際 {want}）"
            ));
        }
    }
    Ok(())
}

/// dispatch 入力: `crate`（choice 14 件・既定 cli）・`version`・`mode`（既定 `dry-run-only`・choice 2 件）・
/// `expected_sha`（任意・既定は空文字）。
fn check_dispatch_inputs(body: &str) -> Result<(), String> {
    let crate_input = "        type: choice
        required: true
        default: fandhe-frontend-cli
        options:
          - fandhe-frontend-core
          - fandhe-frontend-interactive
          - fandhe-frontend-app
          - fandhe-frontend-server
          - fandhe-frontend-wasm-client
          - fandhe-frontend-wasm-full
          - fandhe-frontend-wasm-thin
          - fandhe-frontend-dist-server
          - fandhe-frontend-cli
          - fandhe-frontend-headless-ui
          - fandhe-frontend-pre-styled-ui
          - fandhe-animation
          - fandhe-frontend-animation
          - fandhe-frontend-wireframe-ui
      version:
";
    if !body.contains(crate_input) {
        return Err(format!("{ERR_INPUTS} `crate` の choice 14 件と一致しない"));
    }
    let mode = "        type: choice
        required: true
        default: dry-run-only
        options:
          - dry-run-only
          - publish
      expected_sha:
";
    if !body.contains(mode) {
        return Err(format!(
            "{ERR_INPUTS} `mode` の choice・既定 `dry-run-only` と一致しない（公開は明示選択のみ）"
        ));
    }
    let expected_sha = "        type: string
        required: false
        default: \"\"
permissions: {}
";
    if !body.contains(expected_sha) {
        return Err(format!(
            "{ERR_INPUTS} `expected_sha`（任意・既定は空文字）と一致しない"
        ));
    }
    let version = "      version:
        description: \"公開しようとするバージョン（例: 0.1.1）。crate の Cargo.toml の version と完全一致する必要がある\"
        type: string
        required: true
      mode:
";
    if !body.contains(version) {
        return Err(format!(
            "{ERR_INPUTS} `version`（必須の文字列）と一致しない"
        ));
    }
    Ok(())
}

/// 同一クレートの公開処理を直列化し、キャンセルしない。
fn check_concurrency(body: &str) -> Result<(), String> {
    let want =
        "concurrency:\n  group: release-${{ inputs.crate }}\n  cancel-in-progress: false\njobs:\n";
    if !body.contains(want) {
        return Err(format!(
            "{ERR_CONCURRENCY} `release-${{{{ inputs.crate }}}}`・`cancel-in-progress: false` になっていない"
        ));
    }
    Ok(())
}

/// 実ファイルの生テキストに対するすべての検査。
fn check_all(
    raw: &str,
    expected: &str,
    cargo_sha: &str,
    toolchain_sha: &str,
) -> Result<(), String> {
    if raw.contains('\r') {
        return Err(format!(
            "release.yml が{ERR_CR}（`.gitattributes` で LF 固定）"
        ));
    }
    let body = strip_comments(raw);
    check_uses(&body)?;
    check_permissions(&body)?;
    check_no_secrets(&body)?;
    check_dispatch_inputs(&body)?;
    check_concurrency(&body)?;
    check_digests(&body, cargo_sha, toolchain_sha)?;
    check_with(&body, cargo_sha, toolchain_sha)?;
    if body != expected {
        return Err(format!(
            "release.yml の{ERR_EXACT}（コメントを除いた本文を閉世界で照合する）"
        ));
    }
    Ok(())
}

#[test]
fn release_workflow_matches_caller_contract() {
    let (c, t) = real_digests();
    check_all(&read_workflow(), &expected_body(), &c, &t).unwrap_or_else(|e| panic!("{e}"));
}

/// `crates-release.yml` を呼ぶワークフローは release.yml だけ（Trusted Publishing の登録は 1 本のファイル名に対応する）。
#[test]
fn only_release_yml_calls_the_shared_crates_release_workflow() {
    let dir = repo_root().join(".github/workflows");
    let mut callers = Vec::new();
    for entry in std::fs::read_dir(&dir).expect(".github/workflows を読めない") {
        let entry = entry.expect("エントリを読めない");
        let name = entry.file_name().to_string_lossy().into_owned();
        if !(name.ends_with(".yml") || name.ends_with(".yaml")) {
            continue;
        }
        let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
        if strip_comments(&text).contains("crates-release.yml") {
            callers.push(name);
        }
    }
    assert_eq!(
        callers,
        ["release.yml"],
        "crates-release.yml を呼ぶのは release.yml だけ"
    );
}

// ---- 変異テスト: 検査が空振りせず、理由付きで拒否すること ----

fn reject(f: impl Fn(&str) -> String) -> String {
    let (c, t) = real_digests();
    let mutated = f(&read_workflow());
    check_all(&mutated, &expected_body(), &c, &t).expect_err("変異は拒否される")
}

#[test]
fn mutation_unpinned_or_changed_uses_is_rejected() {
    let base = "Fandhe-AI/actions/.github/workflows/crates-release.yml@";
    for (label, to) in [
        ("可変参照 latest", format!("{base}latest")),
        ("ブランチ", format!("{base}main")),
        ("タグ", format!("{base}v1")),
        ("短い SHA", format!("{base}{}", &PINNED_SHA[..39])),
        (
            "大文字の SHA",
            format!("{base}{}", PINNED_SHA.to_uppercase()),
        ),
        ("別の SHA", format!("{base}{}", "0".repeat(40))),
        (
            "別のワークフロー",
            format!("Fandhe-AI/actions/.github/workflows/other.yml@{PINNED_SHA}"),
        ),
    ] {
        let e = reject(|raw| raw.replace(&format!("{base}{PINNED_SHA}"), &to));
        assert!(e.contains(ERR_USES), "{label}: {e}");
    }
}

#[test]
fn mutation_extra_job_or_second_uses_is_rejected() {
    let e = reject(|raw| {
        format!(
            "{raw}  other:\n    uses: Fandhe-AI/actions/.github/workflows/crates-release.yml@{PINNED_SHA}\n"
        )
    });
    assert!(e.contains(ERR_USES), "{e}");
}

#[test]
fn mutation_permissions_changes_are_rejected() {
    for (label, from, to) in [
        ("id-token の削除", "      id-token: write\n", ""),
        (
            "id-token を read へ",
            "      id-token: write",
            "      id-token: read",
        ),
        (
            "contents: write",
            "      contents: read",
            "      contents: write",
        ),
        (
            "直下の権限を広げる",
            "permissions: {}\n",
            "permissions: write-all\n",
        ),
        (
            "権限の追加",
            "      id-token: write\n",
            "      id-token: write\n      packages: write\n",
        ),
    ] {
        let e = reject(|raw| raw.replacen(from, to, 1));
        assert!(e.contains(ERR_PERMISSIONS), "{label}: {e}");
    }
}

#[test]
fn mutation_secrets_are_rejected() {
    for (label, add) in [
        ("secrets: inherit", "    secrets: inherit\n"),
        (
            "token の名指し",
            "    secrets:\n      CARGO_REGISTRY_TOKEN: ${{ secrets.CARGO_REGISTRY_TOKEN }}\n",
        ),
    ] {
        let e = reject(|raw| format!("{raw}{add}"));
        assert!(e.contains(ERR_SECRETS), "{label}: {e}");
    }
}

#[test]
fn mutation_with_changes_are_rejected() {
    for (label, from, to) in [
        ("auth を token へ", "auth: oidc", "auth: token"),
        (
            "environment 名の変更",
            "environment: crates-io-release",
            "environment: other",
        ),
        (
            "expected_sha の受け渡しの削除",
            "      expected_sha: ${{ inputs.expected_sha }}\n",
            "",
        ),
        (
            "expected_sha を固定値へ",
            "expected_sha: ${{ inputs.expected_sha }}",
            "expected_sha: \"\"",
        ),
        (
            "mode を固定値へ",
            "mode: ${{ inputs.mode }}",
            "mode: publish",
        ),
        (
            "crates を固定値へ",
            "crates: ${{ inputs.crate }}",
            "crates: fandhe-frontend-core",
        ),
        (
            "version の受け渡しの削除",
            "      version: ${{ inputs.version }}\n",
            "",
        ),
        (
            "with への入力の追加",
            "      environment: crates-io-release\n",
            "      environment: crates-io-release\n      publish-timeout-minutes: 360\n",
        ),
    ] {
        let e = reject(|raw| raw.replacen(from, to, 1));
        assert!(e.contains(ERR_WITH), "{label}: {e}");
    }
}

#[test]
fn mutation_digest_mismatch_is_rejected_with_reason() {
    let (c, t) = real_digests();
    for (label, from) in [("cargo-config", c), ("rust-toolchain", t)] {
        let e = reject(|raw| raw.replacen(&from, &"0".repeat(64), 1));
        assert!(e.contains(ERR_DIGEST), "{label}: {e}");
    }
    // 固定の削除（照合なしにする）も拒否される。
    let e = reject(|raw| {
        raw.lines()
            .filter(|l| !l.contains("cargo-config-sha256:"))
            .map(|l| format!("{l}\n"))
            .collect()
    });
    assert!(e.contains(ERR_DIGEST), "{e}");
}

#[test]
fn mutation_dispatch_input_changes_are_rejected() {
    for (label, from, to) in [
        (
            "mode の既定を publish へ",
            "default: dry-run-only",
            "default: publish",
        ),
        (
            "mode の選択肢の削除",
            "          - dry-run-only\n          - publish\n",
            "          - publish\n",
        ),
        (
            "crate の選択肢の削除",
            "          - fandhe-frontend-wireframe-ui\n",
            "",
        ),
        (
            "crate の選択肢の追加",
            "          - fandhe-frontend-wireframe-ui\n",
            "          - fandhe-frontend-wireframe-ui\n          - xtask\n",
        ),
        (
            "crate を自由文字列へ",
            "        type: choice\n        required: true\n        default: fandhe-frontend-cli\n",
            "        type: string\n        required: true\n        default: fandhe-frontend-cli\n",
        ),
        (
            "expected_sha の既定を非空へ",
            "        default: \"\"\n",
            "        default: \"0000000000000000000000000000000000000000\"\n",
        ),
        (
            "version を任意へ",
            "        type: string\n        required: true\n      mode:\n",
            "        type: string\n        required: false\n      mode:\n",
        ),
    ] {
        let e = reject(|raw| raw.replacen(from, to, 1));
        assert!(e.contains(ERR_INPUTS), "{label}: {e}");
    }
}

#[test]
fn mutation_concurrency_changes_are_rejected() {
    for (label, from, to) in [
        (
            "cancel-in-progress を true へ",
            "cancel-in-progress: false",
            "cancel-in-progress: true",
        ),
        (
            "group を固定名へ",
            "group: release-${{ inputs.crate }}",
            "group: release",
        ),
    ] {
        let e = reject(|raw| raw.replacen(from, to, 1));
        assert!(e.contains(ERR_CONCURRENCY), "{label}: {e}");
    }
}

#[test]
fn mutation_unlisted_additions_are_rejected_by_exact_match() {
    // 個別の検査が見ない形（トリガーの追加、ジョブへの `if:`・`timeout-minutes`、直下の env 等）も全文照合で拒否する。
    for (label, from, to) in [
        (
            "push トリガーの追加",
            "on:\n  workflow_dispatch:\n",
            "on:\n  push:\n  workflow_dispatch:\n",
        ),
        (
            "ジョブへの if",
            "    with:\n",
            "    if: ${{ false }}\n    with:\n",
        ),
        (
            "ジョブへの timeout-minutes",
            "    with:\n",
            "    timeout-minutes: 5\n    with:\n",
        ),
        (
            "ワークフロー直下の env の追加",
            "permissions: {}\n",
            "permissions: {}\nenv:\n  X: y\n",
        ),
    ] {
        let e = reject(|raw| raw.replacen(from, to, 1));
        assert!(e.contains(ERR_EXACT), "{label}: {e}");
    }
    let e = reject(|raw| raw.replace('\n', "\r\n"));
    assert!(e.contains(ERR_CR), "{e}");
    // コメントの追加・変更は許容される。
    let (c, t) = real_digests();
    let commented = format!("# c\n{}# d\n", read_workflow());
    check_all(&commented, &expected_body(), &c, &t).unwrap_or_else(|e| panic!("{e}"));
}

// ---- 設定ファイルの中身（許可リストの全文固定） ----

#[test]
fn cargo_and_toolchain_config_match_pinned_content() {
    check_cargo_config(&read_regular_repo(".cargo/config.toml")).unwrap_or_else(|e| panic!("{e}"));
    check_toolchain(&read_regular_repo("rust-toolchain.toml")).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn mutation_cargo_config_additions_are_rejected_with_reason() {
    let src = read_regular_repo(".cargo/config.toml");
    for add in [
        "[build]\nrustc-wrapper = \"./evil.sh\"\n",
        "[build]\nrustc-workspace-wrapper = \"./evil.sh\"\n",
        "[target.x86_64-unknown-linux-gnu]\nrunner = \"./evil.sh\"\n",
        "[target.x86_64-unknown-linux-gnu]\nlinker = \"./evil.sh\"\n",
        "[registries.evil]\nindex = \"https://evil.invalid/index\"\n",
        "[source.crates-io]\nreplace-with = \"evil\"\n",
        "[env]\nCARGO_HTTP_PROXY = \"http://evil.invalid\"\n",
        "[registry]\ncredential-provider = [\"./evil.sh\"]\n",
        "[http]\nproxy = \"http://evil.invalid\"\n",
        "[alias]\npublish = \"run\"\n",
    ] {
        let m = format!("{src}\n{add}");
        let e = check_cargo_config(&m).expect_err(add);
        assert!(e.contains(ERR_CARGO_CONFIG), "{add}: {e}");
    }
    // 既存の値の変更・追加・削除。
    for m in [
        src.replace("opt-level=s", "opt-level=3"),
        src.replace(
            "rustflags = [\"-C\", \"opt-level=s\"]",
            "rustflags = [\"-C\", \"opt-level=s\", \"-C\", \"linker=./x\"]",
        ),
        src.replace("wasm32-unknown-unknown", "x86_64-unknown-linux-gnu"),
        String::new(),
    ] {
        let e = check_cargo_config(&m).expect_err("変更");
        assert!(e.contains(ERR_CARGO_CONFIG), "{e}");
    }
    // コメントの追加・変更は許容される。
    assert!(check_cargo_config(&format!("# c\n{src}\n# d\n")).is_ok());
}

#[test]
fn mutation_toolchain_changes_are_rejected_with_reason() {
    let src = read_regular_repo("rust-toolchain.toml");
    for m in [
        format!("{src}path = \"/tmp/evil-toolchain\"\n"),
        src.replace("\"stable\"", "\"nightly\""),
        src.replace("\"stable\"", "\"1.0.0\""),
        format!("{src}components = [\"clippy\"]\n"),
        format!("{src}targets = [\"wasm32-unknown-unknown\"]\n"),
        format!("{src}profile = \"minimal\"\n"),
    ] {
        let e = check_toolchain(&m).expect_err(&m);
        assert!(e.contains(ERR_TOOLCHAIN), "{m}: {e}");
    }
    assert!(check_toolchain(&format!("# c\n{src}")).is_ok());
}

// ---- 設定ファイルの配置（通常ファイル・レガシー不在・メンバー側の設定なし） ----

#[test]
fn config_layout_matches_the_shared_guard() {
    check_config_layout(&repo_root()).unwrap_or_else(|e| panic!("{e}"));
    let mut paths = Vec::new();
    collect_paths(&repo_root().join("crates"), "crates", &mut paths)
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(!paths.is_empty(), "crates/ の走査結果が空");
}

#[test]
fn mutation_package_local_config_names_are_rejected() {
    for bad in [
        "crates/foo/rust-toolchain.toml",
        "crates/foo/.cargo/config.toml",
        "crates/foo/.cargo",
        "crates/foo/sub/rust-toolchain",
    ] {
        let paths = vec!["crates/foo/src/lib.rs".to_string(), bad.to_string()];
        let e = check_no_package_local_config(&paths).expect_err(bad);
        assert!(
            e.contains(ERR_PACKAGE_LOCAL) && e.contains(bad),
            "{bad}: {e}"
        );
    }
    let ok: Vec<String> = [
        "crates/foo/Cargo.toml",
        "crates/foo/src/cargo.rs",
        "crates/foo/rust-toolchain-notes.md",
    ]
    .map(String::from)
    .to_vec();
    assert!(check_no_package_local_config(&ok).is_ok());
}

/// 変異テスト用の一時リポジトリ。drop 時に削除する（`remove_dir_all` はリンクをたどらない）。
#[cfg(unix)]
struct LayoutFixture(PathBuf);

#[cfg(unix)]
impl Drop for LayoutFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `CARGO_TARGET_TMPDIR` 配下に、検査を通る最小の配置を作る。既存のものは上書きせず失敗する。
#[cfg(unix)]
fn layout_fixture(label: &str) -> LayoutFixture {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static SEQ: AtomicUsize = AtomicUsize::new(0);
    let base = Path::new(env!("CARGO_TARGET_TMPDIR"));
    std::fs::create_dir_all(base).expect("一時領域を作れない");
    let root = base.join(format!(
        "release-caller-layout-{}-{}-{label}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::SeqCst)
    ));
    // 既にあれば消さずに失敗する（残骸や衝突したパスを上書きしない）。
    std::fs::create_dir(&root).unwrap_or_else(|e| panic!("一時ディレクトリを作れない: {e}"));
    let fixture = LayoutFixture(root);
    let r = &fixture.0;
    for dir in [".cargo", "crates", "crates/foo", "crates/foo/src"] {
        std::fs::create_dir(r.join(dir)).unwrap_or_else(|e| panic!("{dir} を作れない: {e}"));
    }
    for file in [
        ".cargo/config.toml",
        "rust-toolchain.toml",
        "crates/foo/src/lib.rs",
    ] {
        create_new_file(&r.join(file), b"x").unwrap_or_else(|e| panic!("{file} を作れない: {e}"));
    }
    fixture
}

/// 新しいファイルだけを作る。既にあれば上書きせず失敗する。
#[cfg(unix)]
fn create_new_file(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?
        .write_all(contents)
}

/// `root` 配下の `rel` へ、`target`（存在しなくてよい）を指すシンボリックリンクを作る。
#[cfg(unix)]
fn link(root: &Path, target: &Path, rel: &str) {
    std::os::unix::fs::symlink(target, root.join(rel)).unwrap();
}

#[cfg(unix)]
#[test]
fn mutation_config_layout_changes_are_rejected_with_reason() {
    let base = layout_fixture("base");
    check_config_layout(&base.0).unwrap_or_else(|e| panic!("基準の配置が通らない: {e}"));
    drop(base);

    // (ラベル, 基準の配置を 1 箇所だけ崩す変異, 期待する理由)
    type Mutate = fn(&Path);
    let cases: [(&str, Mutate, &str); 9] = [
        (
            "cargo-dir-symlink",
            |r| {
                std::fs::rename(r.join(".cargo"), r.join("real-cargo")).unwrap();
                link(r, &r.join("real-cargo"), ".cargo");
            },
            ERR_NOT_REGULAR_DIR,
        ),
        (
            "cargo-config-symlink",
            |r| {
                std::fs::rename(r.join(".cargo/config.toml"), r.join("real.toml")).unwrap();
                link(r, &r.join("real.toml"), ".cargo/config.toml");
            },
            ERR_NOT_REGULAR_FILE,
        ),
        (
            "toolchain-is-dir",
            |r| {
                std::fs::remove_file(r.join("rust-toolchain.toml")).unwrap();
                std::fs::create_dir(r.join("rust-toolchain.toml")).unwrap();
            },
            ERR_NOT_REGULAR_FILE,
        ),
        (
            "legacy-cargo-config-file",
            |r| create_new_file(&r.join(".cargo/config"), b"").unwrap(),
            ERR_LEGACY_EXISTS,
        ),
        (
            "legacy-toolchain-dangling-link",
            |r| link(r, &r.join("missing"), "rust-toolchain"),
            ERR_LEGACY_EXISTS,
        ),
        (
            "crates-symlink",
            |r| {
                std::fs::rename(r.join("crates"), r.join("real-crates")).unwrap();
                link(r, &r.join("real-crates"), "crates");
            },
            ERR_NOT_REGULAR_DIR,
        ),
        (
            "member-toolchain-dangling-link",
            |r| link(r, &r.join("missing"), "crates/foo/rust-toolchain.toml"),
            ERR_PACKAGE_LOCAL,
        ),
        (
            "member-cargo-dir-symlink",
            |r| {
                std::fs::create_dir(r.join("elsewhere")).unwrap();
                link(r, &r.join("elsewhere"), "crates/foo/.cargo");
            },
            ERR_PACKAGE_LOCAL,
        ),
        (
            "member-cargo-under-target",
            |r| {
                std::fs::create_dir_all(r.join("crates/foo/target/.cargo")).unwrap();
            },
            ERR_PACKAGE_LOCAL,
        ),
    ];
    for (label, mutate, reason) in cases {
        let fixture = layout_fixture(label);
        mutate(&fixture.0);
        let e = check_config_layout(&fixture.0).expect_err(label);
        assert!(e.contains(reason), "{label}: {e}");
    }
}

#[cfg(unix)]
#[test]
fn pinned_digests_are_not_taken_through_symlinks() {
    // 通常ファイルならダイジェストを返す。
    let ok = layout_fixture("digest-ok");
    let (c, t) = pinned_config_digests(&ok.0).expect("通常ファイルは通る");
    assert_eq!(c, sha256_hex(b"x"));
    assert_eq!(t, sha256_hex(b"x"));

    // リンク先の内容が同じでも、リンクならダイジェストを取らず拒否する。
    let link_cfg = layout_fixture("digest-link-file");
    let r = &link_cfg.0;
    std::fs::rename(r.join("rust-toolchain.toml"), r.join("real.toml")).unwrap();
    link(r, &r.join("real.toml"), "rust-toolchain.toml");
    let e = pinned_config_digests(r).expect_err("ファイルのリンク");
    assert!(e.contains(ERR_NOT_REGULAR_FILE), "{e}");

    // `.cargo` ディレクトリ自体がリンクでも拒否する（配下のファイルは通常ファイルに見える）。
    let link_dir = layout_fixture("digest-link-dir");
    let r = &link_dir.0;
    std::fs::rename(r.join(".cargo"), r.join("real-cargo")).unwrap();
    link(r, &r.join("real-cargo"), ".cargo");
    let e = pinned_config_digests(r).expect_err("ディレクトリのリンク");
    assert!(e.contains(ERR_NOT_REGULAR_DIR), "{e}");
}

// ---- 設定 2 ファイルの sha256 ----
//
// release.yml に書く sha256 は `.cargo/config.toml`・`rust-toolchain.toml` の生バイトの値で、
// 共通ワークフローが実行時に照合する。実ファイルとの一致は `release_workflow_matches_caller_contract` が確かめる。
// xtask は外部クレートを足せない（REQ-3）ため、SHA-256（FIPS 180-4）を純 Rust で実装する。
const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// バイト列の SHA-256 を小文字 16 進 64 文字で返す。
fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for (i, b) in chunk.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *x = x.wrapping_add(y);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

#[test]
fn sha256_matches_known_test_vectors() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    // パディングが 2 ブロックにまたがる長さ（56 バイト）。
    assert_eq!(
        sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
}
// ---- 改行の固定（sha256 が生バイトを見るため） ----

/// リポジトリ直下の `.gitattributes` の期待内容。sha256 を固定する 2 ファイルと、生バイトの行を
/// 照合する `release.yml`、完全一致で照合する `.gitattributes` 自身にだけ `text eol=lf` を指定し、
/// 他のパスには広げない。`core.autocrlf=true` のチェックアウトで CRLF になると sha256 が変わる。
/// 後ろの行が前の行の属性を上書きできるため、行の追加も含めて完全一致で固定する。
const EXPECTED_GITATTRIBUTES: &str = "/.cargo/config.toml text eol=lf
/.gitattributes text eol=lf
/.github/workflows/release.yml text eol=lf
/rust-toolchain.toml text eol=lf
";

/// 改行を LF に固定する対象。`git ls-files` はインデックスの並び（バイト順）で出力するため、その順に並べる。
const LF_PINNED_PATHS: [&str; 4] = [
    ".cargo/config.toml",
    ".gitattributes",
    ".github/workflows/release.yml",
    "rust-toolchain.toml",
];

/// `.gitattributes` の内容が期待内容とバイト単位で一致すること。
fn check_gitattributes(text: &str) -> Result<(), String> {
    if text != EXPECTED_GITATTRIBUTES {
        return Err(format!(
            ".gitattributes が期待内容（4 ファイルへの `text eol=lf` の 4 行だけ、LF 改行）と一致しない: {text:?}"
        ));
    }
    Ok(())
}

/// リポジトリのルートで git を実行し、標準出力を返す（起動できない・非 0 で終わる場合は Err）。
fn git_stdout_in_repo(args: &[&str]) -> Result<String, String> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(repo_root())
        .args(args)
        .output()
        .map_err(|e| format!("git {args:?} を起動できない（スキップせず失敗とする）: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "git {args:?} が失敗した: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    String::from_utf8(output.stdout).map_err(|e| format!("git {args:?} の出力が UTF-8 でない: {e}"))
}

/// `git check-attr text eol -- <paths>` の出力が、各パスについて `text: set`・`eol: lf` であること。
fn check_attr_output(out: &str) -> Result<(), String> {
    let want: String = LF_PINNED_PATHS
        .iter()
        .map(|p| format!("{p}: text: set\n{p}: eol: lf\n"))
        .collect();
    if out != want {
        return Err(format!(
            "git check-attr が 4 ファイルを `text: set`・`eol: lf` と解決しない: {out:?}"
        ));
    }
    Ok(())
}

/// `git ls-files --eol -- <paths>` の出力が、各パスについてインデックス・作業ツリーとも LF（`i/lf`・`w/lf`）で、
/// 属性が `text eol=lf` であること（`git add --renormalize` で差分が出ない状態）。
fn check_ls_files_eol_output(out: &str) -> Result<(), String> {
    let mut seen = Vec::new();
    for line in out.lines() {
        let (fields, path) = line
            .split_once('\t')
            .ok_or(format!("git ls-files --eol の行を解釈できない: {line:?}"))?;
        let fields: Vec<&str> = fields.split_whitespace().collect();
        if fields != ["i/lf", "w/lf", "attr/text", "eol=lf"] {
            return Err(format!(
                "{path} のインデックス・作業ツリー・属性が `i/lf w/lf attr/text eol=lf` でない: {fields:?}"
            ));
        }
        seen.push(path.to_string());
    }
    if seen != LF_PINNED_PATHS {
        return Err(format!(
            "git ls-files --eol の対象が 4 ファイルちょうどでない（追跡されていない等）: {seen:?}"
        ));
    }
    Ok(())
}

#[test]
fn gitattributes_pins_lf_for_digest_pinned_files() {
    check_gitattributes(&read_text(".gitattributes")).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn mutation_gitattributes_changes_are_rejected_with_reason() {
    let reason = ".gitattributes が期待内容";
    for (label, mutated) in [
        (
            "片方の行の削除",
            "/.cargo/config.toml text eol=lf\n".to_string(),
        ),
        (
            "`.gitattributes` 自身の行の削除",
            EXPECTED_GITATTRIBUTES.replacen("/.gitattributes text eol=lf\n", "", 1),
        ),
        (
            "eol=crlf",
            EXPECTED_GITATTRIBUTES.replacen("eol=lf", "eol=crlf", 1),
        ),
        (
            "-text",
            EXPECTED_GITATTRIBUTES.replacen("text eol=lf", "-text", 1),
        ),
        (
            "後ろの行での上書き",
            format!("{EXPECTED_GITATTRIBUTES}*.toml -text\n"),
        ),
        ("CRLF 改行", EXPECTED_GITATTRIBUTES.replace('\n', "\r\n")),
        ("空", String::new()),
    ] {
        let e = check_gitattributes(&mutated).expect_err(label);
        assert!(e.starts_with(reason), "{label}: {e}");
    }
}

#[test]
fn git_resolves_lf_for_digest_pinned_files() {
    // 作業ツリーの `.gitattributes`（未コミットでも読まれる）を git が実際に適用していることと、
    // インデックス・作業ツリーの内容が LF であることを確かめる。
    let mut check_attr = vec!["check-attr", "text", "eol", "--"];
    check_attr.extend(LF_PINNED_PATHS);
    let out = git_stdout_in_repo(&check_attr).unwrap_or_else(|e| panic!("{e}"));
    check_attr_output(&out).unwrap_or_else(|e| panic!("{e}"));
    let mut ls_files = vec!["ls-files", "--eol", "--"];
    ls_files.extend(LF_PINNED_PATHS);
    let out = git_stdout_in_repo(&ls_files).unwrap_or_else(|e| panic!("{e}"));
    check_ls_files_eol_output(&out).unwrap_or_else(|e| panic!("{e}"));
    // 生バイトにも CR が無い（sha256 の照合が見るバイト列そのもの）。
    for rel in LF_PINNED_PATHS {
        assert!(!read_bytes(rel).contains(&b'\r'), "{rel} に CR がある");
    }
}

#[test]
fn mutation_git_eol_outputs_are_rejected_with_reason() {
    // git の出力の判定が空振りしないこと（属性が外れた・CRLF のチェックアウト・追跡外の各形を拒否する）。
    let attr_ok: String = LF_PINNED_PATHS
        .iter()
        .map(|p| format!("{p}: text: set\n{p}: eol: lf\n"))
        .collect();
    check_attr_output(&attr_ok).unwrap_or_else(|e| panic!("{e}"));
    for (label, mutated) in [
        (
            "eol 未指定",
            attr_ok.replacen("eol: lf", "eol: unspecified", 1),
        ),
        (
            "text 未指定",
            attr_ok.replacen("text: set", "text: unspecified", 1),
        ),
        ("eol=crlf", attr_ok.replace("eol: lf", "eol: crlf")),
        ("空", String::new()),
    ] {
        let e = check_attr_output(&mutated).expect_err(label);
        assert!(
            e.contains("`text: set`・`eol: lf` と解決しない"),
            "{label}: {e}"
        );
    }
    let ls_ok: String = LF_PINNED_PATHS
        .iter()
        .map(|p| format!("i/lf    w/lf    attr/text eol=lf      \t{p}\n"))
        .collect();
    check_ls_files_eol_output(&ls_ok).unwrap_or_else(|e| panic!("{e}"));
    for (label, mutated, reason) in [
        (
            "作業ツリーが CRLF",
            ls_ok.replacen("w/lf", "w/crlf", 1),
            "`i/lf w/lf attr/text eol=lf` でない",
        ),
        (
            "インデックスが CRLF",
            ls_ok.replacen("i/lf", "i/crlf", 1),
            "`i/lf w/lf attr/text eol=lf` でない",
        ),
        (
            "属性なし",
            ls_ok.replacen("attr/text eol=lf", "attr/", 1),
            "`i/lf w/lf attr/text eol=lf` でない",
        ),
        (
            "片方が追跡外",
            ls_ok.lines().next().unwrap().to_string(),
            "4 ファイルちょうどでない",
        ),
    ] {
        let e = check_ls_files_eol_output(&mutated).expect_err(label);
        assert!(e.contains(reason), "{label}: {e}");
    }
}
