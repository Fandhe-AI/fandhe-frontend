//! イシュー #3926「`release.yml` の `version` 入力で複数行を拒否する」の契約テスト。
//!
//! 旧検証は `echo | grep -Eq` の行単位判定で、semver の行を 1 行含む複数行の値
//! （例: `0.1.0\n::notice::x`）を通し、検証失敗時は生の入力を `::error::` 行へ展開した。
//! これを (1) 検証ステップの `run:` を実際に bash で実行して正常値・異常値の終了コードと
//! 出力（生の入力を含まない）を確認し、(2) 検証ステップが verify の他の `RELEASE_VERSION`
//! 展開より前にあること・`inputs.version` を env 以外で展開しないことを固定する。
//!
//! `workflow_release_expected_sha_contract.rs`（expected_sha 検証・ステップ正規形の検査）とは
//! 独立した検査で、同ファイルのヘルパーには依存しない。外部 YAML パーサは使わず
//! 行ベースの文字列一致に留める（xtask 外部依存ゼロ方針）。bash 実行は同ファイルの先例に
//! 合わせ、起動できなければスキップせず失敗とする（fail-closed）。

use std::path::PathBuf;
use std::process::{Command, Stdio};

/// 拒否時に出す固定のエラー行（入力値を含まない）。
const FIXED_ERROR: &str =
    "::error::invalid version format (expected a single-line semver, e.g. 0.1.1).";
const GUARD_STEP_NAME: &str = "guard: 入力バージョン形式の検証";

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

