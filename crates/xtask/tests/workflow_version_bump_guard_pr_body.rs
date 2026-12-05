//! イシュー #4125: `version-bump-guard` が免除判定の PR 本文を実行時に API から読むことの契約テスト。
//!
//! 「Re-run jobs」で最新の本文が使われること（payload 参照の不在）、起動条件・権限・トークン範囲が
//! 変わらないことを行リストの完全一致で固定し、取得スクリプトの fail-closed 挙動を実行して確かめる。
//! 外部 YAML パーサは使わない（REQ-3）。挙動テストは `bash` と `jq` を前提とする。

use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf()
}

fn ci_lines() -> Vec<String> {
    let text = fs::read_to_string(root().join(".github/workflows/ci.yml")).expect("ci.yml");
    text.lines().map(str::to_string).collect()
}

fn is_comment(l: &str) -> bool {
    l.trim_start().starts_with('#')
}

/// `  version-bump-guard:` から次のインデント 2 のキーまでの非コメント行。
fn job_block() -> Vec<String> {
    let lines = ci_lines();
    let start = lines
        .iter()
        .position(|l| l.trim_end() == "  version-bump-guard:")
        .expect("version-bump-guard job");
    let mut out = Vec::new();
    for l in &lines[start + 1..] {
        let indent = l.len() - l.trim_start().len();
        if indent == 2 && !l.trim().is_empty() && !is_comment(l) {
            break;
        }
        if !is_comment(l) {
            out.push(l.clone());
        }
    }
    out
}

fn fetch_step(block: &[String]) -> Vec<String> {
    let head = "      - name: \"prepare: fetch latest PR body via GitHub API\"";
    let start = block.iter().position(|l| l == head).expect("fetch step");
    let mut out = vec![block[start].clone()];
    for l in &block[start + 1..] {
        if l.starts_with("      - ") {
            break;
        }
        if !l.trim().is_empty() {
            out.push(l.clone());
        }
    }
    out
}

#[test]
fn fetch_step_is_exactly_the_expected_lines() {
    let step = fetch_step(&job_block());
    let expected = [
        "      - name: \"prepare: fetch latest PR body via GitHub API\"",
        "        env:",
        "          GH_TOKEN: ${{ github.token }}",
        "          PR_NUMBER: ${{ github.event.pull_request.number }}",
        "        run: bash tools/ci/fetch-pr-body.sh pr-body.txt",
    ];
    assert_eq!(step, expected);
}

#[test]
fn payload_body_is_never_referenced() {
    let hits: Vec<_> = ci_lines()
        .into_iter()
        .filter(|l| !is_comment(l) && l.contains("github.event.pull_request.body"))
        .collect();
    assert!(hits.is_empty(), "payload の本文参照が残っている: {hits:?}");
}

#[test]
fn job_permissions_are_read_only_pair() {
    let block = job_block();
    let start = block
        .iter()
        .position(|l| l == "    permissions:")
        .expect("job permissions");
    assert_eq!(
        &block[start..start + 3],
        [
            "    permissions:",
            "      contents: read",
            "      pull-requests: read"
        ]
    );
    assert!(block[start + 3].starts_with("    steps:"));
}

#[test]
fn token_only_reaches_the_fetch_step() {
    let hits: Vec<_> = job_block()
        .into_iter()
        .filter(|l| l.contains("github.token") || l.contains("secrets."))
        .collect();
    assert_eq!(hits, ["          GH_TOKEN: ${{ github.token }}"]);
}

#[test]
fn triggers_and_top_level_permissions_unchanged() {
    let lines: Vec<String> = ci_lines().into_iter().filter(|l| !is_comment(l)).collect();
    let on = lines.iter().position(|l| l == "on:").expect("on:");
    assert_eq!(
        &lines[on..on + 6],
        [
            "on:",
            "  pull_request:",
            "    branches: [main]",
            "  push:",
            "    branches: [main]",
            ""
        ]
    );
    let perm = lines
        .iter()
        .position(|l| l == "permissions:")
        .expect("permissions:");
    assert_eq!(
        &lines[perm..perm + 3],
        ["permissions:", "  contents: read", ""]
    );
}

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// スコープを抜けるとき（panic 時を含む）に自身を削除するフィクスチャガード。
struct ScratchDir(PathBuf);

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// プロセス ID と連番を含む一意なディレクトリを `create_dir`（既存ならエラー）で作る。
fn tmp_dir(name: &str) -> ScratchDir {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("fetch-pr-body-{name}-{}-{n}", std::process::id()));
    fs::create_dir_all(d.parent().expect("parent")).expect("mkdir parent");
    fs::create_dir(&d).expect("mkdir");
    ScratchDir(d)
}

