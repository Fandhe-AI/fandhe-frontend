#!/usr/bin/env bash
# bench/create-revert-check/spike.sh: #4564・#4565 の効果を測るための 5 構成のビルド（#4574）。
# - 固定 BASE を一時ディレクトリへ展開し、構成ごとに逆差分を当てて同一パスでビルドする。
# - 成果物は bench/.tmp/create-revert-check/<構成>/ へ置く。追跡ファイル・crates/ は変えない。
#
# 使い方:
#   bash bench/create-revert-check/spike.sh check      # ビルドせず、全パッチが BASE に当たり印が付くかだけ確かめる
#   bash bench/create-revert-check/spike.sh build      # 全構成をビルドし sha256 を表示（SPIKE_ONLY="<構成> ..." で絞る）
#   bash bench/create-revert-check/spike.sh counters   # 構成ごとに BENCH_ALLOC_COUNTER=1 の別ビルドを作り、確保・DOM 呼び出しの件数を採る
# 前提: bench/create-stage-timing/spike.sh と同じ（pin の wasm-bindgen / wasm-opt、bench/csr の npm ci --ignore-scripts）。
set -euo pipefail

BASE="a0e174ce75f28e77f83f51f2190abda030edbd7f"
# 構成名:当てる逆差分（空白区切り、左から順）。main-aa は main の成果物の複製（版の印だけ違う A/A 対照）。
VARIANTS=(
  "main:-"
  "main-aa:-"
  "no4564:revert-4564"
  "no4565:revert-4565"
  "none:revert-4565 revert-4564"
)

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)"
stash_dir="${repo_root}/bench/.tmp/create-revert-check"

sha() { shasum -a 256 "$1" | awk '{print $1}'; }

# 構成を識別する版数の印（validate-run.mjs の suffixOf と同じ）。
suffix_of() { echo "+spike-$1"; }

# BASE を ${tmp}/work へ展開し、パッチを順に当てる。tree は fandhe（ビルド用）か full（counters 用）。
prepare_work() {
  local patches="$1" tmp="$2" tree="${3:-fandhe}" p
  rm -rf "${tmp:?}/work"
  mkdir -p "${tmp}/work"
  if [ "${tree}" = full ]; then
    git -C "${repo_root}" archive "${BASE}" crates bench Cargo.toml Cargo.lock rust-toolchain.toml .cargo | tar -x -C "${tmp}/work"
  else
    git -C "${repo_root}" archive "${BASE}" crates bench/csr/fandhe bench/wasm-opt-pin.sh bench/wasm-path-remap.sh bench/wasm-sections.mjs \
      Cargo.toml Cargo.lock rust-toolchain.toml .cargo | tar -x -C "${tmp}/work"
  fi
  # 展開先を独立した repo にする（親の作業ツリー配下だと git apply が対象外パスを黙って飛ばす）。
  git -C "${tmp}/work" init -q
  [ "${patches}" = "-" ] && return 0
  for p in ${patches}; do
    git -C "${tmp}/work" apply "${script_dir}/${p}.patch"
  done
}

# 逆差分が実際に効いた印を両方向で確かめる。当たっていなければ失敗する。
verify_applied() {
  local name="$1" w="$2/work"
  local dom="${w}/crates/wasm-client/src/template_dom.rs" slot="${w}/crates/wasm-client/src/template_slot.rs"
  local has4564=1 has4565=1
  case "${name}" in
    no4564 | none) has4564=0 ;;
  esac
  case "${name}" in
    no4565 | none) has4565=0 ;;
  esac
  local got4564=0 got4565=0
  grep -q 'fn set_prev_from' "${slot}" && got4564=1
  grep -q 'fn prev_capacity_hint' "${slot}" && got4565=1
  if [ "${got4564}" -ne "${has4564}" ] || [ "${got4565}" -ne "${has4565}" ]; then
    echo "error: patch state of ${name} is wrong (set_prev_from=${got4564} want ${has4564}, prev_capacity_hint=${got4565} want ${has4565})." >&2
    exit 1
  fi
  [ -f "${dom}" ] || { echo "error: ${dom} missing." >&2; exit 1; }
}

stamp_meta() {
  local out="$1" name="$2"
  sed -i.bak "s/\"version\":\"\([^\"]*\)\"/\"version\":\"\1$(suffix_of "${name}")\"/" "${out}/meta.json"
  rm -f "${out}/meta.json.bak"
}

