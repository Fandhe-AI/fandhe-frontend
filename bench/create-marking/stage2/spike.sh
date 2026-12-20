#!/usr/bin/env bash
# bench/create-marking/stage2/spike.sh: 段階 2（§68.10 以降）の計測専用構成のビルド。
# - 固定 BASE を一時ディレクトリへ展開し、構成ごとにパッチを順に当てて同一パスでビルドする。
# - 成果物は bench/.tmp/create-marking/<構成>/ へ置く（段階 1 の fandhe-base・vanilla-base と同じ場所）。製品コードは変えない。
#
# 使い方:
#   bash bench/create-marking/stage2/spike.sh check   # ビルドせず、全パッチが BASE に当たり印が付くかだけ確かめる
#   bash bench/create-marking/stage2/spike.sh build   # 全構成をビルドし sha256 を表示（SPIKE_ONLY="<構成> ..." で絞る）
#   bash bench/create-marking/stage2/spike.sh shape   # ビルド済みの全構成で create 後の表の HTML の sha256 を出し、同じ種別の base と一致するかを確かめる（BENCH_CHROMIUM が要る）
# 前提: 段階 1 と同じ（pin の wasm-bindgen / wasm-opt、bench/csr の npm ci --ignore-scripts）。
set -euo pipefail

BASE="ab1e135bdca3424bab639ecc7e92a49b43f8e1f2"
# 構成名:種別:パッチ（空白区切り・左から順）。種別は fandhe（wasm）か vanilla（esbuild）。パッチ無しは -。
VARIANTS=(
  "fandhe-base:fandhe:-"
  "fandhe-keep3:fandhe:refs"
  "fandhe-noroot:fandhe:refs keep-noroot"
  "fandhe-notext:fandhe:refs keep-notext"
  "fandhe-noret:fandhe:refs keep-noret"
  "fandhe-noout:fandhe:refs keep-noout"
  "fandhe-nowrap:fandhe:refs keep-nowrap"
  "vanilla-base:vanilla:-"
  "vanilla-addwrap:vanilla:vanilla-addwrap"
  "vanilla-addtable:vanilla:vanilla-addtable"
  "vanilla-addout:vanilla:vanilla-addout"
  "vanilla-addstr:vanilla:vanilla-addstr"
)

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)"
stash_dir="${repo_root}/bench/.tmp/create-marking"

sha() { shasum -a 256 "$1" | awk '{print $1}'; }

# run.mjs・layout-cause.mjs が照合する版数の印。
suffix_of() { echo "+spike-$1"; }

# BASE を ${tmp}/work へ展開し、パッチを順に当てる。
prepare_work() {
  local kind="$1" patches="$2" tmp="$3" p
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
  [ "${patches}" = "-" ] && return 0
  for p in ${patches}; do
    git -C "${tmp}/work" apply "${script_dir}/${p}.patch"
  done
}

# パッチが実際に効いた印。当たっていなければ失敗する（無改変の構成を別物として測らない）。
verify_applied() {
  local name="$1" w="$2/work"
  local rb="${w}/crates/wasm-client/src/row_batch.rs" vm="${w}/bench/csr/apps/vanilla/main.js"
  case "${name}" in
    fandhe-base) grep -q 'fw_build_rows(proto, plan, text, ends, fragment) {' "${rb}" && ! grep -q 'KEEP' "${rb}" ;;
    fandhe-keep3) grep -q 'const KEEP: u32 = 3;' "${rb}" ;;
    fandhe-noroot) grep -q 'const KEEP: u32 = 2;' "${rb}" ;;
    fandhe-notext) grep -q 'const KEEP: u32 = 1;' "${rb}" ;;
    fandhe-noret) grep -q 'const KEEP: u32 = 0;' "${rb}" ;;
    fandhe-noout) grep -q 'const KEEP: u32 = 4;' "${rb}" ;;
    fandhe-nowrap) grep -q 'const KEEP: u32 = 8;' "${rb}" && grep -q 't.textContent = text.substring' "${rb}" ;;
    vanilla-base) ! grep -q 'sink\|refs\|decoder' "${vm}" ;;
    vanilla-addwrap) grep -q 'sink = tdId.firstChild' "${vm}" && ! grep -q 'refs' "${vm}" ;;
    vanilla-addtable) grep -q 'refs.set(used++, t2)' "${vm}" ;;
    vanilla-addout) grep -q 'out\[k++\] = tr' "${vm}" ;;
    vanilla-addstr) grep -q 'text.substring(idEnd, pos)' "${vm}" ;;
    *) false ;;
  esac || { echo "error: patch state of ${name} is wrong." >&2; exit 1; }
}