/// 検証ステップの位置と本文を返す（ちょうど 1 件であること）。
fn find_guard(steps: &[String]) -> Result<(usize, &String), String> {
    let hits: Vec<_> = steps
        .iter()
        .enumerate()
        .filter(|(_, s)| step_name(s).as_deref() == Some(GUARD_STEP_NAME))
        .collect();
    match hits.as_slice() {
        [(i, s)] => Ok((*i, *s)),
        _ => Err(format!(
            "`{GUARD_STEP_NAME}` ステップがちょうど 1 件ではない（{} 件）",
            hits.len()
        )),
    }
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
    for ok in ["0.1.1", "1.2.3-rc.1", "1.2.3+build.5", "10.20.30-a.b-c+d.e"] {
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

/// 検証ステップの構造（`shell: bash`・`if` / `continue-on-error` 不在）を検査する。
fn check_guard_shape(step: &str) -> Result<(), String> {
    if !step.lines().any(|l| l == "        shell: bash") {
        return Err("検証ステップに `shell: bash` が無い".into());
    }
    for l in step.lines() {
        let t = l.trim_start_matches(' ');
        let indent = l.len() - t.len();
        let key = t.split(':').next().unwrap_or("").trim_matches(['"', '\'']);
        if indent == 8 && (key == "if" || key == "continue-on-error") {
            return Err(format!(
                "検証ステップに `{key}` がある（無効化できてしまう）"
            ));
        }
        // ステップ env はジョブ env の RELEASE_VERSION を上書きできるため持たせない。
        if indent == 8 && key == "env" {
            return Err(
                "検証ステップに `env:` がある（RELEASE_VERSION を再定義できてしまう）".into(),
            );
        }
    }
    Ok(())
}

/// verify ジョブ内の順序・展開箇所を検査する。
fn check_verify_ordering(verify: &str) -> Result<(), String> {
    let steps = steps_of(verify)?;
    let (guard_at, guard) = find_guard(&steps)?;
    check_guard_shape(guard)?;
    // 検証より前のステップでは version を一切参照しない。
    for (i, s) in steps.iter().enumerate().take(guard_at) {
        if s.contains("RELEASE_VERSION") || s.contains("inputs.version") {
            return Err(format!(
                "検証より前のステップ {i}（{:?}）が version を参照している",
                step_name(s)
            ));
        }
    }
    // ジョブ直下（steps より前）の version 参照は env の 1 行のみ。
    let head = verify.split("\n    steps:\n").next().unwrap_or("");
    for l in head.lines().filter(|l| l.contains("inputs.version")) {
        if l.trim() != "RELEASE_VERSION: ${{ inputs.version }}" {
            return Err(format!(
                "ジョブ直下で version が env 以外に展開されている: {l}"
            ));
        }
    }
    Ok(())
}

/// ワークフロー全体で version 入力を env 代入以外へ展開しないことを検査する
/// （`run:` への直接展開は検証前のコマンド行注入になる）。
///
/// 式の表記ゆれ（大文字小文字・空白・`github.event.inputs`・`inputs[...]`・
/// `toJSON(inputs)`）で迂回できないよう、空白除去 + 小文字化した行で判定する。
/// `inputs.crate` / `inputs.mode` / `inputs.expected_sha` の個別参照は許可する。
fn check_inputs_version_only_in_env(contents: &str) -> Result<(), String> {
    for l in strip_comments(contents).lines() {
        let norm: String = l
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_lowercase();
        for pat in ["github.event.inputs", "inputs[", "tojson(inputs"] {
            if norm.contains(pat) {
                return Err(format!(
                    "`{pat}` 形式の inputs 参照がある（version を迂回展開できる）: {l}"
                ));
            }
        }
        if norm.contains("inputs.version") && l.trim() != "RELEASE_VERSION: ${{ inputs.version }}" {
            return Err(format!(
                "`inputs.version` が env 代入以外で使われている: {l}"
            ));
        }
    }
    Ok(())
}

/// publish ジョブが version を使うなら、同じ検証ステップを先頭側に持つことを要求する
/// （現状は version を使わず `needs: verify` の検証に依存する）。
fn check_publish_version_usage(publish: &str) -> Result<(), String> {
    let steps = steps_of(publish)?;
    let uses_version = |s: &String| s.contains("RELEASE_VERSION") || s.contains("inputs.version");
    let Some(first_use) = steps.iter().position(uses_version) else {
        return Ok(());
    };
    match find_guard(&steps) {
        Ok((guard_at, guard)) if guard_at < first_use => {
            check_guard_shape(guard)?;
            check_guard_behavior(&guard_script(guard)?)
        }
        _ => {
            Err("publish ジョブが version を参照しているが、先行する形式検証ステップが無い".into())
        }
    }
}

fn check_all(contents: &str) -> Result<(), String> {
    let (verify, publish) = jobs(contents)?;
    let steps = steps_of(&verify)?;
    let (_, guard) = find_guard(&steps)?;
    check_guard_behavior(&guard_script(guard)?)?;
    check_verify_ordering(&verify)?;
    check_inputs_version_only_in_env(contents)?;
    check_publish_version_usage(&publish)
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
}

#[test]
fn mutation_grep_with_fixed_message_is_still_rejected_for_multiline() {
    // メッセージだけ固定文にしても、行単位の grep 判定では複数行が通るため落ちる。
    let src = read_release_workflow();
    let start = src.find("          semver_re=").expect("semver_re 行");
    let end = src[start..].find("          fi\n").expect("fi 行") + start + "          fi\n".len();
    let old = format!(
        "          if ! echo \"${{RELEASE_VERSION}}\" | grep -Eq '{SEMVER_RE}'; then\n            echo \"::error::invalid version format (expected a single-line semver, e.g. 0.1.1).\"\n            exit 1\n          fi\n"
    );
    let mutated = format!("{}{}{}", &src[..start], old, &src[end..]);
    assert!(check_all(&mutated).is_err());
}

#[test]
fn mutation_expanding_input_in_error_message_is_rejected() {
    assert_mutation_rejected(
        "invalid version format (expected a single-line semver, e.g. 0.1.1).",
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
            check_inputs_version_only_in_env(&mutated).is_err(),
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
    check_inputs_version_only_in_env(&src).expect("現行の inputs 参照は許可される");
}

#[test]
fn mutation_guard_step_env_redefining_release_version_is_rejected() {
    assert_mutation_rejected(
        "        shell: bash\n        run: |\n          set -euo pipefail\n          export LC_ALL=C",
        "        shell: bash\n        env:\n          RELEASE_VERSION: \"0.1.0\"\n        run: |\n          set -euo pipefail\n          export LC_ALL=C",
    );
}
