#!/usr/bin/env bash
# bench/glue-loader/spike.sh: glue の既定 URL 解決と ArrayBuffer 後戻りを省く構成（#4323）の計測用ビルド。
# - 製品コードは変えない。固定 BASE を git archive で一時ディレクトリへ展開して構成 A を build.sh で作り、
#   同じ cargo 成果物に wasm-bindgen を再実行して B/C/C0/D を作る（wasm は全構成で A の wasm-opt 済みを共用）。
# - 構成: A 現行 / B --omit-default-module-path + 明示 URL / C glue 後加工の自前ローダー（bundle）
#         C0 後加工なしの bundle / D --omit-default-module-path + compileStreaming + initSync（bundle）。
# - 使い方: spike.sh build | use A|B|C|C0|D。成果物は bench/.tmp/glue-loader/（追跡外）。
# - 前提: PATH 上の wasm-bindgen-cli と wasm-opt が bench の lock・pin と一致すること（build.sh が fail-closed で検証）。
# - 計測後は bench/csr/fandhe/build.sh で通常版へ戻す。
set -euo pipefail

BASE="9dd7dc9e63acc136ee09f81fbf30c56df07a866a"
script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo="$(cd -- "${script_dir}/../.." && pwd)"
store="${repo}/bench/.tmp/glue-loader"
dist="${repo}/bench/csr/dist"
ids="A B C C0 D"

