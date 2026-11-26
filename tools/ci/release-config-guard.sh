#!/usr/bin/env bash
# release.yml の package・build・verify・publish の 4 ジョブが、checkout の直後かつ
# rustup の起動より前に呼ぶ「Cargo と rustup の設定の検査」の共通実装（イシュー #3943）。
#
# 目的: 後続の `rustup show` と `cargo package` / `cargo publish` が読む
# `rust-toolchain.toml`・`.cargo/config.toml` を、`rustc-wrapper`・`runner`・`[source]`・
# `credential-provider`・`path` 指定のツールチェーン等による外部プロセスの実行や
# 送出先の差し替えから守る。sha256 の固定値の照合、シンボリックリンクとレガシー設定の拒否、
# `crates/` 配下の設定の不在を、bash と coreutils（sha256sum・cut・find）だけで検査する。
# cargo・rustup・ネットワークは使わない。違反は固定文の `::error::` で止める（fail-closed）。
#
# 前提: 作業ディレクトリはリポジトリルート（承認 SHA の checkout 直下）。本ファイルは
# `ref: github.sha`（`expected_sha` 検証済み）の checkout の一部であり、信頼の範囲は
# 従来 YAML に直書きしていたガード（同じコミットの release.yml）と同じ。
# 固定値は契約テスト（release_cargo_config_contract.rs）が実ファイルの sha256 と突き合わせ、
# 本ファイルの全文は workflow_release_expected_sha_contract.rs が固定する。

set -euo pipefail
if [ ! -f Cargo.toml ] || [ ! -d crates ]; then
  echo "::error::run this script from the repository root."
  exit 1
fi
expected_cargo_config_sha256="9ae4080dbb9da2fadf01a73b18999176e03985758beec0a5b65e3fc85ae45cca"
expected_toolchain_sha256="e5cc0545f232bde807bd9394c2433322d1cd2cf42b060ceab2ac7329bc9cdaa2"
if [ -L .cargo ] || [ ! -d .cargo ]; then
  echo "::error::.cargo must be a regular directory, not a symbolic link."
  exit 1
fi
for f in .cargo/config.toml rust-toolchain.toml; do
  if [ -L "${f}" ] || [ ! -f "${f}" ]; then
    echo "::error::a pinned Cargo or rustup configuration file is missing or is not a regular file."
    exit 1
  fi
done
if [ -e .cargo/config ] || [ -L .cargo/config ] || [ -e rust-toolchain ] || [ -L rust-toolchain ]; then
  echo "::error::a legacy Cargo or rustup configuration file exists."
  exit 1
fi
if [ -L crates ] || [ ! -d crates ]; then
  echo "::error::crates must be a regular directory, not a symbolic link."
  exit 1
fi
nested="$(find -P crates \( -name rust-toolchain -o -name rust-toolchain.toml -o -name .cargo \) -print -quit)"
if [ -n "${nested}" ]; then
  echo "::error::a Cargo or rustup configuration exists under crates/."
  exit 1
fi
actual_cargo_config_sha256="$(sha256sum -- .cargo/config.toml | cut -d ' ' -f 1)"
actual_toolchain_sha256="$(sha256sum -- rust-toolchain.toml | cut -d ' ' -f 1)"
if [ "${actual_cargo_config_sha256}" != "${expected_cargo_config_sha256}" ]; then
  echo "::error::.cargo/config.toml does not match the pinned digest."
  exit 1
fi
if [ "${actual_toolchain_sha256}" != "${expected_toolchain_sha256}" ]; then
  echo "::error::rust-toolchain.toml does not match the pinned digest."
  exit 1
fi
