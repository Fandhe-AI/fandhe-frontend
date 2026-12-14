#!/usr/bin/env bash
# bench/owned-stage-timing/spike.sh: 新 CSR ランタイム（OwnedRuntime）の create を工程別に測る計測専用スパイク。
# - 固定 BASE を一時ディレクトリへ展開し、構成ごとにパッチを当てて同一パスでビルドする。
# - 成果物は bench/.tmp/owned-stage-timing/<構成>/ へ置く。追跡ファイル・crates/ は変えない。
# - 除去・増幅の構成は安全機構を外すので、dist へ置けるのは base だけ（`use base`）。
#
# 使い方:
#   bash bench/owned-stage-timing/spike.sh build      # 全構成をビルドし sha256 を表示
#   bash bench/owned-stage-timing/spike.sh use base   # dist/fandhe と dist/fandhe-legacy を base へ差し替え
# 前提: bench/stage-timing/spike.sh と同じ（pin の wasm-bindgen / wasm-opt、bench/csr の npm ci --ignore-scripts）。
set -euo pipefail

BASE="207b79f7b4298238137f138dc2625ed473848a18"
# 構成名:パッチ（+ 区切り）。パッチ無しは -。legacy は BENCH_FANDHE_API=legacy でビルドする。
VARIANTS=(
  "owned-base:-"
  "owned-timed:stage-marks"
  "owned-nochecked:no-checked"
  "owned-checkedx8:checked-x8"
  "owned-nostrip:no-strip"
  "owned-nochecked-nostrip:no-checked+no-strip"
  "legacy-base:-"
)

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)"
stash_dir="${repo_root}/bench/.tmp/owned-stage-timing"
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
  local name="$1" patches="$2" tmp="$3"
  rm -rf "${tmp:?}/work"
  mkdir -p "${tmp}/work"
  git -C "${repo_root}" archive "${BASE}" crates bench/csr/fandhe bench/wasm-opt-pin.sh bench/wasm-sections.mjs \
    Cargo.toml Cargo.lock rust-toolchain.toml .cargo | tar -x -C "${tmp}/work"
  ln -s "${node_modules}" "${tmp}/work/bench/csr/node_modules"
  # 展開先を独立した repo にする（親の作業ツリー配下だと git apply が対象外パスを黙って飛ばす）。
  git -C "${tmp}/work" init -q
  local p dist="fandhe"
  if [ "${patches}" != "-" ]; then
    IFS='+' read -r -a plist <<<"${patches}"
    for p in "${plist[@]}"; do
      git -C "${tmp}/work" apply "${script_dir}/${p}.patch"
    done
  fi
  case "${name}" in
    owned-timed) [ -f "${tmp}/work/crates/wasm-client/src/stage_mark.rs" ] || { echo "error: stage-marks not applied." >&2; exit 1; } ;;
    owned-checkedx8) grep -q 'for _ in 0..7' "${tmp}/work/crates/wasm-full/src/owned_dom.rs" || { echo "error: checked-x8 not applied." >&2; exit 1; } ;;
    owned-nochecked) grep -q 'let ok = true;' "${tmp}/work/crates/core/src/template.rs" || { echo "error: no-checked not applied." >&2; exit 1; } ;;
    owned-nostrip) [ "$(grep -c 'strip_dangerous_attrs(' "${tmp}/work/crates/wasm-full/src/owned_dom.rs")" -le 2 ] || { echo "error: no-strip not applied." >&2; exit 1; } ;;
    owned-nochecked-nostrip)
      grep -q 'let ok = true;' "${tmp}/work/crates/core/src/template.rs" || { echo "error: no-checked not applied." >&2; exit 1; }
      [ "$(grep -c 'strip_dangerous_attrs(' "${tmp}/work/crates/wasm-full/src/owned_dom.rs")" -le 2 ] || { echo "error: no-strip not applied." >&2; exit 1; } ;;
  esac
  if [ "${name}" = legacy-base ]; then
    dist="fandhe-legacy"
    (cd "${tmp}/work" && env -u CARGO_TARGET_DIR BENCH_FANDHE_API=legacy bash bench/csr/fandhe/build.sh)
  else
    (cd "${tmp}/work" && env -u CARGO_TARGET_DIR bash bench/csr/fandhe/build.sh)
  fi
  local out="${stash_dir}/${name}"
  rm -rf "${out:?}"
  mkdir -p "${out}"
  cp -R "${tmp}/work/bench/csr/dist/${dist}/." "${out}/"
  # 計測時に構成を識別できるよう version へ印を付ける。
  sed -i.bak "s/\"version\":\"\([^\"]*\)\"/\"version\":\"\1+spike-${name}\"/" "${out}/meta.json"
  rm -f "${out}/meta.json.bak"
  printf '%s  %s wasm\n' "$(sha "${out}/fandhe_bench_bg.wasm")" "${name}"
  printf '%s  %s glue\n' "$(sha "${out}/fandhe_bench.js")" "${name}"
  printf '%s  %s bootstrap\n' "$(sha "${out}/bootstrap.js")" "${name}"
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
      tmp="${SPIKE_TMPDIR}"
      mkdir -p "${tmp}"
    else
      tmp="$(mktemp -d)"
      trap 'rm -rf "${tmp:?}"' EXIT
    fi
    mkdir -p "${stash_dir}"
    # SPIKE_ONLY=<構成名> で 1 構成だけビルドできる（スモーク用）。
    for v in "${VARIANTS[@]}"; do
      [ -z "${SPIKE_ONLY:-}" ] || [ "${v%%:*}" = "${SPIKE_ONLY}" ] || continue
      build_one "${v%%:*}" "${v#*:}" "${tmp}"
    done
    # __fwStage を持つのは timed だけ。
    for v in "${VARIANTS[@]}"; do
      n="${v%%:*}"
      [ -d "${stash_dir}/${n}" ] || continue
      if grep -q '__fwStage' "${stash_dir}/${n}/fandhe_bench.js"; then
        [ "${n}" = owned-timed ] || { echo "error: ${n} glue must not reference __fwStage." >&2; exit 1; }
      else
        [ "${n}" != owned-timed ] || { echo "error: timed glue has no __fwStage." >&2; exit 1; }
      fi
    done
    echo "ok: only owned-timed references __fwStage."
    ;;
  use)
    [ "$#" -eq 2 ] && [ "$2" = base ] || usage
    for pair in "owned-base:fandhe" "legacy-base:fandhe-legacy"; do
      src="${stash_dir}/${pair%%:*}"
      [ -d "${src}" ] || { echo "error: ${src} not found. Run: bash bench/owned-stage-timing/spike.sh build" >&2; exit 1; }
      rm -rf "${dist_dir:?}/${pair#*:}"
      mkdir -p "${dist_dir}/${pair#*:}"
      cp -R "${src}/." "${dist_dir}/${pair#*:}/"
    done
    echo "bench/csr/dist/fandhe, fandhe-legacy -> base"
    ;;
  *)
    usage
    ;;
esac
