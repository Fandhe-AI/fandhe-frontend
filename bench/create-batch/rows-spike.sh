#!/usr/bin/env bash
# bench/create-batch/rows-spike.sh: create の行の一括生成（rows.patch）を測るための 3 構成のビルド（#4575）。
# - 固定 BASE を一時ディレクトリへ展開し、batch だけに rows.patch を当てて同一パスでビルドする。
# - 成果物は bench/.tmp/create-rows/<構成>/ へ置く。追跡ファイル・crates/ は変えない。
# - batch だけ snippets/（inline_js の別ファイル）が出る。他の JS と同じ esbuild で minify する。
#
# 使い方:
#   bash bench/create-batch/rows-spike.sh check      # ビルドせず、全パッチが BASE に当たり印が付くかだけ確かめる
#   bash bench/create-batch/rows-spike.sh build      # 全構成をビルドし sha256 を表示（SPIKE_ONLY="<構成> ..." で絞る）
#   bash bench/create-batch/rows-spike.sh counters   # 構成ごとに BENCH_ALLOC_COUNTER=1 の別ビルドを作り、確保・DOM 呼び出しの件数を採る
# 前提: bench/create-revert-check/spike.sh と同じ（pin の wasm-bindgen / wasm-opt、bench/csr の npm ci --ignore-scripts）。
set -euo pipefail

BASE="96bb3cf1104f6f6ce4bf09667b17363d0b184130"
# 構成名:当てるパッチ（空白区切り、左から順）。main-aa は main の成果物の複製（版の印だけ違う A/A 対照）。
VARIANTS=(
  "main:-"
  "main-aa:-"
  "batch:rows"
)

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)"
stash_dir="${repo_root}/bench/.tmp/create-rows"

sha() { shasum -a 256 "$1" | awk '{print $1}'; }

# 構成を識別する版数の印（rows-validate-run.mjs の suffixOf と同じ）。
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

# パッチが実際に効いた印（row_batch.rs の有無）を両方向で確かめる。当たっていなければ失敗する。
verify_applied() {
  local name="$1" w="$2/work"
  local has=0 got=0
  [ "${name}" = batch ] && has=1
  [ -f "${w}/crates/wasm-client/src/row_batch.rs" ] && grep -q 'fw_build_rows' "${w}/crates/wasm-client/src/row_batch.rs" && got=1
  if [ "${got}" -ne "${has}" ]; then
    echo "error: patch state of ${name} is wrong (row_batch=${got} want ${has})." >&2
    exit 1
  fi
}

stamp_meta() {
  local out="$1" name="$2"
  sed -i.bak "s/\"version\":\"\([^\"]*\)\"/\"version\":\"\1$(suffix_of "${name}")\"/" "${out}/meta.json"
  rm -f "${out}/meta.json.bak"
}

# snippets/ の JS を glue と同じ esbuild（--minify --format=esm）で minify する。batch だけ snippets/ があることを両方向で確かめる。
minify_snippets() {
  local out="$1" f n=0 t
  if [ -d "${out}/snippets" ]; then
    while IFS= read -r f; do
      t="$(mktemp "${out}/.snip.XXXXXX")"
      "${node_modules}/.bin/esbuild" "${f}" --minify --format=esm --outfile="${t}" --allow-overwrite --log-level=warning
      mv "${t}" "${f}"
      n=$((n + 1))
    done < <(find "${out}/snippets" -type f -name '*.js')
  fi
  case "${out##*/}" in
    batch) [ "${n}" -ge 1 ] || { echo "error: batch has no snippets." >&2; exit 1; } ;;
    *) [ ! -e "${out}/snippets" ] || { echo "error: ${out##*/} must not have snippets." >&2; exit 1; } ;;
  esac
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
    minify_snippets "${out}"
    stamp_meta "${out}" "${name}"
  fi
  printf '%s  %s wasm\n' "$(sha "${out}/fandhe_bench_bg.wasm")" "${name}"
  printf '%s  %s glue\n' "$(sha "${out}/fandhe_bench.js")" "${name}"
  printf '%s  %s bootstrap\n' "$(sha "${out}/bootstrap.js")" "${name}"
  if [ -d "${out}/snippets" ]; then
    find "${out}/snippets" -type f -name '*.js' | sort | while IFS= read -r f; do printf '%s  %s snippet\n' "$(sha "${f}")" "${name}"; done
  fi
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
    echo "usage: rows-spike.sh check | build | counters" >&2
    exit 2
    ;;
esac
