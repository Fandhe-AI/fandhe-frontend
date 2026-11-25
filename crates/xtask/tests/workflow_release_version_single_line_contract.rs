//! イシュー #3926「`release.yml` の `version` 入力で複数行を拒否する」の契約テスト。
//!
//! 旧検証は `echo | grep -Eq` の行単位判定で、semver の行を含む複数行の値
//! （例: `0.1.0\n::notice::x`）を通し、失敗時は生の入力を `::error::` 行へ展開した。
//! 「悪い書き方を探す」走査は迂回が尽きないため、閉世界の照合に固定する。
//! (1) release.yml の生テキスト（コメントも剥がさない）で `inputs`・`needs`・
//! `RELEASE_VERSION` を含む行の全件を、下の期待リストと順序・個数とも完全一致で照合する。
//! あわせて、空白を除いた全文に `FORBIDDEN_TERMS` が 1 件も無いことを確認する。
//! (2) 検証ステップ全文（コメント込み）が生テキストにちょうど 1 回ある。
//! (3) (2) の検証スクリプトをテスト側の定数から bash で実行して挙動を確認する。
//! (4) イシュー #3937: 既公開版の照合行（`grep -qF --`）から `fi` の次の行（継続時の `echo`）までを release.yml から
//! 抜き出して bash で実行し、sparse index のフィクスチャ本文に対する停止・継続を確認する
//! （実ネットワークには出ない）。`-F` を外す変異は、拒否理由（誤停止したケース名）まで照合する。
//!
//! **リストは意図的に完全一致**であり、release.yml の該当行（コメント含む）を変えたら
//! 本ファイルを更新する。publish ジョブは `RELEASE_VERSION` を持たない（イシュー #3939。
//! 使うステップが無く、公開トークンを扱うジョブへ不要な入力を渡さない）。ジョブ env・ステップ env への
//! 再追加や `run` での参照は、`EXPECTED_INPUTS_LINES` / `EXPECTED_RELEASE_VERSION_LINES` の
//! 更新を伴わない限り拒否される（検証ステップの追加もここで見直す）。
//! 検知の対象外: 検証より前の既存ステップへ、上の語を含まない処理（`env` の一括出力等）を足す変更。
//! ジョブ env の生の `RELEASE_VERSION` が検証前のステップから見える従来の挙動は、レビューで見る
//! 制約として受け入れている（前段のステップは全文照合しない）。
//! 外部 YAML パーサは使わない（xtask 外部依存ゼロ）。bash を起動できなければ
//! スキップせず失敗とする（`workflow_release_expected_sha_contract.rs` の先例どおり）。

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

/// `inputs`（大文字小文字不問）を含む行の期待リスト（trim 済み、ファイル順）。
const EXPECTED_INPUTS_LINES: [&str; 15] = [
    r###"inputs:"###,
    r###"group: release-${{ inputs.crate }}"###,
    r###"name: "verify: guards + cargo publish --dry-run (${{ inputs.crate }})""###,
    r###"RELEASE_CRATE: ${{ inputs.crate }}"###,
    r###"RELEASE_VERSION: ${{ inputs.version }}"###,
    r###"RELEASE_MODE: ${{ inputs.mode }}"###,
    r###"RELEASE_MODE: ${{ inputs.mode }}"###,
    r###"RELEASE_EXPECTED_SHA: ${{ inputs.expected_sha }}"###,
    r###"# 'release-${{ inputs.crate }}' でクレート単位のみ直列化するため、"###,
    r###"name: "publish: cargo publish (${{ inputs.crate }})（要 環境承認）""###,
    r###"if: ${{ inputs.mode == 'publish' }}"###,
    r###"RELEASE_CRATE: ${{ inputs.crate }}"###,
    r###"RELEASE_MODE: ${{ inputs.mode }}"###,
    r###"RELEASE_MODE: ${{ inputs.mode }}"###,
    r###"RELEASE_EXPECTED_SHA: ${{ inputs.expected_sha }}"###,
];

