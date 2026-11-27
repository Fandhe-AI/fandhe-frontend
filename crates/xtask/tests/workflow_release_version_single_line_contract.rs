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
//! (2b) イシュー #3940: `RELEASE_VERSION` の定義行（`env` の `RELEASE_VERSION: ...`）が、使う 5 ステップ
//! （verify の形式検証・Cargo.toml 一致・既公開検証・`cargo package --list` と、publish の公開と事後照合のステップ
//! 〔codex round 8・round 10 の P1〕）の `env:` 直下にだけ、この順で 1 件ずつ
//! あること。行リストの照合は「定義を隣接ステップ間で移しても行の並びが変わらない」変異（形式検証の定義を
//! 先頭の承認 SHA 検証ステップへ移す、`env` から同じステップの `run` 本文の先頭へ移す等）を見逃すため、
//! 定義行ごとに帰属ステップ名・直前のインデント 8 のキーが `env:` であること・生の行が字下げ 10 であることを
//! 照合する。ジョブ env・ワークフロー直下 env の定義は字下げが合わず fail-closed で拒否される。
//! (3) 検証スクリプトの実ファイル（`tools/ci/release-verify.sh version-format`）を bash で実行して挙動を確認する
//! （(2) の検証ステップ全文は、実ファイルのスクリプトを `run: |` の本文へ展開した形で照合する）。変異テストは、
//! 本文を変えたテスト側の文字列を同じ検査へ渡して挙動の検査が落ちることを確かめる。
//! (4) イシュー #3937・#3955: 既公開版の照合（`GREP_EXIT=0` の行から、`fi` の次の行 = 継続時の `echo` まで）を
//! release.yml から抜き出して bash で実行し、sparse index のフィクスチャ本文に対する停止・継続を確認する
//! （実ネットワークには出ない）。`grep -qF` の終了コードは 0 = 一致（停止）、1 = 不一致（継続）、
//! 2 以上 = 環境エラー（読めない・存在しない本文ファイル等。停止）で、(a) 実物の grep に存在しないパスを
//! 渡す実行テストと、(b) `grep` を終了コード 2・3・137 で返すシェル関数の代役に差し替える実行テストで
//! 環境エラーの停止（終了コード 1・標準出力が終了コード入りの固定文と完全一致・継続しない）を確認する
//! （存在しないパスもディレクトリも grep は 2 を返すため、2 以外の失敗は代役でしか確認できない）。`-F` を外す・終了コードを無視する・環境エラーの分岐を消す等の変異は、
//! 拒否理由（外れたケース名）まで照合する。環境エラーの分岐は `RELEASE_VERSION` を含まない行なので
//! 行リストでは守れず、実行テストが唯一の拒否経路になる。
//!
//! **リストは意図的に完全一致**であり、release.yml の該当行（コメント含む）を変えたら
//! 本ファイルを更新する。`RELEASE_MODE` は 4 ジョブ（package・build・verify・publish）とも承認 SHA 検証ステップの env にだけ定義し、
//! ジョブ env には置かない（イシュー #3956。使うステップが無い）。
//! package・build ジョブは `RELEASE_VERSION` を持たない（イシュー #3939・#3943。使うステップが無い）。
//! publish ジョブは公開と事後照合のステップ（最後のステップ）の env にだけ持ち、`cargo publish` の直後に
//! トークンを `unset` した後ろで、sparse index から当該版の行を選ぶ jq の引数としてだけ使う（codex round 8 の
//! P1）。codex round 10 の P1 で公開と事後照合を 1 つのステップにまとめたため、イシュー #3939 の「トークンを
//! 扱うステップは版を持たない」は成り立たなくなり、「版の使用は `unset` より後ろの jq の引数 1 行だけ」
//! （`workflow_release_expected_sha_contract.rs` の `check_published_digest` が固定）へ置き換えた。値は同じ run の verify が
//! 形式検証済みで、publish は verify の成功を前提にする。ジョブ env・ほかのステップ env への
//! 再追加や `run` での参照は、`EXPECTED_INPUTS_LINES` / `EXPECTED_RELEASE_VERSION_LINES` /
//! `EXPECTED_RELEASE_MODE_LINES` の更新を伴わない限り拒否される（検証ステップの追加もここで見直す）。
//! verify ジョブでは `RELEASE_VERSION` をジョブ env に置かず、使う 4 ステップのステップ env にだけ定義する
//! （イシュー #3940）。形式検証より前の 3 ステップ（承認 SHA 検証・Checkout・Setup Rust toolchain）へは
//! 未検証の値が渡らず、その 3 ステップの env へ定義を足す変更は (1)(2b) で拒否される。イシュー #3943 の
//! ダイジェスト照合と展開・検証ビルドの 2 ステップは build ジョブにあり、`RELEASE_VERSION` を持たない。
//! 検知の対象外: 検証より前の既存ステップへ、上の語を含まない処理（`env` の一括出力等）を足す変更。
//! （前段のステップは全文照合しない。`RELEASE_VERSION` の名前を使わない経路は閉世界の行照合の範囲外。）
//! 検知の対象外（行ベースの限界）: YAML として無効な形（例: `run: |` の直後へ字下げ 8 の `env:` と定義を
//! 挿入した形）や、仕様に反する字下げの複数行引用符。外部 YAML パーサは使わないため、有効な YAML の範囲の
//! 変異だけを閉世界で拒否する。
//! 外部 YAML パーサは使わない（xtask 外部依存ゼロ）。bash を起動できなければ
//! スキップせず失敗とする（`workflow_release_expected_sha_contract.rs` の先例どおり）。

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[path = "support/release_scripts.rs"]
mod release_scripts;
use std::sync::atomic::{AtomicUsize, Ordering};

/// `inputs`（大文字小文字不問）を含む行の期待リスト（trim 済み、ファイル順）。
///
/// `RELEASE_MODE` の定義行は承認 SHA 検証ステップの env（package・build・verify・publish 各 1 件）にだけある。
/// ジョブ env には置かない（使うステップが無い、イシュー #3956）。
const EXPECTED_INPUTS_LINES: [&str; 24] = [
    r###"inputs:"###,
    r###"group: release-${{ inputs.crate }}"###,
    // package ジョブ（イシュー #3943。ダイジェストを確定する。`RELEASE_VERSION` は持たない）。
    r###"name: "package: cargo package --no-verify (${{ inputs.crate }})""###,
    r###"RELEASE_CRATE: ${{ inputs.crate }}"###,
    // package ジョブの承認 SHA 検証ステップ env の定義（ジョブ env には無い、#3956）。
    MODE_DEFINITION_LINE,
    r###"RELEASE_EXPECTED_SHA: ${{ inputs.expected_sha }}"###,
    // build ジョブ（codex round 8 の P1。照合済みパッケージの検証ビルド。`RELEASE_VERSION` は持たない）。
    r###"name: "build: 照合済みパッケージの検証ビルド (${{ inputs.crate }})""###,
    r###"RELEASE_CRATE: ${{ inputs.crate }}"###,
    // build ジョブの承認 SHA 検証ステップ env の定義（ジョブ env には無い、#3956）。
    MODE_DEFINITION_LINE,
    r###"RELEASE_EXPECTED_SHA: ${{ inputs.expected_sha }}"###,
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
    r###"name: "publish: cargo publish (${{ inputs.crate }})（環境 crates-io-release）""###,
    r###"if: ${{ inputs.mode == 'publish' }}"###,
    r###"RELEASE_CRATE: ${{ inputs.crate }}"###,
    // publish ジョブの承認 SHA 検証ステップ env の定義（ジョブ env には無い、#3956）。
    MODE_DEFINITION_LINE,
    r###"RELEASE_EXPECTED_SHA: ${{ inputs.expected_sha }}"###,
    // publish の公開と事後照合のステップ env の定義（codex round 8・round 10 の P1）。
    r###"RELEASE_VERSION: ${{ inputs.version }}"###,
];

