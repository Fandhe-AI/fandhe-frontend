//! イシュー #3927「docs-site.yml の workflow_dispatch を main に限定する」の
//! ガードを fail-closed に固定する契約テスト。
//!
//! `workflow_dispatch` は任意のブランチ・タグから起動できる。環境 `github-pages` の
//! 許可（branch:main のみ）は設定依存でビルド後の deploy でしか効かないため、
//! `build` ジョブの最初のステップで `github.ref` を検査して止める。
//! 固定する性質は次のとおり。
//! (1) ガードが build の最初のステップ（checkout より前）である。
//! (2) `if:` / `continue-on-error` / `shell: bash` 以外の指定で無効化されていない
//!     （ジョブレベルの `if:` は skip で緑に見えるため build・deploy とも禁止）。
//! (3) ref は `env:` 経由で受け取り、`run:` へ `${{ }}` を直接展開しない。
//! (4) `refs/heads/main` との厳密比較で、`::error::`（ASCII・ref 名を出さない）と
//!     `exit 1` を持つ。
//! (5) jobs は build と deploy のみで、deploy は `needs: build` を持つ。
//! 加えてガードの `run:` を実際に bash で実行して判定を確認する。
//!
//! 「ガードを消しても通る」形骸化を防ぐため、実ファイルへ変異を加えた文字列を
//! 同じ検査関数へ渡して FAIL を確認する（`mutation_*`）。外部 YAML パーサは使わず
//! （REQ-3）、行ベースの文字列一致に留める。

use std::path::PathBuf;
use std::process::{Command, Stdio};

const ENV_NAME: &str = "DOCS_SITE_RUN_REF";
const GUARD_NAME_PREFIX: &str = "guard: main 以外";

fn read_workflow() -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("crates/xtask/ から 2 段上でワークスペースルートに到達する")
        .to_path_buf();
    std::fs::read_to_string(root.join(".github/workflows/docs-site.yml"))
        .expect(".github/workflows/docs-site.yml の読み込みに失敗した")
}

fn strip_comments(s: &str) -> String {
    s.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

fn indent_of(l: &str) -> usize {
    l.len() - l.trim_start().len()
}

/// `key: value` を分解する。引用符付きキーは引用符を外して正規化する。
fn split_kv(s: &str) -> Option<(String, String)> {
    let (raw, v) = s.trim().split_once(':')?;
    let raw = raw.trim();
    let k = ["\"", "'"]
        .iter()
        .find_map(|q| raw.strip_prefix(q).and_then(|r| r.strip_suffix(q)))
        .unwrap_or(raw);
    if k.is_empty()
        || !k
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return None;
    }
    Some((k.to_string(), v.trim().to_string()))
}

/// `jobs:` 直下（インデント 2）のジョブ ID を宣言順に返す。
fn job_ids(body: &str) -> Vec<String> {
    let mut in_jobs = false;
    let mut ids = Vec::new();
    for l in body.lines() {
        if l == "jobs:" {
            in_jobs = true;
        } else if in_jobs && indent_of(l) == 0 && !l.trim().is_empty() {
            break;
        } else if in_jobs && indent_of(l) == 2 {
            if let Some((k, _)) = split_kv(l) {
                ids.push(k);
            }
        }
    }
    ids
}

/// ジョブ本文（ヘッダ行の次から、次のインデント 2 のキーまで）を返す。
fn job_block(body: &str, id: &str) -> Result<Vec<String>, String> {
    let header = format!("  {id}:");
    let mut lines = body.lines();
    lines
        .by_ref()
        .find(|l| l.trim_end() == header)
        .ok_or(format!("{id} ジョブが無い"))?;
    Ok(lines
        .take_while(|l| l.trim().is_empty() || indent_of(l) > 2)
        .map(String::from)
        .collect())
}

/// ジョブ直下（インデント 4）のキーと値。`steps:` の後ろに置かれたものも拾う
/// （`run: |` 本文・ステップ項目はインデント 6 以上のため混ざらない）。
fn job_level_keys(block: &[String]) -> Vec<(String, String)> {
    block
        .iter()
        .filter(|l| indent_of(l) == 4)
        .filter_map(|l| split_kv(l))
        .collect()
}