/// 全文から空白・改行を除いて小文字化した文字列に含まれてはならない語（式を複数行に分けても
/// 検出する）。前 3 件は `inputs` を使わない入力の参照経路、残りは検証の失敗後に後続のステップ・
/// ジョブを動かす書き方（既定の `success()` を覆す状態関数と `continue-on-error`）。
const FORBIDDEN_TERMS: [&str; 8] = [
    "github.event",
    "github[",
    "tojson(",
    "always(",
    "failure(",
    "cancelled(",
    "success(",
    "continue-on-error",
];

/// `RELEASE_VERSION` を含む行の期待リスト。verify ジョブの env 定義・検証・検証後の使用・コメントを含む。
/// publish ジョブは `RELEASE_VERSION` を持たない（使うステップが無く、公開トークンを扱うジョブへ
/// 不要な入力を渡さないため。イシュー #3939）ので、このリストに publish 側の行は無い。
/// 順序により、検証ステップより前でこの名前を含む行が増えた場合も拒否される。
const EXPECTED_RELEASE_VERSION_LINES: [&str; 11] = [
    r###"RELEASE_VERSION: ${{ inputs.version }}"###,
    r###"if [[ ! "${RELEASE_VERSION}" =~ ${semver_re} ]]; then"###,
    r###"# RELEASE_VERSION は直前の形式検証を通過した単一行の semver のため、"###,
    r###"if [ "${CARGO_VERSION}" != "${RELEASE_VERSION}" ]; then"###,
    r###"echo "::error::version mismatch: Cargo.toml has '${CARGO_VERSION}' but input version is '${RELEASE_VERSION}'. Update Cargo.toml's version or correct the workflow input.""###,
    r###"# 以降の RELEASE_VERSION は形式検証済みの単一行 semver（イシュー #3926）。"###,
    r###"if grep -qF -- "\"vers\":\"${RELEASE_VERSION}\"" "${INDEX_BODY_FILE}"; then"###,
    r###"echo "::error::version already published: ${RELEASE_CRATE} ${RELEASE_VERSION} already exists on crates.io.""###,
    r###"echo "crate '${RELEASE_CRATE}' has published versions, but '${RELEASE_VERSION}' is not among them; continuing.""###,
    r###"# RELEASE_VERSION は形式検証済みの単一行 semver（イシュー #3926）。"###,
    r###"echo "## cargo package --list: ${RELEASE_CRATE} ${RELEASE_VERSION}""###,
];

/// 検証ステップの先頭部（`- name:` から `run: |` まで。コメント込み）。
const GUARD_HEAD: &str = r##"      - name: "guard: 入力バージョン形式の検証"
        # `X.Y.Z` に任意の `-`・`+` 部を付けた単一行の形式（厳密な SemVer ではなく
        # `01.2.3` 等も通る緩い形式）以外の入力は後続ステップへ渡さず即座に停止する。
        # 判定は bash の全体一致
        # （行単位の grep は複数行の値を通すため使わない）。エラーは固定文で、
        # 入力値を ::error:: 行へ展開しない。契約テスト:
        # workflow_release_version_single_line_contract.rs（イシュー #3926）。
        shell: bash
        run: |
"##;

/// 検証スクリプト本文（検証ステップの `run:` の中身）。ステップ全文はこの定数から組み立てる。
const GUARD_SCRIPT: &str = r##"set -euo pipefail
export LC_ALL=C
semver_re='^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?(\+[0-9A-Za-z.-]+)?$'
if [[ ! "${RELEASE_VERSION}" =~ ${semver_re} ]]; then
  echo "::error::invalid version format (expected X.Y.Z with optional -pre and +build parts on a single line, e.g. 0.1.1)."
  exit 1
fi"##;

/// 検証ステップの直後に続く行（次のステップの先頭）。`run:` の後ろへ `if`・
/// `continue-on-error` 等のキーを足した変更を検知するため、ステップの終端まで含めて照合する。
const GUARD_TAIL: &str = r##"
      - name: "guard: Cargo.toml バージョン一致の検証"
"##;

/// 検証ステップ全文と次のステップの先頭（生テキストと比較する。スクリプトは字下げ 10 で並べる）。
fn expected_guard_step() -> String {
    let body: String = GUARD_SCRIPT
        .lines()
        .map(|l| format!("          {l}\n"))
        .collect();
    format!("{GUARD_HEAD}{body}{GUARD_TAIL}")
}

