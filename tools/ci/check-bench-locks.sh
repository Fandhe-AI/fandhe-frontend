#!/usr/bin/env bash
# `bench/` 配下の独立ワークスペースの Cargo.lock が、path 依存で参照する
# workspace 内クレートの現行 version と同期しているかを検知する。
#
# 背景: `bench/csr/fandhe` は root の `members = ["crates/*"]` の外にあり、
# root の `--locked` ビルドでは検査されない。workspace 内クレートの version を
# 上げるたびに自身の Cargo.lock が古いまま残り、`cargo metadata --locked` が
# 失敗する構造だった。`--locked` は Cargo.lock を書き換えずに版ずれだけを検知する。
#
# 是正: 出力された manifest に対し
#   cargo metadata --manifest-path <manifest> --format-version 1 > /dev/null
# を実行して Cargo.lock を再生成し、同じ PR にコミットする（path 依存の版だけが動く）。
#
# 呼び出し元: `.github/workflows/ci.yml` の `dep-version-check` ジョブ。
# 運用の正は `bench/PROTOCOL.md` §5。
#
# 使い方: check-bench-locks.sh [<bench-root>]（既定 `bench`、リポジトリルートで実行）
set -euo pipefail

root="${1:-bench}"
found=0
status=0

while IFS= read -r lock; do
  found=1
  manifest="$(dirname "$lock")/Cargo.toml"
  echo "bench-lock-check: manifest=$manifest"
  if ! cargo metadata --locked --manifest-path "$manifest" --format-version 1 > /dev/null; then
    echo "::error file=$lock::bench-lock-check: $lock is out of sync with a path-dependent workspace crate version. Run 'cargo metadata --manifest-path $manifest --format-version 1 > /dev/null' to regenerate it and commit the result (bench/PROTOCOL.md section 5)."
    status=1
  fi
done < <(find "$root" -name Cargo.lock -not -path '*/node_modules/*' | sort)

if [ "$found" -eq 0 ]; then
  echo "::error::bench-lock-check: no Cargo.lock found under $root (check moved or removed?)"
  exit 1
fi
exit "$status"