/// `steps:` 配下のステップを行群で返す（先頭行の `- ` はインデントへ置換する）。
fn steps(block: &[String]) -> Result<Vec<Vec<String>>, String> {
    let at = block
        .iter()
        .position(|l| l.trim_end() == "    steps:")
        .ok_or("steps: が無い")?;
    let mut out: Vec<Vec<String>> = Vec::new();
    for l in &block[at + 1..] {
        if indent_of(l) == 6 && l.trim_start().starts_with("- ") {
            out.push(vec![format!("        {}", &l.trim_start()[2..])]);
        } else if let Some(cur) = out.last_mut() {
            cur.push(l.clone());
        } else if !l.trim().is_empty() {
            return Err("steps: 直後がステップ項目でない".into());
        }
    }
    Ok(out)
}

/// ステップ直下（インデント 8）のキーと値。
fn step_keys(step: &[String]) -> Vec<(String, String)> {
    step.iter()
        .filter(|l| indent_of(l) == 8)
        .filter_map(|l| split_kv(l))
        .collect()
}

fn key_value(keys: &[(String, String)], k: &str) -> Option<String> {
    keys.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone())
}

/// `run: |` の本文を dedent して返す。
fn run_script(step: &[String]) -> Result<String, String> {
    let at = step
        .iter()
        .position(|l| indent_of(l) == 8 && split_kv(l).is_some_and(|(k, _)| k == "run"))
        .ok_or("run: が無い")?;
    let (_, v) = split_kv(&step[at]).ok_or("run: を解釈できない")?;
    if v != "|" {
        return Err(format!("run: は `|` ブロックである必要がある（実際: {v}）"));
    }
    Ok(step[at + 1..]
        .iter()
        .take_while(|l| l.trim().is_empty() || indent_of(l) >= 10)
        .map(|l| l.get(10..).unwrap_or("").to_string())
        .collect::<Vec<_>>()
        .join("\n"))
}

/// ガードの `run:` を bash で実行し `(終了コード, 出力)` を返す。`None` は env 未設定。
fn run_guard(script: &str, reference: Option<&str>) -> Result<(i32, String), String> {
    let mut cmd = Command::new("bash");
    cmd.arg("-c")
        .arg(script)
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .stdin(Stdio::null());
    if let Some(r) = reference {
        cmd.env(ENV_NAME, r);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("bash を起動できない（スキップせず失敗とする）: {e}"))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let code = out
        .status
        .code()
        .ok_or("bash がシグナルで終了した".to_string())?;
    Ok((code, text))
}

fn check_behavior(script: &str) -> Result<(), String> {
    let secret = "refs/heads/ZZ-distinct-ref-name";
    let cases: [(Option<&str>, bool); 10] = [
        (Some("refs/heads/main"), true),
        (Some("refs/heads/x"), false),
        (Some(secret), false),
        (Some("refs/tags/main"), false),
        (Some("refs/heads/main2"), false),
        (Some("refs/heads/main/x"), false),
        (Some("refs/heads/mai"), false),
        (Some(" refs/heads/main"), false),
        (Some(""), false),
        (None, false),
    ];
    for (r, ok) in cases {
        let (code, text) = run_guard(script, r)?;
        if (code == 0) != ok {
            return Err(format!("ref={r:?} の終了コードが期待と異なる: {code}"));
        }
        if !ok {
            // 未設定は `set -u` で止まる（::error:: 注釈は不要、非 0 であればよい）。
            if r.is_some() && !text.contains("::error::") {
                return Err(format!("ref={r:?} の拒否時に ::error:: が出ない"));
            }
            if r == Some(secret) && text.contains("ZZ-distinct-ref-name") {
                return Err("拒否メッセージに ref 名が展開されている".into());
            }
        }
    }
    Ok(())
}

