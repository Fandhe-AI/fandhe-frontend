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
//! これらが 1 つも存在しないことを併せて検査する。
//! 変更が必要なときは、本テストの期待値を同じ PR で見直す（内容の固定は意図的な摩擦）。
//!
//! 配置の検査は release.yml の「guard: Cargo と rustup の設定の検査」（package・build・verify・publish ジョブ）が
//! 呼ぶ共通スクリプト `tools/ci/release-config-guard.sh` と同じ条件にそろえる（codex round 7 の P1）。ガードは `.cargo`・`crates` が通常のディレクトリ、
//! `.cargo/config.toml`・`rust-toolchain.toml` が通常のファイルで、いずれもシンボリックリンクでないこと、
//! 旧形式の `.cargo/config`・`rust-toolchain` が（リンク切れのシンボリックリンクを含めて）存在しないこと、
//! `crates/` 配下をリンクをたどらずに（`find -P`）走査して該当する名前が無いことを求める。
//! `std::fs::read`・`exists()` はリンクをたどり、リンク切れのリンクを「不在」と判定するため使わず、
//! `symlink_metadata` で判定する（`check_config_layout`）。内容の比較は通常ファイルであることを
//! 確かめてから読む。
//!
//! 内容の変異テストは文字列の上で行い、実ファイルは変更しない。配置の変異テストは
//! `CARGO_TARGET_TMPDIR` 配下の一時ディレクトリへシンボリックリンク等を作って行う（Unix のみ）。
//! 改行の固定（codex round 12 の P2）: 固定値の照合（`workflow_pinned_digests_match_real_files`）と
//! 公開ジョブの検査は、作業ツリーの生バイトの sha256 を見る。`core.autocrlf=true` のチェックアウトでは
//! 2 ファイルが CRLF になってダイジェストが変わるため、リポジトリ直下の `.gitattributes` で両パスに
//! `text eol=lf` を指定する。生バイトの行を照合する `release.yml`（`\r` を拒否する）と共通スクリプトにも同じ指定をする。`.gitattributes` 自身も同じ指定で LF に固定する（生バイトを完全一致で
//! 照合するため。Cursor Bugbot の指摘）。`.gitattributes` の内容をこの 10 行と完全一致で固定し、git が実際に
//! 10 ファイルを `text: set`・`eol: lf` と解決すること・インデックスと作業ツリーの内容が LF であることを
//! `git check-attr`・`git ls-files --eol` で確かめる。git を起動できなければスキップせず失敗とする
//! （bash を使う release 系の契約テストと同じ扱い）。
//!
//! 外部クレート依存なし（REQ-3）。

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

/// 配置の検査の Err 文言（変異テストが理由まで照合する）。
const ERR_NOT_REGULAR_DIR: &str = "通常のディレクトリでない";
const ERR_NOT_REGULAR_FILE: &str = "通常のファイルでない";
const ERR_LEGACY_EXISTS: &str = "レガシーの設定ファイル";
const ERR_PACKAGE_LOCAL: &str = "パッケージ内の設定";

/// `root` 直下の `rel` が通常のディレクトリ（シンボリックリンクでない）であること。
/// ガードの `[ -L x ] || [ ! -d x ]` に相当する。`symlink_metadata` はリンクをたどらないため、
/// ディレクトリを指すリンクも「ディレクトリでない」と判定される。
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
/// ガードの `[ -L f ] || [ ! -f f ]` に相当する。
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

/// `root` 直下の `rel` が存在しないこと。ガードの `[ -e x ] || [ -L x ]` の否定に相当し、
/// リンク切れのシンボリックリンクも「存在する」とみなす。`NotFound` だけを不在とし、
/// ほかの取得エラー（権限等）は判定できないため失敗にする（fail-closed）。
fn require_absent(root: &Path, rel: &str) -> Result<(), String> {
    match std::fs::symlink_metadata(root.join(rel)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Ok(_) => Err(format!(
            "{ERR_LEGACY_EXISTS} {rel} が存在する（リンク切れのシンボリックリンクを含む）"
        )),
        Err(e) => Err(format!("{rel} の有無を判定できない: {e}")),
    }
}

