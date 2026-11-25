//! イシュー #3926「`release.yml` の `version` 入力で複数行を拒否する」の契約テスト。
//!
//! 旧検証は `echo | grep -Eq` の行単位判定で、semver の行を含む複数行の値
//! （例: `0.1.0\n::notice::x`）を通し、失敗時は生の入力を `::error::` 行へ展開した。
//! 「悪い書き方を探す」走査は迂回が尽きないため、閉世界の照合に固定する。
//! (1) release.yml の生テキスト（コメントも剥がさない）で `inputs`・`needs`・
//! `RELEASE_VERSION`・`RELEASE_MODE` を含む行の全件を、下の期待リストと順序・個数とも完全一致で照合する。
//! あわせて、空白を除いた全文に `FORBIDDEN_TERMS` が 1 件も無いことを確認する。
//! (2) 検証ステップ全文（コメント込み。ステップ env の `RELEASE_VERSION` 定義を含む）が生テキストに
//! ちょうど 1 回ある。
//! (2b) イシュー #3940: `RELEASE_VERSION` の定義行（`env` の `RELEASE_VERSION: ...`）が、使う 4 ステップ
//! （形式検証・Cargo.toml 一致・既公開検証・`cargo package --list`）の `env:` 直下にだけ、この順で 1 件ずつ
//! あること。行リストの照合は「定義を隣接ステップ間で移しても行の並びが変わらない」変異（形式検証の定義を
//! 先頭の承認 SHA 検証ステップへ移す、`env` から同じステップの `run` 本文の先頭へ移す等）を見逃すため、
//! 定義行ごとに帰属ステップ名・直前のインデント 8 のキーが `env:` であること・生の行が字下げ 10 であることを
//! 照合する。ジョブ env・ワークフロー直下 env の定義は字下げが合わず fail-closed で拒否される。
//! (3) (2) の検証スクリプトをテスト側の定数から bash で実行して挙動を確認する。
//! (4) イシュー #3959: 既公開版の照合ステップ（bash + curl + `grep -qF` による断片一致の実装は廃止し、xtask の
//! `check-release-index` へ一本化した）。判定そのもの（HTTP status・全行の JSON 検証・`name`/`vers` の検証・
//! build metadata を除く照合）は `crates/xtask/src/check_release_index.rs` の単体テストと
//! `crates/xtask/tests/cli_check_release_index.rs`（擬似サーバー経由の CLI 契約）が固定し、旧 bash 実装の
//! ケース（#3937・#3955・#3959）は単体テストへ旧ケース名のまま移した。ここでは、照合ステップについて
//! (a) 全文（コメント込み。次のステップの名前行まで）が生テキストにちょうど 1 回あること、
//! (b) `check-release-index` を含む非コメント行が `cargo run --quiet --locked -p xtask -- ...` の 1 行だけで、
//! `--index-base-url`（テスト専用の差し替え口）がコメントを含めてワークフローのどこにも無く、旧 bash 実装の部品
//! （jq・curl・grep・index の URL・本文ファイル・HTTP status 変数）が非コメント行に無く、ステップが verify ジョブの
//! Cargo.toml 一致の検証と `cargo package --list` の間にあること、(c) ステップのスクリプトを bash で実行し、
//! 偽の `cargo`（PATH 上のシェルスクリプト）の終了コード 0 だけで継続し、1・2・5・101・127・137・255 と cargo が
//! PATH に無い場合は終了コード 1 と固定の `::error::` 行（標準出力の完全一致・stderr 空）で停止すること、
//! cargo へ渡る引数が期待どおり 1 要素ずつ（空白・glob・`$(...)` を含む入力値も分割・展開されずに）届くことを確認する。
//! `if !` を外す・`|| true`・`exit 0`・`--version` や `--crate` の固定化・クォート外し・`--index-base-url` の追加・
//! cargo 行の削除・エラー文への値の展開などの変異は、挙動検査と全文一致の両方が拒否する（挙動が変わらない
//! `set -euo pipefail` の変更等は全文一致だけが拒否する）。`if:`・`continue-on-error` 等のキーの追加は
//! 全文一致（と `FORBIDDEN_TERMS`）が拒否する。`xtask` のビルド先は packaged ビルドの `CARGO_TARGET_DIR` とは
//! 別の `fandhe-frontend-release-xtask-target` にする（#1192）。bash を起動できなければスキップせず失敗とする。
//!
//! **リストは意図的に完全一致**であり、release.yml の該当行（コメント含む）を変えたら
//! 本ファイルを更新する。`RELEASE_MODE` は両ジョブとも承認 SHA 検証ステップの env にだけ定義し、
//! ジョブ env には置かない（イシュー #3956。使うステップが無い）。
//! publish ジョブは `RELEASE_VERSION` を持たない（イシュー #3939。
//! 使うステップが無く、公開トークンを扱うジョブへ不要な入力を渡さない）。ジョブ env・ステップ env への
//! 再追加や `run` での参照は、`EXPECTED_INPUTS_LINES` / `EXPECTED_RELEASE_VERSION_LINES` /
//! `EXPECTED_RELEASE_MODE_LINES` の更新を伴わない限り拒否される（検証ステップの追加もここで見直す）。
//! verify ジョブでは `RELEASE_VERSION` をジョブ env に置かず、使う 4 ステップのステップ env にだけ定義する
//! （イシュー #3940）。形式検証より前の 3 ステップ（承認 SHA 検証・Checkout・Setup Rust toolchain）へは
//! 未検証の値が渡らず、その 3 ステップの env へ定義を足す変更は (1)(2b) で拒否される。
//! 検知の対象外: 検証より前の既存ステップへ、上の語を含まない処理（`env` の一括出力等）を足す変更。
//! （前段のステップは全文照合しない。`RELEASE_VERSION` の名前を使わない経路は閉世界の行照合の範囲外。）
//! 検知の対象外（行ベースの限界）: YAML として無効な形（例: `run: |` の直後へ字下げ 8 の `env:` と定義を
//! 挿入した形）や、仕様に反する字下げの複数行引用符。外部 YAML パーサは使わないため、有効な YAML の範囲の
//! 変異だけを閉世界で拒否する。
//! 外部 YAML パーサは使わない（xtask 外部依存ゼロ）。bash を起動できなければ
//! スキップせず失敗とする（`workflow_release_expected_sha_contract.rs` の先例どおり）。

#[cfg(unix)]
use std::path::Path;
use std::path::PathBuf;
use std::process::{Command, Stdio};
#[cfg(unix)]
use std::sync::atomic::{AtomicUsize, Ordering};

/// `inputs`（大文字小文字不問）を含む行の期待リスト（trim 済み、ファイル順）。
///
/// `RELEASE_MODE` の定義行は承認 SHA 検証ステップの env（verify・publish 各 1 件）にだけある。
/// ジョブ env には置かない（使うステップが無い、イシュー #3956）。
const EXPECTED_INPUTS_LINES: [&str; 15] = [
    r###"inputs:"###,
    r###"group: release-${{ inputs.crate }}"###,
    r###"name: "verify: guards + cargo publish --dry-run (${{ inputs.crate }})""###,
    r###"RELEASE_CRATE: ${{ inputs.crate }}"###,
    // verify ジョブの承認 SHA 検証ステップ env の定義（ジョブ env には無い、#3956）。
    MODE_DEFINITION_LINE,
    r###"RELEASE_EXPECTED_SHA: ${{ inputs.expected_sha }}"###,
    // 形式検証・Cargo.toml 一致・既公開検証の各ステップ env の定義（ジョブ env には無い、#3940）。
    r###"RELEASE_VERSION: ${{ inputs.version }}"###,
    r###"RELEASE_VERSION: ${{ inputs.version }}"###,
    r###"RELEASE_VERSION: ${{ inputs.version }}"###,
    // `cargo package --list` ステップ env の定義。
    r###"RELEASE_VERSION: ${{ inputs.version }}"###,
    r###"name: "publish: cargo publish (${{ inputs.crate }})（要 環境承認）""###,
    r###"if: ${{ inputs.mode == 'publish' }}"###,
    r###"RELEASE_CRATE: ${{ inputs.crate }}"###,
    // publish ジョブの承認 SHA 検証ステップ env の定義（ジョブ env には無い、#3956）。
    MODE_DEFINITION_LINE,
    r###"RELEASE_EXPECTED_SHA: ${{ inputs.expected_sha }}"###,
];

/// `RELEASE_MODE` の定義行（trim 済み）。承認 SHA 検証ステップの env にだけある（#3956）。
/// `EXPECTED_INPUTS_LINES` と `EXPECTED_RELEASE_MODE_LINES` で共有する。
const MODE_DEFINITION_LINE: &str = r###"RELEASE_MODE: ${{ inputs.mode }}"###;

