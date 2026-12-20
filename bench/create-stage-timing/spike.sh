#!/usr/bin/env bash
# bench/create-stage-timing/spike.sh: CSR の create を fandhe と vanilla で工程別に測る計測専用スパイク（#4530）。
# - 固定 BASE を一時ディレクトリへ展開し、構成ごとにパッチを当てて同一パスでビルドする。
# - 成果物は bench/.tmp/create-stage-timing/<構成>/ へ置く。追跡ファイル・crates/ は変えない。
# - dist へ置く経路は作らない（除去・近道の構成は安全機構や構造を変えるため）。
#
# 使い方:
#   bash bench/create-stage-timing/spike.sh check   # ビルドせず、全パッチが BASE に当たり、印が付くかだけ確かめる
#   bash bench/create-stage-timing/spike.sh build   # 全構成をビルドし sha256 を表示（SPIKE_ONLY="<構成> ..." で空白区切りの構成だけ）
# 世代: SPIKE_SET=batch（既定。行の一括生成を入れた main、#4591・§67）か legacy（§60 までの BASE と構成。§53・§56・§60・§64 の再現用）。
#   SPIKE_BASE で BASE のコミットだけを差し替えられる。一括の経路は `instantiate` を通らないので、1 行ずつの経路を増幅する legacy の構成は batch に含めない。
# 前提: bench/owned-stage-timing/spike.sh と同じ（pin の wasm-bindgen / wasm-opt、bench/csr の npm ci --ignore-scripts）。
set -euo pipefail

LEGACY_BASE="a0e174ce75f28e77f83f51f2190abda030edbd7f"
BATCH_BASE="ab1e135bdca3424bab639ecc7e92a49b43f8e1f2"
# 構成名:種別:パッチ。種別は fandhe（wasm）か vanilla（esbuild）。パッチ無しは -。
LEGACY_VARIANTS=(
  "fandhe-base:fandhe:-"
  "fandhe-timed:fandhe:create-marks"
  "fandhe-clonex8:fandhe:clone-x8"
  "fandhe-resolvex8:fandhe:resolve-x8"
  "fandhe-writex8:fandhe:write-x8"
  "fandhe-callx8:fandhe:call-x8"
  "fandhe-callnoargx8:fandhe:call-noarg-x8"
  "fandhe-allocx8:fandhe:alloc-x8"
  "fandhe-createel:fandhe:create-element"
  "fandhe-createel-direct:fandhe:create-element-direct"
  "fandhe-importnode:fandhe:import-node"
  "vanilla-base:vanilla:-"
  "vanilla-timed:vanilla:vanilla-marks"
  "vanilla-clone:vanilla:vanilla-clone"
  "vanilla-shape:vanilla:vanilla-shape"
  "vanilla-page:vanilla:vanilla-page"
)

# 一括生成の経路（SPIKE_SET=batch）。`*-timed` は区間マーク入り、他は 1 回の create を増幅する plain 用。
BATCH_VARIANTS=(
  "fandhe-base:fandhe:-"
  "fandhe-batch-timed:fandhe:batch-marks"
  "fandhe-batch-clonex8:fandhe:batch-clone-x8"
  "fandhe-batch-appendx8:fandhe:batch-append-x8"
  "fandhe-batch-walkx8:fandhe:batch-walk-x8"
  "fandhe-batch-writex8:fandhe:batch-write-x8"
  "fandhe-batch-argsx64:fandhe:batch-args-x64"
  "fandhe-batch-handlex8:fandhe:batch-handle-x8"
  "vanilla-base:vanilla:-"
  "vanilla-timed:vanilla:vanilla-marks"
)

case "${SPIKE_SET:-batch}" in
  legacy) BASE="${SPIKE_BASE:-${LEGACY_BASE}}"; VARIANTS=("${LEGACY_VARIANTS[@]}") ;;
  batch) BASE="${SPIKE_BASE:-${BATCH_BASE}}"; VARIANTS=("${BATCH_VARIANTS[@]}") ;;
  *) echo "error: SPIKE_SET must be batch or legacy (got: ${SPIKE_SET})." >&2; exit 2 ;;
esac

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)"
stash_dir="${repo_root}/bench/.tmp/create-stage-timing"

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
    fandhe-timed) echo "+spike-create-timed" ;;
    vanilla-timed) echo "+spike-vcreate-timed" ;;
    *) echo "+spike-$1" ;;
  esac
}

