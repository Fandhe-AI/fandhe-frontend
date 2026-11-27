#!/usr/bin/env bash
# release.yml の verify ジョブの検査ステップの共通実装（イシュー #3926・#3937・#3940・#3943・#3955）。
# 固定の引数 1 つで 5 つの検査を呼び分ける。入力は step の env（RELEASE_CRATE・RELEASE_VERSION・
# CARGO_TARGET_DIR）から受け取り、失敗は固定文の `::error::` で止める（未検証の入力値を ::error:: 行へ展開しない。
# 展開するのは、version-format を通過した単一行の版だけ）。
#   version-format  「guard: 入力バージョン形式の検証」。単一行の `X.Y.Z[-pre][+build]` 以外を拒否する。
#   cargo-version   「guard: Cargo.toml バージョン一致の検証」。`cargo pkgid` の版と入力の完全一致。
#   published       「guard: crates.io 既公開バージョンの検証」。sparse index に当該版が無いこと。
#   list            「verify: cargo package --list」。公開に含まれるファイル一覧を Step Summary へ書く。
#   dry-run         「verify: cargo publish --dry-run」。パッケージ検証ビルドまでを行う。
# dry-run は依存の build.rs・proc-macro を実行する（ビルドコードを動かす唯一のサブコマンド）ため、
# verify ジョブの最後のステップに置き、後ろに tools/ci のスクリプトを呼ぶステップを置かない
# （ビルドコードは checkout ごとスクリプトを書き換え得る。契約テストが順序を固定する）。
# published の 2 本目の検査（イシュー #3959）は、2xx の本文に対象クレートの版レコード（行頭が
# `{"name":"<RELEASE_CRATE>","vers":"` の行。sparse index の各行はこの順で始まる）が 1 行以上あることを
# `grep -E` で確かめる。`RELEASE_CRATE` は release.yml の `type: choice` の固定の選択肢（英小文字とハイフンだけ）
# なので正規表現のメタ文字を含まず、そのまま埋め込んでよい。この前提が崩れる（選択肢へ `.` などを足す）場合は、
# 固定文字列の行頭判定へ改めること。版の行が途中で切れた本文の検知は対象外。
# sparse index の URL の計算は publish の事後照合（release-publish.sh）と同一で、契約テストが同一性を確かめる。
#
# 前提: 作業ディレクトリはリポジトリルート（承認 SHA の checkout 直下）。本ファイルは `ref: github.sha`
# （`expected_sha` 検証済み）の checkout の一部で、信頼の範囲は同じコミットの release.yml と同じ。
# 本文の全体は workflow_release_expected_sha_contract.rs が固定する。

set -euo pipefail
if [ ! -f Cargo.toml ] || [ ! -d crates ]; then
  echo "::error::run this script from the repository root."
  exit 1
fi
cmd_version_format() {
  export LC_ALL=C
  semver_re='^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?(\+[0-9A-Za-z.-]+)?$'
  if [[ ! "${RELEASE_VERSION}" =~ ${semver_re} ]]; then
    echo "::error::invalid version format (expected X.Y.Z with optional -pre and +build parts on a single line, e.g. 0.1.1)."
    exit 1
  fi
}
cmd_cargo_version() {
  PKGID="$(cargo pkgid -p "${RELEASE_CRATE}" --locked)"
  CARGO_VERSION="${PKGID##*#}"
  CARGO_VERSION="${CARGO_VERSION##*@}"
  if [ "${CARGO_VERSION}" != "${RELEASE_VERSION}" ]; then
    echo "::error::version mismatch: Cargo.toml has '${CARGO_VERSION}' but input version is '${RELEASE_VERSION}'. Update Cargo.toml's version or correct the workflow input."
    exit 1
  fi
}
cmd_published() {
  if ! command -v curl >/dev/null 2>&1; then
    echo "::error::environment error: curl is not available on this runner. Install curl or use a runner image with curl preinstalled."
    exit 1
  fi
  CRATE="${RELEASE_CRATE}"
  LEN=${#CRATE}
  if [ "${LEN}" -le 2 ]; then
    INDEX_PATH="${LEN}/${CRATE}"
  elif [ "${LEN}" -eq 3 ]; then
    INDEX_PATH="3/${CRATE:0:1}/${CRATE}"
  else
    INDEX_PATH="${CRATE:0:2}/${CRATE:2:2}/${CRATE}"
  fi
  URL="https://index.crates.io/${INDEX_PATH}"
  INDEX_BODY_FILE="$(mktemp "${RUNNER_TEMP:-/tmp}/release-index-body.XXXXXX.json")"
  trap 'rm -f "${INDEX_BODY_FILE}"' EXIT
  set +e
  HTTP_STATUS="$(curl -sS -o "${INDEX_BODY_FILE}" -w '%{http_code}' "${URL}")"
  CURL_EXIT=$?
  set -e
  if [ "${CURL_EXIT}" -ne 0 ]; then
    echo "::error::failed to reach crates.io sparse index (${URL}, curl exit=${CURL_EXIT}). Check network reachability to crates.io."
    exit 1
  fi
  if [ "${HTTP_STATUS}" = "404" ]; then
    echo "crate '${RELEASE_CRATE}' is not yet published on crates.io; continuing."
  elif [ "${HTTP_STATUS}" -ge 200 ] 2>/dev/null && [ "${HTTP_STATUS}" -lt 300 ] 2>/dev/null; then
    GREP_EXIT=0
    grep -qF -- "\"vers\":\"${RELEASE_VERSION}\"" "${INDEX_BODY_FILE}" || GREP_EXIT=$?
    if [ "${GREP_EXIT}" -eq 0 ]; then
      echo "::error::version already published: ${RELEASE_CRATE} ${RELEASE_VERSION} already exists on crates.io."
      exit 1
    elif [ "${GREP_EXIT}" -ne 1 ]; then
      echo "::error::failed to search the crates.io sparse index response (grep exit=${GREP_EXIT}). Check that the runner can read the downloaded index file."
      exit 1
    fi
    VERS_EXIT=0
    grep -qE -- "^\{\"name\":\"${RELEASE_CRATE}\",\"vers\":\"" "${INDEX_BODY_FILE}" || VERS_EXIT=$?
    if [ "${VERS_EXIT}" -eq 1 ]; then
      echo "::error::unexpected crates.io sparse index response: no version record for the target crate found in a successful (2xx) response. Check crates.io status and re-run."
      exit 1
    elif [ "${VERS_EXIT}" -ne 0 ]; then
      echo "::error::failed to search the crates.io sparse index response (grep exit=${VERS_EXIT}). Check that the runner can read the downloaded index file."
      exit 1
    fi
    echo "crate '${RELEASE_CRATE}' has published versions, but '${RELEASE_VERSION}' is not among them; continuing."
  else
    echo "::error::unexpected HTTP status from crates.io sparse index (${URL}, status=${HTTP_STATUS})."
    exit 1
  fi
}
cmd_list() {
  {
    echo "## cargo package --list: ${RELEASE_CRATE} ${RELEASE_VERSION}"
    echo '```'
    cargo package --list -p "${RELEASE_CRATE}" --locked
    echo '```'
  } >> "${GITHUB_STEP_SUMMARY}"
}
cmd_dry_run() {
  cargo publish --dry-run -p "${RELEASE_CRATE}" --locked
}
case "${1:-}" in
  version-format) cmd_version_format ;;
  cargo-version) cmd_cargo_version ;;
  published) cmd_published ;;
  list) cmd_list ;;
  dry-run) cmd_dry_run ;;
  *)
    echo "::error::unknown subcommand."
    exit 1
    ;;
esac