build_one() {
  local name="$1" kind="$2" patches="$3" tmp="$4"
  prepare_work "${kind}" "${patches}" "${tmp}"
  verify_applied "${name}" "${tmp}"
  local out="${stash_dir}/${name}"
  rm -rf "${out:?}"
  mkdir -p "${out}"
  if [ "${kind}" = fandhe ]; then
    ln -s "${node_modules}" "${tmp}/work/bench/csr/node_modules"
    (cd "${tmp}/work" && env -u CARGO_TARGET_DIR bash bench/csr/fandhe/build.sh)
    cp -R "${tmp}/work/bench/csr/dist/fandhe/." "${out}/"
    [ -d "${out}/snippets" ] || { echo "error: ${name} has no snippets/ directory." >&2; exit 1; }
    # 計測時に構成を識別できるよう version へ印を付ける。
    sed -i.bak "s/\"version\":\"\([^\"]*\)\"/\"version\":\"\1$(suffix_of "${name}")\"/" "${out}/meta.json"
    rm -f "${out}/meta.json.bak"
    printf '%s  %s wasm\n' "$(sha "${out}/fandhe_bench_bg.wasm")" "${name}"
    printf '%s  %s glue\n' "$(sha "${out}/fandhe_bench.js")" "${name}"
    printf '%s  %s snippet\n' "$(cat "${out}"/snippets/*/*.js | shasum -a 256 | awk '{print $1}')" "${name}"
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
      IFS=: read -r name kind patches <<<"${v}"
      prepare_work "${kind}" "${patches}" "${tmp}"
      verify_applied "${name}" "${tmp}"
      echo "ok: ${name} (${patches}) on ${BASE:0:9}"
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
      IFS=: read -r name kind patches <<<"${v}"
      selected "${name}" || continue
      build_one "${name}" "${kind}" "${patches}" "${tmp}"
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
  shape)
    # create 後の表が、同じ種別の base と一致すること（HTML の sha256 と、dom-shape.mjs の形: ノード数・テキストノードの分け方を含む）を確かめる。
    declare -a hashes=()
    shape_tmp="$(mktemp -d)"
    trap 'rm -rf "${shape_tmp}"' EXIT
    for v in "${VARIANTS[@]}"; do
      IFS=: read -r name kind _ <<<"${v}"
      selected "${name}" || continue
      [ -d "${stash_dir}/${name}" ] || { echo "error: ${name} is not built." >&2; exit 1; }
      h="$(node "${script_dir}/dom-hash.mjs" "${stash_dir}/${name}")"
      node "${repo_root}/bench/create-stage-timing/dom-shape.mjs" "${stash_dir}/${name}" --out "${shape_tmp}/${name}.json" || { echo "error: dom-shape failed for ${name}." >&2; exit 1; }
      echo "${h}  ${name}"
      hashes+=("${kind}:${name}:${h}")
    done
    rc=0
    for e in "${hashes[@]}"; do
      IFS=: read -r kind name h <<<"${e}"
      for b in "${hashes[@]}"; do
        IFS=: read -r bk bn bh <<<"${b}"
        if [ "${bk}" = "${kind}" ] && [ "${bn}" = "${kind}-base" ] && [ "${bh}" != "${h}" ]; then echo "error: ${name} differs from ${bn}." >&2; rc=1; fi
      done
    done
    for e in "${hashes[@]}"; do
      IFS=: read -r kind name _ <<<"${e}"
      [ "${name}" = "${kind}-base" ] && continue
      node "${repo_root}/bench/create-stage-timing/dom-shape.mjs" --diff "${shape_tmp}/${kind}-base.json" "${shape_tmp}/${name}.json" > /dev/null || { echo "error: ${name} shape differs from ${kind}-base." >&2; rc=1; }
    done
    [ "${rc}" -eq 0 ] && echo "ok: every build matches its base."
    exit "${rc}"
    ;;
  *)
    echo "usage: spike.sh check | build | shape" >&2
    exit 2
    ;;
esac