cmd="${1:-}"
case "${cmd}" in
  build)
    esbuild_bin="${repo}/bench/csr/node_modules/.bin/esbuild"
    if [ ! -x "${esbuild_bin}" ]; then
      echo "error: ${esbuild_bin} not found (npm ci --ignore-scripts in bench/csr)." >&2
      exit 1
    fi
    tmp="$(mktemp -d)"
    trap 'rm -rf "${tmp:?}"' EXIT
    git -C "${repo}" archive "${BASE}" crates bench/csr/fandhe bench/wasm-opt-pin.sh Cargo.toml Cargo.lock rust-toolchain.toml .cargo | tar -x -C "${tmp}"
    ln -s "${repo}/bench/csr/node_modules" "${tmp}/bench/csr/node_modules"
    (cd "${tmp}" && bash bench/csr/fandhe/build.sh)
    a_dir="${tmp}/bench/csr/dist/fandhe"
    cargo_wasm="${CARGO_TARGET_DIR:-${tmp}/bench/csr/fandhe/target}/wasm32-unknown-unknown/release/fandhe_bench_csr_wasm.wasm"
    if [ ! -f "${cargo_wasm}" ]; then
      echo "error: ${cargo_wasm} not found." >&2
      exit 1
    fi
    rm -rf "${store:?}"
    mkdir -p "${store}"
    # 末尾（window.__bench 以降）は現行 bootstrap.js を共用し、先頭の init 部分だけを構成ごとに差し替える。
    tail_js="${tmp}/tail.js"
    git -C "${repo}" show "${BASE}:bench/csr/fandhe/bootstrap.js" | sed '1,/^await init();$/d' >"${tail_js}"
    if ! grep -q '^window.__bench' "${tail_js}"; then
      echo "error: bootstrap.js tail extraction failed." >&2
      exit 1
    fi
    sha_file="${store}/wasm-sha256.txt"
    : >"${sha_file}"
    printf 'A(wasm-opt済み,全構成で共用) %s\n' "$(shasum -a 256 "${a_dir}/fandhe_bench_bg.wasm" | awk '{print $1}')" >>"${sha_file}"
    ref_sha=""
    for id in ${ids}; do
      raw="${tmp}/raw-${id}"
      flag=()
      case "${id}" in B | D) flag=(--omit-default-module-path) ;; esac
      wasm-bindgen --target web ${flag[@]+"${flag[@]}"} --out-dir "${raw}" --out-name fandhe_bench "${cargo_wasm}"
      sha="$(shasum -a 256 "${raw}/fandhe_bench_bg.wasm" | awk '{print $1}')"
      printf 'raw-%s(wasm-opt前) %s\n' "${id}" "${sha}" >>"${sha_file}"
      if [ -z "${ref_sha}" ]; then
        ref_sha="${sha}"
      elif [ "${sha}" != "${ref_sha}" ]; then
        # 構成 A の wasm-opt 済み wasm を全構成で共用するため、raw が違えば比較が成立しない。
        echo "error: raw wasm differs for ${id} (see wasm-sha256.txt); configs would not share A's wasm." >&2
        exit 1
      fi
      out="${tmp}/out-${id}"
      mkdir -p "${out}"
      cp "${a_dir}/fandhe_bench_bg.wasm" "${a_dir}/index.html" "${out}/"
      sed "s/\"version\":\"\([^\"]*\)\"/\"version\":\"\1+spike-${id}\"/" "${a_dir}/meta.json" >"${out}/meta.json"
      work="${tmp}/work-${id}"
      mkdir -p "${work}"
      cp "${raw}/fandhe_bench.js" "${work}/fandhe_bench.js"
      case "${id}" in
        A) cp "${a_dir}/bootstrap.js" "${out}/bootstrap.js"; cp "${a_dir}/fandhe_bench.js" "${out}/fandhe_bench.js"; continue ;;
        B) head_file="${script_dir}/head-b.js" ;;
        C) head_file="${script_dir}/head-c.js" ;;
        C0) head_file="${script_dir}/head-c0.js" ;;
        D) head_file="${script_dir}/head-d.js" ;;
      esac
      {
        sed 's/__WASM_GLUE__/fandhe_bench.js/' "${head_file}"
        cat "${tail_js}"
      } >"${work}/bootstrap.js"
      case "${id}" in
        B)
          "${esbuild_bin}" "${work}/fandhe_bench.js" --minify --format=esm --outfile="${out}/fandhe_bench.js" --log-level=warning
          "${esbuild_bin}" "${work}/bootstrap.js" --minify --format=esm --outfile="${out}/bootstrap.js" --log-level=warning
          ;;
        C | C0 | D)
          if [ "${id}" = "C" ]; then
            for sym in __wbg_get_imports __wbg_finalize_init; do
              if ! grep -q "^function ${sym}(" "${work}/fandhe_bench.js"; then
                echo "error: glue has no top-level ${sym}; the post-processing cannot be applied." >&2
                exit 1
              fi
            done
            cp "${work}/fandhe_bench.js" "${work}/fandhe_bench.orig.js"
            printf '\nexport { __wbg_get_imports, __wbg_finalize_init };\n' >>"${work}/fandhe_bench.js"
            diff -u --label glue.orig --label glue.c "${work}/fandhe_bench.orig.js" "${work}/fandhe_bench.js" >"${store}/c-glue.diff" || true
            rm -f "${work}/fandhe_bench.orig.js"
          fi
          "${esbuild_bin}" "${work}/bootstrap.js" --bundle --minify --format=esm --outfile="${out}/bootstrap.js" --log-level=warning
          ;;
      esac
    done
    # 残存確認（minify 後の出力に対する grep）。
    chk="${store}/checks.txt"
    : >"${chk}"
    for id in ${ids}; do
      out="${tmp}/out-${id}"
      for pat in arrayBuffer expectedResponseType instantiateStreaming compileStreaming import.meta.url 'console.warn'; do
        n="$(cat "${out}"/*.js | { grep -o -F -- "${pat}" || true; } | wc -l | tr -d ' ')"
        printf '%s %s %s\n' "${id}" "${pat}" "${n}" >>"${chk}"
      done
      for f in bootstrap.js fandhe_bench.js; do
        if [ -f "${out}/${f}" ]; then
          printf '%s %s raw=%s\n' "${id}" "${f}" "$(wc -c <"${out}/${f}" | tr -d ' ')" >>"${chk}"
        fi
      done
      cp -R "${out}" "${store}/fandhe-${id}"
    done
    echo "built: ${store}/fandhe-{A,B,C,C0,D} (checks.txt, wasm-sha256.txt, c-glue.diff)"
    ;;
  use)
    id="${2:-}"
    case "${id}" in
      A | B | C | C0 | D) ;;
      *)
        echo "usage: spike.sh use A|B|C|C0|D" >&2
        exit 2
        ;;
    esac
    src="${store}/fandhe-${id}"
    if [ ! -d "${src}" ]; then
      echo "error: ${src} not found (run spike.sh build first)." >&2
      exit 1
    fi
    rm -rf "${dist:?}/fandhe"
    mkdir -p "${dist}"
    cp -R "${src}" "${dist}/fandhe"
    echo "using ${id}: ${dist}/fandhe"
    ;;
  *)
    echo "usage: spike.sh build | use A|B|C|C0|D" >&2
    exit 2
    ;;
esac