fn read_release_workflow() -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("crates/xtask/ から 2 段上でワークスペースルートに到達する")
        .to_path_buf();
    std::fs::read_to_string(root.join(".github/workflows/release.yml"))
        .expect(".github/workflows/release.yml の読み込みに失敗した")
}

/// `pred` に合う行を trim して順に集める（コメント行も含む）。
fn lines_where(src: &str, pred: impl Fn(&str) -> bool) -> Vec<String> {
    src.lines()
        .filter(|l| pred(l))
        .map(|l| l.trim().to_string())
        .collect()
}

fn check_list(label: &str, actual: Vec<String>, expected: &[&str]) -> Result<(), String> {
    if actual
        .iter()
        .map(String::as_str)
        .ne(expected.iter().copied())
    {
        return Err(format!(
            "{label} の行が期待リストと一致しない:\n{actual:#?}"
        ));
    }
    Ok(())
}

/// 閉世界の照合（リスト 3 件 + 禁止語なし + 検証ステップ全文がちょうど 1 回）。
fn check_contract(src: &str) -> Result<(), String> {
    let lower = |l: &str| l.to_lowercase();
    check_list(
        "inputs",
        lines_where(src, |l| lower(l).contains("inputs")),
        &EXPECTED_INPUTS_LINES,
    )?;
    check_list(
        "RELEASE_VERSION",
        lines_where(src, |l| l.contains("RELEASE_VERSION")),
        &EXPECTED_RELEASE_VERSION_LINES,
    )?;
    check_list(
        "needs",
        lines_where(src, |l| lower(l).contains("needs")),
        &["needs: verify"],
    )?;
    let compact: String = lower(src).split_whitespace().collect();
    if let Some(t) = FORBIDDEN_TERMS.iter().find(|t| compact.contains(**t)) {
        return Err(format!("禁止語 `{t}` が release.yml にある"));
    }
    let n = src.matches(&expected_guard_step()).count();
    if n != 1 {
        return Err(format!(
            "検証ステップ全文の一致がちょうど 1 回ではない（{n} 回）"
        ));
    }
    Ok(())
}

/// 検証スクリプトを bash で実行し、(終了コード, stdout + stderr) を返す。
/// 環境は `PATH` と `RELEASE_VERSION` のみ。
fn run_script(script: &str, version: &str) -> Result<(i32, String), String> {
    let out = Command::new("bash")
        .arg("-c")
        .arg(script)
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("RELEASE_VERSION", version)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("bash を起動できない（スキップせず失敗とする）: {e}"))?;
    let code = out.status.code().ok_or("bash がシグナルで終了した")?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    Ok((code, text))
}

/// 挙動検査: 正規の値は通り、改行・CR 等は固定のエラー 1 行だけで拒否される。
fn check_behavior(script: &str) -> Result<(), String> {
    // `01.2.3`・`1.2.3-rc..1` は従来どおり通す緩い形式（形式は変えない）。
    for ok in [
        "0.1.1",
        "1.2.3-rc.1",
        "1.2.3+build.5",
        "01.2.3",
        "1.2.3-rc..1",
    ] {
        let (code, out) = run_script(script, ok)?;
        if code != 0 {
            return Err(format!("正常値 {ok:?} が拒否された: {out}"));
        }
    }
    let rejected = [
        "0.1.0\n::notice::x",
        "0.1.0\n::add-mask::0.1.0",
        "x\n0.1.0",
        "0.1.0\n",
        "0.1.0\r",
        "0.1.0\r\n",
        "",
        "0.1",
        "v0.1.0",
        " 0.1.0",
        "0.1.0 ",
        "$(id)",
        "0.1.0-\u{e9}",
    ];
    for bad in rejected {
        let (code, out) = run_script(script, bad)?;
        if code == 0 {
            return Err(format!("異常値 {bad:?} が通った"));
        }
        if out != format!("{FIXED_ERROR}\n") {
            return Err(format!(
                "異常値 {bad:?} の出力が固定のエラー 1 行ではない: {out:?}"
            ));
        }
    }
    Ok(())
}