/// `RELEASE_MODE` を含む行の期待リスト（trim 済み、ファイル順。コメント行も含む）。使うのは各ジョブの
/// 承認 SHA 検証ステップだけで、定義（そのステップの env）と参照（`run`）が verify・publish に 1 組ずつある。
/// `inputs` を使わない形（`RELEASE_MODE: "publish"` 等）でジョブ env へ戻す変異は `inputs` の行リストを
/// 通り抜けるため、この名前の行そのものを閉世界で照合する（イシュー #3956）。
/// ステップ env の式・字下げ・`env:` 直下であることは `workflow_release_expected_sha_contract.rs` が固定する。
const EXPECTED_RELEASE_MODE_LINES: [&str; 4] = [
    MODE_DEFINITION_LINE,
    r###"if [ "${RELEASE_MODE}" = "publish" ] && [ -z "${RELEASE_EXPECTED_SHA}" ]; then"###,
    MODE_DEFINITION_LINE,
    r###"if [ "${RELEASE_MODE}" = "publish" ] && [ -z "${RELEASE_EXPECTED_SHA}" ]; then"###,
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

/// `RELEASE_VERSION` を含む行の期待リスト。verify ジョブの 4 ステップの env 定義・検証・検証後の使用・コメントを含む。
/// publish ジョブは `RELEASE_VERSION` を持たない（使うステップが無く、公開トークンを扱うジョブへ
/// 不要な入力を渡さないため。イシュー #3939）ので、このリストに publish 側の行は無い。
/// 順序により、検証ステップより前でこの名前を含む行が増えた場合も拒否される。
const EXPECTED_RELEASE_VERSION_LINES: [&str; 11] = [
    r###"RELEASE_VERSION: ${{ inputs.version }}"###,
    r###"if [[ ! "${RELEASE_VERSION}" =~ ${semver_re} ]]; then"###,
    r###"RELEASE_VERSION: ${{ inputs.version }}"###,
    r###"# RELEASE_VERSION は直前の形式検証を通過した単一行の semver のため、"###,
    r###"if [ "${CARGO_VERSION}" != "${RELEASE_VERSION}" ]; then"###,
    r###"echo "::error::version mismatch: Cargo.toml has '${CARGO_VERSION}' but input version is '${RELEASE_VERSION}'. Update Cargo.toml's version or correct the workflow input.""###,
    // 既公開検証ステップ env の定義と、xtask の check-release-index 呼び出し（#3959）。
    r###"RELEASE_VERSION: ${{ inputs.version }}"###,
    CARGO_RUN_LINE,
    r###"RELEASE_VERSION: ${{ inputs.version }}"###,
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
        env:
          RELEASE_VERSION: ${{ inputs.version }}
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

/// `RELEASE_VERSION` の定義行（字下げ 10 = ステップ `env:` の直下。改行付き）。契約検査と変異テストで共有する。
const DEFINITION_LINE: &str = "          RELEASE_VERSION: ${{ inputs.version }}\n";

const STEP_FORMAT: &str = "      - name: \"guard: 入力バージョン形式の検証\"\n";
const STEP_CARGO: &str = "      - name: \"guard: Cargo.toml バージョン一致の検証\"\n";
const STEP_PUBLISHED: &str = "      - name: \"guard: crates.io 既公開バージョンの検証\"\n";
const STEP_PACKAGE: &str = "      - name: \"verify: cargo package --list\"\n";
/// 定義行を持つ 4 ステップの見出し行（使う順。改行付き）。契約検査と変異テストで共有する。
const DEFINING_STEPS: [&str; 4] = [STEP_FORMAT, STEP_CARGO, STEP_PUBLISHED, STEP_PACKAGE];

/// `RELEASE_VERSION` の定義行（trim 後が `RELEASE_VERSION` で始まる行）の帰属を検査する（イシュー #3940）。
/// 行リストの照合は、定義を隣接ステップ間で移す・`env` から同じステップの `run` 本文へ移す変異で
/// 行の並びが変わらず見逃すため、定義行ごとに次を求める（認識できない形はすべて Err、fail-closed）。
/// (1) 生の行が `DEFINITION_LINE`（字下げ 10・式まで完全一致）、(2) 直前の生の行が `        env:`
/// （字下げ 8・完全一致。空行・コメント・別キーを挟めない。`run: |` の本文やジョブ env・ワークフロー直下
/// env は不可で、`FOO: "a` / `b"` のような複数行の引用符スカラーで定義を包む変異も拒否する）、
/// (3) 帰属ステップが `DEFINING_STEPS` の順に 1 件ずつ。ステップは字下げ 6 の `- ` 行で
/// 切り替わり、ジョブ見出し（字下げ 2 の `key:`）・字下げ 0 の行で帰属をリセットする。
/// 行ベースの照合のため、YAML として無効な形（`run: |` の直後へ字下げ 8 の `env:` と定義を挿入した形等）や、
/// 仕様に反する字下げの複数行引用符は検知しない。
fn check_definition_owners(src: &str) -> Result<(), String> {
    const PREFIX: &str = "RELEASE_VERSION 定義の帰属が期待と一致しない";
    let mut step: Option<String> = None;
    let mut prev = "";
    let mut found: Vec<String> = Vec::new();
    for raw in src.lines() {
        let trimmed = raw.trim();
        let indent = raw.len() - raw.trim_start().len();
        let before = std::mem::replace(&mut prev, raw);
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("RELEASE_VERSION") {
            if raw != DEFINITION_LINE.trim_end_matches('\n') {
                return Err(format!("{PREFIX}: 定義行の字下げ・式が不正: {raw:?}"));
            }
            if before != "        env:" {
                return Err(format!(
                    "{PREFIX}: 定義行が `env:` の直下にない（直前の行: {before:?}）"
                ));
            }
            let Some(owner) = step.clone() else {
                return Err(format!("{PREFIX}: 定義行がステップに属さない"));
            };
            found.push(owner);
            continue;
        }
        if trimmed.starts_with('#') {
            continue;
        }
        if indent == 0 || (indent == 2 && trimmed.ends_with(':')) {
            step = None;
        } else if raw.starts_with("      - ") {
            step = Some(trimmed.to_string());
        }
    }
    if found
        .iter()
        .map(String::as_str)
        .ne(DEFINING_STEPS.map(str::trim))
    {
        return Err(format!("{PREFIX}: 帰属ステップの列が不正:\n{found:#?}"));
    }
    Ok(())
}

/// 検証ステップ全文（`env` の定義を含む）が生テキストにちょうど 1 回あること。
fn check_guard_step_once(src: &str) -> Result<(), String> {
    let n = src.matches(&expected_guard_step()).count();
    if n != 1 {
        return Err(format!(
            "検証ステップ全文の一致がちょうど 1 回ではない（{n} 回）"
        ));
    }
    Ok(())
}

/// 閉世界の照合（リスト 4 件 + 定義の帰属 + 禁止語なし + 検証ステップ全文がちょうど 1 回）。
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
        "RELEASE_MODE",
        lines_where(src, |l| l.contains("RELEASE_MODE")),
        &EXPECTED_RELEASE_MODE_LINES,
    )?;
    check_definition_owners(src)?;
    check_list(
        "needs",
        lines_where(src, |l| lower(l).contains("needs")),
        &["needs: verify"],
    )?;
    let compact: String = lower(src).split_whitespace().collect();
    if let Some(t) = FORBIDDEN_TERMS.iter().find(|t| compact.contains(**t)) {
        return Err(format!("禁止語 `{t}` が release.yml にある"));
    }
    check_guard_step_once(src)
}

/// 検証スクリプトを bash で実行し、(終了コード, stdout + stderr) を返す。
/// 環境は `PATH` と、`version` が `Some` のときの `RELEASE_VERSION` のみ。`None` は定義が欠けた状態。
fn run_script(script: &str, version: Option<&str>) -> Result<(i32, String), String> {
    let mut cmd = Command::new("bash");
    cmd.arg("-c")
        .arg(script)
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default());
    if let Some(v) = version {
        cmd.env("RELEASE_VERSION", v);
    }
    let out = cmd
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
        let (code, out) = run_script(script, Some(ok))?;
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
        let (code, out) = run_script(script, Some(bad))?;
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

#[test]
fn guard_script_fails_closed_when_release_version_is_unset() {
    // 定義が欠けた（env に `RELEASE_VERSION` が無い）場合、`set -u` で停止する。空文字も正規表現で
    // 拒否されるため、固定のエラー文ではなく `unbound variable` で落ちること（理由）まで照合する。
    let (code, out) = run_script(GUARD_SCRIPT, None).unwrap_or_else(|e| panic!("{e}"));
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("RELEASE_VERSION: unbound variable"), "{out}");
    assert_ne!(out, format!("{FIXED_ERROR}\n"));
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

// ---------------------------------------------------------------------------
// イシュー #3940: `RELEASE_VERSION` の定義を使う 4 ステップの env だけに置く
// ---------------------------------------------------------------------------

const STEP_SHA: &str = "      - name: \"guard: 承認 SHA（expected_sha）の検証\"\n";
const STEP_CHECKOUT: &str = "      - name: Checkout\n";
const STEP_SETUP: &str = "      - name: Setup Rust toolchain\n";
/// 形式検証より前で、未検証の値を見せてはならない 3 ステップ。
const EARLIER_STEPS: [&str; 3] = [STEP_SHA, STEP_CHECKOUT, STEP_SETUP];

/// verify ジョブ内（最初の `\n  publish:\n` より前）で `name_line` の見出しを持つステップの範囲
/// （見出し行の先頭から、次のステップ見出しの直前まで）。見出しが 1 件でなければ panic。
fn step_range(src: &str, name_line: &str) -> (usize, usize) {
    let publish_at = src.find("\n  publish:\n").expect("publish ジョブがある");
    let verify = &src[..publish_at];
    assert_eq!(verify.matches(name_line).count(), 1, "{name_line}");
    let start = verify.find(name_line).unwrap();
    let after = start + name_line.len();
    let end = verify[after..]
        .find("\n      - ")
        .map_or(verify.len(), |i| after + i + 1);
    (start, end)
}

/// ステップの本文へ `f` を適用した release.yml を返す。
fn mutate_step(src: &str, name_line: &str, f: impl FnOnce(&str) -> String) -> String {
    let (start, end) = step_range(src, name_line);
    let changed = f(&src[start..end]);
    assert_ne!(&src[start..end], changed, "変異が空振り: {name_line}");
    format!("{}{}{}", &src[..start], changed, &src[end..])
}

/// ステップから定義行を 1 行取り除く（`env:` は残る）。
fn remove_definition(src: &str, name_line: &str) -> String {
    mutate_step(src, name_line, |b| {
        assert_eq!(b.matches(DEFINITION_LINE).count(), 1, "{name_line}");
        b.replacen(DEFINITION_LINE, "", 1)
    })
}

/// ステップへ定義行（`value` の式）を足す。`env:` がなければ新設する。
fn add_definition(src: &str, name_line: &str, value: &str) -> String {
    let line = format!("          RELEASE_VERSION: {value}\n");
    mutate_step(src, name_line, |b| {
        assert!(!b.contains("RELEASE_VERSION"), "{name_line}");
        if b.contains("        env:\n") {
            b.replacen("        env:\n", &format!("        env:\n{line}"), 1)
        } else if b.contains("        with:\n") {
            b.replacen(
                "        with:\n",
                &format!("        env:\n{line}        with:\n"),
                1,
            )
        } else {
            format!("{}\n        env:\n{line}\n", b.trim_end_matches('\n'))
        }
    })
}

/// ステップの `env:` から定義を取り除き、同じステップの `run:` 本文の先頭へ同じ行を移す。
/// 行リストの並びが変わらない変異（式インジェクションの形）。
fn move_definition_into_run(src: &str, name_line: &str) -> String {
    mutate_step(src, name_line, |b| {
        assert_eq!(b.matches(DEFINITION_LINE).count(), 1, "{name_line}");
        let removed = b.replacen(DEFINITION_LINE, "", 1);
        assert_eq!(
            removed.matches("        run: |\n").count(),
            1,
            "{name_line}"
        );
        removed.replacen(
            "        run: |\n",
            &format!("        run: |\n{DEFINITION_LINE}"),
            1,
        )
    })
}

fn inputs_list_check(src: &str) -> Result<(), String> {
    check_list(
        "inputs",
        lines_where(src, |l| l.to_lowercase().contains("inputs")),
        &EXPECTED_INPUTS_LINES,
    )
}

