//! イシュー #3922 作業 4「承認 SHA の固定」（`release.yml` の `expected_sha` 入力）の
//! 配線を fail-closed に固定する契約テスト。
//!
//! `workflow_dispatch` はブランチ先端を解決するため、人が SHA を確認した後に
//! ブランチが進むと未承認コミットが公開され得る。これを防ぐ検証ステップが
//! (1) 入力として宣言され、(2) verify / publish の両ジョブで、
//! (3) `CARGO_REGISTRY_TOKEN` を参照するどのステップよりも前に置かれ、
//! (4) 入力値を `run:` へ直接展開せず `env:` 経由で受け取ることを確認する。
//!
//! 外部 YAML パーサは使わない（REQ-3・xtask 外部依存ゼロ方針）ため、
//! `workflow_shared_target_contract.rs` と同じく行ベースの文字列一致に留める。

use std::path::PathBuf;

const GUARD_STEP_NAME: &str = "guard: 承認 SHA（expected_sha）の検証";

fn read_release_workflow() -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("crates/xtask/ から 2 段上でワークスペースルートに到達する")
        .to_path_buf();
    std::fs::read_to_string(root.join(".github/workflows/release.yml"))
        .expect(".github/workflows/release.yml の読み込みに失敗した")
}

/// コメント行を除去した本文を返す。
fn strip_comments(s: &str) -> String {
    s.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `jobs:` 直下の `verify` / `publish` ジョブ本文をコメント除去後に返す。
fn jobs(contents: &str) -> (String, String) {
    let body = strip_comments(contents);
    let verify_at = body.find("\n  verify:").expect("verify ジョブが無い");
    let publish_at = body.find("\n  publish:").expect("publish ジョブが無い");
    assert!(verify_at < publish_at, "verify は publish より前にある");
    (
        body[verify_at..publish_at].to_string(),
        body[publish_at..].to_string(),
    )
}

#[test]
fn expected_sha_input_is_optional_string_with_empty_default() {
    let body = strip_comments(&read_release_workflow());
    let at = body
        .find("      expected_sha:")
        .expect("workflow_dispatch に expected_sha 入力が無い");
    let block: String = body[at..].lines().take(5).collect::<Vec<_>>().join("\n");
    assert!(
        block.contains("type: string"),
        "expected_sha は string 入力:\n{block}"
    );
    assert!(
        block.contains("required: false"),
        "expected_sha は dry-run で任意（required: false）:\n{block}"
    );
    assert!(
        block.contains("default: \"\""),
        "expected_sha の既定は空文字:\n{block}"
    );
}

fn check_job(name: &str, job: &str) {
    let guard_at = job
        .find(GUARD_STEP_NAME)
        .unwrap_or_else(|| panic!("`{name}` ジョブに SHA 検証ステップが無い"));
    // トークン注入より前、かつ checkout より前に検証する。
    for needle in ["CARGO_REGISTRY_TOKEN", "actions/checkout@"] {
        if let Some(at) = job.find(needle) {
            assert!(
                guard_at < at,
                "`{name}` ジョブの SHA 検証は `{needle}` を含むステップより前でなければならない"
            );
        }
    }
    let rest = &job[guard_at..];
    let end = rest[1..]
        .find("\n      - name:")
        .map_or(rest.len(), |i| i + 1);
    let step = &rest[..end];
    for required in [
        "shell: bash",
        "set -euo pipefail",
        "RELEASE_EXPECTED_SHA: ${{ inputs.expected_sha }}",
        "RELEASE_RUN_SHA: ${{ github.sha }}",
        "RELEASE_MODE: ${{ inputs.mode }}",
        "[0-9a-f]{40}",
    ] {
        assert!(
            step.contains(required),
            "`{name}` の検証ステップに `{required}` が無い"
        );
    }
    // run 本文（`run: |` 以降）へ式を直接展開しない。
    let run_body = &step[step.find("run: |").expect("run: | が無い")..];
    assert!(
        !run_body.contains("${{"),
        "`{name}` の検証ステップの run 本文に式展開がある（env 経由のみ許可）"
    );
    // エラーメッセージへ入力値を展開しない。
    for line in run_body.lines().filter(|l| l.contains("::error::")) {
        assert!(
            !line.contains("${"),
            "`{name}` の ::error:: 行に変数展開がある: {line}"
        );
    }
}

#[test]
fn verify_job_guards_expected_sha_first() {
    let (verify, _) = jobs(&read_release_workflow());
    check_job("verify", &verify);
    // verify の最初のステップであること。
    let first_step = verify.find("\n      - name:").expect("steps が無い");
    assert!(
        verify[first_step..].starts_with(&format!("\n      - name: \"{GUARD_STEP_NAME}\"")),
        "verify の先頭ステップは SHA 検証でなければならない"
    );
}

#[test]
fn publish_job_guards_expected_sha_before_token_check() {
    let (_, publish) = jobs(&read_release_workflow());
    check_job("publish", &publish);
    let first_step = publish.find("\n      - name:").expect("steps が無い");
    assert!(
        publish[first_step..].starts_with(&format!("\n      - name: \"{GUARD_STEP_NAME}\"")),
        "publish の先頭ステップは SHA 検証でなければならない"
    );
}

#[test]
fn publish_checkout_stays_pinned_to_github_sha() {
    let (_, publish) = jobs(&read_release_workflow());
    assert!(
        publish.contains("ref: ${{ github.sha }}"),
        "publish の checkout は github.sha 固定を維持する"
    );
}
