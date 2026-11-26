#!/usr/bin/env bash
# release.yml の package・build・verify・publish の 4 ジョブが、設定の検査（release-config-guard.sh）の
# 直後に呼ぶ「rustup の確認と toolchain の同期」の共通実装（イシュー #3943、#3925 の方式）。
#
# 可変参照の action は GITHUB_PATH / GITHUB_ENV 経由で後続の cargo を差し替えられるため、共通 action を
# 使わず runner 標準の rustup を直接呼ぶ。rust-toolchain.toml を単一の正として `rustup show` で同期する。
# rustup が無い runner では導入せず、固定文の環境エラーで止める（fail-closed、ネットワーク導入はしない）。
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
if ! command -v rustup >/dev/null 2>&1 || ! rustup --version >/dev/null 2>&1; then
  echo "::error::environment error: rustup is not available on this runner (not installed or broken). Network installation is intentionally not performed in the release jobs."
  exit 1
fi
rustup show
