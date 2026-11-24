//! イシュー #3926「`release.yml` の `version` 入力で複数行を拒否する」の契約テスト。
//!
//! 旧検証は `echo | grep -Eq` の行単位判定で、semver の行を 1 行含む複数行の値
//! （例: `0.1.0\n::notice::x`）を通し、検証失敗時は生の入力を `::error::` 行へ展開した。
//! これを (1) 検証ステップの `run:` を実際に bash で実行して正常値・異常値の終了コードと
//! 出力（生の入力を含まない）を確認し、(2) 検証ステップが verify の他の `RELEASE_VERSION`
//! 展開より前にあること・`inputs.version` を env 以外で展開しないことを固定する。
//!
//! `workflow_release_expected_sha_contract.rs`（expected_sha 検証・ステップ正規形の検査）とは
//! 検証ステップは `- name:` から次のステップ直前まで（コメント行・空行を除く）を
//! `EXPECTED_GUARD_STEP` と完全一致で比較し、`if :` 等の表記ゆれや余分な行による迂回を
//! 個別検査ではなく一括で拒否する。`inputs.version` は verify / publish のジョブ直下
//! `env:` の正規の 1 行だけを許可する。
//!
//! 独立した検査で、同ファイルのヘルパーには依存しない。外部 YAML パーサは使わず
//! 行ベースの文字列一致に留める（xtask 外部依存ゼロ方針）。bash 実行は同ファイルの先例に
//! 合わせ、起動できなければスキップせず失敗とする（fail-closed）。

use std::path::PathBuf;
use std::process::{Command, Stdio};

/// 拒否時に出す固定のエラー行（入力値を含まない）。
const FIXED_ERROR: &str = "::error::invalid version format (expected X.Y.Z with optional -pre and +build parts on a single line, e.g. 0.1.1).";
const GUARD_STEP_NAME: &str = "guard: 入力バージョン形式の検証";

/// verify / publish のジョブ直下 `env:`（字下げ 6）で許可する唯一の `inputs.version` 行。
const ALLOWED_ENV_LINE: &str = "      RELEASE_VERSION: ${{ inputs.version }}";

/// 検証ステップの正規の全文（コメント行・空行を除く）。release.yml と完全一致を要求する。
const EXPECTED_GUARD_STEP: &str = r#"      - name: "guard: 入力バージョン形式の検証"
        shell: bash
        run: |
          set -euo pipefail
          export LC_ALL=C
          semver_re='^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?(\+[0-9A-Za-z.-]+)?$'
          if [[ ! "${RELEASE_VERSION}" =~ ${semver_re} ]]; then
            echo "::error::invalid version format (expected X.Y.Z with optional -pre and +build parts on a single line, e.g. 0.1.1)."
            exit 1
          fi"#;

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

/// コメント除去後の `verify` / `publish` ジョブ本文を返す。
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

/// ジョブ本文の `steps:` 以降を、インデント 6 の `- ` 始まりでステップ単位に分割する。
fn steps_of(job: &str) -> Result<Vec<String>, String> {
    let at = job.find("\n    steps:\n").ok_or("steps が無い")? + "\n    steps:\n".len();
    let mut steps: Vec<String> = Vec::new();
    for l in job[at..].lines() {
        if l.starts_with("      - ") {
            steps.push(String::new());
        }
        if let Some(cur) = steps.last_mut() {
            cur.push_str(l);
            cur.push('\n');
        }
    }
    Ok(steps)
}

fn step_name(step: &str) -> Option<String> {
    let first = step.lines().next()?;
    let v = first.strip_prefix("      - name: ")?.trim();
    Some(v.trim_matches('"').to_string())
}

/// 検証ステップの `run:` 本文（ブロックスカラーのインデント 10 を除去）を取り出す。
fn guard_script(step: &str) -> Result<String, String> {
    let mut lines = step.lines();
    lines
        .by_ref()
        .find(|l| *l == "        run: |")
        .ok_or("検証ステップに `run: |` が無い")?;
    Ok(lines
        .take_while(|l| l.is_empty() || l.starts_with("          "))
        .map(|l| l.strip_prefix("          ").unwrap_or(l))
        .collect::<Vec<_>>()
        .join("\n"))
}