const FIXED_ERROR: &str = "::error::invalid version format (expected X.Y.Z with optional -pre and +build parts on a single line, e.g. 0.1.1).";

#[test]
fn release_workflow_satisfies_version_contract() {
    let src = read_release_workflow();
    // 完全一致の確認後にだけ、テスト側の定数のスクリプトを実行する。
    check_contract(&src).unwrap_or_else(|e| panic!("release.yml が契約と一致しない: {e}"));
    check_behavior(GUARD_SCRIPT).unwrap_or_else(|e| panic!("{e}"));
}

/// `from` を `to` へ 1 回置換した release.yml が契約違反になること。
fn assert_rejected(from: &str, to: &str) {
    let src = read_release_workflow();
    assert!(src.contains(from), "変異対象が見つからない: {from}");
    assert!(
        check_contract(&src.replacen(from, to, 1)).is_err(),
        "{from:?} -> {to:?}"
    );
}

#[test]
fn mutation_old_line_based_grep_is_rejected() {
    // 旧 grep 判定へ戻すと、全文一致で落ち、かつ挙動検査でも複数行が通る。
    let from = r#"if [[ ! "${RELEASE_VERSION}" =~ ${semver_re} ]]; then"#;
    let to = r#"if ! echo "${RELEASE_VERSION}" | grep -Eq "${semver_re}"; then"#;
    assert_rejected(from, to);
    let err = check_behavior(&GUARD_SCRIPT.replace(from, to)).expect_err("旧 grep は挙動で落ちる");
    assert!(err.contains("が通った"), "{err}");
}

#[test]
fn mutation_error_message_expanding_input_is_rejected() {
    assert_rejected("e.g. 0.1.1).\"", "e.g. 0.1.1): ${RELEASE_VERSION}\"");
}

#[test]
fn mutation_inputs_version_in_run_body_comment_is_rejected() {
    // run 本文の `#` 行（コメント扱いで見逃されやすい）にも式を置けない。
    assert_rejected(
        "          export LC_ALL=C\n",
        "          export LC_ALL=C\n          # ${{ inputs.version }}\n",
    );
}

#[test]
fn mutation_expression_split_across_lines_is_rejected() {
    assert_rejected("${{ inputs.version }}", "${{ inputs\n        .version }}");
}

#[test]
fn mutation_other_context_routes_are_rejected() {
    assert_rejected(
        "${{ inputs.crate }}",
        "${{ fromJSON('{\"v\":1}').v }} ${{ INPUTS.version }}",
    );
}

#[test]
fn mutation_each_forbidden_term_is_rejected_by_that_term() {
    // 期待リストと検証ステップの対象外（末尾）へ足し、その語を理由に拒否されることまで見る。
    // `FORBIDDEN_TERMS` から語が消えた場合も検知するため、対応はここへ直書きする。
    let src = read_release_workflow();
    let cases = [
        ("github.event", "${{ github\n  .event.x }}"),
        ("github[", "${{ github ['event'].x }}"),
        ("tojson(", "${{ toJSON (github) }}"),
        ("always(", "${{ always() }}"),
        ("failure(", "${{ failure() }}"),
        ("cancelled(", "${{ !cancelled() }}"),
        ("success(", "${{ !success() }}"),
        ("continue-on-error", "continue-on-error : true"),
    ];
    for (term, text) in cases {
        assert_eq!(
            check_contract(&format!("{src}\n{text}\n")),
            Err(format!("禁止語 `{term}` が release.yml にある"))
        );
    }
}

/// `from` を `to` へ 1 回置換した release.yml の拒否理由（`check_contract` の Err 文言）を返す。
/// 拒否されなければ panic する。変異が別の照合で先に落ちて意味を失わないよう、理由を呼び出し側で照合する。
fn rejection_reason(from: &str, to: &str) -> String {
    let src = read_release_workflow();
    assert_eq!(src.matches(from).count(), 1, "変異対象が一意でない: {from}");
    check_contract(&src.replacen(from, to, 1))
        .expect_err(&format!("拒否されなかった: {from:?} -> {to:?}"))
}

