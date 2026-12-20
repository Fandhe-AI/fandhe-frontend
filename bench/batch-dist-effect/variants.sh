#!/usr/bin/env bash
# bench/batch-dist-effect/variants.sh: 計測する 3 構成（batch・batch-aa・rowwise）のビルド（#4593）。
# - batch: BASE のまま。batch-aa: batch の成果物の複製（版数の印だけ違う A/A の対照）
# - rowwise: rowwise.patch を当てる。一括のコードは wasm に残すが、入口で `black_box(false)` を見て必ず 1 行ずつの経路へ戻る
# - BASE（既定は固定の main の sha、BDE_BASE で上書き）の crates を一時ディレクトリへ展開し、アプリは本ツリーの
#   bench/batch-dist-effect をそのまま使う。構成ごとに同じパスで順にビルドする（パスが変わると wasm の関数の並びも変わりうる）
# - 成果物は bench/.tmp/batch-dist-effect/<構成>/（配布物）と bench/.tmp/batch-dist-effect-raw/<構成>.wasm（関数名つき）へ置く。追跡ファイル・crates/ は変えない
#
# 使い方:
#   bash bench/batch-dist-effect/variants.sh check   # ビルドせず、パッチが BASE に当たり印が付くかを両方向で確かめる
#   bash bench/batch-dist-effect/variants.sh build   # 全構成をビルドし sha256 と確認結果を表示する（BDE_ONLY="<構成> ..." で絞る）
# 前提: bench/csr/fandhe/build.sh と同じ（pin の wasm-bindgen / wasm-opt、bench/csr で npm ci --ignore-scripts）。
set -euo pipefail

BASE="${BDE_BASE:-ab1e135bdca3424bab639ecc7e92a49b43f8e1f2}"
VARIANTS=("batch:-" "batch-aa:-" "rowwise:rowwise")

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)"
stash_dir="${repo_root}/bench/.tmp/batch-dist-effect"

sha() { shasum -a 256 "$1" | awk '{print $1}'; }
suffix_of() { echo "+bde-$1"; }

# BASE の crates 等を ${tmp}/work へ展開し、アプリを重ね、パッチを当てる。
prepare_work() {
  local patches="$1" tmp="$2" p
  rm -rf "${tmp:?}/work"
  mkdir -p "${tmp}/work"
  git -C "${repo_root}" archive "${BASE}" crates bench/wasm-opt-pin.sh bench/wasm-path-remap.sh bench/wasm-sections.mjs \
    Cargo.toml Cargo.lock clippy.toml rust-toolchain.toml .cargo | tar -x -C "${tmp}/work"
  tar -C "${repo_root}" -cf - --exclude=target --exclude=dist bench/batch-dist-effect | tar -x -C "${tmp}/work"
  # 展開先を独立した repo にする（親の作業ツリー配下だと git apply が対象外パスを黙って飛ばす）。
  git -C "${tmp}/work" init -q
  [ "${patches}" = "-" ] && return 0
  for p in ${patches}; do
    git -C "${tmp}/work" apply "${script_dir}/${p}.patch"
  done
}

# パッチが実際に効いた印を両方向で確かめる。rowwise だけが入口の `black_box(false)` を持つ。
verify_applied() {
  local name="$1" w="$2/work" gate=0 want=0
  [ "${name}" = rowwise ] && want=1
  grep -q 'black_box(false)' "${w}/crates/wasm-client/src/template_list.rs" && gate=1
  grep -q 'fw_build_rows' "${w}/crates/wasm-client/src/row_batch.rs" || { echo "error: ${name}: BASE has no batch code (row_batch.rs)." >&2; exit 1; }
  if [ "${gate}" -ne "${want}" ]; then
    echo "error: patch state of ${name} is wrong (gate=${gate} want ${want})." >&2
    exit 1
  fi
}

stamp_meta() {
  local out="$1" name="$2"
  sed -i.bak "s/\"version\":\"\([^\"]*\)\"/\"version\":\"\1$(suffix_of "${name}")\"/" "${out}/meta.json"
  rm -f "${out}/meta.json.bak"
}