/// 検証スクリプトを bash で実行し、(終了コード, stdout + stderr) を返す。
/// 環境は `PATH` と `RELEASE_VERSION` のみ（`env_clear()`）。bash を起動できなければ失敗。
fn run_guard(script: &str, version: &str) -> Result<(i32, String), String> {
    let out = Command::new("bash")
        .arg("-c")
        .arg(script)
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("RELEASE_VERSION", version)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("bash を起動できない（スキップせず失敗とする）: {e}"))?;
    let code = out
        .status
        .code()
        .ok_or_else(|| "bash がシグナルで終了した".to_string())?;
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    Ok((code, text))
}

/// 検証スクリプトの挙動を検査する。
fn check_guard_behavior(script: &str) -> Result<(), String> {
    // `01.2.3`・`1.2.3-rc..1` は従来どおり通す緩い形式（形式は変えない）。
    for ok in [
        "0.1.1",
        "1.2.3-rc.1",
        "1.2.3+build.5",
        "10.20.30-a.b-c+d.e",
        "01.2.3",
        "1.2.3-rc..1",
    ] {
        let (code, out) = run_guard(script, ok)?;
        if code != 0 {
            return Err(format!("正常値 {ok:?} が拒否された（exit={code}）: {out}"));
        }
    }
    let rejected = [
        "0.1.0\n::notice::x",
        "0.1.0\n::add-mask::0.1.0",
        "x\n0.1.0",
        "0.1.0\n",
        "0.1.0\r",
        "0.1.0\r\n",
        "0.1.0\n0.1.1",
        "0.1.0\t",
        "",
        "0.1",
        "v0.1.0",
        " 0.1.0",
        "0.1.0 ",
        "$(id)",
        "0.1.0$(id)",
        "0.1.0-\u{e9}",
        "\u{ff10}.1.0",
    ];
    for bad in rejected {
        let (code, out) = run_guard(script, bad)?;
        if code == 0 {
            return Err(format!("異常値 {bad:?} が通った"));
        }
        // 非 0 が bash 自体の失敗（構文エラー等）ではなく、検証の拒否であること。
        if !out.contains("::error::invalid version format") {
            return Err(format!(
                "異常値 {bad:?} の拒否が検証メッセージ経由でない: {out:?}"
            ));
        }
        // 生の入力・注入行を出力へ展開しない（固定文のみ）。
        if out.contains("::notice::") || out.contains("::add-mask::") || out.contains("uid=") {
            return Err(format!("異常値 {bad:?} の出力に入力が展開された: {out:?}"));
        }
        // 出力は固定のエラー 1 行のみ（入力はどの形でも出力に現れない）。
        if out != format!("{FIXED_ERROR}\n") {
            return Err(format!(
                "異常値 {bad:?} の出力が固定のエラー 1 行ではない: {out:?}"
            ));
        }
        // ワークフローコマンド行（`::` 始まり）は固定のエラー 1 行だけ。
        let cmd_lines: Vec<_> = out.lines().filter(|l| l.starts_with("::")).collect();
        if cmd_lines.len() != 1 || !cmd_lines[0].starts_with("::error::invalid version format") {
            return Err(format!(
                "異常値 {bad:?} でコマンド行が固定の 1 行ではない: {cmd_lines:?}"
            ));
        }
    }
    Ok(())
}

/// 検証ステップ本文が正規の全文と完全一致することを検査する
/// （`if :`・`continue-on-error :`・`env :` のような空白付き YAML も余分な行も不一致になる）。
fn check_guard_exact(step: &str) -> Result<(), String> {
    let body: Vec<&str> = step.lines().filter(|l| !l.trim().is_empty()).collect();
    if body.join("\n") != EXPECTED_GUARD_STEP {
        return Err(format!(
            "検証ステップが正規の全文と一致しない:\n{}",
            body.join("\n")
        ));
    }
    Ok(())
}