/// `check_contract` の拒否理由が `prefix` で始まること。
fn assert_contract_reason(mutated: &str, prefix: &str) {
    let err = check_contract(mutated).expect_err("拒否される");
    assert!(err.starts_with(prefix), "{err}");
}

const R_INPUTS: &str = "inputs の行が期待リストと一致しない";
const R_MODE: &str = "RELEASE_MODE の行が期待リストと一致しない";
const R_VERSION: &str = "RELEASE_VERSION の行が期待リストと一致しない";
const R_OWNERS: &str = "RELEASE_VERSION 定義の帰属が期待と一致しない";
const R_GUARD: &str = "検証ステップ全文の一致がちょうど 1 回ではない";

#[test]
fn definitions_belong_to_exactly_the_four_steps_in_the_workflow() {
    // 現行 release.yml: 4 ステップの env にだけ定義があり、ジョブ env・publish には無い。
    let src = read_release_workflow();
    check_definition_owners(&src).unwrap_or_else(|e| panic!("{e}"));
    let publish_at = src.find("\n  publish:\n").expect("publish ジョブがある");
    assert!(!src[publish_at..].contains("RELEASE_VERSION"));
    for step in DEFINING_STEPS {
        let (start, end) = step_range(&src, step);
        assert_eq!(
            src[start..end].matches(DEFINITION_LINE).count(),
            1,
            "{step}"
        );
    }
    for step in EARLIER_STEPS {
        let (start, end) = step_range(&src, step);
        assert!(!src[start..end].contains("RELEASE_VERSION"), "{step}");
    }
}

#[test]
fn mutation_removing_definition_from_format_step_is_rejected() {
    // (a) 形式検証ステップの env から定義を外す（`RELEASE_VERSION` 未定義のまま検証が走る）。
    let mutated = remove_definition(&read_release_workflow(), STEP_FORMAT);
    assert_contract_reason(&mutated, R_INPUTS);
    assert!(inputs_list_check(&mutated).is_err());
    assert!(release_version_list_check(&mutated).is_err());
    assert!(check_definition_owners(&mutated).is_err());
    // 検証ステップ全文の照合も独立に拒否する（env が欠ける）。
    let err = check_guard_step_once(&mutated).unwrap_err();
    assert!(
        err.starts_with(R_GUARD) && err.contains("（0 回）"),
        "{err}"
    );
}

#[test]
fn mutation_removing_definition_from_each_other_defining_step_is_rejected() {
    // (b) 残り 3 ステップ（Cargo.toml 一致・既公開検証・package --list）のそれぞれから定義を外す。
    let src = read_release_workflow();
    for step in [STEP_CARGO, STEP_PUBLISHED, STEP_PACKAGE] {
        let mutated = remove_definition(&src, step);
        assert_contract_reason(&mutated, R_INPUTS);
        assert!(inputs_list_check(&mutated).is_err(), "{step}");
        assert!(release_version_list_check(&mutated).is_err(), "{step}");
        assert!(check_definition_owners(&mutated).is_err(), "{step}");
    }
}

#[test]
fn mutation_restoring_definition_to_verify_job_env_is_rejected() {
    // (c) verify ジョブ env へ定義を戻す。`inputs` 経由・非経由の両方で拒否理由まで照合する。
    let src = read_release_workflow();
    let head = "      RELEASE_CRATE: ${{ inputs.crate }}\n      # イシュー #1192 の";
    let publish_at = src.find("\n  publish:\n").unwrap();
    assert_eq!(src.matches(head).count(), 1);
    assert!(
        src.find(head).unwrap() < publish_at,
        "変異点は verify ジョブ内"
    );
    for (value, reason) in [
        ("${{ inputs.version }}", R_INPUTS),
        ("\"0.0.0\"", R_VERSION),
    ] {
        let line = format!("      RELEASE_VERSION: {value}\n");
        let restored = head.replacen("      # イシュー", &format!("{line}      # イシュー"), 1);
        assert_ne!(restored, head, "変異が元と異なる（空振りしない）");
        let mutated = src.replacen(head, &restored, 1);
        assert_ne!(mutated, src, "変異が元と異なる（空振りしない）");
        assert_contract_reason(&mutated, reason);
        assert!(release_version_list_check(&mutated).is_err(), "{value}");
        assert!(check_definition_owners(&mutated).is_err(), "{value}");
    }
}

#[test]
fn mutation_adding_definition_to_earlier_steps_is_rejected() {
    // (d) 形式検証より前の 3 ステップ（承認 SHA 検証・Checkout・Setup）へ定義を足す。
    let src = read_release_workflow();
    for step in EARLIER_STEPS {
        for (value, reason) in [
            ("${{ inputs.version }}", R_INPUTS),
            ("\"0.0.0\"", R_VERSION),
        ] {
            let mutated = add_definition(&src, step, value);
            assert_contract_reason(&mutated, reason);
            assert!(release_version_list_check(&mutated).is_err(), "{step}");
            assert!(check_definition_owners(&mutated).is_err(), "{step} {value}");
        }
    }
}

#[test]
fn mutation_adding_definition_to_workflow_top_level_env_is_rejected() {
    // (e) ワークフロー直下 env へ定義を足す。
    let src = read_release_workflow();
    let anchor = "\nconcurrency:\n";
    assert_eq!(src.matches(anchor).count(), 1);
    for (value, reason) in [
        ("${{ inputs.version }}", R_INPUTS),
        ("\"0.0.0\"", R_VERSION),
    ] {
        let mutated = src.replacen(
            anchor,
            &format!("\nenv:\n  RELEASE_VERSION: {value}\n{anchor}"),
            1,
        );
        assert_contract_reason(&mutated, reason);
        assert!(release_version_list_check(&mutated).is_err(), "{value}");
        assert!(check_definition_owners(&mutated).is_err(), "{value}");
    }
}

#[test]
fn mutation_moving_format_definition_to_sha_step_is_rejected_by_owners_and_full_text() {
    // (f) 形式検証ステップの定義を先頭の承認 SHA 検証ステップの env へ移す（#3926 のレビューで制約として
    // 受け入れていた変異）。移した定義は `RELEASE_VERSION` を含む次の行（形式検証の `if [[ ...`）の直前に
    // 並ぶため、2 つの行リストは元と同一で、行の照合だけでは検知できない。帰属照合と検証ステップ全文の
    // 照合が、それぞれ独立に拒否する。
    let src = read_release_workflow();
    let removed = remove_definition(&src, STEP_FORMAT);
    let anchor = "          RELEASE_RUN_SHA: ${{ github.sha }}\n";
    let (start, end) = step_range(&removed, STEP_SHA);
    assert_eq!(removed[start..end].matches(anchor).count(), 1);
    let mutated = mutate_step(&removed, STEP_SHA, |b| {
        b.replacen(anchor, &format!("{anchor}{DEFINITION_LINE}"), 1)
    });
    inputs_list_check(&mutated).expect("行リスト（inputs）は元と同一で通る");
    release_version_list_check(&mutated).expect("行リスト（RELEASE_VERSION）は元と同一で通る");
    assert_contract_reason(&mutated, R_OWNERS);
    assert!(check_definition_owners(&mutated)
        .unwrap_err()
        .contains("`env:` の直下にない"));
    // 承認 SHA ステップの env の先頭（`env:` の直下）へ置いた場合は、直前行の規則を満たすため
    // 帰属ステップの列で拒否される（行リストも、定義の位置が変わるため拒否する）。
    let at_head = mutate_step(&removed, STEP_SHA, |b| {
        b.replacen(
            "        env:\n",
            &format!("        env:\n{DEFINITION_LINE}"),
            1,
        )
    });
    assert!(inputs_list_check(&at_head).is_err());
    assert!(check_definition_owners(&at_head)
        .unwrap_err()
        .contains("帰属ステップの列が不正"));
    let err = check_guard_step_once(&mutated).unwrap_err();
    assert!(
        err.starts_with(R_GUARD) && err.contains("（0 回）"),
        "{err}"
    );
    // 全文照合だけでも落ちることを、帰属照合が先に落ちる `check_contract` とは別に確かめた上で、
    // 形式検証ステップ本文を完全に元へ戻す変異（SHA 側へ足しただけ）は帰属照合が拒否する。
    let only_added = mutate_step(&src, STEP_SHA, |b| {
        b.replacen(anchor, &format!("{anchor}{DEFINITION_LINE}"), 1)
    });
    assert_contract_reason(&only_added, R_INPUTS);
    assert!(check_definition_owners(&only_added).is_err());
}

#[test]
fn mutation_moving_definition_into_run_body_is_invisible_to_lists_but_rejected_by_owners() {
    // 定義を `env` から同じステップの `run` 本文の先頭へ移す（式インジェクションの形）。4 ステップとも、
    // 2 つの行リストは元と同一で通る。帰属照合（直前の字下げ 8 のキーが `env:`）が拒否する。
    let src = read_release_workflow();
    for step in DEFINING_STEPS {
        let mutated = move_definition_into_run(&src, step);
        inputs_list_check(&mutated).unwrap_or_else(|e| panic!("{step}: {e}"));
        release_version_list_check(&mutated).unwrap_or_else(|e| panic!("{step}: {e}"));
        assert_contract_reason(&mutated, R_OWNERS);
        assert!(check_definition_owners(&mutated)
            .unwrap_err()
            .contains("`env:` の直下にない"));
    }
}

#[test]
fn mutation_wrapping_definition_in_multiline_quoted_scalar_is_rejected_by_owners() {
    // 定義行の前後を `FOO: "a` / `b"` で挟むと、YAML では複数行の引用符スカラーの一部になり、定義は
    // env に入らない。行リスト 2 種は通るが、直前の行が `        env:` でないため帰属照合が拒否する。
    // 空行・コメントを挟んだ形も同じ規則で拒否される。形式検証を含む 4 ステップすべてで確認する。
    let src = read_release_workflow();
    for step in DEFINING_STEPS {
        for (before, after, label) in [
            ("          FOO: \"a\n", "          b\"\n", "quoted"),
            ("\n", "", "blank"),
            ("          # c\n", "", "comment"),
        ] {
            let mutated = mutate_step(&src, step, |b| {
                assert_eq!(b.matches(DEFINITION_LINE).count(), 1, "{step}");
                b.replacen(
                    DEFINITION_LINE,
                    &format!("{before}{DEFINITION_LINE}{after}"),
                    1,
                )
            });
            inputs_list_check(&mutated).unwrap_or_else(|e| panic!("{step} {label}: {e}"));
            release_version_list_check(&mutated).unwrap_or_else(|e| panic!("{step} {label}: {e}"));
            assert_contract_reason(&mutated, R_OWNERS);
            let err = check_definition_owners(&mutated).unwrap_err();
            assert!(err.contains("`env:` の直下にない"), "{step} {label}: {err}");
        }
    }
}