/// `RELEASE_MODE` の定義行（trim 済み）。承認 SHA 検証ステップの env にだけある（#3956）。
/// `EXPECTED_INPUTS_LINES` と `EXPECTED_RELEASE_MODE_LINES` で共有する。
const MODE_DEFINITION_LINE: &str = r###"RELEASE_MODE: ${{ inputs.mode }}"###;

/// `RELEASE_MODE` を含む行の期待リスト（trim 済み、ファイル順。コメント行も含む）。使うのは各ジョブの
/// 承認 SHA 検証ステップだけで、定義（そのステップの env）と参照（`run`）が package・build・verify・publish に
/// 1 組ずつある。
/// `inputs` を使わない形（`RELEASE_MODE: "publish"` 等）でジョブ env へ戻す変異は `inputs` の行リストを
/// 通り抜けるため、この名前の行そのものを閉世界で照合する（イシュー #3956）。
/// ステップ env の式・字下げ・`env:` 直下であることは `workflow_release_expected_sha_contract.rs` が固定する。
const EXPECTED_RELEASE_MODE_LINES: [&str; 8] = [
    MODE_DEFINITION_LINE,
    r###"if [ "${RELEASE_MODE}" = "publish" ] && [ -z "${RELEASE_EXPECTED_SHA}" ]; then"###,
    MODE_DEFINITION_LINE,
    r###"if [ "${RELEASE_MODE}" = "publish" ] && [ -z "${RELEASE_EXPECTED_SHA}" ]; then"###,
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

/// `RELEASE_VERSION` を含む行の期待リスト。verify ジョブの 4 ステップの env 定義・検証・検証後の使用と、
/// publish ジョブの公開と事後照合のステップ（codex round 8・round 10 の P1）の env 定義・jq の引数の 2 行を含む。
/// publish のほかのステップは持たない。公開と事後照合のステップはトークンも持つ（round 10 でまとめたため。
/// イシュー #3939 の「トークンを扱うステップは版を持たない」の代わりに、版の使用はトークンの `unset` より後ろの
/// jq の引数 1 行だけに限る）。
/// 順序により、検証ステップより前でこの名前を含む行が増えた場合も拒否される。
const EXPECTED_RELEASE_VERSION_LINES: [&str; 13] = [
    r###"RELEASE_VERSION: ${{ inputs.version }}"###,
    r###"if [[ ! "${RELEASE_VERSION}" =~ ${semver_re} ]]; then"###,
    r###"RELEASE_VERSION: ${{ inputs.version }}"###,
    r###"if [ "${CARGO_VERSION}" != "${RELEASE_VERSION}" ]; then"###,
    r###"echo "::error::version mismatch: Cargo.toml has '${CARGO_VERSION}' but input version is '${RELEASE_VERSION}'. Update Cargo.toml's version or correct the workflow input.""###,
    r###"RELEASE_VERSION: ${{ inputs.version }}"###,
    r###"grep -qF -- "\"vers\":\"${RELEASE_VERSION}\"" "${INDEX_BODY_FILE}" || GREP_EXIT=$?"###,
    r###"echo "::error::version already published: ${RELEASE_CRATE} ${RELEASE_VERSION} already exists on crates.io.""###,
    r###"echo "crate '${RELEASE_CRATE}' has published versions, but '${RELEASE_VERSION}' is not among them; continuing.""###,
    r###"RELEASE_VERSION: ${{ inputs.version }}"###,
    r###"echo "## cargo package --list: ${RELEASE_CRATE} ${RELEASE_VERSION}""###,
    // publish の公開と事後照合のステップ（codex round 8・round 10 の P1）。
    r###"RELEASE_VERSION: ${{ inputs.version }}"###,
    r###"if ! published_cksum="$(jq -rs --arg v "${RELEASE_VERSION}" '[.[] | select(.vers == $v)] | if length == 0 then "" elif length == 1 and (.[0].cksum | type) == "string" and (.[0].cksum | length) == 64 and (.[0].cksum | explode | all(.[]; (. >= 48 and . <= 57) or (. >= 97 and . <= 102))) then .[0].cksum else "invalid" end' "${INDEX_BODY_FILE}")"; then"###,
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

/// スクリプト展開済みの release.yml（実ファイルの `run: bash tools/ci/...` を `tools/ci/` の実ファイルから
/// `run: |` の本文へ展開したもの。展開の定義は `support/release_scripts.rs`）。行リスト・ステップ全文の照合は
/// 展開済みの本文に対して行う。
fn read_release_workflow() -> String {
    release_scripts::read_expanded_workflow()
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
/// publish の公開と事後照合のステップ（codex round 8・round 10 の P1）。
const STEP_POSTCHECK: &str =
    "      - name: \"publish: cargo publish と公開物のダイジェストの事後照合\"\n";
/// 定義行を持つ 5 ステップの見出し行（使う順。改行付き）。契約検査と変異テストで共有する。
const DEFINING_STEPS: [&str; 5] = [
    STEP_FORMAT,
    STEP_CARGO,
    STEP_PUBLISHED,
    STEP_PACKAGE,
    STEP_POSTCHECK,
];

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
        &[
            // イシュー #3943・codex round 8 の P1: build は package ジョブが確定したダイジェストを受け取る
            // （verify は package の値を使わず、`needs` を持たない）。
            "needs: package",
            // build の照合・展開ステップが package の出力を受ける 1 行。
            "EXPECTED_CRATE_SHA256: ${{ needs.package.outputs.crate_sha256 }}",
            // publish は build・verify の両方の成功を前提にし、ダイジェストは package の出力から受ける。
            "needs: [package, build, verify]",
            // publish の公開前の照合と、公開後の事後照合。
            "EXPECTED_CRATE_SHA256: ${{ needs.package.outputs.crate_sha256 }}",
            "EXPECTED_CRATE_SHA256: ${{ needs.package.outputs.crate_sha256 }}",
        ],
    )?;
    let compact: String = lower(src).split_whitespace().collect();
    if let Some(t) = FORBIDDEN_TERMS.iter().find(|t| compact.contains(**t)) {
        return Err(format!("禁止語 `{t}` が release.yml にある"));
    }
    check_guard_step_once(src)
}

/// `run_script` へ渡す `script` の代わりに、`tools/ci/release-verify.sh version-format` の実ファイルを実行する印。
const REAL_SCRIPT_FILE: &str = "<tools/ci/release-verify.sh version-format>";

/// 検証スクリプトを bash で実行し、(終了コード, stdout + stderr) を返す。
/// 環境は `PATH` と、`version` が `Some` のときの `RELEASE_VERSION` のみ。`None` は定義が欠けた状態。
fn run_script(script: &str, version: Option<&str>) -> Result<(i32, String), String> {
    let mut cmd = Command::new("bash");
    if script == REAL_SCRIPT_FILE {
        // 実ファイル `tools/ci/release-verify.sh` をリポジトリルートで `version-format` として実行する
        // （テスト側の定数ではなく、release.yml が呼ぶスクリプトそのもの）。
        let root = release_scripts::repo_root();
        cmd.arg(root.join("tools/ci/release-verify.sh"))
            .arg("version-format")
            .current_dir(&root);
    } else {
        cmd.arg("-c").arg(script);
    }
    cmd.env_clear()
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
    let (code, out) = run_script(REAL_SCRIPT_FILE, None).unwrap_or_else(|e| panic!("{e}"));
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
    // 実ファイルのスクリプトを実行して挙動を確認する（`GUARD_SCRIPT` は展開後の本文の固定内容で、
    // `check_guard_step_once` が実ファイルとの一致を確かめる）。
    check_behavior(REAL_SCRIPT_FILE).unwrap_or_else(|e| panic!("{e}"));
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

/// release.yml のジョブの並び（イシュー #3943 で package を、codex round 8 の P1 で build を verify の前に追加）。
const JOB_ORDER: [&str; 4] = ["package", "build", "verify", "publish"];

/// ジョブ `job` の範囲（見出し行 `\n  <job>:\n` の改行の位置から、次のジョブ見出しの改行の位置
/// またはファイル末尾まで）。見出しが 1 件でない・並びが `JOB_ORDER` と違う場合は panic。
fn job_bounds(src: &str, job: &str) -> (usize, usize) {
    let heads: Vec<usize> = JOB_ORDER
        .iter()
        .map(|j| {
            let h = format!("\n  {j}:\n");
            assert_eq!(src.matches(&h).count(), 1, "{j} ジョブの見出し");
            src.find(&h).unwrap()
        })
        .collect();
    assert!(heads.windows(2).all(|w| w[0] < w[1]), "ジョブの並び");
    let i = JOB_ORDER
        .iter()
        .position(|j| *j == job)
        .unwrap_or_else(|| panic!("未知のジョブ: {job}"));
    (heads[i], heads.get(i + 1).copied().unwrap_or(src.len()))
}

/// verify ジョブ（公開と事後照合のステップ `STEP_POSTCHECK` だけは publish ジョブ）内で `name_line` の見出しを持つ
/// ステップの範囲（見出し行の先頭から、次のステップ見出しの直前まで。`src` 上の位置）。見出しが 1 件でなければ
/// panic。package・build ジョブにも同名のステップ（承認 SHA 検証・Checkout・Setup）があるため、範囲はジョブに限る。
fn step_range(src: &str, name_line: &str) -> (usize, usize) {
    let job = if name_line == STEP_POSTCHECK {
        "publish"
    } else {
        "verify"
    };
    let (job_at, job_end) = job_bounds(src, job);
    let body = &src[job_at..job_end];
    assert_eq!(body.matches(name_line).count(), 1, "{name_line}");
    let start = body.find(name_line).unwrap();
    let after = start + name_line.len();
    let end = body[after..]
        .find("\n      - ")
        .map_or(body.len(), |i| after + i + 1);
    (job_at + start, job_at + end)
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
fn definitions_belong_to_exactly_the_five_steps_in_the_workflow() {
    // 現行 release.yml: 5 ステップ（verify の 4 ステップと publish の公開と事後照合）の env にだけ定義があり、
    // ジョブ env・package・build には無い。publish では公開と事後照合のステップの外に無い。
    let src = read_release_workflow();
    check_definition_owners(&src).unwrap_or_else(|e| panic!("{e}"));
    for job in ["package", "build"] {
        let (start, end) = job_bounds(&src, job);
        assert!(!src[start..end].contains("RELEASE_VERSION"), "{job}");
    }
    let (p_start, p_end) = job_bounds(&src, "publish");
    let (s_start, s_end) = step_range(&src, STEP_POSTCHECK);
    assert!(p_start < s_start && s_end <= p_end);
    assert!(
        !src[p_start..s_start].contains("RELEASE_VERSION"),
        "publish の事後照合より前"
    );
    assert!(
        !src[s_end..p_end].contains("RELEASE_VERSION"),
        "publish の事後照合より後ろ"
    );
    assert_eq!(
        src[s_start..s_end].matches("RELEASE_VERSION").count(),
        2,
        "定義と jq の引数"
    );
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
    // (b) 残り 4 ステップ（Cargo.toml 一致・既公開検証・package --list・publish の事後照合）のそれぞれから
    // 定義を外す。
    let src = read_release_workflow();
    for step in [STEP_CARGO, STEP_PUBLISHED, STEP_PACKAGE, STEP_POSTCHECK] {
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
    // 定義を `env` から同じステップの `run` 本文の先頭へ移す（式インジェクションの形）。5 ステップとも、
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
    // 空行・コメントを挟んだ形も同じ規則で拒否される。形式検証を含む 5 ステップすべてで確認する。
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
    let tail = "            echo \"::error::unexpected HTTP status from crates.io sparse index (${URL}, status=${HTTP_STATUS}).\"\n            exit 1\n          fi\n";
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
fn mutation_adding_release_version_to_package_job_is_rejected() {
    // package ジョブ（イシュー #3943）と build ジョブ（codex round 8 の P1）は `RELEASE_VERSION` を使わない。
    // ジョブ env・cargo を呼ぶステップ env へ足す変異を、`inputs` 経由・非経由の両方で拒否する。
    let src = read_release_workflow();
    for (job, head, label) in [
        (
            "package",
            "      RELEASE_CRATE: ${{ inputs.crate }}\n    steps:\n",
            "ジョブ env",
        ),
        (
            "package",
            "          CARGO_TARGET_DIR: ${{ runner.temp }}/fandhe-frontend-release-package-target\n",
            "ステップ env",
        ),
        (
            "build",
            "      RELEASE_CRATE: ${{ inputs.crate }}\n    steps:\n",
            "ジョブ env",
        ),
        (
            "build",
            "          CARGO_TARGET_DIR: ${{ runner.temp }}/fandhe-frontend-release-verify-build-target\n",
            "ステップ env",
        ),
    ] {
        let (start, end) = job_bounds(&src, job);
        assert_eq!(src[start..end].matches(head).count(), 1, "{job} {label}");
        let at = start + src[start..end].find(head).unwrap();
        let indent = if label == "ジョブ env" { 6 } else { 10 };
        let first = head.split_inclusive('\n').next().unwrap();
        for value in ["${{ inputs.version }}", "\"0.0.0\""] {
            let line = format!("{}RELEASE_VERSION: {value}\n", " ".repeat(indent));
            let mutated = format!(
                "{}{}{}",
                &src[..at],
                head.replacen(first, &format!("{first}{line}"), 1),
                &src[at + head.len()..]
            );
            assert_ne!(mutated, src);
            assert!(check_contract(&mutated).is_err(), "{job} {label} {value}");
        }
    }
}

#[test]
fn mutation_restoring_release_version_to_publish_job_env_is_rejected() {
    // publish ジョブの env へ `RELEASE_VERSION` を戻す変異。`inputs` 経由・非経由の両方で、
    // 拒否理由（どの照合で落ちたか）まで確認する。
    let head = "      id-token: write\n    env:\n";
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
    // 公開と事後照合のステップ（codex round 10 の P1 でまとめたステップ）は版を env の 1 行で持つ。
    // (1) publish のほかのステップ（認証より前のダイジェスト照合）の env へ足す変異、(2) 公開と事後照合の
    // ステップの env へ 2 行目を足す変異（式・リテラル）を拒否する。
    let digest_head = "        env:\n          EXPECTED_CRATE_SHA256: ${{ needs.package.outputs.crate_sha256 }}\n          CARGO_TARGET_DIR: ${{ runner.temp }}/fandhe-frontend-release-target\n";
    let src = read_release_workflow();
    let (p_start, p_end) = job_bounds(&src, "publish");
    assert_eq!(src.matches(digest_head).count(), 1);
    let at = src.find(digest_head).unwrap();
    assert!(p_start < at && at < p_end, "変異点は publish ジョブ内");
    let (s_start, _) = step_range(&src, STEP_POSTCHECK);
    assert!(at < s_start, "変異点は公開と事後照合のステップより前");
    let via_inputs = digest_head.replacen(
        "        env:\n",
        "        env:\n          RELEASE_VERSION: ${{ inputs.version }}\n",
        1,
    );
    let err = rejection_reason(digest_head, &via_inputs);
    assert!(err.starts_with(R_INPUTS), "{err}");
    let literal = digest_head.replacen(
        "        env:\n",
        "        env:\n          RELEASE_VERSION: \"0.0.0\"\n",
        1,
    );
    let err = rejection_reason(digest_head, &literal);
    assert!(err.starts_with(R_VERSION), "{err}");
    // 公開と事後照合のステップの env への 2 行目（重複・リテラル）。
    let token = "          CARGO_REGISTRY_TOKEN: ${{ steps.auth.outputs.token }}\n";
    assert_eq!(src.matches(token).count(), 1);
    for (dup, reason) in [
        (
            "          RELEASE_VERSION: ${{ inputs.version }}\n",
            R_INPUTS,
        ),
        ("          RELEASE_VERSION: \"0.0.0\"\n", R_VERSION),
    ] {
        let err = rejection_reason(token, &format!("{dup}{token}"));
        assert!(err.starts_with(reason), "{dup}: {err}");
    }
}

#[test]
fn mutation_using_version_in_publish_requires_list_update() {
    // 公開と事後照合のステップの `run` で、トークンを持つ間（`cargo publish` より前）に `RELEASE_VERSION` を
    // 参照する変異（env にあっても、行の存在で拒否される）。
    let from = "          if timeout --kill-after=30s 600s cargo publish -p \"${RELEASE_CRATE}\" --locked --no-verify; then\n";
    let err = rejection_reason(
        from,
        &format!("          echo \"${{RELEASE_VERSION}}\"\n{from}"),
    );
    assert!(err.starts_with(R_VERSION), "{err}");
}

#[test]
fn mutation_removing_publish_needs_is_rejected() {
    assert_rejected("    needs: [package, build, verify]\n", "");
    // build・verify の成功を前提にしない形・ダイジェストの出所を verify へ戻す形も拒否する
    // （イシュー #3943・codex round 8 の P1）。
    assert_rejected(
        "    needs: [package, build, verify]\n",
        "    needs: package\n",
    );
    assert_rejected(
        "    needs: [package, build, verify]\n",
        "    needs: [verify]\n",
    );
    assert_rejected(
        "    needs: [package, build, verify]\n",
        "    needs: [package, verify]\n",
    );
    assert_rejected(
        "    needs: [package, build, verify]\n",
        "    needs: [package, build]\n",
    );
    assert_rejected("    needs: package\n", "");
    // verify に `needs` を戻す形（package の値を verify で使う旧構成）も拒否する。
    assert_rejected(
        "    name: \"verify: guards + cargo publish --dry-run (${{ inputs.crate }})\"\n",
        "    name: \"verify: guards + cargo publish --dry-run (${{ inputs.crate }})\"\n    needs: package\n",
    );
    assert_rejected(
        "${{ needs.package.outputs.crate_sha256 }}",
        "${{ needs.verify.outputs.crate_sha256 }}",
    );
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
// イシュー #3937: 既公開版の照合（固定文字列）の挙動検査
// ---------------------------------------------------------------------------

/// 既公開版チェックの開始行（grep の終了コードを入れる変数の初期化。trim 後に前方一致）。
const PUBLISHED_CHECK_START: &str = "GREP_EXIT=0";

/// release.yml の既公開版チェック（`GREP_EXIT=0` の行から、2 つ目の `fi` の次の行
/// = 継続時のメッセージ `echo` まで。2 本の grep 行・終了コードの分岐 5 つを含む）を抜き出す。
/// 開始行が 0 件または複数件、あるいは `fi` と続く行が無い場合は Err。
fn extract_published_check(src: &str) -> Result<String, String> {
    let lines: Vec<&str> = src.lines().collect();
    let starts: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.trim_start().starts_with(PUBLISHED_CHECK_START))
        .map(|(i, _)| i)
        .collect();
    if starts.len() != 1 {
        return Err(format!(
            "既公開版の照合の開始行（`{PUBLISHED_CHECK_START}`）がちょうど 1 件ではない（{} 件）",
            starts.len()
        ));
    }
    let start = starts[0];
    // 照合は入れ子の無い 2 本の `if` / `elif` 連鎖（(1) 対象版の照合、(2) 版の行が 1 つも無い応答の検知。
    // イシュー #3959）で、どちらも `fi` で閉じる。2 本目の `fi` までを抜き出す（新しい検査が抜き出しの外へ
    // 出て検査されない状態を作らない）。
    let end = lines[start..]
        .iter()
        .enumerate()
        .filter(|(_, l)| l.trim() == "fi")
        .map(|(i, _)| i)
        .nth(1)
        .ok_or("照合の後ろに 2 つ目の `fi` が無い")?;
    // 2 つ目の `fi` の次の行（継続時の `echo`）まで含める。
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
    run_published_check_with_body(block, &index_body(published), version)
}

/// `run_published_check` の本文直指定版（版の行を持たない本文・「版の行」に似た行を持つ本文の検査用）。
fn run_published_check_with_body(
    block: &str,
    body: &str,
    version: &str,
) -> Result<(i32, String), String> {
    let path = unique_index_path()?;
    // 同名の既存ファイルやリンクがあれば、上書きせず失敗する。
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| format!("フィクスチャ作成失敗: {e}"))?;
    let fixture = IndexFixture(path);
    file.write_all(body.as_bytes())
        .map_err(|e| format!("フィクスチャ書込失敗: {e}"))?;
    drop(file);
    let (code, stdout, stderr) = run_block_with_index_path(block, "", version, &fixture.0)?;
    Ok((code, format!("{stdout}{stderr}")))
}

/// 配置は Cargo の一時領域に固定する（`.claude/rules/ci.md`、#637）。プロセス内で一意なパスを返す
/// （ファイルは作らない）。
fn unique_index_path() -> Result<PathBuf, String> {
    static SEQ: AtomicUsize = AtomicUsize::new(0);
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    std::fs::create_dir_all(dir).map_err(|e| format!("一時領域の作成失敗: {e}"))?;
    Ok(dir.join(format!(
        "release-index-{}-{}.json",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    )))
}

/// 抜き出した照合ブロックを、`INDEX_BODY_FILE` に `index_path` を渡して bash 実行する
/// （(終了コード, stdout, stderr)）。パスが読めない・存在しない場合の挙動検査にも使う。
/// grep 自身の診断（stderr）と release.yml の `::error::` 行（stdout）を区別して照合できるよう分けて返す。
/// `prelude` は `set -euo pipefail` の直後・ブロックの前に置くシェル断片（空なら実物の grep を使う。
/// `grep() { return N; }` のような関数の代役で、grep の終了コードを指定して差し替える用途）。
fn run_block_with_index_path(
    block: &str,
    prelude: &str,
    version: &str,
    index_path: &Path,
) -> Result<(i32, String, String), String> {
    let script = format!("set -euo pipefail\n{prelude}{block}\necho CONTINUED\n");
    let out = Command::new("bash")
        .arg("-c")
        .arg(&script)
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("RELEASE_CRATE", "demo-crate")
        .env("RELEASE_VERSION", version)
        .env("INDEX_BODY_FILE", index_path)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("bash を起動できない（スキップせず失敗とする）: {e}"))?;
    let code = out.status.code().ok_or("bash がシグナルで終了した")?;
    Ok((
        code,
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    ))
}

/// (ケース名, index に公開済みの版, 入力版, 停止するべきか)。
/// 変異テストは「最初に外れたケース名」を照合するため、並び順に意味がある（先頭側のケースを動かさない）。
/// ケース名は失敗の拒否理由として表示し、変異テストが「どの照合で落ちたか」を特定する。
const PUBLISHED_CHECK_CASES: [(&str, &[&str], &str, bool); 13] = [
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
];

/// イシュー #3959: HTTP 2xx で、対象クレートの版レコード（行頭が `{"name":"<crate>","vers":"` の行）を
/// 1 行も含まない本文（名前, 本文, 入力版）。いずれも環境エラーで停止する（継続しない）。
/// 空の本文・版の行を持たない本文・`"vers":"` に似ているが一致しない本文・`"vers":"` を含むが
/// 行頭の対象クレートのレコードではない本文（codex の指摘: エラー応答の入れ子、別クレート、行頭でない位置）を含む。
/// 順序は変異テストの「最初に外れるケース名」に効く。
const NO_VERSION_LINE_BODIES: [(&str, &str, &str); 11] = [
    ("empty-index-body", "", "1.0.0"),
    ("newline-only-body", "\n", "1.0.0"),
    ("name-only-body", "{\"name\":\"demo-crate\"}\n", "1.0.0"),
    (
        "vers-prefix-lookalike-body",
        "{\"versions\":\"1.0.0\"}\n",
        "1.0.0",
    ),
    ("vers-non-string-body", "{\"vers\":1}\n", "1.0.0"),
    (
        "name-vers-prefix-lookalike-body",
        "{\"name\":\"demo-crate\",\"versions\":\"1.0.0\"}\n",
        "1.0.0",
    ),
    (
        "name-vers-non-string-body",
        "{\"name\":\"demo-crate\",\"vers\":null}\n",
        "1.0.0",
    ),
    (
        "nested-error-body",
        "{\"error\":{\"vers\":\"1.0.0\"}}\n",
        "2.0.0",
    ),
    (
        "other-crate-body",
        "{\"name\":\"other-crate\",\"vers\":\"1.0.0\",\"deps\":[]}\n",
        "2.0.0",
    ),
    (
        "leading-space-body",
        " {\"name\":\"demo-crate\",\"vers\":\"1.0.0\",\"deps\":[]}\n",
        "2.0.0",
    ),
    (
        "leading-char-body",
        "x{\"name\":\"demo-crate\",\"vers\":\"1.0.0\",\"deps\":[]}\n",
        "2.0.0",
    ),
];

/// 版の行が 1 つも無い応答で停止するときの標準出力の全文（固定文。本文・URL・ステータスを展開しない）。
const NO_VERSION_LINE_STDOUT: &str = "::error::unexpected crates.io sparse index response: no version record for the target crate found in a successful (2xx) response. Check crates.io status and re-run.\n";

/// 環境エラー停止のケース名（拒否理由の先頭に `[名前]` として出る）。
const ENV_ERROR_CASE: &str = "unreadable-index-file";
/// grep が終了コード `exit` で失敗したときの、環境エラー停止時の標準出力の全文。
/// release.yml の環境エラー文と完全一致で照合する（外部由来の文字列を後ろへ足す変異も拒否する）。
/// 期待値の唯一の定義であり、実物の grep のケースと関数の代役のケースが共有する。
fn env_error_stdout(exit: i32) -> String {
    format!(
        "::error::failed to search the crates.io sparse index response (grep exit={exit}). Check that the runner can read the downloaded index file.\n"
    )
}

/// 関数の代役で grep を差し替えて確かめる終了コード。実物の grep が返さない 3 と、
/// シグナル終了（128 + 9）を表す 137 を含め、「2 だけを環境エラーとする」狭め方を拒否する。
const SHIMMED_GREP_EXITS: [i32; 3] = [2, 3, 137];

/// 代役ケースの名前（拒否理由の先頭に `[名前]` として出る）。
fn shim_case_name(exit: i32) -> String {
    format!("grep-exit-{exit}")
}

/// 2 本目の grep（版の行の有無）を代役で失敗させるケースの名前。
fn vers_shim_case_name(exit: i32) -> String {
    format!("vers-grep-exit-{exit}")
}

/// 環境エラー停止の検査 1 件: 終了コード 1、標準出力が `env_error_stdout(expected_exit)` と完全一致、
/// 「継続」の印が無いこと。拒否理由は、継続した場合（誤継続）と、停止したが出力が違う場合
/// （メッセージ不一致）で分ける。
fn check_env_error_stop(
    block: &str,
    case: &str,
    prelude: &str,
    index_path: &Path,
    expected_exit: i32,
) -> Result<(), String> {
    let (code, stdout, stderr) = run_block_with_index_path(block, prelude, "1.0.0", index_path)?;
    if code == 0 || stdout.contains("CONTINUED") {
        return Err(format!(
            "[{case}] grep の失敗で環境エラー停止しない（誤継続）: code={code} stdout={stdout:?} stderr={stderr:?}"
        ));
    }
    if code != 1 || stdout != env_error_stdout(expected_exit) {
        return Err(format!(
            "[{case}] 環境エラーの終了コードまたはメッセージが不一致（メッセージ不一致）: code={code} stdout={stdout:?} stderr={stderr:?}"
        ));
    }
    Ok(())
}

/// 環境エラーで停止することの確認。(1) 本文ファイルが存在しない（実物の grep が終了コード 2、BSD・GNU 共通）、
/// (2) grep を `SHIMMED_GREP_EXITS` の終了コードで返す関数に差し替える（2 以外の失敗も停止すること）。
/// 存在しないパスは権限に依存せず、root 実行でも同じ結果になる。(1) を先に実行する。
fn check_grep_failures_stop(block: &str) -> Result<(), String> {
    let path = unique_index_path()?;
    if path.exists() {
        return Err(format!(
            "[{ENV_ERROR_CASE}] 前提のパスが既に存在する: {path:?}"
        ));
    }
    check_env_error_stop(block, ENV_ERROR_CASE, "", &path, 2)?;
    for exit in SHIMMED_GREP_EXITS {
        // 1 本目（対象版の完全一致の検索）だけを失敗させ、2 本目（版の行の有無）は 0（版の行あり）を返す。
        // 2 本目も失敗する代役にすると、1 本目の環境エラー分岐が欠けても 2 本目が同じ文言で停止して
        // 見分けが付かなくなるため、片方ずつ失敗させる。
        let prelude = format!(
            "grep() {{ case \"$*\" in *'\"vers\":\"1.0.0\"'*) return {exit} ;; *) return 0 ;; esac; }}\n"
        );
        check_env_error_stop(block, &shim_case_name(exit), &prelude, &path, exit)?;
    }
    // イシュー #3959: 2 本目の grep（版の行の有無）が失敗した場合も同じ系統の環境エラーで停止すること。
    // 1 本目（対象版の完全一致の検索。引数に `"vers":"1.0.0"` を含む）は 1（不一致）を返して通し、
    // それ以外の呼び出し（2 本目）だけを失敗させる。
    for exit in SHIMMED_GREP_EXITS {
        let prelude = format!(
            "grep() {{ case \"$*\" in *'\"vers\":\"1.0.0\"'*) return 1 ;; *) return {exit} ;; esac; }}\n"
        );
        check_env_error_stop(block, &vers_shim_case_name(exit), &prelude, &path, exit)?;
    }
    Ok(())
}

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
    for (name, body, version) in NO_VERSION_LINE_BODIES {
        let (code, out) = run_published_check_with_body(block, body, version)?;
        if code == 0 || out.contains("CONTINUED") || out.contains("continuing") {
            return Err(format!(
                "[{name}] 版の行が無い応答で停止しない（誤継続）: code={code} out={out:?}"
            ));
        }
        if code != 1 || out != NO_VERSION_LINE_STDOUT {
            return Err(format!(
                "[{name}] 版の行が無い応答の停止の終了コードまたはメッセージが不一致（メッセージ不一致）: code={code} out={out:?}"
            ));
        }
    }
    check_grep_failures_stop(block)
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
        .find(|l| l.trim_start().starts_with(PUBLISHED_CHECK_START))
        .expect("開始行がある");
    let removed = src.replacen(line, "            true", 1);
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

/// 抜き出したブロックの `from` の n 番目（0 始まり）の出現だけを `to` へ置き換える。
/// 実際に変異していること（元と異なる）まで確かめる。
fn replace_nth(block: &str, from: &str, to: &str, n: usize) -> String {
    let at = block
        .match_indices(from)
        .nth(n)
        .map(|(i, _)| i)
        .unwrap_or_else(|| panic!("変異対象が {n} 番目に見つからない: {from}"));
    let mutated = format!("{}{to}{}", &block[..at], &block[at + from.len()..]);
    assert_ne!(mutated, block, "変異が空振りしている: {from}");
    mutated
}

#[test]
fn mutation_removing_env_error_branch_is_rejected_by_unreadable_case() {
    // 環境エラーの分岐（`elif` から `fi` の手前まで）を消すと、存在しない本文ファイルで継続してしまう。
    // この分岐は `RELEASE_VERSION` を含まないため行リストでは拒否されず、実行テストだけが拒否経路になる。
    let src = read_release_workflow();
    let block = extract_published_check(&src).unwrap_or_else(|e| panic!("{e}"));
    let lines: Vec<&str> = block.lines().collect();
    let elif_at = lines
        .iter()
        .position(|l| l.trim_start().starts_with("elif "))
        .expect("環境エラーの分岐がある");
    let fi_at = lines
        .iter()
        .position(|l| l.trim() == "fi")
        .expect("fi がある");
    let mut kept: Vec<&str> = lines[..elif_at].to_vec();
    kept.extend(&lines[fi_at..]);
    let mutated = kept.join("\n");
    assert_ne!(mutated, block);
    let err = check_published_behavior(&mutated).expect_err("環境エラーの分岐が無い照合は落ちる");
    assert!(
        err.starts_with(&format!("[{}]", shim_case_name(2))) && err.contains("誤継続"),
        "{err}"
    );
    // 行リストは通る（実行テストが唯一の経路であることの確認）。
    let full = src.replacen(&block, &mutated, 1);
    assert_ne!(full, src);
    assert!(check_contract(&full).is_ok());
}

#[test]
fn mutation_env_error_branch_continuing_is_rejected_by_unreadable_case() {
    // 環境エラーの分岐が `exit 1` ではなく継続する、または条件が 2 以上を拾わない変異。
    let block = extract_published_check(&read_release_workflow()).unwrap_or_else(|e| panic!("{e}"));
    // ブロック内の `exit 1` は 2 つ（既公開の停止、環境エラーの停止）。2 番目だけを落とす。
    let continuing = replace_nth(&block, "exit 1", "true", 1);
    // 実物の grep のケースでは、継続した先の 2 本目の検査が同じ文言で停止するため文言が二重になる
    // （メッセージ不一致）。1 本目だけを失敗させる代役のケースでは継続する（誤継続）。
    let err = check_published_behavior(&continuing).expect_err("継続する環境エラー分岐は落ちる");
    assert!(
        err.starts_with(&format!("[{ENV_ERROR_CASE}]")) && err.contains("メッセージ不一致"),
        "{err}"
    );
    for to in [r#"-gt 100"#, r#"-eq 99"#] {
        let narrowed = replace_nth(&block, "-ne 1", to, 0);
        // 実物の grep のケース（存在しないパス）は 2 本目の検査が同じ文言で停止して通るため、
        // 1 本目だけを失敗させる代役のケースが拒否する。
        let err = check_published_behavior(&narrowed).expect_err("2 以上を拾わない分岐は落ちる");
        assert!(
            err.starts_with(&format!("[{}]", shim_case_name(2))) && err.contains("誤継続"),
            "{to}: {err}"
        );
    }
}

#[test]
fn mutation_ignoring_grep_exit_code_is_rejected() {
    // grep の終了コードを無視する変異は、実行テストと行リストの双方で拒否される。
    let src = read_release_workflow();
    let block = extract_published_check(&src).unwrap_or_else(|e| panic!("{e}"));
    let tail = "|| GREP_EXIT=$?";
    // (置換後, 実行テストで最初に外れるケース名の先頭, 理由)
    let cases = [
        // 常に一致扱い（0 のまま）: 不一致のケースで誤停止する。
        ("|| true", "[dot-is-not-wildcard]".to_string(), "誤停止"),
        // 0 と 1 は正しく扱うが、2 以上を 1（不一致）へ丸める: 読めない本文ファイルで誤継続する。
        (
            "|| GREP_EXIT=1",
            format!("[{}]", shim_case_name(2)),
            "誤継続",
        ),
        // `set -e` で grep の 1 が即時終了させる（取り込み自体を消す）: 不一致のケースで誤停止する。
        ("", "[dot-is-not-wildcard]".to_string(), "誤停止"),
    ];
    for (to, case, why) in cases {
        let mutated = replace_nth(&block, tail, to, 0);
        let err = check_published_behavior(&mutated).expect_err("終了コードを無視する照合は落ちる");
        assert!(err.starts_with(&case) && err.contains(why), "{to:?}: {err}");
        // grep 行は `RELEASE_VERSION` を含むので、行リストも拒否する。
        let full = src.replacen(&block, &mutated, 1);
        assert_ne!(full, src);
        let err = check_contract(&full).expect_err("行リストも拒否する");
        assert!(
            err.starts_with("RELEASE_VERSION の行が期待リストと一致しない"),
            "{to:?}: {err}"
        );
    }
}

#[test]
fn mutation_env_error_message_deviations_are_rejected() {
    // 環境エラー文へ外部由来の文字列を足す・既公開の文言へすり替える変異は、メッセージ不一致で落ちる
    // （行リストの対象外の行でも、標準出力の完全一致が拒否する）。
    let block = extract_published_check(&read_release_workflow()).unwrap_or_else(|e| panic!("{e}"));
    let case = format!("[{ENV_ERROR_CASE}]");
    let expanded = replace_nth(
        &block,
        "index file.\"",
        "index file: ${INDEX_BODY_FILE}\"",
        0,
    );
    let err =
        check_published_behavior(&expanded).expect_err("文末へ展開を足した環境エラー文は落ちる");
    assert!(
        err.starts_with(&case) && err.contains("メッセージ不一致"),
        "{err}"
    );
    let hijacked = replace_nth(&block, "-eq 0", "-ne 1", 0);
    let err = check_published_behavior(&hijacked)
        .expect_err("環境エラーを既公開として停止する変異は落ちる");
    assert!(
        err.starts_with(&case) && err.contains("メッセージ不一致"),
        "{err}"
    );
}

#[test]
fn mutation_narrowing_env_error_condition_is_rejected_by_shimmed_grep_cases() {
    // 環境エラーの条件を一部の終了コードだけに狭める変異は、関数の代役で grep を差し替えるケースが拒否する
    // （実物の grep の存在しないパスは 2 しか返さないため、`-eq 2` のような狭め方は代役でしか落ちない）。
    // (置換後の条件, 最初に外れるケース名, 理由)。実物の grep のケースが先に実行される点に注意する。
    let block = extract_published_check(&read_release_workflow()).unwrap_or_else(|e| panic!("{e}"));
    let from = "-ne 1";
    let cases = [
        // 2 だけを環境エラーとする（3・137 は継続扱い）。実物の 2 は通り、代役 3 で落ちる。
        ("-eq 2", shim_case_name(3)),
        // 3 だけを環境エラーとする。実物の 2 が継続扱いになり、実物のケースで落ちる。
        ("-eq 3", shim_case_name(2)),
        // 2 以上 128 未満だけ環境エラーとする（シグナル終了 137 は継続扱い）。
        ("-ge 2 ] && [ \"${GREP_EXIT}\" -lt 128", shim_case_name(137)),
    ];
    for (to, case) in cases {
        let narrowed = replace_nth(&block, from, to, 0);
        let err = check_published_behavior(&narrowed).expect_err("条件を狭めた分岐は落ちる");
        assert!(
            err.starts_with(&format!("[{case}]")) && err.contains("誤継続"),
            "{to}: {err}"
        );
    }
}

/// 抜き出したブロックから、2 本目の検査（`VERS_EXIT=0` から 2 本目の `fi` まで）の行範囲を返す。
fn vers_check_range(block: &str) -> (usize, usize) {
    let lines: Vec<&str> = block.lines().collect();
    let start = lines
        .iter()
        .position(|l| l.trim_start().starts_with("VERS_EXIT=0"))
        .expect("版の行の検査がある");
    let end = start
        + lines[start..]
            .iter()
            .position(|l| l.trim() == "fi")
            .expect("版の行の検査の fi がある");
    (start, end)
}

#[test]
fn mutation_removing_no_version_line_check_is_rejected() {
    // イシュー #3959: 版の行の検査をブロックごと消すと、空の本文で継続してしまう。
    let block = extract_published_check(&read_release_workflow()).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        block.contains("VERS_EXIT=0"),
        "抜き出しに新しい検査が含まれる"
    );
    let (start, end) = vers_check_range(&block);
    let lines: Vec<&str> = block.lines().collect();
    let mut kept: Vec<&str> = lines[..start].to_vec();
    kept.extend(&lines[end + 1..]);
    let mutated = kept.join("\n");
    assert_ne!(mutated, block);
    let err = check_published_behavior(&mutated).expect_err("版の行の検査が無い照合は落ちる");
    assert!(
        err.starts_with("[empty-index-body]") && err.contains("誤継続"),
        "{err}"
    );
}

#[test]
fn mutation_no_version_line_stop_and_env_error_continuing_are_rejected() {
    let block = extract_published_check(&read_release_workflow()).unwrap_or_else(|e| panic!("{e}"));
    // ブロック内の `exit 1` は 4 つ（0: 既公開の停止、1: 1 本目の環境エラー、2: 版の行なしの停止、
    // 3: 2 本目の環境エラー）。
    let continuing = replace_nth(&block, "exit 1", "true", 2);
    let err = check_published_behavior(&continuing).expect_err("継続する版の行なし分岐は落ちる");
    assert!(
        err.starts_with("[empty-index-body]") && err.contains("誤継続"),
        "{err}"
    );
    let continuing = replace_nth(&block, "exit 1", "true", 3);
    let err =
        check_published_behavior(&continuing).expect_err("継続する 2 本目の環境エラーは落ちる");
    assert!(
        err.starts_with(&format!("[{}]", vers_shim_case_name(2))) && err.contains("誤継続"),
        "{err}"
    );
}

#[test]
fn mutation_changing_no_version_line_search_string_is_rejected() {
    // 検索文字列を変える（縮める・別の語へ替える）・条件をずらす変異の拒否（拒否理由のケース名まで照合）。
    let block = extract_published_check(&read_release_workflow()).unwrap_or_else(|e| panic!("{e}"));
    let from = r##""^\{\"name\":\"${RELEASE_CRATE}\",\"vers\":\"""##;
    assert!(block.contains(from), "変異対象が見つからない");
    // (置換後, 最初に外れるケース名)
    let cases = [
        // 行頭の `^` を外す。
        (
            r##""\{\"name\":\"${RELEASE_CRATE}\",\"vers\":\"""##,
            "leading-space-body",
        ),
        // クレート名の部分を外す・任意の名前にする。
        (
            r##""^\{\"name\":\"[a-z-]*\",\"vers\":\"""##,
            "other-crate-body",
        ),
        (r##""^\{\"name\":\"""##, "name-only-body"),
        // 旧実装（本文中のどこかの `"vers":"`）へ戻す。
        (r##"'"vers":"'"##, "nested-error-body"),
        // 末尾を縮める。
        (
            r##""^\{\"name\":\"${RELEASE_CRATE}\",\"vers\"""##,
            "name-vers-non-string-body",
        ),
        (
            r##""^\{\"name\":\"${RELEASE_CRATE}\",\"vers""##,
            "name-vers-prefix-lookalike-body",
        ),
        // 別の語へ替える。
        (r##"'"zzz":"'"##, "dot-is-not-wildcard"),
    ];
    for (to, case) in cases {
        let err = check_published_behavior(&block.replacen(from, to, 1))
            .expect_err("検索文字列を変えた照合は落ちる");
        assert!(err.starts_with(&format!("[{case}]")), "{to}: {err}");
    }
    // 版の行なしの条件（`-eq 1`）をずらすと、停止文が環境エラー文へすり替わり不一致で落ちる。
    let shifted = replace_nth(
        &block,
        r#""${VERS_EXIT}" -eq 1"#,
        r#""${VERS_EXIT}" -eq 99"#,
        0,
    );
    let err = check_published_behavior(&shifted).expect_err("条件をずらした照合は落ちる");
    assert!(
        err.starts_with("[empty-index-body]") && err.contains("メッセージ不一致"),
        "{err}"
    );
    // 環境エラーの条件を 2 以上だけに狭める変異は、2 本目の代役ケースで落ちる。
    for (to, case) in [
        ("-eq 2", vers_shim_case_name(3)),
        ("-eq 3", vers_shim_case_name(2)),
    ] {
        let narrowed = replace_nth(
            &block,
            r#""${VERS_EXIT}" -ne 0"#,
            &format!(r#""${{VERS_EXIT}}" {to}"#),
            0,
        );
        let err = check_published_behavior(&narrowed).expect_err("条件を狭めた分岐は落ちる");
        assert!(
            err.starts_with(&format!("[{case}]")) && err.contains("誤継続"),
            "{to}: {err}"
        );
    }
}

/// `RELEASE_MODE` の行を `job` の env（`RELEASE_CRATE` の直後）へ戻した release.yml を返す。
/// 変異が元と異なり、挿入行がそのジョブの範囲（publish ジョブの開始位置との前後関係）に入っていることを
/// assert で担保する（空振りしない）。
fn restore_mode_to_job_env(job: &str, line: &str) -> String {
    let src = read_release_workflow();
    let (job_start, job_end) = job_bounds(&src, job);
    // package・build のジョブ env は同じ形のため、変異点はジョブの範囲内で一意に探す。
    let head = match job {
        "package" | "build" => "      RELEASE_CRATE: ${{ inputs.crate }}\n    steps:\n",
        "verify" => "      RELEASE_CRATE: ${{ inputs.crate }}\n      # イシュー #1192 の",
        "publish" => "      RELEASE_CRATE: ${{ inputs.crate }}\n      # イシュー #1192: verify",
        _ => panic!("未知のジョブ: {job}"),
    };
    let body = &src[job_start..job_end];
    assert_eq!(body.matches(head).count(), 1, "{job}: 変異点が一意でない");
    let head_at = job_start + body.find(head).unwrap();
    assert!(
        job_start < head_at && head_at < job_end,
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
    let crate_line = "      RELEASE_CRATE: ${{ inputs.crate }}\n";
    let restored = head.replacen(crate_line, &format!("{crate_line}{inserted}"), 1);
    let mutated = format!(
        "{}{restored}{}",
        &src[..head_at],
        &src[head_at + head.len()..]
    );
    assert_ne!(mutated, src, "{job}: 変異が元と異なる");
    assert_eq!(mutated.matches(&at_line_start).count(), 1, "{job}");
    let inserted_at = mutated.find(&at_line_start).unwrap();
    let (m_start, m_end) = job_bounds(&mutated, job);
    assert!(
        m_start < inserted_at && inserted_at < m_end,
        "{job}: 挿入位置"
    );
    mutated
}

#[test]
fn current_workflow_has_release_mode_only_in_sha_guard_steps() {
    // 現行 release.yml: `RELEASE_MODE` は 4 ジョブの承認 SHA 検証ステップ（定義と参照の 2 件ずつ）にだけあり、
    // ジョブ env には無い（イシュー #3956）。
    let src = read_release_workflow();
    assert_eq!(
        src.matches("RELEASE_MODE").count(),
        EXPECTED_RELEASE_MODE_LINES.len()
    );
    for job in JOB_ORDER {
        let (start, end) = job_bounds(&src, job);
        let body = &src[start..end];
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
    // package・build・verify・publish 各ジョブの env へ `RELEASE_MODE` を戻す変異。`inputs` 経由は `inputs` の行リスト、
    // 非経由（`inputs` を含まない値・コメント）は `RELEASE_MODE` の行リストが、拒否理由まで照合して拒否する。
    for job in JOB_ORDER {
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