/// ジョブごとの検証ステップ配置を検査する。
/// 検証ステップがある場合は完全一致・bash 実行を検査し、それより前のステップは version を
/// 参照しない。無い場合は、どのステップも version を参照しない。`required` なら必須。
fn check_job_guard(job: &str, required: bool) -> Result<(), String> {
    let steps = steps_of(job)?;
    let uses_version = |s: &String| s.contains("RELEASE_VERSION") || s.contains("inputs.version");
    let guards: Vec<usize> = steps
        .iter()
        .enumerate()
        .filter(|(_, s)| step_name(s).as_deref() == Some(GUARD_STEP_NAME))
        .map(|(i, _)| i)
        .collect();
    match guards.as_slice() {
        [] if required => Err(format!("`{GUARD_STEP_NAME}` ステップが無い")),
        [] => match steps.iter().position(uses_version) {
            Some(i) => Err(format!(
                "ステップ {i}（{:?}）が version を参照しているが、先行する形式検証ステップが無い",
                step_name(&steps[i])
            )),
            None => Ok(()),
        },
        [at] => {
            check_guard_exact(&steps[*at])?;
            check_guard_behavior(&guard_script(&steps[*at])?)?;
            // 検証ステップ自身を除き、それより前のステップは version を一切参照しない。
            for (i, s) in steps.iter().enumerate().take(*at) {
                if uses_version(s) {
                    return Err(format!(
                        "検証より前のステップ {i}（{:?}）が version を参照している",
                        step_name(s)
                    ));
                }
            }
            Ok(())
        }
        _ => Err("検証ステップが複数ある".into()),
    }
}

/// ワークフロー全体で version 入力の展開を、verify / publish のジョブ直下 `env:` の
/// 正規の 1 行（字下げ 6 の `ALLOWED_ENV_LINE` と行全体で一致）だけに限る。
/// verify にはちょうど 1 件必須、publish は 0〜1 件。ステップの `run` 本文・ステップ env・
/// 固定値への置換・字下げ違いは許可しない。
///
/// それ以外の行は、式の表記ゆれ（大文字小文字・空白・`github.event.inputs`・`inputs[...]`・
/// `toJSON(inputs)`）で迂回できないよう空白除去 + 小文字化して判定する。
/// `inputs.crate` / `inputs.mode` / `inputs.expected_sha` の個別参照は許可する。
fn check_inputs_version_usage(contents: &str) -> Result<(), String> {
    let mut job = String::new();
    let mut in_job_env = false;
    let (mut verify_n, mut publish_n) = (0, 0);
    for l in strip_comments(contents).lines() {
        let t = l.trim_start_matches(' ');
        let indent = l.len() - t.len();
        if !t.is_empty() && indent <= 4 {
            in_job_env = indent == 4 && l == "    env:";
            if indent == 2 && t.ends_with(':') {
                job = t.trim_end_matches(':').to_string();
            }
        }
        let in_target_job = job == "verify" || job == "publish";
        if in_job_env && in_target_job && l == ALLOWED_ENV_LINE {
            if job == "verify" {
                verify_n += 1;
            } else {
                publish_n += 1;
            }
            continue;
        }
        // ジョブ env 内で RELEASE_VERSION を別の値・形で定義することも拒否する。
        if in_job_env && t.starts_with("RELEASE_VERSION") {
            return Err(format!(
                "ジョブ env の RELEASE_VERSION が正規の行でない: {l}"
            ));
        }
        let norm: String = l
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_lowercase();
        for pat in [
            "github.event.inputs",
            "inputs[",
            "tojson(inputs",
            "inputs.version",
        ] {
            if norm.contains(pat) {
                return Err(format!(
                    "`{pat}` の参照がジョブ直下 env の正規の行以外にある: {l}"
                ));
            }
        }
    }
    if verify_n != 1 {
        return Err(format!(
            "verify のジョブ直下 env に正規の行がちょうど 1 件必要（{verify_n} 件）"
        ));
    }
    if publish_n > 1 {
        return Err(format!(
            "publish のジョブ直下 env の正規の行が {publish_n} 件ある"
        ));
    }
    Ok(())
}

