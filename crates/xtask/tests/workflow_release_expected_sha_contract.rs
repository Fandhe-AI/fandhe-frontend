//! イシュー #3922 作業 4「承認 SHA の固定」（`release.yml` の `expected_sha` 入力）の
//! 配線を fail-closed に固定する契約テスト。
//!
//! `workflow_dispatch` はブランチ先端を解決するため、人が SHA を確認した後に
//! ブランチが進むと未承認コミットが公開され得る。これを防ぐ検証ステップが
//! (1) 入力として宣言され、(2) verify / publish の両ジョブの先頭にあり、
//! (3) `CARGO_REGISTRY_TOKEN` を参照するどのステップよりも前に置かれ、
//! (4) 空値・不一致の検査と失敗経路（`exit 1` 3 個以上）を持ち、
//! (5) `if:` / `continue-on-error` で無効化できず、
//! (6) 入力値を `run:` へ直接展開せず `env:` 経由で受け取ることを確認する。
//! 加えて publish ジョブの `needs: verify` 維持・`continue-on-error` 不在・
//! Checkout ステップ内の `ref: ${{ github.sha }}` を固定する。
//!
//! 「ガードの中身を消しても通る」形骸化を防ぐため、実ファイルへ変異を加えた文字列を
//! 同じ検査関数へ渡し、FAIL することを `mutation_*` テストで確認する。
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
fn jobs(contents: &str) -> Result<(String, String), String> {
    let body = strip_comments(contents);
    let verify_at = body.find("\n  verify:").ok_or("verify ジョブが無い")?;
    let publish_at = body.find("\n  publish:").ok_or("publish ジョブが無い")?;
    if verify_at >= publish_at {
        return Err("verify は publish より前にある必要がある".into());
    }
    Ok((
        body[verify_at..publish_at].to_string(),
        body[publish_at..].to_string(),
    ))
}

/// ジョブ本文から `name_fragment` を含むステップ 1 件分を切り出す。
fn step_of<'a>(job: &'a str, name_fragment: &str) -> Option<&'a str> {
    let at = job.find(name_fragment)?;
    let start = job[..at].rfind("\n      - ").map_or(0, |i| i + 1);
    let rest = &job[start..];
    let end = rest[1..].find("\n      - ").map_or(rest.len(), |i| i + 1);
    Some(&rest[..end])
}

/// 行頭（インデント・リスト記号を除く）が `key:` で始まる行があるか。
fn has_key(block: &str, key: &str) -> bool {
    block.lines().any(|l| {
        l.trim_start()
            .trim_start_matches("- ")
            .starts_with(&format!("{key}:"))
    })
}

fn check_input(contents: &str) -> Result<(), String> {
    let body = strip_comments(contents);
    let at = body
        .find("      expected_sha:")
        .ok_or("workflow_dispatch に expected_sha 入力が無い")?;
    let block: String = body[at..].lines().take(5).collect::<Vec<_>>().join("\n");
    for required in ["type: string", "required: false", "default: \"\""] {
        if !block.contains(required) {
            return Err(format!("expected_sha 入力に `{required}` が無い"));
        }
    }
    Ok(())
}

