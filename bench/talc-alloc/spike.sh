#!/usr/bin/env bash
# bench/talc-alloc/spike.sh — talc を global allocator にした fandhe CSR ベンチ wasm の再評価用スパイク。
#
# 役割: 固定 BASE の bench/csr/fandhe を一時ディレクトリへ展開し、dlmalloc 版（無改変）と talc 版
# （talc.patch 等を適用）を同一の一時パスでビルドして bench/.tmp/talc-alloc/fandhe-<variant>/ へ置く。
# SPIKE_TMPDIR を指定すると展開先をそのパスに固定する（配下の work だけを作り直す）。
# 追跡ファイル・root の Cargo.lock・crates/ は一切変更しない（製品コード不変、依存は一時コピー上のみ）。
#
# 使い方:
#   bash bench/talc-alloc/spike.sh build             # 3 variant をビルドし wasm の sha256 を表示
#   bash bench/talc-alloc/spike.sh use <variant>     # bench/csr/dist/fandhe を指定 variant へ差し替え
#   （計測後の復帰）bash bench/csr/fandhe/build.sh   # 通常版へ戻す
# variant: dlmalloc（無改変）| talc（talc::wasm::WasmDynamicTalc）| talc-claim（WasmGrowAndClaim）
#
# 前提: PATH 上に build.sh の pin に合う wasm-bindgen（Cargo.lock 一致）と wasm-opt（bench/wasm-opt-pin.sh）、
# rustup ターゲット wasm32-unknown-unknown、bench/csr の npm ci --ignore-scripts 済み node_modules
# （別の場所にある場合は BENCH_NODE_MODULES で指定）。BENCH_ALLOC_COUNTER=1 は talc 版と排他のため拒否する。
set -euo pipefail

# 計測の起点コミット（実測はこの commit の bench/csr/fandhe に対して行う）。
BASE="c752fb5c20e23e502e245d4eeb9dc5503a6ffe38"
VARIANTS=(dlmalloc talc talc-claim)

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)"
stash_dir="${repo_root}/bench/.tmp/talc-alloc"
dist_dir="${repo_root}/bench/csr/dist"

usage() {
  echo "usage: spike.sh build | spike.sh use <dlmalloc|talc|talc-claim>" >&2
  exit 2
}

valid_variant() {
  local v
  for v in "${VARIANTS[@]}"; do
    [ "$1" = "$v" ] && return 0
  done
  return 1
}

if [ -n "${BENCH_ALLOC_COUNTER:-}" ] && [ "${BENCH_ALLOC_COUNTER}" != "0" ]; then
  echo "error: BENCH_ALLOC_COUNTER is not supported (alloc-counter is exclusive with the talc global allocator)." >&2
  exit 1
fi

build_one() {
  local variant="$1" tmp="$2"
  # 毎回同じパスへ展開し直す（ビルドパスの差が payload へ混ざるのを防ぐ）。
  rm -rf "${tmp:?}/work"
  mkdir -p "${tmp}/work"
  git -C "${repo_root}" archive "${BASE}" crates bench/csr/fandhe bench/wasm-opt-pin.sh bench/wasm-sections.mjs \
    Cargo.toml Cargo.lock rust-toolchain.toml .cargo | tar -x -C "${tmp}/work"
  ln -s "${node_modules}" "${tmp}/work/bench/csr/node_modules"
  # 展開先を独立した repo にする。親の作業ツリー配下だと git apply が対象外パスを黙って飛ばすため。
  git -C "${tmp}/work" init -q
  case "${variant}" in
    dlmalloc) ;;
    talc)
      git -C "${tmp}/work" apply "${script_dir}/talc.patch"
      ;;
    talc-claim)
      git -C "${tmp}/work" apply "${script_dir}/talc.patch"
      git -C "${tmp}/work" apply "${script_dir}/talc-claim.patch"
      grep -q 'WasmGrowAndClaim' "${tmp}/work/bench/csr/fandhe/src/lib.rs" || {
        echo "error: talc-claim.patch was not applied." >&2
        exit 1
      }
      ;;
  esac
  if [ "${variant}" != dlmalloc ] && ! grep -q '^talc = ' "${tmp}/work/bench/csr/fandhe/Cargo.toml"; then
    echo "error: talc.patch was not applied." >&2
    exit 1
  fi
  (cd "${tmp}/work" && env -u CARGO_TARGET_DIR bash bench/csr/fandhe/build.sh)
  local out="${stash_dir}/fandhe-${variant}"
  rm -rf "${out:?}"
  mkdir -p "${out}"
  cp -R "${tmp}/work/bench/csr/dist/fandhe/." "${out}/"
  # 計測時に variant を識別できるよう version へ印を付ける。
  sed -i.bak "s/\"version\":\"\([^\"]*\)\"/\"version\":\"\1+spike-${variant}\"/" "${out}/meta.json"
  rm -f "${out}/meta.json.bak"
  printf '%s  %s\n' "$(shasum -a 256 "${out}/fandhe_bench_bg.wasm" | awk '{print $1}')" "${variant}"
}

case "${1:-}" in
  build)
    node_modules="${BENCH_NODE_MODULES:-${repo_root}/bench/csr/node_modules}"
    if [ ! -x "${node_modules}/.bin/esbuild" ]; then
      echo "error: esbuild not found under ${node_modules}. Run: (cd bench/csr && npm ci --ignore-scripts)" >&2
      exit 1
    fi
    # ln -s のリンク先は相対解決されるため絶対パスへ正規化する。
    node_modules="$(cd -- "${node_modules}" && pwd)"
    if [ -n "${SPIKE_TMPDIR:-}" ]; then
      # 指定ディレクトリ本体は消さず、配下の work だけを再作成する。
      tmp="${SPIKE_TMPDIR}"
      mkdir -p "${tmp}"
    else
      tmp="$(mktemp -d)"
      trap 'rm -rf "${tmp:?}"' EXIT
    fi
    mkdir -p "${stash_dir}"
    for v in "${VARIANTS[@]}"; do
      build_one "${v}" "${tmp}"
    done
    ;;
  use)
    [ "$#" -eq 2 ] || usage
    variant="$2"
    valid_variant "${variant}" || usage
    src="${stash_dir}/fandhe-${variant}"
    if [ ! -d "${src}" ]; then
      echo "error: ${src} not found. Run: bash bench/talc-alloc/spike.sh build" >&2
      exit 1
    fi
    rm -rf "${dist_dir:?}/fandhe"
    mkdir -p "${dist_dir}/fandhe"
    cp -R "${src}/." "${dist_dir}/fandhe/"
    echo "bench/csr/dist/fandhe -> ${variant}"
    ;;
  *)
    usage
    ;;
esac