fn check_all(contents: &str) -> Result<(), String> {
    let (verify, publish) = jobs(contents)?;
    check_job_guard(&verify, true)?;
    check_job_guard(&publish, false)?;
    check_inputs_version_usage(contents)
}

/// verify の検証ステップを（完全一致の検査を介さず）bash 実行の挙動だけで検査する。
fn verify_guard_behavior(contents: &str) -> Result<(), String> {
    let (verify, _) = jobs(contents)?;
    let steps = steps_of(&verify)?;
    let guard = steps
        .iter()
        .find(|s| step_name(s).as_deref() == Some(GUARD_STEP_NAME))
        .ok_or("検証ステップが無い")?;
    check_guard_behavior(&guard_script(guard)?)
}

#[test]
fn release_workflow_rejects_multiline_version() {
    if let Err(e) = check_all(&read_release_workflow()) {
        panic!("release.yml の version 入力検証が契約を満たさない: {e}");
    }
}

fn assert_mutation_rejected(from: &str, to: &str) {
    let src = read_release_workflow();
    assert!(src.contains(from), "変異対象が見つからない: {from}");
    let mutated = src.replacen(from, to, 1);
    assert!(
        check_all(&mutated).is_err(),
        "変異が検出されなかった: {from} -> {to}"
    );
}

const SEMVER_RE: &str = r"^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?(\+[0-9A-Za-z.-]+)?$";

#[test]
fn mutation_reverting_to_line_based_grep_is_rejected() {
    // 旧実装（行単位の grep + 入力の ::error:: 展開）へ戻す。
    let src = read_release_workflow();
    let start = src.find("          semver_re=").expect("semver_re 行");
    let end = src[start..].find("          fi\n").expect("fi 行") + start + "          fi\n".len();
    let old = format!(
        "          if ! echo \"${{RELEASE_VERSION}}\" | grep -Eq '{SEMVER_RE}'; then\n            echo \"::error::invalid version format: '${{RELEASE_VERSION}}' (expected semver, e.g. 0.1.1)\"\n            exit 1\n          fi\n"
    );
    let mutated = format!("{}{}{}", &src[..start], old, &src[end..]);
    assert!(
        check_all(&mutated).is_err(),
        "旧 grep 実装が検出されなかった"
    );
    // 完全一致ではなく bash 実行の挙動だけでも落ちること。
    assert!(verify_guard_behavior(&mutated).is_err());
}

#[test]
fn mutation_grep_with_fixed_message_is_still_rejected_for_multiline() {
    // メッセージだけ固定文にしても、行単位の grep 判定では複数行が通るため落ちる。
    let src = read_release_workflow();
    let start = src.find("          semver_re=").expect("semver_re 行");
    let end = src[start..].find("          fi\n").expect("fi 行") + start + "          fi\n".len();
    let old = format!(
        "          if ! echo \"${{RELEASE_VERSION}}\" | grep -Eq '{SEMVER_RE}'; then\n            echo \"::error::invalid version format (expected X.Y.Z with optional -pre and +build parts on a single line, e.g. 0.1.1).\"\n            exit 1\n          fi\n"
    );
    let mutated = format!("{}{}{}", &src[..start], old, &src[end..]);
    assert!(check_all(&mutated).is_err());
    // 完全一致ではなく bash 実行の挙動だけでも落ちること（複数行が通る）。
    let err = verify_guard_behavior(&mutated).expect_err("複数行が通る grep 判定は拒否される");
    assert!(err.contains("が通った"), "想定外の理由: {err}");
}