/// `RELEASE_VERSION` 行の期待リストだけを単独で照合した結果（`check_contract` の先頭の `inputs` 照合に
/// 隠れず、このリストが独立して拒否することを確認するため）。
fn release_version_list_check(src: &str) -> Result<(), String> {
    check_list(
        "RELEASE_VERSION",
        lines_where(src, |l| l.contains("RELEASE_VERSION")),
        &EXPECTED_RELEASE_VERSION_LINES,
    )
}

#[test]
fn mutation_removing_verify_env_definition_is_rejected() {
    // verify ジョブの env 定義は 1 件だけある（publish 側は #3939 で削除済み）。
    // `replacen(.., 1)` が先頭（= verify）だけを見ていることを、件数 1 の断定で明示する。
    let line = "      RELEASE_VERSION: ${{ inputs.version }}\n";
    let src = read_release_workflow();
    assert_eq!(src.matches(line).count(), 1);
    let at = src.find(line).expect("verify の env 定義がある");
    assert!(
        at < src.find("\n  publish:\n").expect("publish ジョブがある"),
        "残っている定義は verify ジョブ内にある"
    );
    let removed = src.replacen(line, "", 1);
    let err = check_contract(&removed).expect_err("verify の env 定義の削除は拒否される");
    assert!(
        err.starts_with("inputs の行が期待リストと一致しない"),
        "{err}"
    );
    assert!(release_version_list_check(&removed).is_err());
}

#[test]
fn mutation_restoring_release_version_to_publish_job_env_is_rejected() {
    // publish ジョブの env へ `RELEASE_VERSION` を戻す変異。`inputs` 経由・非経由の両方で、
    // 拒否理由（どの照合で落ちたか）まで確認する。
    let head = "    environment: crates-io-release\n    env:\n";
    let src = read_release_workflow();
    assert_eq!(src.matches(head).count(), 1);
    let publish_at = src.find("\n  publish:\n").expect("publish ジョブがある");
    assert!(
        src.find(head).unwrap() > publish_at,
        "変異点は publish ジョブ内"
    );

    let via_inputs = format!("{head}      RELEASE_VERSION: ${{{{ inputs.version }}}}\n");
    let err = rejection_reason(head, &via_inputs);
    assert!(
        err.starts_with("inputs の行が期待リストと一致しない"),
        "{err}"
    );
    let mutated = src.replacen(head, &via_inputs, 1);
    let err =
        release_version_list_check(&mutated).expect_err("RELEASE_VERSION リストも独立に拒否する");
    assert!(
        err.starts_with("RELEASE_VERSION の行が期待リストと一致しない"),
        "{err}"
    );

    // `inputs` を含まない値は `inputs` リストを通り抜けるため、`RELEASE_VERSION` リストが理由になる。
    let literal = format!("{head}      RELEASE_VERSION: \"0.0.0\"\n");
    let err = rejection_reason(head, &literal);
    assert!(
        err.starts_with("RELEASE_VERSION の行が期待リストと一致しない"),
        "{err}"
    );
}

#[test]
fn mutation_restoring_release_version_to_publish_step_env_is_rejected() {
    // 公開ステップ（`publish: cargo publish`）の env へ戻す変異。
    let head = "        env:\n          CARGO_REGISTRY_TOKEN: ${{ secrets.CARGO_REGISTRY_TOKEN }}\n          # イシュー #1192: 共有";
    let src = read_release_workflow();
    assert_eq!(src.matches(head).count(), 1);
    let step_at = src
        .find("- name: \"publish: cargo publish\"")
        .expect("公開ステップがある");
    assert!(src.find(head).unwrap() > step_at, "変異点は公開ステップ内");

    let via_inputs = head.replacen(
        "          # イシュー",
        "          RELEASE_VERSION: ${{ inputs.version }}\n          # イシュー",
        1,
    );
    let err = rejection_reason(head, &via_inputs);
    assert!(
        err.starts_with("inputs の行が期待リストと一致しない"),
        "{err}"
    );
    let literal = head.replacen(
        "          # イシュー",
        "          RELEASE_VERSION: \"0.0.0\"\n          # イシュー",
        1,
    );
    let err = rejection_reason(head, &literal);
    assert!(
        err.starts_with("RELEASE_VERSION の行が期待リストと一致しない"),
        "{err}"
    );
}