fn check_job(name: &str, job: &str) -> Result<(), String> {
    let guard_at = job
        .find(GUARD_STEP_NAME)
        .ok_or(format!("`{name}` ジョブに SHA 検証ステップが無い"))?;
    // トークン注入より前、かつ checkout より前に検証する。
    for needle in ["CARGO_REGISTRY_TOKEN", "actions/checkout@"] {
        if let Some(at) = job.find(needle) {
            if guard_at >= at {
                return Err(format!(
                    "`{name}` の SHA 検証は `{needle}` を含むステップより前でなければならない"
                ));
            }
        }
    }
    // 先頭ステップであること。
    let first_step = job.find("\n      - name:").ok_or("steps が無い")?;
    if !job[first_step..].starts_with(&format!("\n      - name: \"{GUARD_STEP_NAME}\"")) {
        return Err(format!(
            "`{name}` の先頭ステップは SHA 検証でなければならない"
        ));
    }
    let step = step_of(job, GUARD_STEP_NAME).ok_or("guard ステップを切り出せない")?;
    for required in [
        "shell: bash",
        "set -euo pipefail",
        "RELEASE_EXPECTED_SHA: ${{ inputs.expected_sha }}",
        "RELEASE_RUN_SHA: ${{ github.sha }}",
        "RELEASE_MODE: ${{ inputs.mode }}",
        "[0-9a-f]{40}",
        "-z \"${RELEASE_EXPECTED_SHA}\"",
        "!= \"${RELEASE_RUN_SHA}\"",
    ] {
        if !step.contains(required) {
            return Err(format!("`{name}` の検証ステップに `{required}` が無い"));
        }
    }
    let run_at = step.find("run: |").ok_or("run: | が無い")?;
    let run_body = &step[run_at..];
    // 失敗経路が 3 つ（publish で空・形式不正・不一致）残っていること。
    let exits = run_body.matches("exit 1").count();
    if exits < 3 {
        return Err(format!(
            "`{name}` の検証ステップの `exit 1` が {exits} 個（3 個以上必要）"
        ));
    }
    // ステップを無効化・無視できる修飾子を持たない。
    for key in ["if", "continue-on-error"] {
        if has_key(&step[..run_at], key) {
            return Err(format!("`{name}` の検証ステップが `{key}:` を持つ"));
        }
    }
    // run 本文へ式を直接展開しない。
    if run_body.contains("${{") {
        return Err(format!("`{name}` の検証ステップの run 本文に式展開がある"));
    }
    // エラーメッセージへ入力値を展開しない。
    for line in run_body.lines().filter(|l| l.contains("::error::")) {
        if line.contains("${") {
            return Err(format!("`{name}` の ::error:: 行に変数展開がある"));
        }
    }
    Ok(())
}

/// publish ジョブ固有の不変条件（verify 依存・continue-on-error 不在・Checkout の SHA 固定）。
fn check_publish_extras(publish: &str) -> Result<(), String> {
    let steps_at = publish
        .find("\n    steps:")
        .ok_or("publish に steps が無い")?;
    let header = &publish[..steps_at];
    if !header.lines().any(|l| l.trim() == "needs: verify") {
        return Err("publish は `needs: verify` を維持する必要がある".into());
    }
    if has_key(header, "continue-on-error") {
        return Err("publish ジョブが continue-on-error を持つ".into());
    }
    let checkout = step_of(publish, "actions/checkout@").ok_or("publish に Checkout が無い")?;
    if !checkout.contains("ref: ${{ github.sha }}") {
        return Err("publish の Checkout ステップ内に `ref: ${{ github.sha }}` が無い".into());
    }
    Ok(())
}

fn check_all(contents: &str) -> Result<(), String> {
    check_input(contents)?;
    let (verify, publish) = jobs(contents)?;
    check_job("verify", &verify)?;
    check_job("publish", &publish)?;
    check_publish_extras(&publish)
}

#[test]
fn release_workflow_satisfies_expected_sha_contract() {
    if let Err(msg) = check_all(&read_release_workflow()) {
        panic!("{msg}");
    }
}

/// 実ファイルへ変異を加えたとき契約が FAIL すること（ガードの形骸化検知）。
/// `all = false` は最初の 1 箇所のみ（verify 側）、`true` は全箇所を置換する。
fn assert_mutation_rejected(from: &str, to: &str, all: bool) {
    let src = read_release_workflow();
    assert!(
        src.contains(from),
        "変異元の文字列が実ファイルに無い: {from}"
    );
    let mutated = if all {
        src.replace(from, to)
    } else {
        src.replacen(from, to, 1)
    };
    assert_ne!(src, mutated);
    assert!(
        check_all(&mutated).is_err(),
        "変異 `{from}` -> `{to}` が検知されなかった"
    );
}

