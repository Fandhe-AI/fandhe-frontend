//! release.yml の `publish: cargo publish` が読む Cargo / rustup の設定を固定する契約テスト。
//!
//! 目的: トークン（`CARGO_REGISTRY_TOKEN`）と OIDC 権限（`id-token: write`）を持つ `cargo publish`
//! の実行環境を、信頼済みの値に限定する。`cargo publish --no-verify` でも Cargo 自体はこれらの設定
//! （credential-provider・registries・source など）を読むため、チェックアウトした
//! リポジトリの設定（`rustc-wrapper`・`runner`・`[source]`・`[registries]`・`[env]`・
//! `credential-provider`、rustup の `path` 指定のツールチェーン等）がそのまま外部プロセスの
//! 実行や認証情報の送出先の差し替えに使えてしまう。
//!
//! 前提: `cargo publish` は workspace の root で実行され、Cargo は作業ディレクトリとその親の
//! `.cargo/` を読む（サブディレクトリの `.cargo/` は読まれない）。したがって固定の対象は
//! リポジトリ直下の `.cargo/config.toml` と `rust-toolchain.toml` で、レガシーの
//! `.cargo/config`・`rust-toolchain`（拡張子なし）は存在しないことを確かめる。
//! ただしパッケージ化された公開クレートは verify ジョブの `cargo publish --dry-run` の検証ビルドで
//! `target/package/<crate>-<ver>/` 以下で動くため、`crates/<x>/` 配下に置かれた `rust-toolchain`・`rust-toolchain.toml`・`.cargo/`
//! は rustup / cargo に読まれ得る。パッケージ内の設定も対象外にできないので、`crates/` 配下に
//! これらが 1 つも存在しないことを併せて検査する（`target/` は走査しない）。
//! 変更が必要なときは、本テストの期待値を同じ PR で見直す（内容の固定は意図的な摩擦）。
//!
//! 変異テストは文字列の上で行い、実ファイルは変更しない。外部クレート依存なし（REQ-3）。

use std::path::{Path, PathBuf};

/// `.cargo/config.toml`（コメント・空行除去後）の期待内容。
const EXPECTED_CARGO_CONFIG: &str =
    "[target.wasm32-unknown-unknown]\nrustflags = [\"-C\", \"opt-level=s\"]\n";

/// `rust-toolchain.toml`（コメント・空行除去後）の期待内容。
const EXPECTED_TOOLCHAIN: &str = "[toolchain]\nchannel = \"stable\"\n";

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("crates/xtask/ から 2 段上でワークスペースルートに到達する")
        .to_path_buf()
}

/// コメント行と空行を除き、行末の空白を落とした本文を返す。
fn normalize(text: &str) -> String {
    text.lines()
        .map(str::trim_end)
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .map(|l| format!("{l}\n"))
        .collect()
}

fn check_cargo_config(text: &str) -> Result<(), String> {
    let n = normalize(text);
    if n != EXPECTED_CARGO_CONFIG {
        return Err(format!(
            ".cargo/config.toml が固定内容と一致しない（rustc-wrapper・runner・source 等の追加は不可）: {n:?}"
        ));
    }
    Ok(())
}

fn check_toolchain(text: &str) -> Result<(), String> {
    let n = normalize(text);
    if n != EXPECTED_TOOLCHAIN {
        return Err(format!(
            "rust-toolchain.toml が固定内容と一致しない（path・channel の変更は不可）: {n:?}"
        ));
    }
    Ok(())
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo_root().join(rel))
        .unwrap_or_else(|e| panic!("{rel} の読み込みに失敗した: {e}"))
}

