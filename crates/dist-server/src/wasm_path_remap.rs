//! wasm 成果物にビルド機の絶対パス（ホーム配下の cargo home・rustup toolchain・checkout 先）を残さないための
//! `--remap-path-prefix` 生成と、成果物の漏れ検査。
//!
//! `build.rs` のネスト `cargo build` と `crates/wasm-full/tests/bundle_size.rs` が `#[path]` で共有する。
//! rustflags は `RUSTFLAGS` ではなく cargo の `--config` で渡す（`RUSTFLAGS` があると `.cargo/config.toml` の
//! `opt-level=s` が無視されるため）。一致する remap は後ろのものが優先されるので、一般的なものを先に並べる。
//! 検査は値を出さず、見つかった種別のラベルだけを返す（パスやユーザー名をログへ出さない）。

use std::path::{Path, PathBuf};
use std::process::Command;

/// ネストビルドと `rustc` 検出へ引き継ぐ環境変数の許可リスト（これ以外は遮断する）。
/// `build.rs` と `bundle_size.rs` が同じ関数を使い、計測と配布物の環境を揃える。
pub fn nested_build_env() -> Vec<(String, String)> {
    [
        "PATH",
        "HOME",
        "CARGO_HOME",
        "RUSTUP_HOME",
        "RUSTUP_TOOLCHAIN",
    ]
    .iter()
    .filter_map(|key| std::env::var(key).ok().map(|v| (key.to_string(), v)))
    .collect()
}

/// remap の置き換え元になるビルド機のパス。未取得のものは `None` / 空で、その remap を出さない。
#[derive(Debug, Default, Clone)]
pub struct RemapInputs {
    pub home: Option<PathBuf>,
    pub cargo_home: Option<PathBuf>,
    pub sysroot: Option<PathBuf>,
    pub rustc_commit: Option<String>,
    /// ワークスペースルート（論理パスと物理パスの両方を入れてよい）。
    pub roots: Vec<PathBuf>,
}

/// 意味のあるパスか（空・`/` だけの値は remap・検査の対象にしない）。
fn meaningful(path: &Path) -> bool {
    path.components().count() > 1
}

fn with_trailing_slash(path: &Path) -> Option<String> {
    let s = path.to_str()?;
    Some(if s.ends_with('/') {
        s.to_string()
    } else {
        format!("{s}/")
    })
}

impl RemapInputs {
    /// ネストビルドと同じ環境（`env`）・cwd で `rustc` を呼び、sysroot と commit-hash を求める。
    /// 失敗は内部パスを含まないメッセージで返す。
    pub fn detect(workspace_root: &Path, env: &[(String, String)]) -> Result<Self, String> {
        let lookup = |key: &str| {
            env.iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| PathBuf::from(v))
                .filter(|p| meaningful(p))
        };
        let home = lookup("HOME");
        let cargo_home = lookup("CARGO_HOME").or_else(|| home.as_ref().map(|h| h.join(".cargo")));

        let run = |args: &[&str]| -> Result<String, String> {
            let mut command = Command::new("rustc");
            command.env_clear().current_dir(workspace_root).args(args);
            for (k, v) in env {
                command.env(k, v);
            }
            let output = command
                .output()
                .map_err(|_| "failed to spawn `rustc` for path remap detection".to_string())?;
            if !output.status.success() {
                return Err("`rustc` failed during path remap detection".to_string());
            }
            String::from_utf8(output.stdout)
                .map_err(|_| "`rustc` output is not UTF-8 during path remap detection".to_string())
        };
        let sysroot = run(&["--print", "sysroot"])?;
        let version = run(&["-vV"])?;
        let rustc_commit = version
            .lines()
            .find_map(|l| l.strip_prefix("commit-hash: "))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit()));

        let mut roots = vec![workspace_root.to_path_buf()];
        if let Ok(real) = workspace_root.canonicalize() {
            if real != workspace_root {
                roots.push(real);
            }
        }
        Ok(Self {
            home,
            cargo_home,
            sysroot: Some(PathBuf::from(sysroot.trim())).filter(|p| meaningful(p)),
            rustc_commit,
            roots,
        })
    }
}