#[test]
fn mutation_moving_package_definition_to_end_of_published_run_is_rejected_by_owners() {
    // `cargo package --list` ステップの定義を、既公開検証ステップの `run` 末尾（最後の
    // `RELEASE_VERSION` 行より後）へ移す。行リストの並びは元と同一になる。
    let src = read_release_workflow();
    let removed = remove_definition(&src, STEP_PACKAGE);
    let tail = "            exit 1\n          fi\n";
    let mutated = mutate_step(&removed, STEP_PUBLISHED, |b| {
        assert_eq!(b.matches(tail).count(), 1);
        b.replacen(tail, &format!("{tail}{DEFINITION_LINE}"), 1)
    });
    inputs_list_check(&mutated).expect("行リスト（inputs）は元と同一で通る");
    release_version_list_check(&mutated).expect("行リスト（RELEASE_VERSION）は元と同一で通る");
    assert_contract_reason(&mutated, R_OWNERS);
}

#[test]
fn mutation_deleting_definition_and_duplicating_it_in_another_step_is_rejected() {
    // 移動元の定義を削除し、移動先のステップ env へ 2 件目の定義を足す変異（env 直下のまま）。
    // 実態は「削除 + 二重化」で、行リスト・帰属照合のどちらかが必ず拒否する。
    let src = read_release_workflow();
    for (from, to) in [
        (STEP_PACKAGE, STEP_PUBLISHED),
        (STEP_PUBLISHED, STEP_CARGO),
        (STEP_CARGO, STEP_FORMAT),
        (STEP_FORMAT, STEP_CARGO),
    ] {
        let removed = remove_definition(&src, from);
        let mutated = mutate_step(&removed, to, |b| {
            b.replacen(
                "        env:\n",
                &format!("        env:\n{DEFINITION_LINE}"),
                1,
            )
        });
        let err = check_contract(&mutated).expect_err("拒否される");
        assert!(
            err.starts_with(R_INPUTS) || err.starts_with(R_VERSION) || err.starts_with(R_OWNERS),
            "{from}->{to}: {err}"
        );
        assert!(
            check_definition_owners(&mutated).is_err()
                || release_version_list_check(&mutated).is_err(),
            "{from}->{to}"
        );
    }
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
    // 形式検証ステップの `shell: bash` 〜 `run: |`（ステップ env を含む）。余分なキーは、`env:` の前後の
    // 2 か所のどちらに足しても、全文照合が独立に拒否する。
    let anchor = &format!("        shell: bash\n        env:\n{DEFINITION_LINE}        run: |\n");
    assert_eq!(src.matches(anchor).count(), 1);
    assert!(src.find(anchor).unwrap() < src.find("\n  publish:\n").unwrap());
    for extra in [
        "        if : false\n",
        "        env :\n",
        "        continue-on-error : true\n",
    ] {
        let before_env = anchor.replacen("        env:\n", &format!("{extra}        env:\n"), 1);
        let before_run =
            anchor.replacen("        run: |\n", &format!("{extra}        run: |\n"), 1);
        for changed in [before_env, before_run] {
            let mutated = src.replacen(anchor, &changed, 1);
            assert!(check_guard_step_once(&mutated).is_err(), "{extra:?}");
            assert!(check_contract(&mutated).is_err(), "{extra:?}");
        }
    }
    // ステップ env へ別のキー・定義の重複を足しても落ちる。
    let doubled = anchor.replacen(
        "        run: |\n",
        &format!("{DEFINITION_LINE}        run: |\n"),
        1,
    );
    assert!(check_guard_step_once(&src.replacen(anchor, &doubled, 1)).is_err());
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
// イシュー #3959: 既公開版の照合は xtask の `check-release-index` に一本化した
// ---------------------------------------------------------------------------
//
// 照合の判定（HTTP status・全行の JSON 検証・`name`/`vers` の検証・build metadata を除く照合）は
// `crates/xtask/src/check_release_index.rs`（単体テスト）と `cli_check_release_index.rs`（CLI 契約）が
// 固定する。ここでは release.yml のステップが (1) 全文一致でちょうど 1 回あり、(2) xtask を決まった
// 引数で 1 回だけ呼び、(3) その終了コード 0 だけで継続し、(4) 判定を bash に持たないことを固定する。

/// 照合ステップの先頭部（`- name:` から `run: |` まで。コメント込み。`RELEASE_VERSION` の定義は
/// `env:` の直下に置く。#3940）。
const PUBLISHED_HEAD: &str = r##"      - name: "guard: crates.io 既公開バージョンの検証"
        # この版が crates.io に未公開であることを、xtask の check-release-index で確認する。
        # 判定（HTTP status・応答の全行の JSON 検証・クレート名と SemVer の検証・既公開の照合）は
        # xtask の 1 か所にだけ置き、ここでは持たない。継続するのは未公開（404、または応答に
        # この版が無い）のときだけで、既公開・未確認・環境エラー・引数不備はすべて停止する。
        # 保証と限界・出力の契約は crates/xtask/src/check_release_index.rs の rustdoc を正とする。
        # 限界: 行の境目ちょうどで切れた HTTP 200 の応答などは検知できない（crates.io が同じ版の再公開を
        # 拒否することが支え。詳細は同 rustdoc の「既知の限界」）。
        # エラー文は固定文で、入力値・応答本文を展開しない。
        env:
          RELEASE_VERSION: ${{ inputs.version }}
          # packaged ビルド（cargo package / cargo publish --dry-run）とは別の専用ディレクトリで xtask を
          # ビルドする。path 依存の workspace ビルドと packaged コピーのビルドを混ぜない（イシュー #1192）。
          CARGO_TARGET_DIR: ${{ runner.temp }}/fandhe-frontend-release-xtask-target
        run: |
"##;

/// 照合ステップのスクリプト本文（`run:` の中身）。全文はこの定数から組み立てる。
const PUBLISHED_SCRIPT: &str = r##"set -euo pipefail
if ! cargo run --quiet --locked -p xtask -- check-release-index --crate "${RELEASE_CRATE}" --version "${RELEASE_VERSION}"; then
  echo "::error::this version is already published on crates.io, or could not be confirmed as unpublished (see the log above)."
  exit 1
fi"##;

/// スクリプトの `cargo` 呼び出し行（trim 済み）。行リストと変異テストが共有する唯一の定義。
const CARGO_RUN_LINE: &str = r###"if ! cargo run --quiet --locked -p xtask -- check-release-index --crate "${RELEASE_CRATE}" --version "${RELEASE_VERSION}"; then"###;

/// 停止時の標準出力（`::error::` 行）。期待値の唯一の定義。
#[cfg(unix)]
const PUBLISHED_FIXED_ERROR: &str =
    "::error::this version is already published on crates.io, or could not be confirmed as unpublished (see the log above).";

/// 照合ステップ全文と次のステップの名前行（`run:` の後ろへ `if`・`continue-on-error` 等のキーを足した
/// 変更を、ステップの終端まで含めて検知する）。
fn expected_published_step() -> String {
    published_step_with_script(PUBLISHED_SCRIPT)
}

/// `expected_published_step` の、スクリプト本文を差し替えられる版（変異テスト用）。
fn published_step_with_script(script: &str) -> String {
    let body: String = script.lines().map(|l| format!("          {l}\n")).collect();
    format!("{PUBLISHED_HEAD}{body}\n{STEP_PACKAGE}")
}

/// 照合ステップ全文が生テキストにちょうど 1 回あること。
fn check_published_step_once(src: &str) -> Result<(), String> {
    let n = src.matches(&expected_published_step()).count();
    if n != 1 {
        return Err(format!(
            "既公開版の照合ステップ全文の一致がちょうど 1 回ではない（{n} 回）"
        ));
    }
    Ok(())
}

/// sparse index の取得と照合に結びつく語。ワークフロー全体の非コメント行で禁止する。
/// `curl --version` のような別ステップの環境診断は正当なので `curl`・`jq` は全体禁止に含めず、
/// 別ステップでの迂回は index の URL や旧実装の変数名・`fromjson` で捕まえる。
const WORKFLOW_WIDE_LEGACY_TERMS: [&str; 4] = [
    "index.crates.io",
    "INDEX_BODY_FILE",
    "HTTP_STATUS",
    "fromjson",
];

/// 汎用語。照合ステップの本文だけで禁止し、他のステップでの使用は許す。
const STEP_ONLY_LEGACY_TERMS: [&str; 4] = ["curl", "jq", "grep", "mktemp"];

/// `jobs:` 直下の `verify:` ジョブの範囲（`  verify:` の行から、次のトップレベルジョブ見出しの直前まで）。
/// `jobs:` が 1 件・`verify:` の見出しが 1 件でない場合や、範囲を切り出せない場合は `Err`（fail-closed）。
/// 「`publish:` より前」といった位置だけでは、verify を別名にして成功するだけの `verify` ジョブを
/// publish の直前に置く構成を見逃すため、検査は必ずこの範囲を基準にする。
fn verify_job_text(src: &str) -> Result<&str, String> {
    let jobs = src.matches("\njobs:\n").count();
    if jobs != 1 {
        return Err(format!("`jobs:` がちょうど 1 件ではない（{jobs} 件）"));
    }
    let jobs_at = src.find("\njobs:\n").ok_or("`jobs:` が無い")?;
    let body = &src[jobs_at + "\njobs:\n".len()..];
    let heading = "  verify:\n";
    let hits: Vec<usize> = body
        .match_indices(heading)
        .map(|(k, _)| k)
        .filter(|k| *k == 0 || body.as_bytes()[k - 1] == b'\n')
        .collect();
    if hits.len() != 1 {
        return Err(format!(
            "`verify:` ジョブの見出しがちょうど 1 件ではない（{} 件）",
            hits.len()
        ));
    }
    let start = hits[0];
    let after = start + heading.len();
    // 次のトップレベルジョブ見出し: 字下げがちょうど 2 の、空白だけでもコメントだけでもなく `- ` でも
    // 始まらない行。末尾の `:` は要求しない（見出しの末尾の空白・タブ・行内コメントを許す。`:` で終わる
    // 行だけを境界にすると、そうした見出しを読み飛ばして範囲が `publish` ジョブへ伸びる）。
    let mut end = None;
    let mut pos = after;
    for line in body[after..].split_inclusive('\n') {
        let t = line.trim_end_matches('\n');
        let b = t.as_bytes();
        if b.len() > 2
            && b[0] == b' '
            && b[1] == b' '
            && b[2] != b' '
            && b[2] != b'#'
            && !t.trim().is_empty()
            && !t.starts_with("  - ")
        {
            end = Some(pos);
            break;
        }
        pos += line.len();
    }
    // `verify` は最後のジョブではない。次のジョブ見出しが無い（範囲がファイル末尾まで伸びる）なら fail-closed。
    let end = end.ok_or("`verify:` ジョブの次のジョブ見出しが見つからない")?;
    let text = &body[start..end];
    // 範囲が publish ジョブへ伸びていないこと（境界の読み飛ばしの保険）。
    if text.lines().any(|l| l.starts_with("  publish")) {
        return Err("`verify:` ジョブの範囲に `publish` ジョブの見出しが含まれている".to_string());
    }
    Ok(text)
}

/// verify ジョブ内の照合ステップ（見出し行から次のステップ見出しの直前まで）を切り出す。
/// `step_range` と違い panic せず、見出しが 1 件でない・ジョブ境界が無い場合は `Err`（fail-closed）。
/// 基準は [`verify_job_text`] の範囲で、照合ステップが別ジョブにあれば `Err`。
fn published_step_text(src: &str) -> Result<&str, String> {
    let verify = verify_job_text(src)?;
    // 見出しはワークフロー全体（publish ジョブを含む）でちょうど 1 回。別ジョブの偽の同名ステップを許さない。
    let total = src.matches(STEP_PUBLISHED).count();
    if total != 1 {
        return Err(format!(
            "照合ステップの見出しがワークフロー全体でちょうど 1 件ではない（{total} 件）"
        ));
    }
    let n = verify.matches(STEP_PUBLISHED).count();
    if n != 1 {
        return Err(format!(
            "照合ステップの見出しがちょうど 1 件ではない（{n} 件）"
        ));
    }
    let start = verify.find(STEP_PUBLISHED).ok_or("照合ステップが無い")?;
    let after = start + STEP_PUBLISHED.len();
    let end = verify[after..]
        .find("\n      - ")
        .map_or(verify.len(), |i| after + i + 1);
    Ok(&verify[start..end])
}

/// 照合を xtask の 1 呼び出しに一本化していることの静的検査: (a) `check-release-index` を含む非コメント行が
/// `CARGO_RUN_LINE` の 1 行だけ、(b) `--index-base-url`（テスト専用の差し替え口）がコメントを含めて
/// ワークフローのどこにも無い、(c) 旧 bash 実装の部品（jq・curl・grep・index の URL・本文ファイル・
/// HTTP status 変数）が照合ステップの非コメント行に無い（他ステップは対象外）、(d) ステップが verify ジョブにあり、Cargo.toml 一致の検証と
/// `cargo package --list` の間にある。
fn check_published_wiring(src: &str) -> Result<(), String> {
    let code_lines: Vec<&str> = src
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .collect();
    let calls: Vec<&&str> = code_lines
        .iter()
        .filter(|l| l.contains("check-release-index"))
        .collect();
    if calls.len() != 1 || **calls[0] != *CARGO_RUN_LINE {
        return Err(format!(
            "`check-release-index` の呼び出しがちょうど 1 回の期待どおりの行ではない: {calls:?}"
        ));
    }
    if src.contains("--index-base-url") {
        return Err("`--index-base-url` がワークフローにある".to_string());
    }
    // 旧実装の痕跡は二段で検査する。(1) index の取得・照合に結びつく語（index の URL・旧実装の変数名等）はワークフロー全体の
    // 非コメント行で禁止（別ステップでの index 取得による迂回を許さない）。(2) 汎用語（curl・jq・grep・mktemp）は
    // 照合ステップの本文だけで禁止（他のステップでの使用は正当）。照合ステップを切り出せなければ
    // fail-closed でエラーにする。
    let step = published_step_text(src)?;
    for term in WORKFLOW_WIDE_LEGACY_TERMS {
        if let Some(l) = code_lines.iter().find(|l| l.contains(term)) {
            return Err(format!(
                "旧 bash 実装の部品 `{term}` が非コメント行にある: {l}"
            ));
        }
    }
    for term in STEP_ONLY_LEGACY_TERMS {
        if let Some(l) = step
            .lines()
            .map(str::trim)
            .filter(|l| !l.starts_with('#'))
            .find(|l| l.contains(term))
        {
            return Err(format!(
                "旧 bash 実装の部品 `{term}` が照合ステップの非コメント行にある: {l}"
            ));
        }
    }
    // 3 ステップはすべて verify ジョブの範囲の中に、期待どおりの順で 1 回ずつ並ぶ。
    let verify = verify_job_text(src)?;
    let at = |marker: &str| {
        let n = verify.matches(marker).count();
        if n != 1 {
            return Err(format!(
                "verify ジョブ内のステップがちょうど 1 件ではない（{n} 件）: {marker}"
            ));
        }
        verify
            .find(marker)
            .ok_or(format!("ステップが無い: {marker}"))
    };
    let (cargo, published, package) = (at(STEP_CARGO)?, at(STEP_PUBLISHED)?, at(STEP_PACKAGE)?);
    if !(cargo < published && published < package) {
        return Err("照合ステップの位置が期待（Cargo.toml 一致 → 既公開 → package --list、verify ジョブ内）と異なる".to_string());
    }
    Ok(())
}

/// 契約: 全文一致 + 一本化の静的検査。
fn check_published_contract(src: &str) -> Result<(), String> {
    check_published_step_once(src)?;
    check_published_wiring(src)
}

/// 偽の `cargo`（PATH 上のシェルスクリプト）を置いたディレクトリ。引数を 1 要素ずつ NUL 区切りで記録し、
/// 環境変数 `SHIM_EXIT` の終了コードで終わる。
#[cfg(unix)]
struct CargoShim(PathBuf);

#[cfg(unix)]
impl CargoShim {
    /// 一意な新しいディレクトリ（`create_dir`。既存のパス・リンクには失敗する）に、引数を記録する偽の
    /// `cargo` を新規に作る（`set -C`）。記録先は環境変数 `SHIM_ARGS_FILE`
    /// （[`CargoShim::args_file`]）で渡し、スクリプトへパスを埋め込まない。
    fn new() -> Result<Self, String> {
        use std::io::Write;
        static SEQ: AtomicUsize = AtomicUsize::new(0);
        let base = Path::new(env!("CARGO_TARGET_TMPDIR"));
        std::fs::create_dir_all(base).map_err(|e| format!("一時領域の作成失敗: {e}"))?;
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = base.join(format!(
            "release-cargo-shim-{}-{nanos}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&dir).map_err(|e| format!("シム用ディレクトリ作成失敗: {e}"))?;
        let shim = CargoShim(dir);
        let script = "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\0' \"$a\" >> \"${SHIM_ARGS_FILE}\"; done\nexit \"${SHIM_EXIT}\"\n";
        // テストプロセス自身が書き込み fd を持たない形で書く。テストプロセスで書いて閉じる形だと、並列のテストの
        // fork が書き込み fd を継承した瞬間に exec すると `ETXTBSY`（Text file busy）になり得る。`/bin/sh` の
        // 子プロセス（`set -C` で既存のパスには失敗する。`O_EXCL` 相当でリンクも追わない）へ stdin で本文を渡す。
        let mut child = Command::new("/bin/sh")
            .args([
                "-c",
                "set -C; umask 077; cat > \"$1\" && chmod 755 \"$1\"",
                "sh",
            ])
            .arg(shim.0.join("cargo"))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("/bin/sh を起動できない: {e}"))?;
        let mut stdin = child.stdin.take().ok_or("stdin が無い")?;
        stdin
            .write_all(script.as_bytes())
            .map_err(|e| format!("シム書込失敗: {e}"))?;
        drop(stdin);
        let status = child
            .wait()
            .map_err(|e| format!("sh の終了待ち失敗: {e}"))?;
        if !status.success() {
            return Err("シム作成失敗（既存のパス）".to_string());
        }
        Ok(shim)
    }

    /// 偽の cargo が引数を追記するファイル（環境変数 `SHIM_ARGS_FILE` で渡す）。
    fn args_file(&self) -> PathBuf {
        self.0.join("args")
    }

    fn recorded_args(&self) -> Vec<String> {
        let raw = std::fs::read(self.args_file()).unwrap_or_default();
        raw.split(|b| *b == 0)
            .filter(|s| !s.is_empty())
            .map(|s| String::from_utf8_lossy(s).into_owned())
            .collect()
    }
}

#[cfg(unix)]
impl Drop for CargoShim {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// PATH を走査して `bash` の絶対パスを見つける（PATH を差し替えた子プロセスでも起動できるように）。
#[cfg(unix)]
fn find_bash() -> Result<PathBuf, String> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .map(|d| d.join("bash"))
        .find(|p| p.is_file())
        .ok_or_else(|| "bash が PATH に無い（スキップせず失敗とする）".to_string())
}

/// 照合スクリプトを bash で実行する。`shim_exit` が `Some` なら偽の cargo を PATH の先頭に置いてその終了コードで
/// 終わらせ、`None` なら cargo の無い（空の）PATH で実行する。(終了コード, stdout, stderr, 記録された cargo の引数)。
#[cfg(unix)]
fn run_published_script(
    script: &str,
    crate_name: &str,
    version: &str,
    shim_exit: Option<i32>,
) -> Result<(i32, String, String, Vec<String>), String> {
    let shim = CargoShim::new()?;
    let path_dir = if shim_exit.is_some() {
        shim.0.clone()
    } else {
        // cargo の無い PATH: 中身が空のディレクトリ（シムの親ではなく、新しい空ディレクトリ）。
        let empty = shim.0.join("empty");
        std::fs::create_dir(&empty).map_err(|e| format!("空ディレクトリ作成失敗: {e}"))?;
        empty
    };
    let out = Command::new(find_bash()?)
        .arg("-c")
        .arg(script)
        .env_clear()
        .env("PATH", &path_dir)
        .env("RELEASE_CRATE", crate_name)
        .env("RELEASE_VERSION", version)
        .env("SHIM_EXIT", shim_exit.unwrap_or(0).to_string())
        .env("SHIM_ARGS_FILE", shim.args_file())
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("bash を起動できない（スキップせず失敗とする）: {e}"))?;
    let code = out.status.code().ok_or("bash がシグナルで終了した")?;
    Ok((
        code,
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        shim.recorded_args(),
    ))
}

/// cargo が受け取るべき引数（期待値の唯一の定義）。`crate_name`・`version` は 1 要素のまま届く。
#[cfg(unix)]
fn expected_cargo_args(crate_name: &str, version: &str) -> Vec<String> {
    [
        "run",
        "--quiet",
        "--locked",
        "-p",
        "xtask",
        "--",
        "check-release-index",
        "--crate",
        crate_name,
        "--version",
        version,
    ]
    .map(String::from)
    .to_vec()
}

/// cargo（偽）が終了コード 0 のときだけ継続し、0 以外（1・2・101・127 等）はすべて終了コード 1 と
/// 固定の `::error::` 行（標準出力の完全一致・stderr 空）で停止すること。引数は期待どおり 1 要素ずつ届き、
/// 入力値（空白・glob・クォートを含む値）が分割・展開されない。cargo が PATH に無い場合（実際の 127）も停止する。
#[cfg(unix)]
fn check_published_behavior(script: &str) -> Result<(), String> {
    let inputs = [
        ("demo-crate", "1.2.3"),
        ("a b", "1.0.0-rc.1+build.5"),
        ("demo-crate", "1.0.0 --extra * $(id) ;"),
    ];
    for (krate, version) in inputs {
        let (code, stdout, stderr, args) = run_published_script(script, krate, version, Some(0))?;
        if code != 0 || !stdout.is_empty() || !stderr.is_empty() {
            return Err(format!(
                "[cargo-exit-0] 終了コード 0 で継続しない: code={code} stdout={stdout:?} stderr={stderr:?}"
            ));
        }
        if args != expected_cargo_args(krate, version) {
            return Err(format!(
                "[args] cargo の引数が期待と異なる（{krate:?}, {version:?}）: {args:?}"
            ));
        }
    }
    for exit in [1, 2, 5, 101, 127, 137, 255] {
        let (code, stdout, stderr, args) =
            run_published_script(script, "demo-crate", "1.0.0", Some(exit))?;
        if code == 0 {
            return Err(format!("[cargo-exit-{exit}] 非 0 で継続した（誤継続）"));
        }
        if code != 1 || stdout != format!("{PUBLISHED_FIXED_ERROR}\n") || !stderr.is_empty() {
            return Err(format!(
                "[cargo-exit-{exit}] 終了コードまたは固定文が不一致: code={code} stdout={stdout:?} stderr={stderr:?}"
            ));
        }
        if args != expected_cargo_args("demo-crate", "1.0.0") {
            return Err(format!("[cargo-exit-{exit}] 引数が期待と異なる: {args:?}"));
        }
    }
    // cargo が PATH に無い（bash が 127 を返す実際の場合）。停止して固定文を出す。
    let (code, stdout, stderr, _) = run_published_script(script, "demo-crate", "1.0.0", None)?;
    if code != 1 || stdout != format!("{PUBLISHED_FIXED_ERROR}\n") {
        return Err(format!(
            "[cargo-missing] cargo が無いとき停止しない: code={code} stdout={stdout:?} stderr={stderr:?}"
        ));
    }
    // 入力値は固定文へ展開されない。
    let (_, stdout, stderr, _) = run_published_script(script, "demo-crate", "9.9.9-leak", Some(1))?;
    if stdout.contains("9.9.9") || stderr.contains("9.9.9") || stdout.contains("demo-crate") {
        return Err(format!(
            "[no-echo] 入力値が出力に出る: {stdout:?} {stderr:?}"
        ));
    }
    Ok(())
}

#[test]
fn published_step_matches_the_full_text_and_wiring() {
    let src = read_release_workflow();
    check_published_contract(&src)
        .unwrap_or_else(|e| panic!("release.yml が既公開版の照合の契約と一致しない: {e}"));
    check_contract(&src).unwrap_or_else(|e| panic!("release.yml が契約と一致しない: {e}"));
}

/// 照合ステップのスクリプトの挙動検査（偽の `cargo` = `/bin/sh` のスクリプトと `bash` が前提のため unix のみ。
/// 静的な契約は上のテストが全プラットフォームで検査する）。全文一致の確認後にだけ、テスト側の定数の
/// スクリプトを実行する。
#[cfg(unix)]
#[test]
fn published_script_behaves_as_expected_with_a_fake_cargo() {
    let src = read_release_workflow();
    check_published_contract(&src)
        .unwrap_or_else(|e| panic!("release.yml が既公開版の照合の契約と一致しない: {e}"));
    check_published_behavior(PUBLISHED_SCRIPT).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn published_step_has_no_conditions_or_failure_tolerance() {
    // ステップ全文にジョブ制御のキーが無い（全文一致で保証される内容を、拒否の観点でも明示する）。
    let step = expected_published_step();
    for key in [
        "if:",
        "continue-on-error",
        "timeout-minutes",
        "shell:",
        "working-directory",
        "|| true",
        "|| :",
        "set +e",
        "exit 0",
    ] {
        assert!(!step.contains(key), "{key}");
    }
    for key in [
        "        if: ${{ always() }}\n",
        "        if: false\n",
        "        continue-on-error: true\n",
        "        timeout-minutes: 1\n",
        "        shell: bash\n",
    ] {
        let src = read_release_workflow();
        let mutated = src.replacen(
            "        run: |\n          set -euo pipefail\n          if ! cargo run",
            &format!("{key}        run: |\n          set -euo pipefail\n          if ! cargo run"),
            1,
        );
        assert_ne!(mutated, src, "{key}");
        assert!(check_published_contract(&mutated).is_err(), "{key}");
        // 末尾（次のステップの直前）へ足した場合も拒否される。
        let tail = src.replacen(
            &format!("          fi\n\n{STEP_PACKAGE}"),
            &format!("          fi\n{key}\n{STEP_PACKAGE}"),
            1,
        );
        assert_ne!(tail, src, "{key} (tail)");
        assert!(check_published_contract(&tail).is_err(), "{key} (tail)");
    }
}

/// 全文一致の拒否理由（`check_published_step_once` の Err の先頭）。
const R_PUBLISHED_STEP: &str = "既公開版の照合ステップ全文の一致がちょうど 1 回ではない";

/// 挙動検査が拒否するときの最初に外れた検査のラベル（`check_published_behavior` の Err の先頭）。
/// 変異ごとの期待値はケース表（`mutation_published_script_deviations_are_rejected`）が持つ。
const L_EXIT0: &str = "[cargo-exit-0]";
const L_EXIT1: &str = "[cargo-exit-1]";
const L_ARGS: &str = "[args]";

/// スクリプトの `from` を `to` へ置換した変異が、(1) release.yml 全文の契約（`R_PUBLISHED_STEP` の理由）で、
/// (2) 挙動が変わるものは置換後のスクリプトの挙動検査（偽の cargo による実行、`expected_behavior_label` の
/// ラベル）でも独立に拒否されること。
///
/// `expected` は挙動検査で期待する拒否ラベル。別の理由（シム作成の失敗等）の Err で「拒否された」ことに
/// ならないよう理由まで照合する。挙動が変わらない変異は `None`（全文一致だけが拒否する）。
/// 挙動検査は unix のみのため、それ以外のプラットフォームでは使わない。
#[cfg_attr(not(unix), allow(unused_variables))]
fn assert_published_mutation_rejected(
    name: &str,
    from: &str,
    to: &str,
    expected: Option<&'static str>,
) {
    assert_eq!(
        PUBLISHED_SCRIPT.matches(from).count(),
        1,
        "[{name}] 変異対象が一意でない: {from}"
    );
    let script = PUBLISHED_SCRIPT.replacen(from, to, 1);
    assert_ne!(script, PUBLISHED_SCRIPT, "[{name}]");
    // 挙動検査（偽の cargo を実行する）は unix のみ。全文契約の拒否は全プラットフォームで検査する。
    #[cfg(unix)]
    match expected {
        Some(label) => {
            let err = check_published_behavior(&script)
                .expect_err(&format!("[{name}] 挙動検査が変異を通した"));
            assert!(err.starts_with(label), "[{name}] 期待 {label}、実際: {err}");
        }
        None => check_published_behavior(&script)
            .unwrap_or_else(|e| panic!("[{name}] 挙動が変わらない変異のはずが外れた: {e}")),
    }
    let src = read_release_workflow();
    let mutated = src.replacen(
        &expected_published_step(),
        &published_step_with_script(&script),
        1,
    );
    assert_ne!(mutated, src, "[{name}]");
    let err = check_published_contract(&mutated)
        .expect_err(&format!("[{name}] release.yml の全文契約が変異を通した"));
    assert!(err.starts_with(R_PUBLISHED_STEP), "[{name}] {err}");
}

#[test]
fn mutation_published_script_deviations_are_rejected() {
    let call = r#"cargo run --quiet --locked -p xtask -- check-release-index --crate "${RELEASE_CRATE}" --version "${RELEASE_VERSION}""#;
    let version_arg = "--version \"${RELEASE_VERSION}\"";
    // (名前, 置換前, 置換後, 挙動検査が拒否するときの期待ラベル。挙動が変わらない変異は None)
    // ラベルは unix の挙動検査でのみ使うため、他では常に None と同じ扱い（定数は cfg(unix)）。
    let cases: Vec<(&str, &str, String, Option<&'static str>)> = vec![
        // 失敗の取り込み方
        (
            "drop-negation",
            "if ! cargo",
            "if cargo".to_string(),
            Some(L_EXIT0),
        ),
        (
            "or-true",
            "\"${RELEASE_VERSION}\"; then",
            "\"${RELEASE_VERSION}\" || true; then".to_string(),
            Some(L_EXIT0),
        ),
        (
            "or-colon",
            "\"${RELEASE_VERSION}\"; then",
            "\"${RELEASE_VERSION}\" || :; then".to_string(),
            Some(L_EXIT0),
        ),
        (
            "exit-zero",
            "  exit 1\n",
            "  exit 0\n".to_string(),
            Some(L_EXIT1),
        ),
        (
            "drop-exit",
            "  exit 1\n",
            "  :\n".to_string(),
            Some(L_EXIT1),
        ),
        (
            "exit-code-two",
            "  exit 1\n",
            "  exit 2\n".to_string(),
            Some(L_EXIT1),
        ),
        ("delete-cargo-line", call, "true".to_string(), Some(L_ARGS)),
        (
            "replace-with-echo",
            call,
            "echo ok".to_string(),
            Some(L_EXIT0),
        ),
        // 引数
        (
            "fixed-version",
            version_arg,
            "--version \"1.0.0\"".to_string(),
            Some(L_ARGS),
        ),
        (
            "fixed-crate",
            "--crate \"${RELEASE_CRATE}\"",
            "--crate \"fandhe-frontend-cli\"".to_string(),
            Some(L_ARGS),
        ),
        (
            "unquoted-crate",
            "--crate \"${RELEASE_CRATE}\"",
            "--crate ${RELEASE_CRATE}".to_string(),
            Some(L_ARGS),
        ),
        (
            "unquoted-version",
            version_arg,
            "--version ${RELEASE_VERSION}".to_string(),
            Some(L_ARGS),
        ),
        (
            "add-index-base-url",
            version_arg,
            format!("{version_arg} --index-base-url http://127.0.0.1:1"),
            Some(L_ARGS),
        ),
        ("drop-locked", " --locked", String::new(), Some(L_ARGS)),
        ("drop-quiet", " --quiet", String::new(), Some(L_ARGS)),
        (
            "other-package",
            "-p xtask",
            "-p fandhe-frontend-cli".to_string(),
            Some(L_ARGS),
        ),
        (
            "other-subcommand",
            "check-release-index",
            "check-version-bump".to_string(),
            Some(L_ARGS),
        ),
        // 固定文
        (
            "echo-expands-version",
            "(see the log above).\"",
            "(see the log above): ${RELEASE_VERSION}\"".to_string(),
            Some(L_EXIT1),
        ),
        (
            "echo-expands-crate",
            "(see the log above).\"",
            "(see the log above): ${RELEASE_CRATE}\"".to_string(),
            Some(L_EXIT1),
        ),
        (
            "echo-changed",
            "could not be confirmed",
            "was not confirmed".to_string(),
            Some(L_EXIT1),
        ),
        // 挙動が変わらない変更（全文一致だけが拒否する）
        (
            "drop-pipefail",
            "set -euo pipefail",
            "set -u".to_string(),
            None,
        ),
        (
            "set-plus-e",
            "set -euo pipefail",
            "set -euo pipefail\nset +e".to_string(),
            None,
        ),
        (
            "extra-trailing-line",
            "  exit 1\nfi",
            "  exit 1\nfi\n:".to_string(),
            None,
        ),
    ];
    for (name, from, to, expected) in cases {
        assert_published_mutation_rejected(name, from, &to, expected);
    }
}

#[test]
fn mutation_published_wiring_deviations_are_rejected() {
    let src = read_release_workflow();
    check_published_wiring(&src).unwrap_or_else(|e| panic!("{e}"));
    let call = format!("          {CARGO_RUN_LINE}\n");
    assert_eq!(src.matches(&call).count(), 1);
    let cases: Vec<(&str, String)> = vec![
        // 呼び出しの重複・欠落・コメント化
        ("duplicated-call", src.replacen(&call, &format!("{call}{call}"), 1)),
        ("deleted-call", src.replacen(&call, "", 1)),
        (
            "commented-out-call",
            src.replacen(&call, &format!("          # {CARGO_RUN_LINE}\n"), 1),
        ),
        // 別の場所での呼び出し
        (
            "extra-call-in-comment-free-line",
            src.replacen(
                "      - name: \"verify: cargo package --list\"\n",
                "      - name: \"verify: cargo package --list\"\n        run: cargo run -p xtask -- check-release-index --crate a --version 1.0.0\n",
                1,
            ),
        ),
        // 旧 bash 実装の部品の復活（コメントでない行）
        (
            "restored-jq",
            src.replacen(&call, &format!("{call}          jq -n 1\n"), 1),
        ),
        (
            "restored-curl",
            src.replacen(&call, &format!("{call}          curl -sS x\n"), 1),
        ),
        (
            "restored-grep",
            src.replacen(&call, &format!("{call}          grep -qF x y\n"), 1),
        ),
        (
            "restored-http-status",
            src.replacen(&call, &format!("{call}          HTTP_STATUS=200\n"), 1),
        ),
        // テスト専用の差し替え口は、コメントであってもワークフローに現れない。
        (
            "index-base-url-in-comment",
            src.replacen(&call, &format!("          # --index-base-url\n{call}"), 1),
        ),
    ];
    // 変異ごとの拒否理由（`check_published_wiring` の Err の先頭）。別の理由で落ちて空振りしないよう照合する。
    let expected_reason = |name: &str| -> &'static str {
        match name {
            "duplicated-call"
            | "deleted-call"
            | "commented-out-call"
            | "extra-call-in-comment-free-line" => {
                "`check-release-index` の呼び出しがちょうど 1 回"
            }
            "restored-jq" => "旧 bash 実装の部品 `jq`",
            "restored-curl" => "旧 bash 実装の部品 `curl`",
            "restored-grep" => "旧 bash 実装の部品 `grep`",
            "restored-http-status" => "旧 bash 実装の部品 `HTTP_STATUS`",
            "index-base-url-in-comment" => "`--index-base-url` がワークフローにある",
            other => panic!("期待理由が未定義の変異: {other}"),
        }
    };
    for (name, mutated) in cases {
        assert_ne!(mutated, src, "[{name}]");
        let err = check_published_wiring(&mutated)
            .expect_err(&format!("[{name}] 一本化の静的検査が変異を通した"));
        assert!(err.starts_with(expected_reason(name)), "[{name}] {err}");
    }
    // ステップの位置: 照合ステップを Cargo.toml 一致の検証より前へ移すと位置の検査が落ちる。
    let step = expected_published_step();
    let step_only = step
        .strip_suffix(STEP_PACKAGE)
        .expect("末尾は次のステップの名前行");
    let moved = src.replacen(&step, STEP_PACKAGE, 1).replacen(
        STEP_CARGO,
        &format!("{step_only}{STEP_CARGO}"),
        1,
    );
    assert_ne!(moved, src);
    let err = check_published_wiring(&moved).expect_err("位置の検査が変異を通した");
    assert!(err.starts_with("照合ステップの位置が期待"), "{err}");
    // 名前行が無い場合も拒否される。
    let renamed = src.replacen(STEP_PUBLISHED, "      - name: \"tmp-published\"\n", 1);
    let err = check_published_wiring(&renamed).expect_err("ステップ名の欠落を通した");
    assert!(
        err.starts_with("照合ステップの見出しがワークフロー全体でちょうど 1 件ではない"),
        "{err}"
    );
}

/// `marker` の見出しを持つステップの最初の `run: |` ブロックの先頭へ、字下げ 10 の 1 行を挿入する。
fn insert_into_run_block(src: &str, marker: &str, line: &str) -> String {
    assert_eq!(src.matches(marker).count(), 1, "{marker}");
    let at = src.find(marker).unwrap();
    let run = "        run: |\n";
    let rel = src[at..].find(run).expect("run ブロックがある");
    let pos = at + rel + run.len();
    format!("{}          {line}\n{}", &src[..pos], &src[pos..])
}

/// 旧実装の痕跡の検査は二段: index の URL・旧実装の変数名・`fromjson` はワークフロー全体（verify・publish の
/// 別ステップを含む）で拒否され、curl・jq・grep・mktemp は照合ステップの中でだけ拒否される（他のステップの
/// `curl --version` のような環境診断は通る）。
#[test]
fn mutation_legacy_terms_are_scoped_to_the_published_step() {
    let src = read_release_workflow();
    check_published_wiring(&src).unwrap_or_else(|e| panic!("{e}"));
    // 現行の release.yml は全体禁止の語を非コメント行に含まない（上の check が保証する）。
    let other_steps = [
        STEP_PACKAGE,
        "      - name: \"publish: cargo publish\"\n",
        "      - name: \"guard: CARGO_REGISTRY_TOKEN の存在確認\"\n",
    ];
    for term in WORKFLOW_WIDE_LEGACY_TERMS {
        for marker in other_steps {
            let m = insert_into_run_block(&src, marker, &format!("echo {term}"));
            let err = check_published_wiring(&m)
                .expect_err(&format!("別ステップの `{term}` を通した: {marker}"));
            assert!(err.starts_with("旧 bash 実装の部品"), "{term}: {err}");
        }
    }
    for term in STEP_ONLY_LEGACY_TERMS {
        for marker in other_steps {
            let m = insert_into_run_block(&src, marker, &format!("{term} --version"));
            check_published_wiring(&m)
                .unwrap_or_else(|e| panic!("別ステップの `{term}` を誤って拒否した: {e}"));
        }
    }
    // 照合ステップには 4 語のどれを入れても拒否される。
    for term in WORKFLOW_WIDE_LEGACY_TERMS
        .iter()
        .chain(&STEP_ONLY_LEGACY_TERMS)
    {
        let m = insert_into_run_block(&src, STEP_PUBLISHED, &format!("echo {term}"));
        let err =
            check_published_wiring(&m).expect_err(&format!("照合ステップ内の `{term}` を通した"));
        assert!(err.starts_with("旧 bash 実装の部品"), "{term}: {err}");
    }
    // 照合ステップを切り出せない場合は fail-closed。
    let renamed = src.replacen(STEP_PUBLISHED, "      - name: \"tmp\"\n", 1);
    assert!(published_step_text(&renamed).is_err());
    assert!(published_step_text("no steps").is_err());
}

/// 同名の見出しを publish ジョブ側へ置いた偽ステップは、ワークフロー全体の 1 回検査で拒否される。
#[test]
fn mutation_duplicate_published_heading_in_publish_job_is_rejected() {
    let src = read_release_workflow();
    let fake = format!("{STEP_PUBLISHED}        run: echo fake\n");
    let marker = "      - name: \"publish: cargo publish\"\n";
    assert_eq!(src.matches(marker).count(), 1);
    let m = src.replacen(marker, &format!("{fake}{marker}"), 1);
    assert_ne!(m, src);
    let err = check_published_wiring(&m).expect_err("publish 側の重複見出しを通した");
    assert!(
        err.starts_with("照合ステップの見出しがワークフロー全体でちょうど 1 件ではない"),
        "{err}"
    );
}

/// 位置だけの検査をすり抜ける構成の回帰: (1) 本物の verify ジョブを別名にし、成功するだけの `verify` ジョブを
/// publish の直前に置く、(2) 照合ステップを publish ジョブへ移す。どちらも照合が失敗しても公開が止まらない
/// 構成なので、`verify:` ジョブの範囲を基準にした検査で拒否される。
#[test]
fn mutation_published_step_outside_the_verify_job_is_rejected() {
    let src = read_release_workflow();
    check_published_wiring(&src).unwrap_or_else(|e| panic!("{e}"));
    let verify = verify_job_text(&src).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        verify.contains(STEP_PUBLISHED)
            && verify.contains(STEP_CARGO)
            && verify.contains(STEP_PACKAGE)
    );
    assert!(!verify.contains("  publish:\n"));
    // (1) 別名にした本物 + 成功するだけの verify ジョブ。
    assert_eq!(src.matches("\n  verify:\n").count(), 1);
    let publish = "  publish:\n";
    assert_eq!(src.matches(&format!("\n{publish}")).count(), 1);
    let fake = "  verify:\n    runs-on: ubuntu-latest\n    steps:\n      - name: ok\n        run: echo ok\n\n";
    let m = src
        .replacen("\n  verify:\n", "\n  verify-real:\n", 1)
        .replacen(&format!("\n{publish}"), &format!("\n{fake}{publish}"), 1);
    assert_ne!(m, src);
    assert!(
        verify_job_text(&m).is_ok(),
        "偽の verify ジョブは切り出せる"
    );
    let err = check_published_wiring(&m).expect_err("別名 + 偽の verify ジョブを通した");
    assert!(
        err.starts_with("照合ステップの見出しがちょうど 1 件ではない"),
        "{err}"
    );
    assert!(check_published_contract(&m).is_err());
    // (2) 照合ステップを publish ジョブへ移す。
    let step = expected_published_step();
    let step_only = step
        .strip_suffix(STEP_PACKAGE)
        .expect("末尾は次のステップの名前行");
    let marker = "      - name: \"publish: cargo publish\"\n";
    assert_eq!(src.matches(marker).count(), 1);
    let m =
        src.replacen(&step, STEP_PACKAGE, 1)
            .replacen(marker, &format!("{step_only}{marker}"), 1);
    assert_ne!(m, src);
    let err = check_published_wiring(&m).expect_err("別ジョブへ移した照合ステップを通した");
    assert!(
        err.starts_with("照合ステップの見出しがちょうど 1 件ではない"),
        "{err}"
    );
    assert!(check_published_contract(&m).is_err());
    // 切り出せない入力は fail-closed。
    assert!(verify_job_text("no jobs").is_err());
    assert!(verify_job_text(&src.replacen("\n  verify:\n", "\n  verify-x:\n", 1)).is_err());
    assert!(verify_job_text(&format!("{src}\n  verify:\n")).is_err());
}

