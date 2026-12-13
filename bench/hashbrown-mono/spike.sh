#!/usr/bin/env bash
# bench/hashbrown-mono/spike.sh — hashbrown の単相化（マップの値型・hasher の統一）の損益を測るスパイク。
#
# 役割: 固定 BASE の crates と bench/csr/fandhe を一時ディレクトリへ展開し、variant ごとのパッチを当てて
# 通常ビルド（build.sh そのまま）と twiggy 用の解析ビルド（名前付き）を作る。追跡ファイル・root の
# Cargo.lock・crates/ は変更しない（製品コード不変、パッチは一時コピーにだけ当てる）。
#
# 使い方:
#   bash bench/hashbrown-mono/spike.sh build                    # 全 variant を通常ビルドし wasm の sha256 を表示
#   bash bench/hashbrown-mono/spike.sh analyze <variant>        # 名前付きの解析用 wasm を bench/.tmp/hashbrown-mono/ へ出力
#   bash bench/hashbrown-mono/spike.sh test <variant>           # 展開先で wasm-client / core の cargo test を実行
#   bash bench/hashbrown-mono/spike.sh use <variant>            # bench/csr/dist/fandhe を指定 variant へ差し替え
#   bash bench/hashbrown-mono/spike.sh restore                  # 通常版へ戻す（build.sh を再実行）
#
# 解析用 wasm（wasm-bindgen --keep-debug の後に wasm-opt -Os -g）は通常ビルドより大きい。payload の値には
# 使わず、関数の相対的な内訳（twiggy）にだけ使う。payload は常に `build` の成果物から取る。
#
# 前提: PATH 上に Cargo.lock 一致の wasm-bindgen と wasm-opt（bench/wasm-opt-pin.sh）、rustup ターゲット
# wasm32-unknown-unknown、bench/csr の npm ci --ignore-scripts 済み node_modules（別の場所は BENCH_NODE_MODULES）。
# twiggy はリポジトリの依存に入れず、PATH 上のものを使う。BENCH_ALLOC_COUNTER は拒否する。
set -euo pipefail

# 計測の起点コミット（実測はこの commit の crates と bench/csr/fandhe に対して行う）。
BASE="a680713d92adf61856f4895109602db5a5955e46"
VARIANTS=(base m1 m2 m3 m23 m123 c1 c2 all)

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)"
stash_dir="${repo_root}/bench/.tmp/hashbrown-mono"
dist_dir="${repo_root}/bench/csr/dist"

usage() {
  echo "usage: spike.sh build | analyze <variant> | test <variant> | use <variant> | restore  (variant: ${VARIANTS[*]})" >&2
  exit 2
}

valid_variant() {
  local v
  for v in "${VARIANTS[@]}"; do
    [ "$1" = "$v" ] && return 0
  done
  return 1
}

# variant -> 当てるパッチ（順序どおり。各パッチは BASE に対する差分で、m23・m123・c2 は下位案を含む累積）。
patches_for() {
  case "$1" in
    base) ;;
    all) echo "m23 c2" ;;
    *) echo "$1" ;;
  esac
}

# パッチごとの適用印（パッチが新設する識別子）。展開先に無ければ fail-closed で止める。
markers_for() {
  case "$1" in
    m1) echo "m1-old-keys" ;;
    m2) echo "m2-achieved-slots" ;;
    m3) echo "m3-unit-map" ;;
    m23) echo "m2-achieved-slots m3-unit-map" ;;
    m123) echo "m1-old-keys m2-achieved-slots m3-unit-map" ;;
    c1) echo "c1-set-over-map" ;;
    c2) echo "c1-set-over-map c2-dup-over-map" ;;
  esac
}

if [ -n "${BENCH_ALLOC_COUNTER:-}" ] && [ "${BENCH_ALLOC_COUNTER}" != "0" ]; then
  echo "error: BENCH_ALLOC_COUNTER is not supported by this spike." >&2
  exit 1
fi

# 毎回同じパスへ展開し、独立した git repo にしてからパッチを当てる。
# 親の作業ツリー配下だと git apply が対象外パスを黙って飛ばすため。
prepare_work() {
  local variant="$1" tmp="$2" p m
  rm -rf "${tmp:?}/work"
  mkdir -p "${tmp}/work"
  git -C "${repo_root}" archive "${BASE}" crates templates/embed bench/csr/fandhe bench/wasm-opt-pin.sh bench/wasm-sections.mjs \
    Cargo.toml Cargo.lock rust-toolchain.toml .cargo | tar -x -C "${tmp}/work"
  ln -s "${node_modules}" "${tmp}/work/bench/csr/node_modules"
  git -C "${tmp}/work" init -q
  for p in $(patches_for "${variant}"); do
    git -C "${tmp}/work" apply "${script_dir}/${p}.patch"
    for m in $(markers_for "${p}"); do
      if ! grep -rq -- "${m}" "${tmp}/work/crates"; then
        echo "error: ${p}.patch was not applied (marker ${m} not found)." >&2
        exit 1
      fi
    done
  done
}