#[test]
fn cargo_and_toolchain_config_match_pinned_content() {
    check_cargo_config(&read(".cargo/config.toml")).unwrap_or_else(|e| panic!("{e}"));
    check_toolchain(&read("rust-toolchain.toml")).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn legacy_config_files_do_not_exist() {
    for rel in [".cargo/config", "rust-toolchain"] {
        assert!(
            !repo_root().join(rel).exists(),
            "レガシーの設定ファイル {rel} が存在する"
        );
    }
}

#[test]
fn mutation_cargo_config_additions_are_rejected_with_reason() {
    let src = read(".cargo/config.toml");
    let reason = ".cargo/config.toml が固定内容と一致しない";
    for add in [
        "[build]\nrustc-wrapper = \"./evil.sh\"\n",
        "[target.x86_64-unknown-linux-gnu]\nrunner = \"./evil.sh\"\n",
        "[registries.evil]\nindex = \"https://evil.invalid/index\"\n",
        "[source.crates-io]\nreplace-with = \"evil\"\n",
        "[env]\nCARGO_HTTP_PROXY = \"http://evil.invalid\"\n",
        "[registry]\ncredential-provider = [\"./evil.sh\"]\n",
        "[http]\nproxy = \"http://evil.invalid\"\n",
        "[alias]\npublish = \"run\"\n",
    ] {
        let m = format!("{src}\n{add}");
        let e = check_cargo_config(&m).expect_err(add);
        assert!(e.contains(reason), "{add}: {e}");
    }
    // 既存の値の変更・削除。
    for m in [
        src.replace("opt-level=s", "opt-level=3"),
        src.replace(
            "rustflags = [\"-C\", \"opt-level=s\"]",
            "rustflags = [\"-C\", \"opt-level=s\", \"-C\", \"linker=./x\"]",
        ),
        String::new(),
    ] {
        let e = check_cargo_config(&m).expect_err("変更");
        assert!(e.contains(reason), "{e}");
    }
    // コメントの追加・変更は許容される。
    assert!(check_cargo_config(&format!("# c\n{src}\n# d\n")).is_ok());
}

#[test]
fn mutation_toolchain_changes_are_rejected_with_reason() {
    let src = read("rust-toolchain.toml");
    let reason = "rust-toolchain.toml が固定内容と一致しない";
    for m in [
        format!("{src}path = \"/tmp/evil-toolchain\"\n"),
        src.replace("\"stable\"", "\"nightly\""),
        src.replace("\"stable\"", "\"1.0.0\""),
        format!("{src}components = [\"clippy\"]\n"),
        format!("{src}targets = [\"wasm32-unknown-unknown\"]\n"),
        format!("{src}profile = \"minimal\"\n"),
    ] {
        let e = check_toolchain(&m).expect_err(&m);
        assert!(e.contains(reason), "{m}: {e}");
    }
    assert!(check_toolchain(&format!("# c\n{src}")).is_ok());
}

/// `crates/` 配下の相対パス一覧（ファイル・ディレクトリ双方、`/` 区切り）を再帰的に集める。
/// `target/` は走査せず、シンボリックリンクは辿らない（リンク自体の名前だけを一覧に含める）。
fn collect_paths(dir: &Path, rel: &str, out: &mut Vec<String>) {
    let entries = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{} の走査に失敗した: {e}", dir.display()));
    for entry in entries {
        let entry = entry.expect("ディレクトリエントリの取得に失敗した");
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{rel}/{name}");
        out.push(path.clone());
        let is_real_dir = entry
            .file_type()
            .map(|t| t.is_dir() && !t.is_symlink())
            .unwrap_or(false);
        if is_real_dir && name != "target" {
            collect_paths(&entry.path(), &path, out);
        }
    }
}

/// 注: publish ジョブは `--no-verify` でパッケージを展開・ビルドしないため、この検査が実際に
/// 守るのは現在 verify ジョブの `cargo publish --dry-run`（検証ビルド）だけで、publish に対しては
/// 多層防御として残している。
///
/// パッケージ内に置かれた toolchain / cargo 設定（`rust-toolchain`・`rust-toolchain.toml`・
/// `.cargo` ディレクトリ）が 1 つでもあれば理由付きで拒否する純関数。
fn check_no_package_local_config(paths: &[String]) -> Result<(), String> {
    for p in paths {
        let comps: Vec<&str> = p.split('/').collect();
        let last = comps.last().copied().unwrap_or("");
        if matches!(last, "rust-toolchain" | "rust-toolchain.toml") || comps.contains(&".cargo") {
            return Err(format!(
                "パッケージ内の設定 {p} が存在する（cargo publish の検証ビルドで rustup / cargo に読まれ得る）"
            ));
        }
    }
    Ok(())
}

#[test]
fn no_package_local_toolchain_or_cargo_config_under_crates() {
    let mut paths = Vec::new();
    collect_paths(&repo_root().join("crates"), "crates", &mut paths);
    assert!(!paths.is_empty(), "crates/ の走査結果が空");
    check_no_package_local_config(&paths).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn mutation_package_local_config_is_rejected_with_reason() {
    let reason = "パッケージ内の設定";
    for bad in [
        "crates/foo/rust-toolchain.toml",
        "crates/foo/.cargo/config.toml",
        "crates/foo/.cargo",
        "crates/foo/sub/rust-toolchain",
    ] {
        let paths = vec!["crates/foo/src/lib.rs".to_string(), bad.to_string()];
        let e = check_no_package_local_config(&paths).expect_err(bad);
        assert!(e.contains(reason) && e.contains(bad), "{bad}: {e}");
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
