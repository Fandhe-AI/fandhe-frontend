//! 工程別計測（`crate::timing`）の契約テスト。fixture のみを使い、実サイトはビルドしない。
//!
//! - 計測あり・なしで生成物がバイト単位で一致する
//! - 環境変数 `FANDHE_DOCS_SITE_TIMINGS` の有無で標準出力・生成物の契約が保たれる

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use fandhe_frontend_docs_site::build::{build_site_timed, build_site_with};
use fandhe_frontend_docs_site::page_sections::EMPTY_REGISTRY;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let unique = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "fandhe-frontend-docs-site-timings-{tag}-{}-{unique}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fixture_root(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn read_tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(base: &Path, dir: &Path, acc: &mut BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).expect("read_dir") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                walk(base, &path, acc);
            } else {
                let rel = path
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .to_string();
                acc.insert(rel, std::fs::read(&path).expect("read"));
            }
        }
    }
    let mut acc = BTreeMap::new();
    walk(root, root, &mut acc);
    acc
}

fn assert_timed_matches_plain(fixture: &str) -> fandhe_frontend_docs_site::timing::BuildTimings {
    let plain = TempDir::new("plain");
    let timed = TempDir::new("timed");
    let root = fixture_root(fixture);
    let report = build_site_with(&root, &plain.0, &EMPTY_REGISTRY).expect("plain build");
    let (treport, t) = build_site_timed(&root, &timed.0, &EMPTY_REGISTRY).expect("timed build");
    assert_eq!(report.written.len(), treport.written.len());
    assert_eq!(read_tree(&plain.0), read_tree(&timed.0));
    assert_eq!(t.pages, treport.written.len());
    let sum = t.setup
        + t.read_sources
        + t.markdown
        + t.highlight
        + t.page_tree
        + t.search_index
        + t.stylesheets
        + t.linkcheck
        + t.generate_pages
        + t.assets_write
        + t.other();
    let diff = sum.abs_diff(t.total);
    assert!(diff.as_micros() < 50, "phases must sum to total: {diff:?}");
    t
}

#[test]
fn timed_build_is_byte_identical_and_counts_highlight() {
    let t = assert_timed_matches_plain("site-highlighted-code");
    assert!(t.highlight > std::time::Duration::ZERO);
    assert!(t
        .to_json_line()
        .contains("\"kind\":\"docs-site-build-timings\""));
}

#[test]
fn timed_build_is_byte_identical_with_redirects() {
    assert_timed_matches_plain("site-external");
}

fn run_bin(out: &Path, env: Option<&str>) -> std::process::Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_docs-site"));
    cmd.arg("--no-page-sections")
        .arg("--root")
        .arg(fixture_root("site-ok"))
        .arg("--out")
        .arg(out)
        .env_remove("FANDHE_DOCS_SITE_TIMINGS");
    if let Some(v) = env {
        cmd.env("FANDHE_DOCS_SITE_TIMINGS", v);
    }
    cmd.output().expect("run docs-site")
}

#[test]
fn binary_output_is_unchanged_by_timings_env() {
    let off = TempDir::new("bin-off");
    let on = TempDir::new("bin-on");
    let o_off = run_bin(&off.0, None);
    let o_on = run_bin(&on.0, Some("1"));
    assert!(o_off.status.success() && o_on.status.success());
    assert_eq!(read_tree(&off.0), read_tree(&on.0));

    let s_off = String::from_utf8(o_off.stdout).unwrap();
    assert_eq!(s_off.lines().count(), 1);
    assert!(s_off.contains("wrote "));
    assert!(!s_off.contains("docs-site-build-timings"));

    let s_on = String::from_utf8(o_on.stdout).unwrap();
    let lines: Vec<&str> = s_on.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("wrote "));
    assert!(lines[1].contains("\"kind\":\"docs-site-build-timings\""));
}

#[test]
fn invalid_env_value_fails_before_writing() {
    let out = TempDir::new("bin-bad");
    let target = out.0.join("never");
    let o = run_bin(&target, Some("yes"));
    assert!(!o.status.success());
    assert!(!target.exists());
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("invalid FANDHE_DOCS_SITE_TIMINGS"));
    assert!(!err.contains("yes"));
}

#[cfg(unix)]
#[test]
fn non_utf8_env_value_fails_before_writing() {
    use std::os::unix::ffi::OsStrExt;
    let out = TempDir::new("bin-nonutf8");
    let target = out.0.join("never");
    let o = Command::new(env!("CARGO_BIN_EXE_docs-site"))
        .arg("--no-page-sections")
        .arg("--root")
        .arg(fixture_root("site-ok"))
        .arg("--out")
        .arg(&target)
        .env(
            "FANDHE_DOCS_SITE_TIMINGS",
            std::ffi::OsStr::from_bytes(b"1\xff"),
        )
        .output()
        .expect("run docs-site");
    assert!(!o.status.success());
    assert!(!target.exists());
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("invalid FANDHE_DOCS_SITE_TIMINGS"));
}

#[test]
fn help_succeeds_even_with_invalid_env_value() {
    for flag in ["--help", "-h"] {
        let o = Command::new(env!("CARGO_BIN_EXE_docs-site"))
            .arg(flag)
            .env("FANDHE_DOCS_SITE_TIMINGS", "yes")
            .output()
            .expect("run docs-site");
        assert!(o.status.success(), "{flag}");
        assert!(!o.stdout.is_empty(), "{flag}");
        assert!(o.stderr.is_empty(), "{flag}");
    }
}