/// `verify_job_text` のジョブ境界は、次のジョブ見出しの末尾に空白・タブ・行内コメントがあっても効く
/// （`:` で終わる行だけを境界にしていた頃は、そうした見出しを読み飛ばして範囲が `publish` へ伸びた）。
/// 範囲の終わりが無ければ `Err`（fail-closed）。
#[test]
fn verify_job_boundary_tolerates_trailing_whitespace_and_comments_on_the_next_heading() {
    let src = read_release_workflow();
    let plain = "\n  publish:\n";
    assert_eq!(src.matches(plain).count(), 1);
    let base = verify_job_text(&src).unwrap_or_else(|e| panic!("{e}"));
    for heading in [
        "  publish: \n",
        "  publish:\t\n",
        "  publish: # comment\n",
        "  publish:   \t # comment\n",
        "  publish:\r\n",
    ] {
        let m = src.replacen(plain, &format!("\n{heading}"), 1);
        assert_ne!(m, src);
        let verify = verify_job_text(&m).unwrap_or_else(|e| panic!("{heading:?}: {e}"));
        assert_eq!(verify, base, "{heading:?}: 範囲が変わった");
        assert!(!verify.lines().any(|l| l.starts_with("  publish")));
        // 照合ステップを publish ジョブへ移した変異は、見出しの形によらず拒否される。
        let step = expected_published_step();
        let step_only = step
            .strip_suffix(STEP_PACKAGE)
            .expect("末尾は次のステップの名前行");
        let marker = "      - name: \"publish: cargo publish\"\n";
        assert_eq!(m.matches(marker).count(), 1);
        let moved =
            m.replacen(&step, STEP_PACKAGE, 1)
                .replacen(marker, &format!("{step_only}{marker}"), 1);
        assert_ne!(moved, m);
        assert!(
            check_published_wiring(&moved).is_err(),
            "{heading:?}: 移した照合ステップを通した"
        );
        assert!(check_published_contract(&moved).is_err(), "{heading:?}");
    }
    // 次のジョブ見出しが無い（ファイル末尾まで伸びる）入力は Err。
    let cut = &src[..src.find(plain).expect("publish 見出し") + 1];
    assert!(verify_job_text(cut).is_err());
    // コメント行・空行は境界にならない（範囲に含まれ、`publish` の見出しの直前で終わる）。
    let m = src.replacen(plain, "\n  # comment\n\n  publish:\n", 1);
    let verify = verify_job_text(&m).unwrap_or_else(|e| panic!("{e}"));
    assert!(verify.ends_with("  # comment\n\n"));
    assert!(verify.starts_with(base.trim_end_matches('\n')));
}