fn check_all(src: &str) -> Result<(), String> {
    let body = strip_comments(src);

    // トップレベルキーを限定する（workflow レベルの env: BASH_ENV / defaults による迂回を防ぐ）。
    let top: Vec<String> = body
        .lines()
        .filter(|l| indent_of(l) == 0 && !l.trim().is_empty())
        .filter_map(|l| split_kv(l).map(|(k, _)| k))
        .collect();
    if top != ["name", "on", "permissions", "concurrency", "jobs"] {
        return Err(format!("トップレベルキーが許可外: {top:?}"));
    }

    // push は branches: [main] のみ（+ paths）。ブランチ追加・削除や
    // branches-ignore / tags の追加を拒否する。
    let push: Vec<(String, String)> = body
        .lines()
        .skip_while(|l| *l != "on:")
        .skip(1)
        .take_while(|l| indent_of(l) > 0)
        .skip_while(|l| l.trim_end() != "  push:")
        .skip(1)
        .take_while(|l| indent_of(l) > 2)
        .filter(|l| indent_of(l) == 4)
        .filter_map(split_kv)
        .collect();
    let push_keys: Vec<&str> = push.iter().map(|(k, _)| k.as_str()).collect();
    if push_keys != ["branches", "paths"] {
        return Err(format!("push のキーが許可外: {push_keys:?}"));
    }
    let branches = key_value(&push, "branches").unwrap_or_default();
    if branches.split(" #").next().unwrap_or("").trim() != "[main]" {
        return Err(format!("push.branches は [main] のみ: {branches}"));
    }

    // concurrency: main 以外を別グループにし、main 同士の直列性（中断しない）を保つ。
    let conc: Vec<(String, String)> = body
        .lines()
        .skip_while(|l| *l != "concurrency:")
        .skip(1)
        .take_while(|l| indent_of(l) > 0)
        .filter_map(split_kv)
        .collect();
    let group = key_value(&conc, "group").ok_or("concurrency.group が無い")?;
    if group != "docs-site-pages-${{ github.ref }}" {
        return Err(format!("group が期待値と完全一致しない: {group}"));
    }
    // 行末コメント（` # ...`）は値から除く。
    let cancel = key_value(&conc, "cancel-in-progress")
        .map(|v| v.split(" #").next().unwrap_or("").trim().to_string());
    if cancel.as_deref() != Some("false") {
        return Err("cancel-in-progress: false が必要".into());
    }

    // (5) jobs は build / deploy のみ。deploy は needs: build で build 後にしか動かない。
    let ids = job_ids(&body);
    if ids != ["build", "deploy"] {
        return Err(format!(
            "jobs は build と deploy のみ（needs: build なしで動くジョブを増やさない）: {ids:?}"
        ));
    }
    let deploy = job_block(&body, "deploy")?;
    let dkeys = job_level_keys(&deploy);
    if key_value(&dkeys, "needs").as_deref() != Some("build") {
        return Err("deploy は `needs: build` である必要がある".into());
    }
    for (k, _) in dkeys.iter() {
        if k == "if" || k == "continue-on-error" {
            return Err(format!("deploy にジョブレベルの {k} がある"));
        }
    }

    // build ジョブ: 無効化・skip 化の禁止、needs なし。
    let build = job_block(&body, "build")?;
    for (k, _) in job_level_keys(&build) {
        if matches!(
            k.as_str(),
            "if" | "continue-on-error" | "needs" | "env" | "defaults" | "container" | "services"
        ) {
            return Err(format!("build にジョブレベルの {k} がある"));
        }
    }

    // (1) ガードは最初のステップで、checkout より前。
    let st = steps(&build)?;
    let guard = st.first().ok_or("ステップが無い")?;
    let gk = step_keys(guard);
    let name = key_value(&gk, "name").unwrap_or_default();
    if !name.trim_matches('"').starts_with(GUARD_NAME_PREFIX) {
        return Err(format!("最初のステップがガードでない: {name}"));
    }
    let checkout_at = st
        .iter()
        .position(|s| {
            key_value(&step_keys(s), "uses").is_some_and(|u| u.starts_with("actions/checkout@"))
        })
        .ok_or("checkout ステップが無い")?;
    if checkout_at == 0 {
        return Err("ガードが checkout より後ろにある".into());
    }

    // (2) 無効化の禁止。許可キーは name / shell / env / run のみ。
    for (k, v) in &gk {
        match k.as_str() {
            "name" | "env" | "run" => {}
            "shell" if v == "bash" => {}
            _ => return Err(format!("ガードに許可外のキーがある: {k}: {v}")),
        }
    }
    if key_value(&gk, "shell").as_deref() != Some("bash") {
        return Err("ガードは `shell: bash` を明示する必要がある".into());
    }

    // (3) env 経由。`env:` 配下は ENV_NAME の 1 件のみで github.ref を直接受ける。
    let env_at = guard
        .iter()
        .position(|l| indent_of(l) == 8 && l.trim() == "env:")
        .ok_or("env: が無い")?;
    let env_lines: Vec<&str> = guard[env_at + 1..]
        .iter()
        .take_while(|l| indent_of(l) >= 10 || l.trim().is_empty())
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();
    if env_lines != [format!("{ENV_NAME}: ${{{{ github.ref }}}}")] {
        return Err(format!("env は {ENV_NAME} の 1 件のみ: {env_lines:?}"));
    }
    let script = run_script(guard)?;
    if script.contains("${{") {
        return Err("run: に ${{ }} を直接埋め込んでいる".into());
    }

    // (4) 厳密比較・::error::（ASCII）・exit 1。
    let cmp = format!("[ \"${{{ENV_NAME}}}\" != \"refs/heads/main\" ]");
    if !script.contains(&cmp) {
        return Err(format!("refs/heads/main との厳密比較が無い: {cmp}"));
    }
    if !script.contains("set -euo pipefail") {
        return Err("set -euo pipefail が無い".into());
    }
    let err_line = script
        .lines()
        .find(|l| l.contains("::error::"))
        .ok_or("::error:: が無い")?;
    if !err_line.is_ascii() || err_line.contains('$') {
        return Err("::error:: 行は ASCII かつ変数展開なしである必要がある".into());
    }
    if !script.lines().any(|l| l.trim() == "exit 1") {
        return Err("exit 1 が無い".into());
    }
    check_behavior(&script)?;

    // ガード全体（`- name:` から次のステップ直前まで、コメント・空行を除く）の完全一致。
    let actual = guard_text(&body)?;
    if actual != EXPECTED_GUARD {
        return Err(format!("ガードが期待値と完全一致しない:\n{actual}"));
    }
    Ok(())
}

