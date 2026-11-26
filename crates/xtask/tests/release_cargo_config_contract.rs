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

// ---- release.yml の設定検査ステップの固定値（イシュー #3943） ----
//
// publish ジョブ（`id-token: write`）は、認証の前に rustup と cargo を実行し、これらが上記 2 ファイルを読む。
// 公開ジョブの中でも検査できるよう、release.yml の「guard: Cargo と rustup の設定の検査」ステップが
// 実ファイルの sha256 をワークフローへ固定値として持つ。ここでは固定値が実ファイルと一致することを確かめる
// （内容の変更時は本テストの期待値・ワークフローの固定値・上の固定内容を同じ PR で見直す）。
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

/// release.yml の `name=\"<64 桁>\"` 形式の固定値を 1 件だけ取り出す。
fn workflow_pinned_digest(workflow: &str, name: &str) -> Result<String, String> {
    let prefix = format!("          {name}=\"");
    let mut found = workflow.lines().filter_map(|l| l.strip_prefix(&prefix));
    let v = found
        .next()
        .and_then(|r| r.strip_suffix('"'))
        .ok_or_else(|| format!("release.yml に {name} の固定値が無い"))?;
    if found.next().is_some() {
        return Err(format!("release.yml に {name} が複数ある"));
    }
    if v.len() != 64 || !v.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return Err(format!("{name} が 64 桁の小文字 16 進でない"));
    }
    Ok(v.to_string())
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
                "release.yml の {name} が実ファイル {label} の sha256 と一致しない（固定値 {pinned}、実際 {actual}）"
            ));
        }
    }
    Ok(())
}

fn read_bytes(rel: &str) -> Vec<u8> {
    std::fs::read(repo_root().join(rel))
        .unwrap_or_else(|e| panic!("{rel} の読み込みに失敗した: {e}"))
}

#[test]
fn workflow_pinned_digests_match_real_files() {
    let wf = read(".github/workflows/release.yml");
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
    let wf = read(".github/workflows/release.yml");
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
}
