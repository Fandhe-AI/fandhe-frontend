#!/usr/bin/env bash
# 実行時点の PR 本文を GitHub API から取得し、第 1 引数のファイルへ書く
# （version-bump-guard の免除判定用、イシュー #4125）。
# 入力は env の PR_NUMBER / GITHUB_REPOSITORY / GH_TOKEN のみ。取得失敗は
# payload の本文へ戻さず fail-closed（exit 1）にする。空本文は免除なしの正常系。
# 本文・API 応答・gh の stderr はログへ出さない（件数とハッシュのみ）。
set -euo pipefail

fail() {
  echo "environment error: $1" >&2
  echo "::error::fetch-pr-body failed: $1. Re-run the job after fixing the cause; the stale event payload is intentionally not used."
  exit 1
}

out="${1:-}"
[ -n "${out}" ] || fail "output path argument is missing"
command -v gh >/dev/null 2>&1 || fail "gh command not found"
command -v jq >/dev/null 2>&1 || fail "jq command not found"
case "${PR_NUMBER:-}" in
  '' | *[!0-9]* | 0*) fail "PR_NUMBER is not a positive integer" ;;
esac
[ -n "${GITHUB_REPOSITORY:-}" ] || fail "GITHUB_REPOSITORY is not set"

json="$(mktemp)"
tmp="$(mktemp)"
trap 'rm -f "${json}" "${tmp}"' EXIT

gh api "repos/${GITHUB_REPOSITORY}/pulls/${PR_NUMBER}" >"${json}" 2>/dev/null \
  || fail "GitHub API request for the pull request failed"
jq -e 'type == "object" and has("body")' "${json}" >/dev/null 2>&1 \
  || fail "GitHub API response has no body field"
jq -j '.body // ""' "${json}" >"${tmp}" 2>/dev/null \
  || fail "could not extract the pull request body"

mv "${tmp}" "${out}"
bytes="$(wc -c <"${out}" | tr -d ' ')"
if command -v sha256sum >/dev/null 2>&1; then
  sum="$(sha256sum "${out}" | cut -d' ' -f1)"
else
  sum="$(shasum -a 256 "${out}" | cut -d' ' -f1)"
fi
echo "version-bump-guard: pr-body source=api pr=${PR_NUMBER} bytes=${bytes} sha256=${sum}"