#[test]
fn mutation_using_version_in_publish_requires_list_update() {
    // 公開ステップの `run` で `RELEASE_VERSION` を参照する変異（env に無くても行の存在で拒否される）。
    let from = "          cargo publish -p \"${RELEASE_CRATE}\" --locked";
    let err = rejection_reason(
        from,
        &format!("          echo \"${{RELEASE_VERSION}}\"\n{from}"),
    );
    assert!(
        err.starts_with("RELEASE_VERSION の行が期待リストと一致しない"),
        "{err}"
    );
}

#[test]
fn mutation_removing_publish_needs_is_rejected() {
    assert_rejected("    needs: verify\n", "");
}

#[test]
fn mutation_running_later_steps_after_failure_is_rejected() {
    let next = "      - name: \"guard: Cargo.toml バージョン一致の検証\"\n";
    for key in [
        "        if: ${{ always() }}\n",
        "        if: ${{ !cancelled() }}\n",
        "        if: failure ()\n",
        "        if: >-\n          always\n          ()\n",
        "        if: ${{ !success() }}\n",
    ] {
        assert_rejected(next, &format!("{next}{key}"));
    }
}

#[test]
fn mutation_guard_step_deviations_are_rejected() {
    // 空白付き YAML キー・余分な行・ステップ重複・欠落は全文一致で落ちる。
    let src = read_release_workflow();
    let guard = expected_guard_step();
    let anchor = "        shell: bash\n        run: |\n";
    for extra in [
        "        if : false\n",
        "        env :\n",
        "        continue-on-error : true\n",
    ] {
        assert!(check_contract(&src.replacen(anchor, &format!("{extra}{anchor}"), 1)).is_err());
    }
    // `run:` の後ろ（ステップの末尾）へキーを足した場合も落ちる。
    for extra in ["        if: false\n", "        continue-on-error: true\n"] {
        let with_tail_key = guard.replace(GUARD_TAIL, &format!("{extra}{GUARD_TAIL}"));
        assert_ne!(with_tail_key, guard);
        assert!(check_contract(&src.replacen(&guard, &with_tail_key, 1)).is_err());
    }
    assert!(check_contract(&src.replacen(&guard, "", 1)).is_err());
    assert!(check_contract(&src.replacen(&guard, &format!("{guard}{guard}"), 1)).is_err());
}

// ---------------------------------------------------------------------------
// イシュー #3937: 既公開版の照合（固定文字列）の挙動検査
// ---------------------------------------------------------------------------

/// release.yml の既公開版チェック（`if grep ...` 行から、対応する `fi` の次の行
/// = 継続時のメッセージ `echo` まで）を抜き出す。
/// 照合行が 0 件または複数件、あるいは `fi` と続く行が無い場合は Err。
fn extract_published_check(src: &str) -> Result<String, String> {
    let lines: Vec<&str> = src.lines().collect();
    let starts: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.trim_start().starts_with("if grep "))
        .map(|(i, _)| i)
        .collect();
    if starts.len() != 1 {
        return Err(format!(
            "既公開版の照合行（`if grep `）がちょうど 1 件ではない（{} 件）",
            starts.len()
        ));
    }
    let start = starts[0];
    let end = lines[start..]
        .iter()
        .position(|l| l.trim() == "fi")
        .ok_or("照合行の後ろに `fi` が無い")?;
    // `fi` の次の行（継続時の `echo`）まで含める。
    let last = start + end + 1;
    if last >= lines.len() {
        return Err("`fi` の後ろに継続時の行が無い".to_string());
    }
    Ok(lines[start..=last].join("\n"))
}

/// sparse index のフィクスチャ本文（1 行 1 JSON、`"vers":"X"` の形）。
fn index_body(published: &[&str]) -> String {
    published
        .iter()
        .map(|v| {
            format!(
                "{{\"name\":\"demo-crate\",\"vers\":\"{v}\",\"deps\":[{{\"name\":\"dep\",\"req\":\"^1.0.0\"}}],\"cksum\":\"00\",\"features\":{{}},\"yanked\":false}}\n"
            )
        })
        .collect()
}