#[test]
fn published_step_keeps_the_xtask_target_dir_separate_from_the_packaged_one() {
    // xtask のビルドは packaged ビルド用とは別の CARGO_TARGET_DIR（RUNNER_TEMP 配下）で行う（#1192）。
    let src = read_release_workflow();
    let packaged = "${{ runner.temp }}/fandhe-frontend-release-target";
    let xtask = "${{ runner.temp }}/fandhe-frontend-release-xtask-target";
    assert_eq!(
        src.matches(&format!("CARGO_TARGET_DIR: {xtask}\n")).count(),
        1
    );
    assert!(
        src.matches(&format!("CARGO_TARGET_DIR: {packaged}\n"))
            .count()
            >= 3
    );
    let step = expected_published_step();
    assert!(!step.contains(&format!("CARGO_TARGET_DIR: {packaged}\n")));
}

/// `RELEASE_MODE` の行を `job` の env（`RELEASE_CRATE` の直後）へ戻した release.yml を返す。
/// 変異が元と異なり、挿入行がそのジョブの範囲（publish ジョブの開始位置との前後関係）に入っていることを
/// assert で担保する（空振りしない）。
fn restore_mode_to_job_env(job: &str, line: &str) -> String {
    let src = read_release_workflow();
    let publish_at = src.find("\n  publish:\n").expect("publish ジョブがある");
    let head = match job {
        "verify" => "      RELEASE_CRATE: ${{ inputs.crate }}\n      # イシュー #1192 の",
        "publish" => "      RELEASE_CRATE: ${{ inputs.crate }}\n      # イシュー #1192: verify",
        _ => panic!("未知のジョブ: {job}"),
    };
    assert_eq!(src.matches(head).count(), 1, "{job}: 変異点が一意でない");
    let head_at = src.find(head).unwrap();
    assert_eq!(
        head_at > publish_at,
        job == "publish",
        "{job}: 変異点のジョブ"
    );
    // ジョブ env（字下げ 6）の `RELEASE_MODE` 行は現行 release.yml に無い。
    let inserted = format!("      {line}\n");
    // 字下げ 10 のステップ env の行も部分一致するため、直前の改行まで含めて数える。
    let at_line_start = format!("\n{inserted}");
    assert!(
        !src.contains(&at_line_start),
        "{job}: 既にジョブ env にある"
    );
    let restored = head.replacen(
        "      # イシュー",
        &format!("{inserted}      # イシュー"),
        1,
    );
    let mutated = src.replacen(head, &restored, 1);
    assert_ne!(mutated, src, "{job}: 変異が元と異なる");
    assert_eq!(mutated.matches(&at_line_start).count(), 1, "{job}");
    let inserted_at = mutated.find(&at_line_start).unwrap();
    assert_eq!(
        inserted_at > publish_at,
        job == "publish",
        "{job}: 挿入位置"
    );
    mutated
}

