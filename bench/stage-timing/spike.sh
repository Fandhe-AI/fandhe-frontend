#!/usr/bin/env bash
# bench/stage-timing/spike.sh — CSR の create/update/clear を段階別に測る計測専用スパイク（製品コード不変）。
#
# 役割: 固定 BASE の crates と bench/csr/fandhe を一時ディレクトリへ展開し、base（無改変）と
# timed（stage-timing.patch で区間マークを足したもの）を同一パスでビルドして bench/.tmp/stage-timing/ へ置く。
# 追跡ファイル・root の Cargo.lock・crates/ は変更しない。
#
# 使い方:
#   bash bench/stage-timing/spike.sh build        # base と timed をビルドし wasm・glue・bootstrap の sha256 を表示
#   bash bench/stage-timing/spike.sh use base     # bench/csr/dist/fandhe を base へ差し替え（run_csr.mjs 用）
#   （計測後の復帰）bash bench/csr/fandhe/build.sh
#
# 前提: build.sh の pin に合う wasm-bindgen と wasm-opt、rustup ターゲット wasm32-unknown-unknown、
# bench/csr の npm ci --ignore-scripts 済み node_modules（別の場所は BENCH_NODE_MODULES で指定）。
set -euo pipefail

BASE="5d754984c92350894d207cee4d0f4e8a17e1c8e4"
VARIANTS=(base timed)

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)"
stash_dir="${repo_root}/bench/.tmp/stage-timing"
dist_dir="${repo_root}/bench/csr/dist"

usage() {
  echo "usage: spike.sh build | spike.sh use base" >&2
  exit 2
}

if [ -n "${BENCH_ALLOC_COUNTER:-}" ] && [ "${BENCH_ALLOC_COUNTER}" != "0" ]; then
  echo "error: BENCH_ALLOC_COUNTER is not supported (counting allocator distorts timings)." >&2
  exit 1
fi

sha() { shasum -a 256 "$1" | awk '{print $1}'; }

build_one() {
  local variant="$1" tmp="$2"
  # 毎回同じパスへ展開し直す（ビルドパスの差が payload へ混ざるのを防ぐ）。
  rm -rf "${tmp:?}/work"
  mkdir -p "${tmp}/work"
  git -C "${repo_root}" archive "${BASE}" crates bench/csr/fandhe bench/wasm-opt-pin.sh bench/wasm-sections.mjs \
    Cargo.toml Cargo.lock rust-toolchain.toml .cargo | tar -x -C "${tmp}/work"
  ln -s "${node_modules}" "${tmp}/work/bench/csr/node_modules"
  # 展開先を独立した repo にする（親の作業ツリー配下だと git apply が対象外パスを黙って飛ばす）。
  git -C "${tmp}/work" init -q
  if [ "${variant}" = timed ]; then
    git -C "${tmp}/work" apply "${script_dir}/stage-timing.patch"
    [ -f "${tmp}/work/crates/wasm-client/src/stage_mark.rs" ] || { echo "error: patch was not applied." >&2; exit 1; }
  fi
  (cd "${tmp}/work" && env -u CARGO_TARGET_DIR bash bench/csr/fandhe/build.sh)
  local out="${stash_dir}/fandhe-${variant}"
  rm -rf "${out:?}"
  mkdir -p "${out}"
  cp -R "${tmp}/work/bench/csr/dist/fandhe/." "${out}/"
  # 計測時に構成を識別できるよう version へ印を付ける。
  sed -i.bak "s/\"version\":\"\([^\"]*\)\"/\"version\":\"\1+spike-${variant}\"/" "${out}/meta.json"
  rm -f "${out}/meta.json.bak"
  printf '%s  %s wasm\n' "$(sha "${out}/fandhe_bench_bg.wasm")" "${variant}"
  printf '%s  %s glue\n' "$(sha "${out}/fandhe_bench.js")" "${variant}"
  printf '%s  %s bootstrap\n' "$(sha "${out}/bootstrap.js")" "${variant}"
}

case "${1:-}" in
  build)
    node_modules="${BENCH_NODE_MODULES:-${repo_root}/bench/csr/node_modules}"
    if [ ! -x "${node_modules}/.bin/esbuild" ]; then
      echo "error: esbuild not found under ${node_modules}. Run: (cd bench/csr && npm ci --ignore-scripts)" >&2
      exit 1
    fi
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
    # timed の glue は __fwStage.mark の呼び出しを持ち、base は持たない。持たなければパッチが効いていない。
    grep -q '__fwStage' "${stash_dir}/fandhe-timed/fandhe_bench.js" || { echo "error: timed glue has no __fwStage." >&2; exit 1; }
    if grep -q '__fwStage' "${stash_dir}/fandhe-base/fandhe_bench.js"; then
      echo "error: base glue must not reference __fwStage." >&2
      exit 1
    fi
    echo "ok: timed glue references __fwStage, base does not."
    ;;
  use)
    [ "$#" -eq 2 ] && [ "$2" = base ] || usage
    src="${stash_dir}/fandhe-base"
    if [ ! -d "${src}" ]; then
      echo "error: ${src} not found. Run: bash bench/stage-timing/spike.sh build" >&2
      exit 1
    fi
    rm -rf "${dist_dir:?}/fandhe"
    mkdir -p "${dist_dir}/fandhe"
    cp -R "${src}/." "${dist_dir}/fandhe/"
    echo "bench/csr/dist/fandhe -> base"
    ;;
  *)
    usage
    ;;
esac
