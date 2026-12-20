#!/usr/bin/env bash
# bench/create-marking/spike.sh: create の後の GC の重なりを測る構成のビルド（#4592、§68）。
# - 固定 BASE を一時ディレクトリへ展開して同一パスでビルドする。成果物は bench/.tmp/create-marking/<構成>/ へ置く。
# - 追跡ファイル・crates/ は変えない。段階 1 は無改変の fandhe-base と vanilla-base だけ（パッチ無し）。
# - 段階 2 のパッチ構成は、段階 2 の規則の固定（§68.5）の後に VARIANTS へ足す。
#
# 使い方:
#   bash bench/create-marking/spike.sh check   # ビルドせず、BASE が展開でき構成の印が付くかだけ確かめる
#   bash bench/create-marking/spike.sh build   # 全構成をビルドし sha256 を表示（SPIKE_ONLY="<構成> ..." で空白区切りの構成だけ）
# 前提: bench/create-stage-timing/spike.sh と同じ（pin の wasm-bindgen / wasm-opt、bench/csr の npm ci --ignore-scripts）。
set -euo pipefail

BASE="ab1e135bdca3424bab639ecc7e92a49b43f8e1f2"
# 構成名:種別:パッチ。種別は fandhe（wasm）か vanilla（esbuild）。パッチ無しは -。
VARIANTS=(
  "fandhe-base:fandhe:-"
  "vanilla-base:vanilla:-"
)

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)"
stash_dir="${repo_root}/bench/.tmp/create-marking"

sha() { shasum -a 256 "$1" | awk '{print $1}'; }

# run.mjs・layout-cause.mjs が照合する版数の印（create-stage-timing の suffixOf と同じ規則）。
suffix_of() { echo "+spike-$1"; }

# BASE を ${tmp}/work へ展開し、パッチがあれば当てる。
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
  git -C "${tmp}/work" apply "${script_dir}/${patch}.patch"
}

# 展開物が構成の前提を満たす印。満たさなければ失敗する（別の版を別物として測らない）。
verify_applied() {
  local name="$1" w="$2/work"
  case "${name}" in
    fandhe-base) grep -q 'fw_build_rows' "${w}/crates/wasm-client/src/row_batch.rs" ;;
    vanilla-base) grep -q 'generateRows(1000)' "${w}/bench/csr/apps/vanilla/main.js" ;;
    *) true ;;
  esac || { echo "error: ${name} does not match the expected BASE tree." >&2; exit 1; }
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
    # snippets/ が配信物に入っていること（欠けると glue が読み込めない）。
    [ -d "${out}/snippets" ] || { echo "error: ${name} has no snippets/ directory." >&2; exit 1; }
    # 計測時に構成を識別できるよう version へ印を付ける。
    sed -i.bak "s/\"version\":\"\([^\"]*\)\"/\"version\":\"\1$(suffix_of "${name}")\"/" "${out}/meta.json"
    rm -f "${out}/meta.json.bak"
    printf '%s  %s wasm\n' "$(sha "${out}/fandhe_bench_bg.wasm")" "${name}"
    printf '%s  %s glue\n' "$(sha "${out}/fandhe_bench.js")" "${name}"
    printf '%s  %s bootstrap\n' "$(sha "${out}/bootstrap.js")" "${name}"
  else
    node "${repo_root}/bench/create-stage-timing/vanilla-build.mjs" "${tmp}/work" "${repo_root}/bench/csr" "${out}" "n/a$(suffix_of "${name}")"
    printf '%s  %s bundle\n' "$(sha "${out}/bundle.js")" "${name}"
  fi
}

selected() {
  [ -z "${SPIKE_ONLY:-}" ] || case " ${SPIKE_ONLY} " in *" $1 "*) true ;; *) false ;; esac
}

case "${1:-}" in
  check)
    tmp="$(mktemp -d)"
    trap 'rm -rf "${tmp:?}"' EXIT
    for v in "${VARIANTS[@]}"; do
      IFS=: read -r name kind patch <<<"${v}"
      prepare_work "${kind}" "${patch}" "${tmp}"
      verify_applied "${name}" "${tmp}"
      echo "ok: ${name} (${patch}) on ${BASE:0:9}"
    done
    ;;
  build)
    if [ -n "${BENCH_ALLOC_COUNTER:-}" ] && [ "${BENCH_ALLOC_COUNTER}" != "0" ]; then
      echo "error: BENCH_ALLOC_COUNTER is not supported (counting allocator distorts timings)." >&2
      exit 1
    fi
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
      selected "${name}" || continue
      build_one "${name}" "${kind}" "${patch}" "${tmp}"
    done
    # 計測用の印（__fwStage）はどの構成にも入れない。
    for v in "${VARIANTS[@]}"; do
      IFS=: read -r name kind _ <<<"${v}"
      [ -d "${stash_dir}/${name}" ] || continue
      f="${stash_dir}/${name}/bundle.js"
      [ "${kind}" = fandhe ] && f="${stash_dir}/${name}/fandhe_bench.js"
      if grep -q '__fwStage' "${f}"; then echo "error: ${name} must not reference __fwStage." >&2; exit 1; fi
    done
    echo "ok: no build references __fwStage."
    ;;
  *)
    echo "usage: spike.sh check | build" >&2
    exit 2
    ;;
esac