#[test]
fn mutation_removing_empty_check_is_rejected() {
    let from = "-z \"${RELEASE_EXPECTED_SHA}\"";
    assert_mutation_rejected(from, "-n \"x\"", false);
    // verify だけ残して publish 側を壊す（逆順の 1 箇所）も検知する。
    let src = read_release_workflow();
    let last = src.rfind(from).expect("空値チェックが無い");
    let mutated = format!("{}-n \"x\"{}", &src[..last], &src[last + from.len()..]);
    assert!(check_all(&mutated).is_err(), "publish 側の欠落を見逃した");
}

#[test]
fn mutation_removing_mismatch_check_is_rejected() {
    let from = "!= \"${RELEASE_RUN_SHA}\"";
    assert_mutation_rejected(from, "== \"x\"", false);
    let src = read_release_workflow();
    let last = src.rfind(from).expect("不一致チェックが無い");
    let mutated = format!("{}== \"x\"{}", &src[..last], &src[last + from.len()..]);
    assert!(check_all(&mutated).is_err(), "publish 側の欠落を見逃した");
}

#[test]
fn mutation_removing_exit_is_rejected() {
    // guard ステップ内の `exit 1` を 1 つ潰して 2 個にする（verify 側）。
    let src = read_release_workflow();
    let at = src.find(GUARD_STEP_NAME).expect("guard が無い");
    let exit_at = at + src[at..].find("exit 1").expect("exit が無い");
    let mutated = format!(
        "{}true{}",
        &src[..exit_at],
        &src[exit_at + "exit 1".len()..]
    );
    assert!(
        check_all(&mutated).is_err(),
        "exit 1 の欠落が検知されなかった"
    );
}

#[test]
fn mutation_adding_if_or_continue_on_error_to_guard_is_rejected() {
    let name_line = format!("- name: \"{GUARD_STEP_NAME}\"");
    for line in ["if: false", "continue-on-error: true"] {
        let to = format!("{name_line}\n        {line}");
        assert_mutation_rejected(&name_line, &to, false);
        // publish 側のみ（最後の 1 箇所）への付与も検知する。
        let src = read_release_workflow();
        let last = src.rfind(&name_line).expect("guard が無い");
        let mutated = format!("{}{to}{}", &src[..last], &src[last + name_line.len()..]);
        assert!(
            check_all(&mutated).is_err(),
            "publish 側の `{line}` を見逃した"
        );
    }
}

#[test]
fn mutation_publish_needs_and_continue_on_error_are_rejected() {
    assert_mutation_rejected("needs: verify", "needs: []", false);
    assert_mutation_rejected(
        "\n    environment: crates-io-release\n",
        "\n    environment: crates-io-release\n    continue-on-error: true\n",
        false,
    );
}

#[test]
fn mutation_checkout_ref_outside_checkout_step_is_rejected() {
    // 他ステップに `ref: ${{ github.sha }}` があっても、Checkout 内に無ければ FAIL する。
    let src = read_release_workflow();
    let removed = src.replacen("          ref: ${{ github.sha }}\n", "", 1);
    assert_ne!(src, removed, "変異元の `ref:` 行が無い");
    let moved = removed.replacen(
        "- name: \"publish: cargo publish\"",
        "- name: \"publish: cargo publish\"\n        with:\n          ref: ${{ github.sha }}",
        1,
    );
    assert_ne!(removed, moved);
    assert!(check_all(&moved).is_err(), "Checkout 外の ref が受理された");
}

#[test]
fn mutation_renaming_guard_step_is_rejected() {
    assert_mutation_rejected(
        &format!("- name: \"{GUARD_STEP_NAME}\""),
        "- name: \"renamed\"",
        true,
    );
}

#[test]
fn mutation_removing_input_default_is_rejected() {
    assert_mutation_rejected(
        "required: false\n        default: \"\"",
        "required: true",
        false,
    );
}