# BASE を ${tmp}/work へ展開し、構成のパッチを当てる。mode=check なら当たるかの確認だけ（--check）。
prepare_work() {
  local kind="$1" patch="$2" tmp="$3" mode="${4:-apply}"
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
  if [ "${mode}" = check ]; then
    git -C "${tmp}/work" apply --check "${script_dir}/${patch}.patch"
  else
    git -C "${tmp}/work" apply "${script_dir}/${patch}.patch"
  fi
}

# パッチが実際に効いた印。当たっていなければ失敗する（無改変の構成を別物として測らない）。
verify_applied() {
  local name="$1" w="$2/work"
  local t=crates/wasm-client/src/template_dom.rs
  local rb=crates/wasm-client/src/row_batch.rs
  case "${name}" in
    fandhe-batch-timed) [ -f "${w}/crates/wasm-client/src/stage_mark.rs" ] && grep -q '__fwStage.mark(11)' "${w}/${rb}" && grep -q 'stage_mark::mark(15)' "${w}/crates/wasm-client/src/template_list.rs" ;;
    fandhe-batch-clonex8) grep -q 'fw_sink = proto.cloneNode' "${w}/${rb}" ;;
    fandhe-batch-appendx8) grep -q 'scratch\[k & 1\].appendChild(root)' "${w}/${rb}" ;;
    fandhe-batch-walkx8) grep -q 'let q = 1;' "${w}/${rb}" ;;
    fandhe-batch-writex8) grep -q 'fw_scratch\[k\].nodeValue' "${w}/${rb}" ;;
    fandhe-batch-argsx64) grep -q 'fw_noop_args(template.proto()' "${w}/${rb}" ;;
    fandhe-batch-handlex8) grep -q 'fw_last_rows()' "${w}/${rb}" && grep -q 'fw_clear_last();' "${w}/${rb}" ;;
    fandhe-timed) [ -f "${w}/crates/wasm-client/src/stage_mark.rs" ] ;;
    fandhe-clonex8) grep -q 'for _ in 0..7' "${w}/${t}" && grep -q 'clone_node_with_deep' "${w}/${t}" ;;
    fandhe-resolvex8) grep -q 'self.resolve_all(&root)?);' "${w}/${t}" ;;
    fandhe-writex8) grep -q 'scratch_writes' "${w}/${t}" ;;
    fandhe-callx8) grep -q 'noopStr' "${w}/${t}" ;;
    fandhe-callnoargx8) grep -q '__fwNoop' "${w}/${t}" && ! grep -q 'noopStr' "${w}/${t}" ;;
    fandhe-allocx8) grep -q 'Vec::<Slot>::with_capacity' "${w}/${t}" && grep -q 'String::with_capacity(32)' "${w}/${t}" ;;
    fandhe-createel) grep -q 'build_by_create' "${w}/${t}" && ! grep -q 'build_direct' "${w}/${t}" ;;
    fandhe-createel-direct) grep -q 'build_direct' "${w}/${t}" && ! grep -q 'build_by_create' "${w}/${t}" ;;
    fandhe-importnode) grep -q 'import_node_with_deep' "${w}/${t}" && ! grep -q 'clone_node_with_deep' "${w}/${t}" ;;
    vanilla-timed) grep -q '__fwStage' "${w}/bench/csr/apps/vanilla/main.js" ;;
    vanilla-clone) grep -q 'tpl.cloneNode' "${w}/bench/csr/apps/vanilla/main.js" ;;
    vanilla-shape) grep -q 'id="bench-body"' "${w}/bench/csr/common/index.template.html" ;;
    vanilla-page) grep -q 'lang="ja"' "${w}/bench/csr/common/index.template.html" && grep -q 'id="bench-body"' "${w}/bench/csr/common/index.template.html" ;;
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
      prepare_work "${kind}" "${patch}" "${tmp}" check
      # --check では効きの印を見られないので、当てて確かめる。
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
    # 現在の世代に無い構成名は、黙って何も作らず終わらないようにエラーにする。
    for w in ${SPIKE_ONLY:-}; do
      known=0
      for v in "${VARIANTS[@]}"; do [ "${v%%:*}" = "${w}" ] && known=1; done
      [ "${known}" -eq 1 ] || { echo "error: ${w} is not a variant of SPIKE_SET=${SPIKE_SET:-batch}." >&2; exit 1; }
    done
    for v in "${VARIANTS[@]}"; do
      IFS=: read -r name kind patch <<<"${v}"
      [ -z "${SPIKE_ONLY:-}" ] || case " ${SPIKE_ONLY} " in *" ${name} "*) true ;; *) false ;; esac || continue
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