/// 自分で作成したフィクスチャを、書込失敗や panic の場合も含めて drop 時に削除するガード。
struct IndexFixture(PathBuf);

impl Drop for IndexFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// 抜き出した照合ブロックを、フィクスチャの index 本文と入力版で bash 実行する。
/// 本物のステップと同じく `set -euo pipefail` 下で動かし、`fi` の後ろに到達した印として
/// `CONTINUED` を出す。環境は `PATH`・`RELEASE_CRATE`・`RELEASE_VERSION`・`INDEX_BODY_FILE` のみ。
fn run_published_check(
    block: &str,
    published: &[&str],
    version: &str,
) -> Result<(i32, String), String> {
    static SEQ: AtomicUsize = AtomicUsize::new(0);
    // 配置は Cargo の一時領域に固定する（`.claude/rules/ci.md`、#637）。
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    std::fs::create_dir_all(dir).map_err(|e| format!("一時領域の作成失敗: {e}"))?;
    let path = dir.join(format!(
        "release-index-{}-{}.json",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    // 同名の既存ファイルやリンクがあれば、上書きせず失敗する。
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| format!("フィクスチャ作成失敗: {e}"))?;
    let fixture = IndexFixture(path);
    file.write_all(index_body(published).as_bytes())
        .map_err(|e| format!("フィクスチャ書込失敗: {e}"))?;
    drop(file);
    let script = format!("set -euo pipefail\n{block}\necho CONTINUED\n");
    let out = Command::new("bash")
        .arg("-c")
        .arg(&script)
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("RELEASE_CRATE", "demo-crate")
        .env("RELEASE_VERSION", version)
        .env("INDEX_BODY_FILE", &fixture.0)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("bash を起動できない（スキップせず失敗とする）: {e}"))?;
    let code = out.status.code().ok_or("bash がシグナルで終了した")?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    Ok((code, text))
}

/// (ケース名, index に公開済みの版, 入力版, 停止するべきか)。
/// 変異テストは「最初に外れたケース名」を照合するため、並び順に意味がある（先頭側のケースを動かさない）。
/// ケース名は失敗の拒否理由として表示し、変異テストが「どの照合で落ちたか」を特定する。
const PUBLISHED_CHECK_CASES: [(&str, &[&str], &str, bool); 14] = [
    ("exact-prerelease", &["1.0.0-rc.1"], "1.0.0-rc.1", true),
    ("dot-is-not-wildcard", &["1.0.0-rc-1"], "1.0.0-rc.1", false),
    ("dot-is-not-wildcard-core", &["1a0b0"], "1.0.0", false),
    (
        "release-input-prerelease-published",
        &["1.0.0-rc.1"],
        "1.0.0",
        false,
    ),
    (
        "prerelease-input-release-published",
        &["1.0.0"],
        "1.0.0-rc.1",
        false,
    ),
    (
        "exact-build-metadata",
        &["1.0.0+build.5"],
        "1.0.0+build.5",
        true,
    ),
    (
        "release-input-build-published",
        &["1.0.0+build.5"],
        "1.0.0",
        false,
    ),
    (
        "build-input-release-published",
        &["1.0.0"],
        "1.0.0+build.5",
        false,
    ),
    ("no-substring-prefix-digit", &["11.0.0"], "1.0.0", false),
    ("no-substring-suffix-digit", &["0.1.10"], "0.1.1", false),
    ("exact-release", &["1.0.0"], "1.0.0", true),
    (
        "exact-among-many-lines",
        &["1.0.1", "1.0.0", "1.0.2"],
        "1.0.0",
        true,
    ),
    (
        "absent-among-many-lines",
        &["1.0.1", "1.0.2", "0.9.0"],
        "1.0.0",
        false,
    ),
    ("empty-index-body", &[], "1.0.0", false),
];

