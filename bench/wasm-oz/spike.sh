#!/usr/bin/env bash
# bench/wasm-oz/spike.sh — fandhe CSR ベンチ wasm の wasm-opt レベル（現行 -Os と -Oz）を比べる計測専用スパイク。
#
# 役割: 固定 BASE の bench/csr/fandhe を一時ディレクトリへ展開し、os（無改変）と oz（oz.patch で
# build.sh の wasm-opt を -Oz に変更）を同一の一時パスでビルドして bench/.tmp/wasm-oz/fandhe-<variant>/ へ置く。
# SPIKE_TMPDIR を指定すると展開先をそのパスに固定する（配下の work だけを作り直す）。
# 追跡ファイル・root の Cargo.lock・crates/ は一切変更しない（製品コード不変）。rustc 側の opt-level は変えない。
#
# 使い方:
#   bash bench/wasm-oz/spike.sh build             # 2 variant をビルドし wasm・glue・bootstrap の sha256 を表示
#   bash bench/wasm-oz/spike.sh use <os|oz>       # bench/csr/dist/fandhe を指定 variant へ差し替え
#   （計測後の復帰）bash bench/csr/fandhe/build.sh # 通常版へ戻す
#
# 前提: PATH 上に build.sh の pin に合う wasm-bindgen と wasm-opt（bench/wasm-opt-pin.sh）、
# rustup ターゲット wasm32-unknown-unknown、bench/csr の npm ci --ignore-scripts 済み node_modules
# （別の場所にある場合は BENCH_NODE_MODULES で指定）。
set -euo pipefail

# 計測の起点コミット（実測はこの commit の bench/csr/fandhe に対して行う）。
BASE="a680713d92adf61856f4895109602db5a5955e46"
VARIANTS=(os oz)

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)"
stash_dir="${repo_root}/bench/.tmp/wasm-oz"
dist_dir="${repo_root}/bench/csr/dist"

usage() {
  echo "usage: spike.sh build | spike.sh use <os|oz>" >&2
  exit 2
}

valid_variant() {
  local v
  for v in "${VARIANTS[@]}"; do
    [ "$1" = "$v" ] && return 0
  done
  return 1
}

if [ "${BENCH_SKIP_WASM_OPT:-}" = "1" ]; then
  echo "error: BENCH_SKIP_WASM_OPT=1 is not supported (the wasm-opt level is the variable under test)." >&2
  exit 1
fi
if [ -n "${BENCH_ALLOC_COUNTER:-}" ] && [ "${BENCH_ALLOC_COUNTER}" != "0" ]; then
  echo "error: BENCH_ALLOC_COUNTER is not supported (this spike does not measure counters)." >&2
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
  # 展開先を独立した repo にする。親の作業ツリー配下だと git apply が対象外パスを黙って飛ばすため。
  git -C "${tmp}/work" init -q
  local bs="${tmp}/work/bench/csr/fandhe/build.sh"
  if [ "${variant}" = oz ]; then
    git -C "${tmp}/work" apply "${script_dir}/oz.patch"
    if ! grep -q 'wasm-opt -Oz --strip-debug --strip-producers' "${bs}" || grep -q 'wasm-opt -Os' "${bs}"; then
      echo "error: oz.patch was not applied." >&2
      exit 1
    fi
  else
    if [ "$(grep -c 'wasm-opt -Os --strip-debug --strip-producers' "${bs}")" != 1 ] || grep -q 'wasm-opt -Oz' "${bs}"; then
      echo "error: BASE build.sh does not use -Os as expected." >&2
      exit 1
    fi
  fi
  (cd "${tmp}/work" && env -u CARGO_TARGET_DIR bash bench/csr/fandhe/build.sh)
  local out="${stash_dir}/fandhe-${variant}"
  rm -rf "${out:?}"
  mkdir -p "${out}"
  cp -R "${tmp}/work/bench/csr/dist/fandhe/." "${out}/"
  # 計測時に variant を識別できるよう version へ印を付ける。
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
    # wasm-opt は wasm だけを変える。wasm が同一ならパッチが効いておらず、glue・bootstrap が違えば別要因が混入している。
    [ "$(sha "${stash_dir}/fandhe-os/fandhe_bench_bg.wasm")" != "$(sha "${stash_dir}/fandhe-oz/fandhe_bench_bg.wasm")" ] || {
      echo "error: os and oz wasm are identical." >&2
      exit 1
    }
    for f in fandhe_bench.js bootstrap.js; do
      [ "$(sha "${stash_dir}/fandhe-os/${f}")" = "$(sha "${stash_dir}/fandhe-oz/${f}")" ] || {
        echo "error: ${f} differs between os and oz." >&2
        exit 1
      }
    done
    echo "ok: wasm differs, glue and bootstrap match."
    ;;
  use)
    [ "$#" -eq 2 ] || usage
    variant="$2"
    valid_variant "${variant}" || usage
    src="${stash_dir}/fandhe-${variant}"
    if [ ! -d "${src}" ]; then
      echo "error: ${src} not found. Run: bash bench/wasm-oz/spike.sh build" >&2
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