build_one() {
  local variant="$1" tmp="$2"
  prepare_work "${variant}" "${tmp}"
  (cd "${tmp}/work" && env -u CARGO_TARGET_DIR bash bench/csr/fandhe/build.sh)
  local out="${stash_dir}/fandhe-${variant}"
  rm -rf "${out:?}"
  mkdir -p "${out}"
  cp -R "${tmp}/work/bench/csr/dist/fandhe/." "${out}/"
  sed -i.bak "s/\"version\":\"\([^\"]*\)\"/\"version\":\"\1+spike-${variant}\"/" "${out}/meta.json"
  rm -f "${out}/meta.json.bak"
  printf '%s  %s\n' "$(shasum -a 256 "${out}/fandhe_bench_bg.wasm" | awk '{print $1}')" "${variant}"
}

analyze_one() {
  local variant="$1" tmp="$2"
  prepare_work "${variant}" "${tmp}"
  local w="${tmp}/work/bench/csr/fandhe" gen="${tmp}/analyze-out"
  (cd "${tmp}/work" && env -u CARGO_TARGET_DIR cargo build --manifest-path "${w}/Cargo.toml" \
    --target wasm32-unknown-unknown --release)
  rm -rf "${gen:?}"
  mkdir -p "${gen}"
  wasm-bindgen --target web --no-typescript --keep-debug --out-dir "${gen}" --out-name fandhe_bench \
    "${w}/target/wasm32-unknown-unknown/release/fandhe_bench_csr_wasm.wasm"
  mkdir -p "${stash_dir}"
  wasm-opt -Os -g "${gen}/fandhe_bench_bg.wasm" -o "${stash_dir}/analyze-${variant}.wasm"
  ls -l "${stash_dir}/analyze-${variant}.wasm"
}

test_one() {
  local variant="$1" tmp="$2"
  prepare_work "${variant}" "${tmp}"
  (cd "${tmp}/work" && env -u CARGO_TARGET_DIR cargo test --locked --no-fail-fast -p fandhe-frontend-wasm-client -p fandhe-frontend-core)
}

setup_node_modules() {
  node_modules="${BENCH_NODE_MODULES:-${repo_root}/bench/csr/node_modules}"
  if [ ! -x "${node_modules}/.bin/esbuild" ]; then
    echo "error: esbuild not found under ${node_modules}. Run: (cd bench/csr && npm ci --ignore-scripts)" >&2
    exit 1
  fi
  node_modules="$(cd -- "${node_modules}" && pwd)"
}

# SPIKE_TMPDIR 指定時は配下の work だけを作り直す。未指定は mktemp -d（終了時に削除）。
setup_tmp() {
  if [ -n "${SPIKE_TMPDIR:-}" ]; then
    tmp="${SPIKE_TMPDIR}"
    mkdir -p "${tmp}"
    tmp="$(cd -- "${tmp}" && pwd)"
  else
    tmp="$(mktemp -d)"
    trap 'rm -rf "${tmp:?}"' EXIT
  fi
  mkdir -p "${stash_dir}"
}

case "${1:-}" in
  build)
    setup_node_modules
    setup_tmp
    for v in "${VARIANTS[@]}"; do
      build_one "${v}" "${tmp}"
    done
    ;;
  analyze | test)
    [ "$#" -eq 2 ] || usage
    valid_variant "$2" || usage
    setup_node_modules
    setup_tmp
    if [ "$1" = analyze ]; then analyze_one "$2" "${tmp}"; else test_one "$2" "${tmp}"; fi
    ;;
  use)
    [ "$#" -eq 2 ] || usage
    valid_variant "$2" || usage
    src="${stash_dir}/fandhe-$2"
    if [ ! -d "${src}" ]; then
      echo "error: ${src} not found. Run: bash bench/hashbrown-mono/spike.sh build" >&2
      exit 1
    fi
    rm -rf "${dist_dir:?}/fandhe"
    mkdir -p "${dist_dir}/fandhe"
    cp -R "${src}/." "${dist_dir}/fandhe/"
    echo "bench/csr/dist/fandhe -> $2"
    ;;
  restore)
    bash "${repo_root}/bench/csr/fandhe/build.sh"
    ;;
  *)
    usage
    ;;
esac