/// rustc へ渡す `--remap-path-prefix=<from>=<to>` の並び。非 UTF-8 のパスは `Err`（fail-closed）。
pub fn remap_flags(inputs: &RemapInputs) -> Result<Vec<String>, String> {
    let non_utf8 = || "build machine path is not valid UTF-8; cannot remap".to_string();
    let mut flags = Vec::new();
    let mut push = |from: String, to: &str| flags.push(format!("--remap-path-prefix={from}={to}"));

    if let Some(home) = inputs.home.as_deref().filter(|p| meaningful(p)) {
        push(with_trailing_slash(home).ok_or_else(non_utf8)?, "~/");
    }
    if let Some(cargo_home) = inputs.cargo_home.as_deref().filter(|p| meaningful(p)) {
        push(
            with_trailing_slash(cargo_home).ok_or_else(non_utf8)?,
            "/cargo/",
        );
    }
    if let (Some(sysroot), Some(commit)) = (inputs.sysroot.as_deref(), &inputs.rustc_commit) {
        let src = sysroot.join("lib/rustlib/src/rust");
        push(
            with_trailing_slash(&src).ok_or_else(non_utf8)?,
            &format!("/rustc/{commit}/"),
        );
    }
    for root in inputs.roots.iter().filter(|p| meaningful(p)) {
        push(with_trailing_slash(root).ok_or_else(non_utf8)?, "");
    }
    Ok(flags)
}

/// `--config` に渡す `target.wasm32-unknown-unknown.rustflags=[...]`（TOML の basic string としてエスケープ済み）。
pub fn cargo_config_arg(flags: &[String]) -> Result<String, String> {
    let mut items = Vec::with_capacity(flags.len());
    for flag in flags {
        let mut escaped = String::with_capacity(flag.len() + 2);
        escaped.push('"');
        for c in flag.chars() {
            match c {
                '"' => escaped.push_str("\\\""),
                '\\' => escaped.push_str("\\\\"),
                c if c.is_control() => {
                    return Err("build machine path contains a control character".to_string());
                }
                c => escaped.push(c),
            }
        }
        escaped.push('"');
        items.push(escaped);
    }
    Ok(format!(
        "target.wasm32-unknown-unknown.rustflags=[{}]",
        items.join(",")
    ))
}

/// remap の置き換え先のうち絶対パスの形のもの（`~/` と空文字は needle と衝突しない）。
fn remap_targets(inputs: &RemapInputs) -> Vec<String> {
    let mut targets = vec!["/cargo/".to_string()];
    if let Some(commit) = &inputs.rustc_commit {
        targets.push(format!("/rustc/{commit}/"));
    }
    targets
}

/// 成果物に含まれてはならないバイト列（ラベル付き）。実際に漏れる形（ホーム・cargo registry・rust-src・checkout 先）に絞る。
/// remap の置き換え先と前方一致で重なる needle は除く（`CARGO_HOME=/cargo` 等では remap 後の値と区別できず、漏れる情報もない）。
pub fn leak_needles(inputs: &RemapInputs) -> Vec<(&'static str, Vec<u8>)> {
    let mut needles = Vec::new();
    let mut add = |label: &'static str, path: Option<PathBuf>, suffix: &str| {
        if let Some(p) = path.filter(|p| meaningful(p)) {
            if let Some(s) = p.to_str() {
                needles.push((
                    label,
                    format!("{}{suffix}", s.trim_end_matches('/')).into_bytes(),
                ));
            }
        }
    };
    add("HOME", inputs.home.clone(), "/");
    add(
        "CARGO_HOME",
        inputs.cargo_home.as_ref().map(|p| p.join("registry")),
        "/",
    );
    add(
        "SYSROOT",
        inputs.sysroot.as_ref().map(|p| p.join("lib/rustlib")),
        "/",
    );
    for root in &inputs.roots {
        add("WORKSPACE_ROOT", Some(root.clone()), "/");
    }
    let targets = remap_targets(inputs);
    needles.retain(|(_, n)| {
        !targets
            .iter()
            .any(|t| n.starts_with(t.as_bytes()) || t.as_bytes().starts_with(n))
    });
    needles
}

/// needle が `/root/` のような単一セグメントか。相対パスの途中にも現れうるため、そのままでは照合しない。
fn is_single_segment(needle: &[u8]) -> bool {
    let inner = needle.strip_prefix(b"/").unwrap_or(needle);
    let inner = inner.strip_suffix(b"/").unwrap_or(inner);
    !inner.contains(&b'/')
}