/// ガードステップ本文（コメント除去済み `body` から、コメント行・空行を除いて抽出）。
fn guard_text(body: &str) -> Result<String, String> {
    let mut lines = body.lines();
    let head = lines
        .by_ref()
        .find(|l| l.starts_with("      - name: \"guard: main 以外"))
        .ok_or("ガードの見出しが無い")?;
    let mut out = vec![head];
    for l in lines {
        if indent_of(l) <= 6 && !l.trim().is_empty() {
            break;
        }
        if !l.trim().is_empty() {
            out.push(l);
        }
    }
    Ok(out.join("\n"))
}

const EXPECTED_GUARD: &str = r#"      - name: "guard: main 以外からの実行を build 前に拒否（イシュー #3927）"
        shell: bash
        env:
          DOCS_SITE_RUN_REF: ${{ github.ref }}
        run: |
          set -euo pipefail
          if [ "${DOCS_SITE_RUN_REF}" != "refs/heads/main" ]; then
            echo "::error::docs-site must run from refs/heads/main only."
            exit 1
          fi"#;

#[test]
fn real_workflow_satisfies_contract() {
    if let Err(msg) = check_all(&read_workflow()) {
        panic!("docs-site.yml が main 限定ガードの契約を満たさない: {msg}");
    }
}

#[test]
fn triggers_are_push_main_and_dispatch_only() {
    // pull_request 等を足すとガードの前提（main 起点のみ）が変わるため、変更時は本テストも見直す。
    let body = strip_comments(&read_workflow());
    let on: Vec<String> = body
        .lines()
        .skip_while(|l| *l != "on:")
        .skip(1)
        .take_while(|l| indent_of(l) > 0)
        .filter(|l| indent_of(l) == 2)
        .filter_map(|l| split_kv(l).map(|(k, _)| k))
        .collect();
    assert_eq!(on, ["push", "workflow_dispatch"]);
}

fn assert_rejected(from: &str, to: &str) {
    let src = read_workflow();
    assert!(src.contains(from), "変異元が実ファイルに無い: {from}");
    let mutated = src.replacen(from, to, 1);
    assert_ne!(src, mutated);
    assert!(
        check_all(&mutated).is_err(),
        "変異を見逃した: {from:?} -> {to:?}"
    );
}

const CMP: &str = "[ \"${DOCS_SITE_RUN_REF}\" != \"refs/heads/main\" ]";
const GUARD_HEAD: &str = "      - name: \"guard: main 以外";