#[test]
fn current_workflow_has_release_mode_only_in_sha_guard_steps() {
    // 現行 release.yml: `RELEASE_MODE` は両ジョブの承認 SHA 検証ステップ（定義と参照の 2 件ずつ）にだけあり、
    // ジョブ env には無い（イシュー #3956）。
    let src = read_release_workflow();
    let publish_at = src.find("\n  publish:\n").expect("publish ジョブがある");
    assert_eq!(
        src.matches("RELEASE_MODE").count(),
        EXPECTED_RELEASE_MODE_LINES.len()
    );
    for (job, body) in [
        ("verify", &src[..publish_at]),
        ("publish", &src[publish_at..]),
    ] {
        assert_eq!(body.matches(STEP_SHA).count(), 1, "{job}");
        let start = body.find(STEP_SHA).unwrap();
        let after = start + STEP_SHA.len();
        let end = body[after..]
            .find("\n      - ")
            .map_or(body.len(), |i| after + i + 1);
        assert_eq!(
            body[start..end].matches("RELEASE_MODE").count(),
            2,
            "{job}: 承認 SHA 検証ステップに定義と参照が 1 件ずつ"
        );
        assert_eq!(body.matches("RELEASE_MODE").count(), 2, "{job}");
    }
}

#[test]
fn mutation_restoring_release_mode_to_job_env_is_rejected() {
    // verify・publish 各ジョブの env へ `RELEASE_MODE` を戻す変異。`inputs` 経由は `inputs` の行リスト、
    // 非経由（`inputs` を含まない値・コメント）は `RELEASE_MODE` の行リストが、拒否理由まで照合して拒否する。
    for job in ["verify", "publish"] {
        let mutated = restore_mode_to_job_env(job, MODE_DEFINITION_LINE);
        assert_contract_reason(&mutated, R_INPUTS);
        assert!(inputs_list_check(&mutated).is_err(), "{job}");
        assert!(release_mode_list_check(&mutated).is_err(), "{job}");
        for line in ["RELEASE_MODE: \"publish\"", "# RELEASE_MODE は未使用"] {
            let mutated = restore_mode_to_job_env(job, line);
            inputs_list_check(&mutated).unwrap_or_else(|e| panic!("{job} {line}: {e}"));
            release_version_list_check(&mutated).unwrap_or_else(|e| panic!("{job} {line}: {e}"));
            assert_contract_reason(&mutated, R_MODE);
            assert!(release_mode_list_check(&mutated).is_err(), "{job} {line}");
        }
    }
}

/// `RELEASE_MODE` 行の期待リストだけを単独で照合した結果（`check_contract` の先頭の照合に隠れず、
/// このリストが独立して拒否することを確認するため）。
fn release_mode_list_check(src: &str) -> Result<(), String> {
    check_list(
        "RELEASE_MODE",
        lines_where(src, |l| l.contains("RELEASE_MODE")),
        &EXPECTED_RELEASE_MODE_LINES,
    )
}
