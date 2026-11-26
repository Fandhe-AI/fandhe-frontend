#!/usr/bin/env bash
# release.yml の公開物（.crate）のダイジェストに関する 3 つの手順の共通実装（イシュー #3943）。
# `.crate` の生成（`cargo package --no-verify`）・件数の確認・sha256 の計算を 1 つの関数 `package_crate` に
# まとめ、次の 3 つのサブコマンドが共有する。固定の引数 1 つで呼び分ける。
#   emit    package ジョブの「package: パッケージのダイジェスト」。ダイジェストをジョブ出力
#           （GITHUB_OUTPUT）とログへ書く。値の書き手はこのサブコマンドだけ。
#   extract build ジョブの「build: パッケージのダイジェスト照合と展開」。package ジョブの値と照合した
#           .crate そのものを専用ディレクトリへ展開し、読み取り専用にする。
#   check   publish ジョブの「guard: パッケージのダイジェスト照合」。認証より前に、公開に使う
#           パッケージのダイジェストを package ジョブの値と照合する。事後照合が使う curl・jq・timeout の
#           存在も、公開の前に確かめる。
# `--no-verify` のため展開・ビルドを行わず、build.rs も proc-macro も動かない。展開先が既にある場合は
# 消さずに止める（`rm -rf` は使わない）。ダイジェストは秘密ではないため、不一致時は両方の値を表示する。
# 入力は step の env（RELEASE_CRATE・CARGO_TARGET_DIR・EXPECTED_CRATE_SHA256・GITHUB_OUTPUT）から受け取る。
#
# 前提: 作業ディレクトリはリポジトリルート（承認 SHA の checkout 直下）。本ファイルは `ref: github.sha`
# （`expected_sha` 検証済み）の checkout の一部で、信頼の範囲は同じコミットの release.yml と同じ。
# ビルドコードを実行するステップより後には呼ばない（契約テストが順序を固定する）。
# 本文の全体は workflow_release_expected_sha_contract.rs が固定する。

set -euo pipefail
if [ ! -f Cargo.toml ] || [ ! -d crates ]; then
  echo "::error::run this script from the repository root."
  exit 1
fi
package_crate() {
  cargo package -p "${RELEASE_CRATE}" --locked --no-verify
  crates=( "${CARGO_TARGET_DIR}/package/${RELEASE_CRATE}-"[0-9]*.crate )
  if [ "${#crates[@]}" -ne 1 ] || [ ! -f "${crates[0]}" ]; then
    echo "::error::expected exactly one packaged .crate file for the release crate."
    exit 1
  fi
  crate_sha256="$(sha256sum -- "${crates[0]}" | cut -d ' ' -f 1)"
  if [[ ! "${crate_sha256}" =~ ^[0-9a-f]{64}$ ]]; then
    echo "::error::the computed package digest is not a 64-character lowercase hexadecimal value."
    exit 1
  fi
}
require_expected_digest() {
  if [[ ! "${EXPECTED_CRATE_SHA256}" =~ ^[0-9a-f]{64}$ ]]; then
    echo "::error::the package digest from the package job is missing or malformed."
    exit 1
  fi
}
compare_digest() {
  if [ "${crate_sha256}" != "${EXPECTED_CRATE_SHA256}" ]; then
    echo "::error::package digest mismatch: expected ${EXPECTED_CRATE_SHA256}, actual ${crate_sha256}. The toolchain or Cargo may differ between the jobs."
    exit 1
  fi
}
cmd_emit() {
  package_crate
  echo "crate_sha256=${crate_sha256}" >> "${GITHUB_OUTPUT}"
  echo "release-crate-sha256=${crate_sha256}"
}
cmd_extract() {
  require_expected_digest
  package_crate
  compare_digest
  extract_dir="${RUNNER_TEMP}/fandhe-frontend-release-extract"
  if [ -e "${extract_dir}" ] || [ -L "${extract_dir}" ]; then
    echo "::error::the package extraction directory already exists."
    exit 1
  fi
  mkdir -- "${extract_dir}"
  tar -xzf "${crates[0]}" -C "${extract_dir}"
  extracted=( "${extract_dir}/${RELEASE_CRATE}-"[0-9]* )
  shopt -s nullglob dotglob
  entries=( "${extract_dir}"/* )
  shopt -u nullglob dotglob
  if [ "${#extracted[@]}" -ne 1 ] || [ "${#entries[@]}" -ne 1 ] || [ "${entries[0]}" != "${extracted[0]}" ] || [ ! -d "${extracted[0]}" ] || [ -L "${extracted[0]}" ]; then
    echo "::error::expected exactly one extracted package directory for the release crate."
    exit 1
  fi
  chmod -R a-w "${extract_dir}"
}
cmd_check() {
  if ! command -v curl >/dev/null 2>&1; then
    echo "::error::environment error: curl is not available on this runner. It is required to check the published package digest, so the publish is not started."
    exit 1
  fi
  if ! command -v jq >/dev/null 2>&1; then
    echo "::error::environment error: jq is not available on this runner. It is required to check the published package digest, so the publish is not started."
    exit 1
  fi
  if ! command -v timeout >/dev/null 2>&1; then
    echo "::error::environment error: timeout is not available on this runner. It is required to bound the time of the publish command, so the publish is not started."
    exit 1
  fi
  require_expected_digest
  package_crate
  compare_digest
}
case "${1:-}" in
  emit) cmd_emit ;;
  extract) cmd_extract ;;
  check) cmd_check ;;
  *)
    echo "::error::unknown subcommand."
    exit 1
    ;;
esac