#[test]
fn mutation_expanding_input_in_error_message_is_rejected() {
    assert_mutation_rejected(
        "invalid version format (expected X.Y.Z with optional -pre and +build parts on a single line, e.g. 0.1.1).",
        "invalid version format: ${RELEASE_VERSION}",
    );
}

#[test]
fn mutation_widening_or_weakening_regex_is_rejected() {
    // 許可形式を広げる（先頭 `v` 許可）・全体一致を外す（`$` 削除）。
    assert_mutation_rejected("semver_re='^[0-9]+", "semver_re='^v?[0-9]+");
    assert_mutation_rejected("(\\+[0-9A-Za-z.-]+)?$'", "(\\+[0-9A-Za-z.-]+)?'");
}

#[test]
fn mutation_disabling_guard_is_rejected() {
    assert_mutation_rejected(
        "            exit 1\n          fi\n\n      - name: \"guard: Cargo.toml",
        "            exit 0\n          fi\n\n      - name: \"guard: Cargo.toml",
    );
    assert_mutation_rejected(
        "        shell: bash\n        run: |\n          set -euo pipefail\n          export LC_ALL=C",
        "        shell: bash\n        continue-on-error: true\n        run: |\n          set -euo pipefail\n          export LC_ALL=C",
    );
}

#[test]
fn mutation_guard_moved_after_cargo_version_step_is_rejected() {
    let src = read_release_workflow();
    let g_start = src
        .find("      - name: \"guard: 入力バージョン形式の検証\"")
        .unwrap();
    let g_end = src
        .find("      - name: \"guard: Cargo.toml バージョン一致の検証\"")
        .unwrap();
    let guard = src[g_start..g_end].to_string();
    let rest = format!("{}{}", &src[..g_start], &src[g_end..]);
    let anchor = rest
        .find("      - name: \"guard: crates.io 既公開バージョンの検証\"")
        .unwrap();
    let mutated = format!("{}{}{}", &rest[..anchor], guard, &rest[anchor..]);
    assert!(check_all(&mutated).is_err());
}

#[test]
fn mutation_version_expanded_before_guard_is_rejected() {
    // 検証より前（Setup Rust toolchain ステップ）で version を出力する変異。
    let src = read_release_workflow();
    let anchor = "        uses: Fandhe-AI/actions/rust-toolchain-setup@latest\n";
    assert!(src.contains(anchor));
    let mutated = src.replacen(
        anchor,
        &format!("{anchor}\n      - name: \"debug\"\n        run: echo \"${{RELEASE_VERSION}}\"\n"),
        1,
    );
    assert!(check_all(&mutated).is_err());
}

#[test]
fn mutation_direct_inputs_version_in_run_is_rejected() {
    assert_mutation_rejected(
        "          set -euo pipefail\n          export LC_ALL=C\n",
        "          set -euo pipefail\n          echo \"${{ inputs.version }}\"\n          export LC_ALL=C\n",
    );
}

#[test]
fn mutation_publish_using_version_without_guard_is_rejected() {
    assert_mutation_rejected(
        "          cargo publish -p \"${RELEASE_CRATE}\" --locked",
        "          echo \"${RELEASE_VERSION}\"\n          cargo publish -p \"${RELEASE_CRATE}\" --locked",
    );
}

#[test]
fn missing_guard_step_is_rejected() {
    assert_mutation_rejected(
        "      - name: \"guard: 入力バージョン形式の検証\"",
        "      - name: \"guard: renamed\"",
    );
}