/// ディレクトリ直下の項目名（ディレクトリは末尾 `/` 付き）。読めない・非 UTF-8 の名前があれば `None`。
fn list_dir(dir: &Path) -> Option<Vec<String>> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(dir).ok()? {
        let entry = entry.ok()?;
        let mut name = entry.file_name().into_string().ok()?;
        if entry.path().is_dir() {
            name.push('/');
        }
        names.push(name);
    }
    Some(names)
}

/// 照合に使う needle の並び。単一セグメントの needle はビルド機上の直下の項目ごとの 2 セグメントへ広げる。
/// 漏れるパスは実在する項目を通るため、相対パスの途中の `/root/` 等とは区別できる。列挙できなければ元の needle のまま照合する。
fn expand_needle(needle: &[u8], list: &dyn Fn(&Path) -> Option<Vec<String>>) -> Vec<Vec<u8>> {
    if !is_single_segment(needle) {
        return vec![needle.to_vec()];
    }
    let Ok(s) = std::str::from_utf8(needle) else {
        return vec![needle.to_vec()];
    };
    let dir = s.trim_end_matches('/');
    match list(Path::new(dir)) {
        Some(names) => names
            .iter()
            .map(|n| format!("{dir}/{n}").into_bytes())
            .collect(),
        None => vec![needle.to_vec()],
    }
}