# 配布物の確認（両構成とも一括のコードが wasm に残る・公開名が残る）。実行時の呼び出し回数は precheck.sh が確かめる。
verify_dist() {
  local out="$1" name="${1##*/}" n
  n="$(node "${script_dir}/wasm-surface.mjs" "${out}/fandhe_bench_bg.wasm")"
  echo "surface ${name}: ${n}"
  node "${script_dir}/wasm-surface.mjs" --check "${out}/fandhe_bench_bg.wasm" >/dev/null
  [ -n "$(find "${out}/snippets" -type f -name '*.js' 2>/dev/null)" ] || { echo "error: ${name} has no snippets/ (the batch JS is missing)." >&2; exit 1; }
}

build_one() {
  local name="$1" patches="$2" tmp="$3" out="${stash_dir}/$1"
  rm -rf "${out:?}"
  mkdir -p "${out}"
  if [ "${name}" = batch-aa ]; then
    [ -d "${stash_dir}/batch" ] || { echo "error: build batch before batch-aa." >&2; exit 1; }
    cp -R "${stash_dir}/batch/." "${out}/"
    sed -i.bak "s/+bde-batch\"/$(suffix_of batch-aa)\"/" "${out}/meta.json"
    rm -f "${out}/meta.json.bak"
  else
    prepare_work "${patches}" "${tmp}"
    verify_applied "${name}" "${tmp}"
    mkdir -p "${tmp}/work/bench/csr"
    ln -s "${node_modules}" "${tmp}/work/bench/csr/node_modules"
    (cd "${tmp}/work" && env -u CARGO_TARGET_DIR bash bench/batch-dist-effect/app/build.sh)
    cp -R "${tmp}/work/bench/batch-dist-effect/dist/." "${out}/"
    mkdir -p "${stash_dir}-raw"
    cp "${tmp}/work/bench/batch-dist-effect/app/target/wasm32-unknown-unknown/release/fandhe_bench_dist_wasm.wasm" "${stash_dir}-raw/${name}.wasm"
    stamp_meta "${out}" "${name}"
  fi
  verify_dist "${out}"
  printf '%s  %s wasm\n' "$(sha "${out}/fandhe_bench_bg.wasm")" "${name}"
  printf '%s  %s glue\n' "$(sha "${out}/fandhe_bench.js")" "${name}"
  printf '%s  %s bootstrap\n' "$(sha "${out}/bootstrap.js")" "${name}"
  find "${out}/snippets" -type f -name '*.js' | sort | while IFS= read -r f; do printf '%s  %s snippet\n' "$(sha "${f}")" "${name}"; done
}

# bench/csr の node_modules（esbuild）。BENCH_NODE_MODULES で上書きできる。
resolve_node_modules() {
  node_modules="${BENCH_NODE_MODULES:-${repo_root}/bench/csr/node_modules}"
  if [ ! -x "${node_modules}/.bin/esbuild" ]; then
    echo "error: esbuild not found under ${node_modules}. Run: (cd bench/csr && npm ci --ignore-scripts)" >&2
    exit 1
  fi
  node_modules="$(cd -- "${node_modules}" && pwd)"
}

selected() {
  [ -z "${BDE_ONLY:-}" ] || case " ${BDE_ONLY} " in *" $1 "*) true ;; *) false ;; esac
}

case "${1:-}" in
  check)
    tmp="$(mktemp -d)"
    trap 'rm -rf "${tmp:?}"' EXIT
    for v in "${VARIANTS[@]}"; do
      IFS=: read -r name patches <<<"${v}"
      [ "${name}" = batch-aa ] && continue
      prepare_work "${patches}" "${tmp}"
      verify_applied "${name}" "${tmp}"
      echo "ok: ${name} (${patches}) applies to ${BASE:0:9}"
    done
    ;;
  build)
    if [ -n "${BENCH_ALLOC_COUNTER:-}" ] && [ "${BENCH_ALLOC_COUNTER}" != "0" ]; then
      echo "error: BENCH_ALLOC_COUNTER is not supported for timing builds." >&2
      exit 1
    fi
    if [ -n "${BDE_TMPDIR:-}" ]; then
      tmp="${BDE_TMPDIR}"
      mkdir -p "${tmp}"
    else
      tmp="$(mktemp -d)"
      trap 'rm -rf "${tmp:?}"' EXIT
    fi
    resolve_node_modules
    mkdir -p "${stash_dir}"
    for v in "${VARIANTS[@]}"; do
      IFS=: read -r name patches <<<"${v}"
      selected "${name}" || continue
      build_one "${name}" "${patches}" "${tmp}"
    done
    ;;
  *)
    echo "usage: variants.sh check|build" >&2
    exit 2
    ;;
esac