/// 全ケースを実行し、最初に外れたケースの名前入りの Err を返す。
fn check_published_behavior(block: &str) -> Result<(), String> {
    for (name, published, version, stops) in PUBLISHED_CHECK_CASES {
        let (code, out) = run_published_check(block, published, version)?;
        let stop_msg = format!(
            "::error::version already published: demo-crate {version} already exists on crates.io.\n"
        );
        let go_msg = format!(
            "crate 'demo-crate' has published versions, but '{version}' is not among them; continuing.\n"
        );
        if stops {
            if code != 1 || out != stop_msg {
                return Err(format!(
                    "[{name}] 公開済みの版なのに停止しない（誤継続）: code={code} out={out:?}"
                ));
            }
        } else if code != 0 || out != format!("{go_msg}CONTINUED\n") {
            return Err(format!(
                "[{name}] 公開済みでない版を誤って停止した（誤停止）: code={code} out={out:?}"
            ));
        }
    }
    Ok(())
}

#[test]
fn published_check_stops_only_on_exact_version() {
    let block = extract_published_check(&read_release_workflow()).unwrap_or_else(|e| panic!("{e}"));
    check_published_behavior(&block).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn published_check_extraction_fails_on_missing_or_duplicated_line() {
    let src = read_release_workflow();
    let line = src
        .lines()
        .find(|l| l.trim_start().starts_with("if grep "))
        .expect("照合行がある");
    let removed = src.replacen(line, "            if false; then", 1);
    assert!(extract_published_check(&removed)
        .unwrap_err()
        .contains("0 件"));
    let doubled = src.replacen(line, &format!("{line}\n{line}"), 1);
    assert!(extract_published_check(&doubled)
        .unwrap_err()
        .contains("2 件"));
}

#[test]
fn mutation_removing_fixed_string_flag_is_rejected_by_dot_case() {
    // `-F` を外す（基本正規表現へ戻す）と、`.` が任意の 1 文字に一致して誤停止する。
    // 契約リストでも落ちるが、ここでは挙動検査が当該ケースで落ちることまで照合する。
    let src = read_release_workflow();
    let block = extract_published_check(&src).unwrap_or_else(|e| panic!("{e}"));
    for (from, to) in [
        ("grep -qF -- ", "grep -q -- "),
        ("grep -qF -- ", "grep -q "),
        ("grep -qF -- ", "grep -qE -- "),
    ] {
        assert!(block.contains(from), "変異対象が見つからない: {from}");
        let err = check_published_behavior(&block.replacen(from, to, 1))
            .expect_err("-F を外した照合は誤停止で落ちる");
        assert!(
            err.starts_with("[dot-is-not-wildcard]") && err.contains("誤停止"),
            "{from:?} -> {to:?}: {err}"
        );
    }
    // 契約リスト側の拒否理由は RELEASE_VERSION 行の不一致であること。
    let err = check_contract(&src.replacen("grep -qF -- ", "grep -q -- ", 1))
        .expect_err("契約リストが -F の欠落を拒否する");
    assert!(
        err.starts_with("RELEASE_VERSION の行が期待リストと一致しない"),
        "{err}"
    );
}

#[test]
fn mutation_dropping_closing_quote_is_rejected_by_substring_case() {
    // 末尾の引用符を落とすと前方一致になり、`1.0.0` 入力が `1.0.0-rc.1` 公開済みで誤停止する。
    let block = extract_published_check(&read_release_workflow()).unwrap_or_else(|e| panic!("{e}"));
    let from = r#"${RELEASE_VERSION}\""#;
    assert!(block.contains(from), "変異対象が見つからない");
    let err = check_published_behavior(&block.replacen(from, "${RELEASE_VERSION}", 1))
        .expect_err("閉じ引用符を落とした照合は誤停止で落ちる");
    assert!(
        err.starts_with("[release-input-prerelease-published]") && err.contains("誤停止"),
        "{err}"
    );
}

#[test]
fn mutation_non_stopping_published_check_is_rejected_as_false_continue() {
    // 停止しない（exit 1 を落とす）変異は、公開済みケースで誤継続として落ちる。
    let block = extract_published_check(&read_release_workflow()).unwrap_or_else(|e| panic!("{e}"));
    let from = "exit 1";
    assert!(block.contains(from), "変異対象が見つからない");
    let err = check_published_behavior(&block.replacen(from, "true", 1))
        .expect_err("停止しない照合は誤継続で落ちる");
    assert!(
        err.starts_with("[exact-prerelease]") && err.contains("誤継続"),
        "{err}"
    );
}