build_one() {
  local name="$1" patches="$2" tmp="$3" out="${stash_dir}/$1"
  rm -rf "${out:?}"
  mkdir -p "${out}"
  if [ "${name}" = main-aa ]; then
    [ -d "${stash_dir}/main" ] || { echo "error: build main before main-aa." >&2; exit 1; }
    cp -R "${stash_dir}/main/." "${out}/"
    # main の印を A/A の印へ差し替える。
    sed -i.bak "s/+spike-main\"/$(suffix_of main-aa)\"/" "${out}/meta.json"
    rm -f "${out}/meta.json.bak"
  else
    prepare_work "${patches}" "${tmp}"
    verify_applied "${name}" "${tmp}"
    ln -s "${node_modules}" "${tmp}/work/bench/csr/node_modules"
    (cd "${tmp}/work" && env -u CARGO_TARGET_DIR bash bench/csr/fandhe/build.sh)
    cp -R "${tmp}/work/bench/csr/dist/fandhe/." "${out}/"
    stamp_meta "${out}" "${name}"
  fi
  printf '%s  %s wasm\n' "$(sha "${out}/fandhe_bench_bg.wasm")" "${name}"
  printf '%s  %s glue\n' "$(sha "${out}/fandhe_bench.js")" "${name}"
  printf '%s  %s bootstrap\n' "$(sha "${out}/bootstrap.js")" "${name}"
}

resolve_node_modules() {
  node_modules="${BENCH_NODE_MODULES:-${repo_root}/bench/csr/node_modules}"
  if [ ! -x "${node_modules}/.bin/esbuild" ]; then
    echo "error: esbuild not found under ${node_modules}. Run: (cd bench/csr && npm ci --ignore-scripts)" >&2
    exit 1
  fi
  node_modules="$(cd -- "${node_modules}" && pwd)"
}

selected() {
  [ -z "${SPIKE_ONLY:-}" ] || case " ${SPIKE_ONLY} " in *" $1 "*) true ;; *) false ;; esac
}

case "${1:-}" in
  check)
    tmp="$(mktemp -d)"
    trap 'rm -rf "${tmp:?}"' EXIT
    for v in "${VARIANTS[@]}"; do
      IFS=: read -r name patches <<<"${v}"
      [ "${name}" = main-aa ] && continue
      prepare_work "${patches}" "${tmp}"
      verify_applied "${name}" "${tmp}"
      echo "ok: ${name} (${patches}) applies to ${BASE:0:9}"
    done
    ;;
  build)
    if [ -n "${BENCH_ALLOC_COUNTER:-}" ] && [ "${BENCH_ALLOC_COUNTER}" != "0" ]; then
      echo "error: BENCH_ALLOC_COUNTER is not supported for timing builds (use the counters subcommand)." >&2
      exit 1
    fi
    resolve_node_modules
    if [ -n "${SPIKE_TMPDIR:-}" ]; then
      tmp="${SPIKE_TMPDIR}"
      mkdir -p "${tmp}"
    else
      tmp="$(mktemp -d)"
      trap 'rm -rf "${tmp:?}"' EXIT
    fi
    mkdir -p "${stash_dir}"
    for v in "${VARIANTS[@]}"; do
      IFS=: read -r name patches <<<"${v}"
      selected "${name}" || continue
      build_one "${name}" "${patches}" "${tmp}"
    done
    ;;
  counters)
    resolve_node_modules
    tmp="$(mktemp -d)"
    trap 'rm -rf "${tmp:?}"' EXIT
    for v in "${VARIANTS[@]}"; do
      IFS=: read -r name patches <<<"${v}"
      [ "${name}" = main-aa ] && continue
      selected "${name}" || continue
      prepare_work "${patches}" "${tmp}" full
      verify_applied "${name}" "${tmp}"
      ln -s "${node_modules}" "${tmp}/work/bench/csr/node_modules"
      (cd "${tmp}/work" && env -u CARGO_TARGET_DIR BENCH_ALLOC_COUNTER=1 bash bench/csr/fandhe/build.sh >/dev/null)
      echo "== counters ${name}"
      (cd "${tmp}/work" && node bench/csr/run_counters.mjs --framework fandhe)
    done
    ;;
  *)
    echo "usage: spike.sh check | build | counters" >&2
    exit 2
    ;;
esac