/// スタブ `gh` を置いた PATH でスクリプトを実行する。`gh_script` が None なら gh を置かない。
fn run(
    name: &str,
    gh_script: Option<&str>,
    pr: &str,
) -> (std::process::Output, PathBuf, ScratchDir) {
    let guard = tmp_dir(name);
    let dir = guard.0.clone();
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).expect("bin");
    if let Some(s) = gh_script {
        let gh = bin.join("gh");
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o755)
            .open(&gh)
            .expect("gh");
        f.write_all(format!("#!/bin/sh\n{s}\n").as_bytes())
            .expect("gh write");
    }
    // gh を除いた必要最小限のコマンドだけを PATH に置く（実 gh を拾わない）。
    for tool in [
        "jq",
        "mktemp",
        "wc",
        "tr",
        "cut",
        "mv",
        "rm",
        "sha256sum",
        "shasum",
    ] {
        if let Ok(o) = Command::new("sh")
            .args(["-c", &format!("command -v {tool}")])
            .output()
        {
            let p = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if !p.is_empty() {
                let _ = std::os::unix::fs::symlink(&p, bin.join(tool));
            }
        }
    }
    let out_file = dir.join("pr-body.txt");
    let bash = Command::new("sh")
        .args(["-c", "command -v bash"])
        .output()
        .expect("which bash");
    let bash = String::from_utf8_lossy(&bash.stdout).trim().to_string();
    let output = Command::new(bash)
        .arg(root().join("tools/ci/fetch-pr-body.sh"))
        .arg(&out_file)
        .env_clear()
        .env("PATH", &bin)
        .env("PR_NUMBER", pr)
        .env("GITHUB_REPOSITORY", "o/r")
        .env("GH_TOKEN", "dummy-token")
        .output()
        .expect("run script");
    (output, out_file, guard)
}

fn all_output(o: &std::process::Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

#[test]
fn writes_body_verbatim_and_logs_summary_only() {
    let (o, f, _g) = run("ok", Some(r#"printf '%s' '{"body":"hello\nline2"}'"#), "12");
    assert!(o.status.success(), "{}", all_output(&o));
    assert_eq!(fs::read_to_string(&f).unwrap(), "hello\nline2");
    let log = all_output(&o);
    assert!(log.contains("pr=12 bytes=11 sha256="), "{log}");
    assert!(!log.contains("hello"), "本文をログへ出さない");
}

#[test]
fn null_and_empty_body_yield_empty_file() {
    for (n, json) in [("null", r#"{"body":null}"#), ("empty", r#"{"body":""}"#)] {
        let (o, f, _g) = run(n, Some(&format!("printf '%s' '{json}'")), "3");
        assert!(o.status.success(), "{}", all_output(&o));
        assert_eq!(fs::read_to_string(&f).unwrap(), "");
    }
}

#[test]
fn failures_are_fail_closed() {
    let cases: Vec<(&str, Option<&str>, &str)> = vec![
        ("gh-fail", Some("exit 1"), "5"),
        ("no-body", Some(r#"printf '%s' '{"title":"x"}'"#), "5"),
        ("not-json", Some("printf 'oops'"), "5"),
        ("pr-empty", Some(r#"printf '%s' '{"body":"x"}'"#), ""),
        ("pr-inject", Some(r#"printf '%s' '{"body":"x"}'"#), "1;x"),
        ("pr-zero", Some(r#"printf '%s' '{"body":"x"}'"#), "0"),
        ("no-gh", None, "5"),
    ];
    for (name, gh, pr) in cases {
        let (o, f, _g) = run(name, gh, pr);
        assert!(!o.status.success(), "{name}: 失敗すべき");
        assert!(
            all_output(&o).contains("environment error: "),
            "{name}: {}",
            all_output(&o)
        );
        assert!(!f.exists(), "{name}: 出力ファイルを作らない");
    }
}

#[test]
fn workflow_command_lines_in_body_are_not_echoed() {
    let (o, _, _g) = run(
        "inject",
        Some(r#"printf '%s' '{"body":"::error::pwned\n::set-output name=x::y"}'"#),
        "9",
    );
    assert!(o.status.success());
    assert!(!all_output(&o).contains("pwned"));
}
