#!/usr/bin/env bash
# release.yml の publish ジョブの最後のステップ「publish: cargo publish と公開物のダイジェストの事後照合」の
# 実装（イシュー #3943、codex round 8・10・12 の P1）。`cargo publish` と、公開物の sha256 の sparse index の
# cksum との事後照合を 1 つの手順にまとめる（別のステップに分けると、公開の失敗で照合がスキップされ、
# 公開されたかどうかも分からないまま残る）。
#
# トークン: 短期トークン（CARGO_REGISTRY_TOKEN）は step の env からだけ受け取り、引数には出さず、`set -x` を
# 使わない。トークンを持つ間に動くのは、存在確認・URL の計算・mktemp と、timeout が起動する `cargo publish`
# だけで、その直後（curl・jq を呼ぶ前）に `unset CARGO_REGISTRY_TOKEN` で環境から消す。
# 公開の上限: coreutils の timeout で 600 秒（止まらなければ 30 秒後に KILL）。終了コードは保持され、
# どの終了コードでも事後照合へ進む。exit 0 は cksum が一致し、かつ `cargo publish` が 0 で終わったときだけ。
# 版が index に現れないまま再試行の上限（15 回・20 秒間隔）に達したら、公開結果は未確認である旨の固定文で失敗する。
# sparse index の URL の計算は verify の既公開検証（release-verify.sh の published）と同一で、契約テストが
# 同一性を確かめる。
# 事後照合の jq は `-s` で全行を配列にし、対象版のレコードを数える（codex round 16 の P1）。コマンド置換は末尾の
# 改行を落とすため、行ごとの出力では「先頭が期待値・末尾が空文字列」の重複が期待値だけに見える。0 件は空（再試行）、
# ちょうど 1 件で cksum が 64 桁の小文字 16 進なら値、それ以外は `invalid` を出し、下の形式検査が固定文で失敗させる。
# regex の `test` は oniguruma 無しの jq に依存するため使わない。
#
# 前提: 作業ディレクトリはリポジトリルート。入力は step の env（RELEASE_CRATE・RELEASE_VERSION・
# EXPECTED_CRATE_SHA256・CARGO_REGISTRY_TOKEN・CARGO_TARGET_DIR）。承認 SHA の checkout の一部で、
# 信頼の範囲は同じコミットの release.yml と同じ。publish ジョブにビルドコードを実行するステップは無い。
# 本文の全体は workflow_release_expected_sha_contract.rs が固定する。

set -euo pipefail
if [ ! -f Cargo.toml ] || [ ! -d crates ]; then
  echo "::error::run this script from the repository root."
  exit 1
fi
if ! command -v curl >/dev/null 2>&1; then
  echo "::error::environment error: curl is not available on this runner. The published package digest cannot be checked, so the publish is not started."
  exit 1
fi
if ! command -v jq >/dev/null 2>&1; then
  echo "::error::environment error: jq is not available on this runner. The published package digest cannot be checked, so the publish is not started."
  exit 1
fi
if ! command -v timeout >/dev/null 2>&1; then
  echo "::error::environment error: timeout is not available on this runner. The publish command cannot be bounded in time, so the publish is not started."
  exit 1
fi
if [[ ! "${EXPECTED_CRATE_SHA256}" =~ ^[0-9a-f]{64}$ ]]; then
  echo "::error::the package digest from the package job is missing or malformed."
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
INDEX_BODY_FILE="$(mktemp "${RUNNER_TEMP:?}/release-published-index.XXXXXX.json")"
trap 'rm -f "${INDEX_BODY_FILE}"' EXIT
if timeout --kill-after=30s 600s cargo publish -p "${RELEASE_CRATE}" --locked --no-verify; then
  publish_rc=0
else
  publish_rc=$?
fi
unset CARGO_REGISTRY_TOKEN
published_cksum=""
attempt=1
while [ "${attempt}" -le 15 ]; do
  if curl --fail --silent --show-error --connect-timeout 10 --max-time 30 -o "${INDEX_BODY_FILE}" "${URL}"; then
    if ! published_cksum="$(jq -rs --arg v "${RELEASE_VERSION}" '[.[] | select(.vers == $v)] | if length == 0 then "" elif length == 1 and (.[0].cksum | type) == "string" and (.[0].cksum | length) == 64 and (.[0].cksum | explode | all(.[]; (. >= 48 and . <= 57) or (. >= 97 and . <= 102))) then .[0].cksum else "invalid" end' "${INDEX_BODY_FILE}")"; then
      published_cksum=""
    fi
    if [ -n "${published_cksum}" ]; then
      break
    fi
  fi
  if [ "${attempt}" -lt 15 ]; then
    sleep 20 || true
  fi
  attempt=$((attempt + 1))
done
if [ -z "${published_cksum}" ]; then
  if [ "${publish_rc}" -ne 0 ]; then
    echo "::error::cargo publish failed, and the published version did not appear in the crates.io sparse index within the retry limit. The publish result is unconfirmed: the upload may or may not have been accepted. The crate owner must check crates.io and the sparse index before publishing this version again or yanking it."
  else
    echo "::error::cargo publish exited with status 0, but the published version did not appear in the crates.io sparse index within the retry limit. The publish result is unconfirmed. The crate owner must check crates.io and the sparse index and decide whether to yank this version."
  fi
  exit 1
fi
if [[ ! "${published_cksum}" =~ ^[0-9a-f]{64}$ ]]; then
  echo "::error::the crates.io sparse index does not have exactly one 64-character lowercase hexadecimal cksum for this version. The publish cannot be undone; the crate owner must decide whether to yank this version."
  exit 1
fi
if [ "${published_cksum}" != "${EXPECTED_CRATE_SHA256}" ]; then
  echo "expected-crate-sha256=${EXPECTED_CRATE_SHA256}"
  echo "published-index-cksum=${published_cksum}"
  echo "::error::published package digest mismatch: the crates.io index cksum for this version differs from the package job digest. The publish cannot be undone; the crate owner must decide whether to yank this version."
  exit 1
fi
echo "release-published-cksum=${published_cksum}"
if [ "${publish_rc}" -ne 0 ]; then
  echo "::error::cargo publish failed, but the crates.io sparse index has this version with the verified cksum. The package is published as verified; do not publish this version again, and check the cargo publish log for the cause."
  exit 1
fi
