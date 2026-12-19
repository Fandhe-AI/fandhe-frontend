#!/usr/bin/env bash
# bench/clear-stage-timing/spike.sh: CSR の clear を fandhe と vanilla で工程別に測る計測専用スパイク（#4531）。
# - 固定 BASE を一時ディレクトリへ展開し、構成ごとにパッチを当てて同一パスでビルドする。
# - 成果物は bench/.tmp/clear-stage-timing/<構成>/ へ置く。追跡ファイル・crates/ は変えない。
# - dist へ置く経路は作らない（除去・近道の構成は安全機構や構造を変えるため）。
#
# 使い方:
#   bash bench/clear-stage-timing/spike.sh check   # ビルドせず、全パッチが BASE に当たり、印が付くかだけ確かめる
#   bash bench/clear-stage-timing/spike.sh build   # 全構成をビルドし sha256 を表示（SPIKE_ONLY=<構成> で 1 構成だけ）
# 前提: bench/owned-stage-timing/spike.sh と同じ（pin の wasm-bindgen / wasm-opt、bench/csr の npm ci --ignore-scripts）。
set -euo pipefail

BASE="b3a0d4b7270bb0efde8388452a4b0b6787f34a56"
# 構成名:種別:パッチ。種別は fandhe（wasm）か vanilla（esbuild）。パッチ無しは -、複数は , 区切りで順に当てる。
VARIANTS=(
  "fandhe-base:fandhe:-"
  "fandhe-timed:fandhe:clear-marks"
  "fandhe-norefs-timed:fandhe:clear-marks,fandhe-norefs"
  "fandhe-sharedref-timed:fandhe:clear-marks,fandhe-sharedref"
  "fandhe-jsset-timed:fandhe:clear-marks,fandhe-jsset"
  "vanilla-base:vanilla:-"
  "vanilla-timed:vanilla:vanilla-marks"
  "vanilla-shape-timed:vanilla:vanilla-marks,vanilla-shape"
  "vanilla-clone-timed:vanilla:vanilla-clone-marks,vanilla-shape"
  "vanilla-like-timed:vanilla:vanilla-like-marks,vanilla-shape"
  "vanilla-like:vanilla:vanilla-like,vanilla-shape"
  "vanilla-map-timed:vanilla:vanilla-like-marks,vanilla-hold-map,vanilla-shape"
  "vanilla-weakref-timed:vanilla:vanilla-like-marks,vanilla-hold-weakref,vanilla-shape"
  "vanilla-extable-timed:vanilla:vanilla-like-marks,vanilla-hold-extable,vanilla-shape"
  "vanilla-page-timed:vanilla:vanilla-like-marks,vanilla-hold-extable,../create-stage-timing/vanilla-page"
)

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)"
stash_dir="${repo_root}/bench/.tmp/clear-stage-timing"

usage() {
  echo "usage: spike.sh check | spike.sh build" >&2
  exit 2
}

if [ -n "${BENCH_ALLOC_COUNTER:-}" ] && [ "${BENCH_ALLOC_COUNTER}" != "0" ]; then
  echo "error: BENCH_ALLOC_COUNTER is not supported (counting allocator distorts timings)." >&2
  exit 1
fi

sha() { shasum -a 256 "$1" | awk '{print $1}'; }

# run.mjs が照合する版数の印。マーク入りは profile ごとの固定の印、他は構成名。
suffix_of() {
  case "$1" in
    fandhe-timed) echo "+spike-clear-timed" ;;
    fandhe-*-timed) echo "+spike-$1+spike-clear-timed" ;;
    vanilla-timed) echo "+spike-vclear-timed" ;;
    # マーク入りの vanilla 変種は構成名の後ろに profile の印を付ける（run.mjs は末尾で profile を判定する）。
    vanilla-*-timed) echo "+spike-$1+spike-vclear-timed" ;;
    *) echo "+spike-$1" ;;
  esac
}