/// `bytes` に needle が含まれればそのラベルを返す（値は返さない）。
/// 照合は位置を問わない部分一致（`&'static str` は NUL 終端されず他の文字列と隣接しうる）。
/// 単一セグメントの needle は照合時点のファイルシステムで広げる（`expand_needle`）。
pub fn find_leak(bytes: &[u8], needles: &[(&'static str, Vec<u8>)]) -> Option<&'static str> {
    find_leak_with(bytes, needles, &list_dir)
}

fn find_leak_with(
    bytes: &[u8],
    needles: &[(&'static str, Vec<u8>)],
    list: &dyn Fn(&Path) -> Option<Vec<String>>,
) -> Option<&'static str> {
    needles
        .iter()
        .find(|(_, n)| {
            !n.is_empty()
                && expand_needle(n, list)
                    .iter()
                    .any(|e| !e.is_empty() && bytes.windows(e.len()).any(|w| w == e.as_slice()))
        })
        .map(|(label, _)| *label)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inputs() -> RemapInputs {
        RemapInputs {
            home: Some("/home/u".into()),
            cargo_home: Some("/home/u/.cargo".into()),
            sysroot: Some("/home/u/.rustup/toolchains/t".into()),
            rustc_commit: Some("abc123".into()),
            roots: vec!["/home/u/work/repo".into(), "/real/repo".into()],
        }
    }

    #[test]
    fn flags_are_ordered_general_first_specific_last() {
        let f = remap_flags(&inputs()).unwrap();
        assert_eq!(f[0], "--remap-path-prefix=/home/u/=~/");
        assert_eq!(f[1], "--remap-path-prefix=/home/u/.cargo/=/cargo/");
        assert_eq!(
            f[2],
            "--remap-path-prefix=/home/u/.rustup/toolchains/t/lib/rustlib/src/rust/=/rustc/abc123/"
        );
        assert_eq!(f[3], "--remap-path-prefix=/home/u/work/repo/=");
        assert_eq!(f[4], "--remap-path-prefix=/real/repo/=");
    }

    #[test]
    fn missing_or_root_home_emits_no_remap() {
        let mut i = inputs();
        i.home = Some("/".into());
        i.cargo_home = None;
        i.sysroot = None;
        let f = remap_flags(&i).unwrap();
        assert_eq!(f.len(), 2);
        assert!(f.iter().all(|s| s.ends_with('=')));
    }

    #[test]
    fn config_arg_escapes_quote_and_backslash() {
        let arg = cargo_config_arg(&["a\"b\\c".to_string()]).unwrap();
        assert_eq!(
            arg,
            "target.wasm32-unknown-unknown.rustflags=[\"a\\\"b\\\\c\"]"
        );
    }

    #[test]
    fn config_arg_rejects_control_characters() {
        assert!(cargo_config_arg(&["a\nb".to_string()]).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn non_utf8_path_is_rejected() {
        use std::os::unix::ffi::OsStringExt;
        let mut i = inputs();
        i.home = Some(PathBuf::from(std::ffi::OsString::from_vec(vec![
            b'/', 0xff, b'x',
        ])));
        assert!(remap_flags(&i).is_err());
    }

    #[test]
    fn find_leak_reports_label_only() {
        let needles = leak_needles(&inputs());
        assert_eq!(
            find_leak(b"xx\0/home/u/.cargo/registry/src/yy", &needles),
            Some("HOME")
        );
        assert_eq!(
            find_leak(b"/real/repo/crates/a", &needles),
            Some("WORKSPACE_ROOT")
        );
        assert_eq!(
            find_leak(b"/cargo/registry/src/x /rustc/abc123/library", &needles),
            None
        );
    }

    #[test]
    fn multi_segment_needles_match_without_a_boundary() {
        let needles = leak_needles(&inputs());
        assert_eq!(
            find_leak(b"a.rs\0/real/repo/crates/a.rs", &needles),
            Some("WORKSPACE_ROOT")
        );
        // NUL 終端されない文字列が英数字の直後に並んでも見逃さない。
        assert_eq!(
            find_leak(b"x/real/repo/crates/a.rs", &needles),
            Some("WORKSPACE_ROOT")
        );
        assert_eq!(
            find_leak(b"abc/home/u/.cargo/registry/src/a.rs", &needles),
            Some("HOME")
        );
    }

    /// テスト用の列挙: `/root` と `/src` だけが実在し、それ以外は列挙できない。
    fn fake_list(dir: &Path) -> Option<Vec<String>> {
        match dir.to_str()? {
            "/root" => Some(vec![
                "private/".into(),
                ".cargo/".into(),
                "notes.txt".into(),
            ]),
            "/src" => Some(vec!["crates/".into(), "Cargo.toml".into()]),
            "/empty" => Some(vec![]),
            _ => None,
        }
    }

    #[test]
    fn short_home_leak_is_found_after_an_unterminated_string() {
        let mut i = inputs();
        i.home = Some("/root".into());
        i.cargo_home = Some("/root/.cargo".into());
        let needles = leak_needles(&i);
        let find = |b: &[u8]| find_leak_with(b, &needles, &fake_list);
        assert_eq!(find(b"abc/root/private/a.rs"), Some("HOME"));
        assert_eq!(find(b"\0/root/notes.txt"), Some("HOME"));
        assert_eq!(find(b"crates/a/src/root/mod.rs\0"), None);
    }

    #[test]
    fn short_root_leak_is_found_and_relative_paths_are_not() {
        let mut i = inputs();
        i.roots = vec!["/src".into()];
        let needles = leak_needles(&i);
        let find = |b: &[u8]| find_leak_with(b, &needles, &fake_list);
        let remapped = b"crates/core/src/lib.rs\0/cargo/registry/src/i/a/src/lib.rs\0/rustc/abc123/library/core/src/x.rs";
        assert_eq!(find(remapped), None);
        assert_eq!(
            find(b"x/src/crates/core/src/lib.rs"),
            Some("WORKSPACE_ROOT")
        );
        assert_eq!(find(b"x/src/Cargo.toml"), Some("WORKSPACE_ROOT"));
    }

    #[test]
    fn unlistable_single_segment_needle_matches_anywhere() {
        let mut i = inputs();
        i.roots = vec!["/core".into()];
        let needles = leak_needles(&i);
        assert_eq!(
            find_leak_with(b"crates/core/src/lib.rs", &needles, &fake_list),
            Some("WORKSPACE_ROOT")
        );
    }

    #[test]
    fn empty_single_segment_dir_has_nothing_to_leak() {
        let mut i = inputs();
        i.roots = vec!["/empty".into()];
        let needles = leak_needles(&i);
        assert_eq!(find_leak_with(b"/empty/", &needles, &fake_list), None);
    }

    #[test]
    fn needles_equal_to_a_remap_target_are_dropped() {
        let mut i = inputs();
        i.home = None;
        i.cargo_home = Some("/cargo".into());
        i.roots = vec!["/cargo".into(), "/rustc".into()];
        let needles = leak_needles(&i);
        assert!(needles
            .iter()
            .all(|(l, _)| *l != "CARGO_HOME" && *l != "WORKSPACE_ROOT"));
        assert_eq!(
            find_leak(
                b"\0/cargo/registry/src/x/a.rs\0/rustc/abc123/library/core/a.rs",
                &needles
            ),
            None
        );
    }

    #[test]
    fn needles_skip_degenerate_paths() {
        let mut i = inputs();
        i.home = Some("/".into());
        assert!(leak_needles(&i).iter().all(|(l, _)| *l != "HOME"));
    }
}