/// release.yml の設定ガードと同じ条件で配置を検査する純関数（`root` はリポジトリのルート）。
/// 順序もガードに合わせる: `.cargo` → 固定 2 ファイル → 旧形式 2 件 → `crates` → `crates/` 配下。
fn check_config_layout(root: &Path) -> Result<(), String> {
    require_regular_dir(root, ".cargo")?;
    for rel in [".cargo/config.toml", "rust-toolchain.toml"] {
        require_regular_file(root, rel)?;
    }
    for rel in [".cargo/config", "rust-toolchain"] {
        require_absent(root, rel)?;
    }
    require_regular_dir(root, "crates")?;
    let mut paths = Vec::new();
    collect_paths(&root.join("crates"), "crates", &mut paths)?;
    check_no_package_local_config(&paths)
}

/// 通常ファイルであることを確かめてから内容を読む（リンク先の内容を検査しない）。
fn read_regular(root: &Path, rel: &str) -> Result<String, String> {
    require_regular_file(root, rel)?;
    std::fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel} の読み込みに失敗した: {e}"))
}

fn read(rel: &str) -> String {
    read_regular(&repo_root(), rel).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn cargo_and_toolchain_config_match_pinned_content() {
    check_cargo_config(&read(".cargo/config.toml")).unwrap_or_else(|e| panic!("{e}"));
    check_toolchain(&read("rust-toolchain.toml")).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn config_layout_matches_the_workflow_guard() {
    check_config_layout(&repo_root()).unwrap_or_else(|e| panic!("{e}"));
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

/// `crates/` 配下の相対パス一覧（ファイル・ディレクトリ・シンボリックリンク、`/` 区切り）を再帰的に集める。
/// ガードの `find -P crates` と同じく、シンボリックリンクはたどらず（リンク自体の名前だけを一覧に含める。
/// リンク切れのリンクも含む）、`target/` を含む全ディレクトリを走査する。種別は `symlink_metadata` で
/// 判定し、取得できないエントリは失敗にする（fail-closed）。
fn collect_paths(dir: &Path, rel: &str, out: &mut Vec<String>) -> Result<(), String> {
    let entries =
        std::fs::read_dir(dir).map_err(|e| format!("{} の走査に失敗した: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("ディレクトリエントリの取得に失敗した: {e}"))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{rel}/{name}");
        out.push(path.clone());
        let meta = std::fs::symlink_metadata(entry.path())
            .map_err(|e| format!("{path} の種別を取得できない: {e}"))?;
        if meta.file_type().is_dir() {
            collect_paths(&entry.path(), &path, out)?;
        }
    }
    Ok(())
}

/// 注: パッケージを展開してビルドするのは build ジョブ（package ジョブのダイジェストと照合した .crate を展開した
/// 検証ビルド）と、verify ジョブの `cargo publish --dry-run`（内部で .crate を作り直して展開・ビルドする）だけで、
/// package・publish ジョブは `--no-verify` のため展開・ビルドをしない。この検査が実際に守るのは build の検証
/// ビルドと verify の dry-run で、各ジョブの設定ガード（`find -P crates`）は同じ条件を実行時にも確かめる
/// 多層防御である（イシュー #3943。codex round 13 の P2 で担当ジョブの記述を実装に合わせた）。
///
/// パッケージ内に置かれた toolchain / cargo 設定（`rust-toolchain`・`rust-toolchain.toml`・
/// `.cargo` ディレクトリ）が 1 つでもあれば理由付きで拒否する純関数。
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

#[test]
fn no_package_local_toolchain_or_cargo_config_under_crates() {
    let mut paths = Vec::new();
    collect_paths(&repo_root().join("crates"), "crates", &mut paths)
        .unwrap_or_else(|e| panic!("{e}"));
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

// ---- 配置の変異テスト（シンボリックリンク・リンク切れのリンク。codex round 7 の P1） ----

/// 変異テスト用の一時リポジトリ。自分で作成したディレクトリを、panic した場合も含めて drop 時に削除する
/// ガード（xtask のテストの一時フィクスチャの規則: `CARGO_TARGET_TMPDIR` + `create_new` + `Drop` での後始末。
/// `workflow_release_version_single_line_contract.rs` の `IndexFixture` と同じ方針）。
/// `remove_dir_all` はシンボリックリンクをたどらずリンク自体を消すため、変異で作ったリンクの先は消さない。
#[cfg(unix)]
struct LayoutFixture(PathBuf);

#[cfg(unix)]
impl LayoutFixture {
    fn path(&self) -> &Path {
        &self.0
    }
}

#[cfg(unix)]
impl Drop for LayoutFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `path` に新しいファイルを作って `contents` を書く。同名のファイル・リンクが既にあれば上書きせず失敗する。
#[cfg(unix)]
fn write_new(path: &Path, contents: &str) {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .unwrap_or_else(|e| panic!("新しいファイルを作れない（既存なら上書きしない）: {e}"));
    f.write_all(contents.as_bytes())
        .unwrap_or_else(|e| panic!("書き込めない: {e}"));
}

/// 変異テスト用の一時リポジトリ（`CARGO_TARGET_TMPDIR` 配下、#637）。プロセス ID・連番・時刻で一意な名前の
/// 空ディレクトリを `create_dir` で作り（既存なら消さずに失敗する）、ガードを通る最小の配置
/// （`.cargo/config.toml`・`rust-toolchain.toml`・`crates/foo/src/lib.rs`）を作る。ディレクトリは 1 段ずつ
/// `create_dir`、ファイルは `create_new` で作り、既存のものを上書きしない。
#[cfg(unix)]
fn layout_fixture(label: &str) -> LayoutFixture {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static SEQ: AtomicUsize = AtomicUsize::new(0);
    let base = Path::new(env!("CARGO_TARGET_TMPDIR"));
    std::fs::create_dir_all(base).expect("一時領域を作れない");
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let root = base.join(format!(
        "release-cargo-config-layout-{}-{}-{nanos}-{label}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir(&root)
        .unwrap_or_else(|e| panic!("一時ディレクトリを作れない（既存なら消さずに失敗する）: {e}"));
    // 作成直後にガードへ渡し、以降の失敗（panic）でも後始末されるようにする。
    let fixture = LayoutFixture(root);
    let r = fixture.path();
    for dir in [".cargo", "crates", "crates/foo", "crates/foo/src"] {
        std::fs::create_dir(r.join(dir))
            .unwrap_or_else(|e| panic!("{dir} を作れない（既存なら失敗する）: {e}"));
    }
    write_new(&r.join(".cargo/config.toml"), EXPECTED_CARGO_CONFIG);
    write_new(&r.join("rust-toolchain.toml"), EXPECTED_TOOLCHAIN);
    write_new(&r.join("crates/foo/src/lib.rs"), "");
    fixture
}

/// `root` 配下の `rel` へ、`target`（存在しなくてよい）を指すシンボリックリンクを作る。
#[cfg(unix)]
fn link(root: &Path, target: &Path, rel: &str) {
    std::os::unix::fs::symlink(target, root.join(rel)).unwrap();
}

#[cfg(unix)]
#[test]
fn layout_fixture_passes_and_mutated_layouts_are_rejected_with_reason() {
    let base = layout_fixture("base");
    check_config_layout(base.path()).unwrap_or_else(|e| panic!("基準の配置が通らない: {e}"));
    drop(base);

    // (ラベル, 変異, 期待する理由)。変異はガードを通る基準の配置を 1 箇所だけ崩す。
    type Mutate = fn(&Path);
    let cases: [(&str, Mutate, &str); 13] = [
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
                std::fs::rename(r.join(".cargo/config.toml"), r.join("real-config.toml")).unwrap();
                link(r, &r.join("real-config.toml"), ".cargo/config.toml");
            },
            ERR_NOT_REGULAR_FILE,
        ),
        (
            "toolchain-symlink",
            |r| {
                std::fs::rename(r.join("rust-toolchain.toml"), r.join("real-toolchain.toml"))
                    .unwrap();
                link(r, &r.join("real-toolchain.toml"), "rust-toolchain.toml");
            },
            ERR_NOT_REGULAR_FILE,
        ),
        (
            "cargo-config-missing",
            |r| std::fs::remove_file(r.join(".cargo/config.toml")).unwrap(),
            ERR_NOT_REGULAR_FILE,
        ),
        (
            "cargo-config-is-dir",
            |r| {
                std::fs::remove_file(r.join(".cargo/config.toml")).unwrap();
                std::fs::create_dir(r.join(".cargo/config.toml")).unwrap();
            },
            ERR_NOT_REGULAR_FILE,
        ),
        (
            "legacy-cargo-config-file",
            |r| write_new(&r.join(".cargo/config"), ""),
            ERR_LEGACY_EXISTS,
        ),
        (
            "legacy-cargo-config-dangling",
            |r| link(r, &r.join("missing"), ".cargo/config"),
            ERR_LEGACY_EXISTS,
        ),
        (
            "legacy-toolchain-dangling",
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
            "nested-toolchain-dangling",
            |r| link(r, &r.join("missing"), "crates/foo/rust-toolchain.toml"),
            ERR_PACKAGE_LOCAL,
        ),
        (
            "nested-cargo-dir-symlink",
            |r| {
                std::fs::create_dir(r.join("elsewhere")).unwrap();
                link(r, &r.join("elsewhere"), "crates/foo/.cargo");
            },
            ERR_PACKAGE_LOCAL,
        ),
        (
            "nested-legacy-toolchain-file",
            |r| write_new(&r.join("crates/foo/rust-toolchain"), ""),
            ERR_PACKAGE_LOCAL,
        ),
        (
            // ガードの `find -P crates` は `target/` も走査するため、テストも除外しない。
            "nested-under-target",
            |r| {
                std::fs::create_dir(r.join("crates/foo/target")).unwrap();
                std::fs::create_dir(r.join("crates/foo/target/.cargo")).unwrap();
            },
            ERR_PACKAGE_LOCAL,
        ),
    ];
    for (label, mutate, reason) in cases {
        let fixture = layout_fixture(label);
        mutate(fixture.path());
        let e = check_config_layout(fixture.path()).expect_err(label);
        assert!(e.contains(reason), "{label}: {e}");
    }
}

#[cfg(unix)]
#[test]
fn dangling_legacy_symlink_is_invisible_to_exists_but_rejected() {
    // 以前の検査（`Path::exists()`）がリンク切れのリンクを見逃すことの確認（反例の固定）。
    let fixture = layout_fixture("dangling-exists");
    let root = fixture.path();
    link(root, &root.join("missing"), "rust-toolchain");
    assert!(
        !root.join("rust-toolchain").exists(),
        "exists() はリンクをたどる前提"
    );
    let e = check_config_layout(root).expect_err("リンク切れ");
    assert!(e.contains(ERR_LEGACY_EXISTS), "{e}");
    // 通常ファイルの確認より前に内容を読まない（リンク先の内容で通さない）。
    let fixture2 = layout_fixture("read-regular");
    let root2 = fixture2.path();
    std::fs::rename(root2.join("rust-toolchain.toml"), root2.join("real.toml")).unwrap();
    link(root2, &root2.join("real.toml"), "rust-toolchain.toml");
    let e = read_regular(root2, "rust-toolchain.toml").expect_err("リンクは読まない");
    assert!(e.contains(ERR_NOT_REGULAR_FILE), "{e}");
    // 固定 sha256 の照合に使うバイト読みも同じ（リンク先の内容で sha256 を通さない）。
    let e = read_regular_bytes(root2, "rust-toolchain.toml").expect_err("バイト読みもリンクを拒否");
    assert!(e.contains(ERR_NOT_REGULAR_FILE), "{e}");
    assert!(
        read_regular_bytes(root2, "real.toml").is_ok(),
        "通常ファイルは読める"
    );
}

// ---- release.yml の設定検査ステップの固定値（イシュー #3943） ----
//
// publish ジョブ（`id-token: write`）は、認証の前に rustup と cargo を実行し、これらが上記 2 ファイルを読む。
// 公開ジョブの中でも検査できるよう、release.yml の「guard: Cargo と rustup の設定の検査」ステップが呼ぶ
// 共通スクリプト（`tools/ci/release-config-guard.sh`）が実ファイルの sha256 を固定値として持つ。ここでは固定値が
// 実ファイルと一致することを確かめる（内容の変更時は本テストの期待値・スクリプトの固定値・上の固定内容を同じ PR で
// 見直す）。release.yml 自身には固定値を持たせない（`release_yml_has_no_pinned_digests`）。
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

/// 共通スクリプト（`tools/ci/release-config-guard.sh`）のリポジトリルートからの相対パス。
const GUARD_SCRIPT_PATH: &str = "tools/ci/release-config-guard.sh";

/// 固定値の行はスクリプトに 1 件ずつ。4 ジョブが同じスクリプトを呼ぶため、ジョブごとの複製は無い
/// （呼び出しの同一性は `workflow_release_expected_sha_contract.rs` が全文固定する）。
const PINNED_DIGEST_OCCURRENCES: usize = 1;

/// スクリプトの `name="<64 桁>"` 形式（行頭）の固定値を取り出す。行は `PINNED_DIGEST_OCCURRENCES` 件ちょうどで、
/// 全て同じ値であること（二重定義で片方だけ改変される形を拒否する）。
fn workflow_pinned_digest(script: &str, name: &str) -> Result<String, String> {
    let prefix = format!("{name}=\"");
    let found: Vec<&str> = script
        .lines()
        .filter_map(|l| l.strip_prefix(&prefix))
        .collect();
    if found.is_empty() {
        return Err(format!("{GUARD_SCRIPT_PATH} に {name} の固定値が無い"));
    }
    if found.len() != PINNED_DIGEST_OCCURRENCES {
        return Err(format!(
            "{GUARD_SCRIPT_PATH} の {name} が {PINNED_DIGEST_OCCURRENCES} 件でない（{} 件）",
            found.len()
        ));
    }
    let mut values = Vec::new();
    for r in found {
        let v = r
            .strip_suffix('"')
            .ok_or_else(|| format!("{GUARD_SCRIPT_PATH} の {name} の行が `\"` で終わらない"))?;
        if v.len() != 64 || !v.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(format!("{name} が 64 桁の小文字 16 進でない"));
        }
        values.push(v);
    }
    if values.iter().any(|v| *v != values[0]) {
        return Err(format!("{GUARD_SCRIPT_PATH} の {name} が一致しない"));
    }
    Ok(values[0].to_string())
}

fn check_pinned_digests(
    workflow: &str,
    cargo_config: &[u8],
    toolchain: &[u8],
) -> Result<(), String> {
    for (name, data, label) in [
        (
            "expected_cargo_config_sha256",
            cargo_config,
            ".cargo/config.toml",
        ),
        (
            "expected_toolchain_sha256",
            toolchain,
            "rust-toolchain.toml",
        ),
    ] {
        let pinned = workflow_pinned_digest(workflow, name)?;
        let actual = sha256_hex(data);
        if pinned != actual {
            return Err(format!(
                "{GUARD_SCRIPT_PATH} の {name} が実ファイル {label} の sha256 と一致しない（固定値 {pinned}、実際 {actual}）"
            ));
        }
    }
    Ok(())
}

/// 通常ファイルであることを確かめてからバイト列を読む（`read_regular` のバイト版。リンク先を読まない）。
fn read_regular_bytes(root: &Path, rel: &str) -> Result<Vec<u8>, String> {
    require_regular_file(root, rel)?;
    std::fs::read(root.join(rel)).map_err(|e| format!("{rel} の読み込みに失敗した: {e}"))
}

fn read_bytes(rel: &str) -> Vec<u8> {
    read_regular_bytes(&repo_root(), rel).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn workflow_pinned_digests_match_real_files() {
    let wf = read(GUARD_SCRIPT_PATH);
    check_pinned_digests(
        &wf,
        &read_bytes(".cargo/config.toml"),
        &read_bytes("rust-toolchain.toml"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn mutation_pinned_digest_changes_are_rejected_with_reason() {
    // 理由: 実ファイルだけを変えてワークフローの固定値を更新し忘れると、公開ジョブの検査が常に失敗する
    // （逆に固定値だけ改変すると、別内容のファイルを通す検査になり得る）。
    let wf = read(GUARD_SCRIPT_PATH);
    let cfg = read_bytes(".cargo/config.toml");
    let tc = read_bytes("rust-toolchain.toml");
    let reason = "の sha256 と一致しない";
    // 実ファイルの内容が変わった場合。
    let mut cfg2 = cfg.clone();
    cfg2.extend_from_slice(b"[build]\nrustc-wrapper = \"./evil.sh\"\n");
    let e = check_pinned_digests(&wf, &cfg2, &tc).expect_err("config 変更");
    assert!(
        e.contains(reason) && e.contains("expected_cargo_config_sha256"),
        "{e}"
    );
    let mut tc2 = tc.clone();
    tc2.extend_from_slice(b"path = \"/tmp/evil\"\n");
    let e = check_pinned_digests(&wf, &cfg, &tc2).expect_err("toolchain 変更");
    assert!(
        e.contains(reason) && e.contains("expected_toolchain_sha256"),
        "{e}"
    );
    // 固定値が改変された・形式が不正・欠落した場合。
    let pinned = workflow_pinned_digest(&wf, "expected_toolchain_sha256").unwrap();
    let e = check_pinned_digests(&wf.replace(&pinned, &"0".repeat(64)), &cfg, &tc)
        .expect_err("固定値の改変");
    assert!(e.contains(reason), "{e}");
    let e = check_pinned_digests(&wf.replace(&pinned, "xyz"), &cfg, &tc).expect_err("形式不正");
    assert!(e.contains("64 桁の小文字 16 進でない"), "{e}");
    let e = check_pinned_digests("", &cfg, &tc).expect_err("欠落");
    assert!(e.contains("固定値が無い"), "{e}");
    // 二重定義（件数の不一致）と、値の異なる二重定義。
    let line = format!("expected_toolchain_sha256=\"{pinned}\"\n");
    let added = format!("{wf}{line}");
    let e = check_pinned_digests(&added, &cfg, &tc).expect_err("追加");
    assert!(e.contains("件でない"), "{e}");
    let other = format!("{wf}expected_toolchain_sha256=\"{}\"\n", "0".repeat(64));
    let e = check_pinned_digests(&other, &cfg, &tc).expect_err("値の異なる二重定義");
    assert!(e.contains("件でない"), "{e}");
    let removed = wf.replacen(&line, "", 1);
    let e = check_pinned_digests(&removed, &cfg, &tc).expect_err("削除");
    assert!(e.contains("固定値が無い"), "{e}");
}

#[test]
fn release_yml_has_no_pinned_digests() {
    // 固定値は共通スクリプトにだけ置く。release.yml に値・代入が残ると、スクリプトと食い違う二重管理になり、
    // 4 ジョブの複製に戻りやすい。
    let wf = read(".github/workflows/release.yml");
    let script = read(GUARD_SCRIPT_PATH);
    for name in ["expected_cargo_config_sha256", "expected_toolchain_sha256"] {
        assert!(!wf.contains(name), "release.yml に {name} が残っている");
        let pinned = workflow_pinned_digest(&script, name).unwrap_or_else(|e| panic!("{e}"));
        assert!(
            !wf.contains(&pinned),
            "release.yml に {name} の値が残っている"
        );
    }
}

/// リポジトリ直下の `.gitattributes` の期待内容（codex round 12 の P2）。固定値の照合が生バイトを見る
/// 2 ファイルと、生バイトを完全一致で照合する `.gitattributes` 自身にだけ `text eol=lf` を指定し、他のパスには
/// 広げない（`.gitattributes` 自身を外すと、`core.autocrlf=true` のチェックアウトで本ファイルが CRLF になり
/// `check_gitattributes` が失敗する。Cursor Bugbot の指摘）。後ろの行が前の行の属性を上書きできるため、
/// 行の追加も含めて完全一致で固定する（このファイルを変えるときは本テストを同じ PR で見直す）。
const EXPECTED_GITATTRIBUTES: &str = "/.cargo/config.toml text eol=lf
/.gitattributes text eol=lf
/.github/workflows/release.yml text eol=lf
/rust-toolchain.toml text eol=lf
/tools/ci/release-config-guard.sh text eol=lf
/tools/ci/release-package-build.sh text eol=lf
/tools/ci/release-package-digest.sh text eol=lf
/tools/ci/release-publish.sh text eol=lf
/tools/ci/release-rustup-setup.sh text eol=lf
/tools/ci/release-verify.sh text eol=lf
";

/// 改行を LF に固定する対象（固定値の照合が生バイトの sha256 を見る 2 ファイルと、内容を生バイトで完全一致させる
/// `.gitattributes`）。`git ls-files` はインデックスの並び（バイト順）で出力するため、その順に並べる。
const LF_PINNED_PATHS: [&str; 10] = [
    ".cargo/config.toml",
    ".gitattributes",
    ".github/workflows/release.yml",
    "rust-toolchain.toml",
    "tools/ci/release-config-guard.sh",
    "tools/ci/release-package-build.sh",
    "tools/ci/release-package-digest.sh",
    "tools/ci/release-publish.sh",
    "tools/ci/release-rustup-setup.sh",
    "tools/ci/release-verify.sh",
];

/// `.gitattributes` の内容が期待内容とバイト単位で一致すること。
fn check_gitattributes(text: &str) -> Result<(), String> {
    if text != EXPECTED_GITATTRIBUTES {
        return Err(format!(
            ".gitattributes が期待内容（10 ファイルへの `text eol=lf` の 10 行だけ、LF 改行）と一致しない: {text:?}"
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
            "git check-attr が 10 ファイルを `text: set`・`eol: lf` と解決しない: {out:?}"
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
            "git ls-files --eol の対象が 10 ファイルちょうどでない（追跡されていない等）: {seen:?}"
        ));
    }
    Ok(())
}

#[test]
fn gitattributes_pins_lf_for_digest_pinned_files() {
    check_gitattributes(&read(".gitattributes")).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn mutation_gitattributes_changes_are_rejected_with_reason() {
    // 理由（codex round 12 の P2）: 指定が欠ける・`eol=crlf` や `-text` に変わる・後ろの行で上書きされると、
    // `core.autocrlf=true` のチェックアウトで 2 ファイルが CRLF になり、固定値の照合と公開ジョブの検査が
    // 失敗する（逆に固定値を CRLF の内容へ合わせると、LF のチェックアウトで失敗する）。
    let reason = ".gitattributes が期待内容";
    let one = "/.cargo/config.toml text eol=lf\n";
    for (label, mutated) in [
        ("片方の行の削除", one.to_string()),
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
    // インデックス・作業ツリーの内容が LF であること（`git add --renormalize` で差分が出ないこと）を確かめる。
    let mut check_attr = vec!["check-attr", "text", "eol", "--"];
    check_attr.extend(LF_PINNED_PATHS);
    let out = git_stdout_in_repo(&check_attr).unwrap_or_else(|e| panic!("{e}"));
    check_attr_output(&out).unwrap_or_else(|e| panic!("{e}"));
    let mut ls_files = vec!["ls-files", "--eol", "--"];
    ls_files.extend(LF_PINNED_PATHS);
    let out = git_stdout_in_repo(&ls_files).unwrap_or_else(|e| panic!("{e}"));
    check_ls_files_eol_output(&out).unwrap_or_else(|e| panic!("{e}"));
    // 生バイトにも CR が無い（固定値の照合が見るバイト列そのもの）。
    for rel in LF_PINNED_PATHS {
        assert!(!read_bytes(rel).contains(&b'\r'), "{rel} に CR がある");
    }
}

#[test]
fn mutation_git_eol_outputs_are_rejected_with_reason() {
    // git の出力の判定が空振りしないこと（属性が外れた・CRLF のチェックアウト・追跡外の各形を拒否する）。
    let attr_ok: String = LF_PINNED_PATHS
        .iter()
        .map(|p| {
            format!(
                "{p}: text: set
{p}: eol: lf
"
            )
        })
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
        .map(|p| {
            format!(
                "i/lf    w/lf    attr/text eol=lf      	{p}
"
            )
        })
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
            "10 ファイルちょうどでない",
        ),
    ] {
        let e = check_ls_files_eol_output(&mutated).expect_err(label);
        assert!(e.contains(reason), "{label}: {e}");
    }
}