#[test]
fn mutation_alternative_inputs_notations_are_rejected() {
    // `inputs.version` 以外の表記・大文字小文字・空白ありでの展開を拒否する。
    // 他の検査（bash 実行）で先に落ちて見逃さないよう、対象の検査関数を直接呼ぶ。
    let src = read_release_workflow();
    let anchor = "          export LC_ALL=C\n";
    assert!(src.contains(anchor));
    for expr in [
        "${{ github.event.inputs.version }}",
        "${{ GitHub.Event.Inputs.version }}",
        "${{ inputs['version'] }}",
        "${{ inputs [ 'version' ] }}",
        "${{ toJSON(inputs) }}",
        "${{ tojson( inputs ) }}",
        "${{ INPUTS.VERSION }}",
        "${{ inputs . version }}",
    ] {
        let mutated = src.replacen(anchor, &format!("{anchor}          echo \"{expr}\"\n"), 1);
        assert!(
            check_inputs_version_usage(&mutated).is_err(),
            "迂回表記が検出されなかった: {expr}"
        );
    }
}

#[test]
fn legitimate_inputs_usages_are_allowed() {
    // `inputs.crate` / `inputs.mode` / `inputs.expected_sha` の個別参照は通す。
    let src = read_release_workflow();
    for needle in ["inputs.crate", "inputs.mode", "inputs.expected_sha"] {
        assert!(src.contains(needle), "{needle} の正当な使用が見つからない");
    }
    check_inputs_version_usage(&src).expect("現行の inputs 参照は許可される");
}

#[test]
fn mutation_guard_step_env_redefining_release_version_is_rejected() {
    assert_mutation_rejected(
        "        shell: bash\n        run: |\n          set -euo pipefail\n          export LC_ALL=C",
        "        shell: bash\n        env:\n          RELEASE_VERSION: \"0.1.0\"\n        run: |\n          set -euo pipefail\n          export LC_ALL=C",
    );
}

/// guard ステップ（コメント込みの生テキスト）を release.yml から切り出す。
fn raw_guard_step(src: &str) -> String {
    let a = src
        .find("      - name: \"guard: 入力バージョン形式の検証\"")
        .unwrap();
    let b = src
        .find("      - name: \"guard: Cargo.toml バージョン一致の検証\"")
        .unwrap();
    src[a..b].to_string()
}

#[test]
fn mutation_guard_step_any_deviation_is_rejected_by_exact_match() {
    // 空白付き YAML キー・余分な行・env 再定義はいずれも完全一致で落ちる。
    let src = read_release_workflow();
    let anchor = "        shell: bash\n        run: |\n          set -euo pipefail\n          export LC_ALL=C";
    assert!(src.contains(anchor));
    for extra in [
        "        if : false\n",
        "        if: false\n",
        "        continue-on-error : true\n",
        "        env :\n          RELEASE_VERSION: \"0.1.0\"\n",
        "        timeout-minutes: 1\n",
        "        working-directory: /tmp\n",
    ] {
        let mutated = src.replacen(anchor, &format!("{extra}{anchor}"), 1);
        let (verify, _) = jobs(&mutated).unwrap();
        let steps = steps_of(&verify).unwrap();
        let guard = steps
            .iter()
            .find(|s| step_name(s).as_deref() == Some(GUARD_STEP_NAME))
            .unwrap();
        assert!(check_guard_exact(guard).is_err(), "逸脱が通った: {extra:?}");
        assert!(check_all(&mutated).is_err());
    }
    // コメント行・空行の追加は本文に影響しないので許容される。
    let commented = src.replacen(anchor, &format!("\n        # note\n{anchor}"), 1);
    check_all(&commented).expect("コメント・空行は完全一致の対象外");
}

#[test]
fn mutation_inputs_version_outside_job_env_is_rejected() {
    let src = read_release_workflow();
    let allowed = format!("{ALLOWED_ENV_LINE}\n");
    assert_eq!(src.matches(&allowed).count(), 2, "verify / publish の 2 件");
    // (a) ステップの run 本文に正規の行と同じ文字列がある（ジョブ env の範囲外）。
    let anchor = "          export LC_ALL=C\n";
    let in_run = src.replacen(anchor, &format!("{anchor}{allowed}"), 1);
    assert!(check_inputs_version_usage(&in_run).is_err());
    // (b) ステップ env（字下げ 10）での展開。
    let step_env = src.replacen(
        anchor,
        &format!("{anchor}          RELEASE_VERSION: ${{{{ inputs.version }}}}\n"),
        1,
    );
    assert!(check_inputs_version_usage(&step_env).is_err());
    // (c) 字下げ違い（8）の行はジョブ env の正規の行ではない。
    let indented = src.replacen(
        &allowed,
        "        RELEASE_VERSION: ${{ inputs.version }}\n",
        1,
    );
    assert!(check_inputs_version_usage(&indented).is_err());
}