#[test]
fn mutation_comparison_polarity_and_prefix_are_rejected() {
    assert_rejected(CMP, "[ \"${DOCS_SITE_RUN_REF}\" = \"refs/heads/main\" ]");
    assert_rejected(CMP, "[[ \"${DOCS_SITE_RUN_REF}\" != refs/heads/main* ]]");
    assert_rejected(CMP, "[[ \"${DOCS_SITE_RUN_REF}\" != refs/heads/* ]]");
    assert_rejected(CMP, "[ \"${DOCS_SITE_RUN_REF}\" != \"refs/heads/main2\" ]");
}

#[test]
fn mutation_exit_and_error_are_rejected() {
    assert_rejected(
        "            exit 1\n          fi\n\n      - name: Checkout",
        "            exit 0\n          fi\n\n      - name: Checkout",
    );
    assert_rejected(
        "::error::docs-site must run",
        "::notice::docs-site must run",
    );
    assert_rejected(
        "::error::docs-site must run from",
        "::error::docs-site ${DOCS_SITE_RUN_REF} must run from",
    );
    assert_rejected(
        "::error::docs-site must run",
        "::error::docs-site は main のみ。must run",
    );
}

#[test]
fn mutation_disabling_guard_is_rejected() {
    let anchor = "        shell: bash\n        env:\n          DOCS_SITE_RUN_REF";
    for extra in [
        "        if: github.event_name == 'workflow_dispatch'\n",
        "        if: always()\n",
        "        \"if\": false\n",
        "        continue-on-error: true\n",
        "        'continue-on-error': true\n",
    ] {
        assert_rejected(anchor, &format!("{extra}{anchor}"));
    }
    assert_rejected("        shell: bash\n        env:", "        env:");
    assert_rejected(
        "        shell: bash\n        env:",
        "        shell: sh\n        env:",
    );
}

#[test]
fn mutation_guard_position_is_rejected() {
    // ガードの前に別ステップを置く / ガードを checkout の後ろへ移す。
    assert_rejected(
        GUARD_HEAD,
        &format!("      - name: pre\n        run: echo pre\n\n{GUARD_HEAD}"),
    );
    assert_rejected(
        GUARD_HEAD,
        &format!("      - uses: actions/checkout@abc\n\n{GUARD_HEAD}"),
    );
}

#[test]
fn mutation_env_passing_is_rejected() {
    assert_rejected(
        "DOCS_SITE_RUN_REF: ${{ github.ref }}",
        "DOCS_SITE_RUN_REF: ${{ github.ref_name }}",
    );
    assert_rejected(
        "          DOCS_SITE_RUN_REF: ${{ github.ref }}\n",
        "          DOCS_SITE_RUN_REF: ${{ github.ref }}\n          OTHER: x\n",
    );
    assert_rejected(
        "          set -euo pipefail\n          if [ \"${DOCS_SITE_RUN_REF}\"",
        "          set -euo pipefail\n          X=\"${{ github.ref }}\"\n          if [ \"${DOCS_SITE_RUN_REF}\"",
    );
}

#[test]
fn mutation_job_structure_is_rejected() {
    // build の skip 化・needs 付与、deploy の needs 欠落・if・continue-on-error、余分なジョブ。
    assert_rejected(
        "    runs-on: ubuntu-latest\n    # クリーン",
        "    runs-on: ubuntu-latest\n    if: github.ref == 'refs/heads/main'\n    # クリーン",
    );
    assert_rejected("    needs: build\n", "");
    assert_rejected("    needs: build\n", "    needs: build\n    if: always()\n");
    assert_rejected(
        "    needs: build\n",
        "    needs: build\n    continue-on-error: true\n",
    );
    let src = read_workflow();
    let extra = format!(
        "{}\n  extra:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo x\n",
        src.trim_end()
    );
    assert!(check_all(&extra).is_err(), "余分なジョブを見逃した");
}

#[test]
fn mutation_removing_guard_step_is_rejected() {
    // 旧 docs-site.yml（ガードなし）の再現。
    let src = read_workflow();
    let start = src.find(GUARD_HEAD).expect("ガードが無い");
    let end = start
        + src[start..]
            .find("      - name: Checkout")
            .expect("checkout が無い");
    let removed = format!("{}{}", &src[..start], &src[end..]);
    assert!(check_all(&removed).is_err(), "ガード削除を見逃した");
}