# BASE を ${tmp}/work へ展開し、構成のパッチを当てる。
prepare_work() {
  local kind="$1" patch="$2" tmp="$3"
  rm -rf "${tmp:?}/work"
  mkdir -p "${tmp}/work"
  if [ "${kind}" = fandhe ]; then
    git -C "${repo_root}" archive "${BASE}" crates bench/csr/fandhe bench/wasm-opt-pin.sh bench/wasm-path-remap.sh bench/wasm-sections.mjs \
      Cargo.toml Cargo.lock rust-toolchain.toml .cargo | tar -x -C "${tmp}/work"
  else
    git -C "${repo_root}" archive "${BASE}" bench/csr/apps/vanilla bench/csr/common | tar -x -C "${tmp}/work"
  fi
  # 展開先を独立した repo にする（親の作業ツリー配下だと git apply が対象外パスを黙って飛ばす）。
  git -C "${tmp}/work" init -q
  [ "${patch}" = "-" ] && return 0
  local p
  for p in ${patch//,/ }; do
    git -C "${tmp}/work" apply "${script_dir}/${p}.patch"
  done
}

# パッチが実際に効いた印。当たっていなければ失敗する（無改変の構成を別物として測らない）。
verify_applied() {
  local name="$1" w="$2/work"
  local f=crates/wasm-client/src/template_list.rs
  case "${name}" in
    fandhe-timed) [ -f "${w}/crates/wasm-client/src/stage_mark.rs" ] ;;
    fandhe-norefs-timed) [ -f "${w}/crates/wasm-client/src/stage_mark.rs" ] && grep -q 'spike_swap_refs(None)' "${w}/${f}" ;;
    fandhe-sharedref-timed) [ -f "${w}/crates/wasm-client/src/stage_mark.rs" ] && grep -q 'spike_swap_refs(Some' "${w}/${f}" ;;
    fandhe-jsset-timed) [ -f "${w}/crates/wasm-client/src/stage_mark.rs" ] && grep -q 'body.textContent' "${w}/bench/csr/fandhe/bootstrap.js" ;;
    vanilla-map-timed) grep -q 'new Map' "${w}/bench/csr/apps/vanilla/main.js" && grep -q 'bench-body' "${w}/bench/csr/common/index.template.html" ;;
    vanilla-weakref-timed) grep -q 'new WeakRef' "${w}/bench/csr/apps/vanilla/main.js" && grep -q 'bench-body' "${w}/bench/csr/common/index.template.html" ;;
    vanilla-extable-timed) grep -q 'heldTable' "${w}/bench/csr/apps/vanilla/main.js" && grep -q 'bench-body' "${w}/bench/csr/common/index.template.html" ;;
    vanilla-page-timed) grep -q 'heldTable' "${w}/bench/csr/apps/vanilla/main.js" && grep -q 'lang="ja"' "${w}/bench/csr/common/index.template.html" ;;
    vanilla-timed) grep -q '__fwStage' "${w}/bench/csr/apps/vanilla/main.js" ;;
    vanilla-shape-timed) grep -q '__fwStage' "${w}/bench/csr/apps/vanilla/main.js" && grep -q 'bench-body' "${w}/bench/csr/common/index.template.html" ;;
    vanilla-clone-timed) grep -q '__fwStage' "${w}/bench/csr/apps/vanilla/main.js" && grep -q 'cloneNode' "${w}/bench/csr/apps/vanilla/main.js" && ! grep -q 'held' "${w}/bench/csr/apps/vanilla/main.js" && grep -q 'bench-body' "${w}/bench/csr/common/index.template.html" ;;
    vanilla-like-timed) grep -q '__fwStage' "${w}/bench/csr/apps/vanilla/main.js" && grep -q 'held.push' "${w}/bench/csr/apps/vanilla/main.js" && grep -q 'bench-body' "${w}/bench/csr/common/index.template.html" ;;
    vanilla-like) ! grep -q '__fwStage' "${w}/bench/csr/apps/vanilla/main.js" && grep -q 'held.push' "${w}/bench/csr/apps/vanilla/main.js" && grep -q 'bench-body' "${w}/bench/csr/common/index.template.html" ;;
    *) true ;;
  esac || { echo "error: patch for ${name} did not take effect." >&2; exit 1; }
}

build_one() {
  local name="$1" kind="$2" patch="$3" tmp="$4"
  prepare_work "${kind}" "${patch}" "${tmp}"
  verify_applied "${name}" "${tmp}"
  local out="${stash_dir}/${name}"
  rm -rf "${out:?}"
  mkdir -p "${out}"
  if [ "${kind}" = fandhe ]; then
    ln -s "${node_modules}" "${tmp}/work/bench/csr/node_modules"
    (cd "${tmp}/work" && env -u CARGO_TARGET_DIR bash bench/csr/fandhe/build.sh)
    cp -R "${tmp}/work/bench/csr/dist/fandhe/." "${out}/"
    # 計測時に構成を識別できるよう version へ印を付ける。
    sed -i.bak "s/\"version\":\"\([^\"]*\)\"/\"version\":\"\1$(suffix_of "${name}")\"/" "${out}/meta.json"
    rm -f "${out}/meta.json.bak"
    printf '%s  %s wasm\n' "$(sha "${out}/fandhe_bench_bg.wasm")" "${name}"
    printf '%s  %s glue\n' "$(sha "${out}/fandhe_bench.js")" "${name}"
    printf '%s  %s bootstrap\n' "$(sha "${out}/bootstrap.js")" "${name}"
  else
    node "${script_dir}/vanilla-build.mjs" "${tmp}/work" "${repo_root}/bench/csr" "${out}" "n/a$(suffix_of "${name}")"
    printf '%s  %s bundle\n' "$(sha "${out}/bundle.js")" "${name}"
  fi
}

case "${1:-}" in
  check)
    tmp="$(mktemp -d)"
    trap 'rm -rf "${tmp:?}"' EXIT
    for v in "${VARIANTS[@]}"; do
      IFS=: read -r name kind patch <<<"${v}"
      prepare_work "${kind}" "${patch}" "${tmp}"
      verify_applied "${name}" "${tmp}"
      echo "ok: ${name} (${patch}) applies to ${BASE:0:9}"
    done
    ;;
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
    for v in "${VARIANTS[@]}"; do
      IFS=: read -r name kind patch <<<"${v}"
      [ -z "${SPIKE_ONLY:-}" ] || [ "${name}" = "${SPIKE_ONLY}" ] || continue
      build_one "${name}" "${kind}" "${patch}" "${tmp}"
    done
    # __fwStage を参照するのは timed だけ。
    for v in "${VARIANTS[@]}"; do
      IFS=: read -r name kind _ <<<"${v}"
      [ -d "${stash_dir}/${name}" ] || continue
      f="${stash_dir}/${name}/bundle.js"
      [ "${kind}" = fandhe ] && f="${stash_dir}/${name}/fandhe_bench.js"
      if grep -q '__fwStage' "${f}"; then
        case "${name}" in *-timed) ;; *) echo "error: ${name} must not reference __fwStage." >&2; exit 1 ;; esac
      else
        case "${name}" in *-timed) echo "error: ${name} has no __fwStage." >&2; exit 1 ;; esac
      fi
    done
    echo "ok: only the timed builds reference __fwStage."
    ;;
  *)
    usage
    ;;
esac