#[test]
fn mutation_verify_job_env_line_removed_or_replaced_is_rejected() {
    let src = read_release_workflow();
    let allowed = format!("{ALLOWED_ENV_LINE}\n");
    // 削除（verify 側 = 先頭の 1 件）。
    assert!(check_inputs_version_usage(&src.replacen(&allowed, "", 1)).is_err());
    // 固定値への置換（verify 側）。
    let fixed = src.replacen(&allowed, "      RELEASE_VERSION: \"0.1.0\"\n", 1);
    assert!(check_inputs_version_usage(&fixed).is_err());
    // publish 側の固定値置換（2 件目）も拒否する。
    let idx = src.rfind(&allowed).unwrap();
    let mut pub_fixed = src.clone();
    pub_fixed.replace_range(
        idx..idx + allowed.len(),
        "      RELEASE_VERSION: \"0.1.0\"\n",
    );
    assert!(check_inputs_version_usage(&pub_fixed).is_err());
    // verify の重複（2 件）。
    let dup = src.replacen(&allowed, &format!("{allowed}{allowed}"), 1);
    assert!(check_inputs_version_usage(&dup).is_err());
    // publish 側を削除するのは許容（publish は version を使わない）。
    let mut pub_removed = src.clone();
    pub_removed.replace_range(idx..idx + allowed.len(), "");
    check_inputs_version_usage(&pub_removed).expect("publish の env 行は任意");
}

#[test]
fn publish_with_own_guard_before_first_use_is_accepted() {
    // publish に同じ検証ステップを置き、後続の利用より先にあれば受理する（検証ステップ
    // 自身は「利用」に数えない）。逆順・改変・先行ステップでの利用は拒否する。
    let src = read_release_workflow();
    let guard = raw_guard_step(&src);
    let token_guard = "      - name: \"guard: CARGO_REGISTRY_TOKEN の存在確認\"";
    let use_line = "          cargo publish -p \"${RELEASE_CRATE}\" --locked";
    let used = format!("          echo \"${{RELEASE_VERSION}}\"\n{use_line}");

    let ok = src
        .replacen(token_guard, &format!("{guard}{token_guard}"), 1)
        .replacen(use_line, &used, 1);
    check_all(&ok).expect("検証ステップが先行する publish は受理される");

    // 検証ステップが利用より後ろ。
    let publish_step = "      - name: \"publish: cargo publish\"";
    let late = src
        .replacen(
            "          if [ -z \"${CARGO_REGISTRY_TOKEN:-}\" ]; then",
            "          echo \"${RELEASE_VERSION}\"\n          if [ -z \"${CARGO_REGISTRY_TOKEN:-}\" ]; then",
            1,
        )
        .replacen(publish_step, &format!("{guard}{publish_step}"), 1);
    assert!(check_all(&late).is_err());

    // publish の検証ステップが改変されている（完全一致しない）。
    let tampered_guard = guard.replacen(
        "        shell: bash\n",
        "        shell: bash\n        if : false\n",
        1,
    );
    let tampered = src
        .replacen(token_guard, &format!("{tampered_guard}{token_guard}"), 1)
        .replacen(use_line, &used, 1);
    assert!(check_all(&tampered).is_err());

    // 検証ステップが publish に 2 つ。
    let twice = src
        .replacen(token_guard, &format!("{guard}{guard}{token_guard}"), 1)
        .replacen(use_line, &used, 1);
    assert!(check_all(&twice).is_err());
}