#[test]
fn mutation_inert_guard_is_rejected_by_execution() {
    // 文字列の断片は残したまま実質無効化した変異は、実行結果（bash）で拒否される。
    let src = read_workflow();
    for (from, to) in [
        (
            "          if [ \"${DOCS_SITE_RUN_REF}\" != \"refs/heads/main\" ]; then",
            "          if [ \"${DOCS_SITE_RUN_REF}\" != \"refs/heads/main\" ] && [ -n \"${NOPE:-}\" ]; then",
        ),
        (
            "          if [ \"${DOCS_SITE_RUN_REF}\" != \"refs/heads/main\" ]; then",
            "          if [ \"${DOCS_SITE_RUN_REF}\" != \"refs/heads/main\" ] || true; then",
        ),
    ] {
        assert!(src.contains(from), "変異元が無い: {from}");
        let mutated = src.replacen(from, to, 1);
        let err = check_all(&mutated).expect_err("実行検査で拒否されるべき");
        assert!(err.contains("終了コード") || err.contains("::error::"), "{err}");
    }
}

#[test]
fn mutation_job_level_keys_after_steps_are_rejected() {
    // `steps:` の後ろ（次のジョブの直前）に置いたジョブレベルの無効化も拒否する。
    let from = "\n  deploy:\n";
    for extra in [
        "    if: false",
        "    continue-on-error: true",
        "    \"if\": false",
    ] {
        assert_rejected(from, &format!("\n{extra}\n  deploy:\n"));
    }
}

#[test]
fn mutation_concurrency_is_rejected() {
    // group を固定値へ戻す・ref 以外にする・cancel-in-progress を true にする。
    let g = "group: docs-site-pages-${{ github.ref }}";
    assert_rejected(g, "group: docs-site-pages");
    assert_rejected(g, "group: docs-site-pages-${{ github.ref_name }}");
    assert_rejected(g, "group: other-${{ github.ref }}");
    assert_rejected("cancel-in-progress: false", "cancel-in-progress: true");
}

#[test]
fn mutation_workflow_level_keys_are_rejected() {
    // BASH_ENV / defaults でガードの shell を差し替える迂回を拒否する。
    let from = "\npermissions:\n";
    assert_rejected(from, "\nenv:\n  BASH_ENV: /tmp/x\n\npermissions:\n");
    assert_rejected(from, "\ndefaults:\n  run:\n    shell: sh\n\npermissions:\n");
    // build ジョブ直下の env / defaults / container / services。
    let anchor = "    timeout-minutes: 30\n";
    for extra in [
        "    env:\n      BASH_ENV: /tmp/x\n",
        "    defaults:\n      run:\n        shell: sh\n",
        "    container: alpine\n",
        "    services:\n      x:\n        image: y\n",
    ] {
        assert_rejected(anchor, &format!("{anchor}{extra}"));
    }
}

#[test]
fn mutation_concurrency_exact_and_push_branches_are_rejected() {
    assert_rejected(
        "group: docs-site-pages-${{ github.ref }}",
        "group: docs-site-pages-${{ github.ref }}-${{ github.run_id }}",
    );
    assert_rejected(
        "cancel-in-progress: false",
        "cancel-in-progress: false && true",
    );
    // push.branches の削除・追加と、branches-ignore / tags の追加。
    assert_rejected("    branches: [main]\n", "");
    assert_rejected("branches: [main]", "branches: [main, dev]");
    assert_rejected("branches: [main]", "branches: ['**']");
    assert_rejected("    branches: [main]\n", "    branches-ignore: [main]\n");
    assert_rejected(
        "    branches: [main]\n",
        "    branches: [main]\n    tags: ['v*']\n",
    );
    assert_rejected(
        "    branches: [main]\n",
        "    branches: [main]\n    tags-ignore: ['v*']\n",
    );
}

#[test]
fn mutation_guard_whitespace_loopholes_are_rejected() {
    // 空白付きキー・余分なキー・余分な行は完全一致で拒否される。
    let anchor = "        shell: bash\n        env:";
    for extra in [
        "        if : false\n",
        "        continue-on-error : true\n",
        "        working-directory: /tmp\n",
    ] {
        assert_rejected(anchor, &format!("{extra}{anchor}"));
    }
    assert_rejected(
        "          fi\n\n      - name: Checkout",
        "          fi\n          true\n\n      - name: Checkout",
    );
}
