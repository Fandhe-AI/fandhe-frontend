#!/usr/bin/env bash
# release.yml の build ジョブの最後のステップ「build: 展開したパッケージの検証ビルド」の実装（イシュー #3943、
# codex round 8 の P1）。release-package-digest.sh の `extract` が照合・展開・読み取り専用化した木を、
# 固定パスから再計算して 1 件・ディレクトリ・非シンボリックリンクであることを確かめ直し、`cargo build --locked`
# でパッケージ単体としてビルドする（path 依存は crates.io の版へ解決され、同梱の Cargo.lock を使う）。
#
# 本スクリプトは依存の build.rs・proc-macro を実行する（ビルドコードを動かす唯一のスクリプト）ため、
# build ジョブの最後のステップに置き、後ろに tools/ci のスクリプトを呼ぶステップを置かない
# （ビルドコードは checkout ごとスクリプトを書き換え得る。契約テストが順序を固定する）。
# 限界: 読み取り専用の属性は戻せるため、保証は「照合した .crate から展開した木を入力にビルドを始めた」
# ことまでで、ビルド中の改変の防止ではない。
#
# 前提: 作業ディレクトリはリポジトリルート（承認 SHA の checkout 直下）。本ファイルは `ref: github.sha`
# （`expected_sha` 検証済み）の checkout の一部で、信頼の範囲は同じコミットの release.yml と同じ。
# 入力は step の env（RELEASE_CRATE・CARGO_TARGET_DIR）。
# 本文の全体は workflow_release_expected_sha_contract.rs が固定する。

set -euo pipefail
if [ ! -f Cargo.toml ] || [ ! -d crates ]; then
  echo "::error::run this script from the repository root."
  exit 1
fi
extracted=( "${RUNNER_TEMP}/fandhe-frontend-release-extract/${RELEASE_CRATE}-"[0-9]* )
if [ "${#extracted[@]}" -ne 1 ] || [ ! -d "${extracted[0]}" ] || [ -L "${extracted[0]}" ] || [ ! -f "${extracted[0]}/Cargo.toml" ]; then
  echo "::error::expected exactly one extracted package directory for the release crate."
  exit 1
fi
cargo build --locked --manifest-path "${extracted[0]}/Cargo.toml"
