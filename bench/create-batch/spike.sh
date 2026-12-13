#!/usr/bin/env bash
# bench/create-batch/spike.sh: create の行生成を 1 回の JS 呼び出しにまとめる案（#4315）の計測用ビルド。
# - 製品コードは変えない。固定 BASE を git archive で一時ディレクトリへ展開し、コピーにだけ
#   create-batch.patch を当てて bench/csr/fandhe/build.sh を実行する（base 版はパッチなし）。
# - 使い方: spike.sh build / spike.sh use base|batch [fandhe|fandhe-counters]。成果物は bench/.tmp/create-batch/（追跡外）。
# - use は指定した成果物（既定 fandhe）だけを差し替え、無ければエラー終了する。計測後は
#   bench/csr/fandhe/build.sh で通常版へ戻す。
# - 環境変数: SPIKE_TMPDIR は本スクリプトが展開先の固定に使う。BENCH_SKIP_WASM_OPT・BENCH_ALLOC_COUNTER は build.sh へそのまま渡る。
set -euo pipefail

BASE="c752fb5c20e23e502e245d4eeb9dc5503a6ffe38"
script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo="$(cd -- "${script_dir}/../.." && pwd)"
store="${repo}/bench/.tmp/create-batch"
dist="${repo}/bench/csr/dist"
patch_file="${script_dir}/create-batch.patch"

cmd="${1:-}"
case "${cmd}" in
  build)
    esbuild_bin="${repo}/bench/csr/node_modules/.bin/esbuild"
    if [ ! -x "${esbuild_bin}" ]; then
      echo "error: ${esbuild_bin} not found (npm ci --ignore-scripts in bench/csr)." >&2
      exit 1
    fi
    if [ "${BENCH_ALLOC_COUNTER:-}" = "1" ]; then
      built_name="fandhe-counters"
    else
      built_name="fandhe"
    fi
    # talc-alloc/spike.sh と同じ配置（${tmp}/work）へ展開する。SPIKE_TMPDIR 指定時は work だけを作り直す。
    if [ -n "${SPIKE_TMPDIR:-}" ]; then
      tmp="${SPIKE_TMPDIR}"
      mkdir -p "${tmp}"
    else
      tmp="$(mktemp -d)"
      trap 'rm -rf "${root:?}"' EXIT
    fi
    root="${tmp}"
    rm -rf "${tmp:?}/work"
    mkdir -p "${tmp}/work"
    git -C "${repo}" archive "${BASE}" crates bench/csr/fandhe bench/wasm-opt-pin.sh bench/wasm-sections.mjs Cargo.toml Cargo.lock rust-toolchain.toml .cargo | tar -x -C "${tmp}/work"
    ln -s "${repo}/bench/csr/node_modules" "${tmp}/work/bench/csr/node_modules"
    # 展開先を独立した repo にする。親の作業ツリー配下だと git apply が対象外パスを黙って飛ばすため。
    git -C "${tmp}/work" init -q
    tmp="${tmp}/work"
    mkdir -p "${store}"
    for variant in base batch; do
      if [ "${variant}" = "batch" ]; then
        (cd "${tmp}" && git apply --check "${patch_file}" && git apply "${patch_file}")
      fi
      (cd "${tmp}" && bash bench/csr/fandhe/build.sh)
      out="${tmp}/bench/csr/dist/${built_name}"
      if [ "${variant}" = "batch" ]; then
        if [ ! -d "${out}/snippets" ]; then
          echo "error: batch build has no snippets/ directory." >&2
          exit 1
        fi
        # glue と同条件で snippet を minify する。
        find "${out}/snippets" -name '*.js' -print0 | while IFS= read -r -d '' f; do
          "${esbuild_bin}" "${f}" --minify --format=esm --outfile="${f}.min" --log-level=warning
          mv "${f}.min" "${f}"
        done
      elif [ -d "${out}/snippets" ]; then
        echo "error: base build unexpectedly has snippets/." >&2
        exit 1
      fi
      sed -i.bak "s/\"version\":\"\([^\"]*\)\"/\"version\":\"\1+spike-${variant}\"/" "${out}/meta.json"
      rm -f "${out}/meta.json.bak"
      rm -rf "${store:?}/${built_name}-${variant}"
      cp -R "${out}" "${store}/${built_name}-${variant}"
    done
    echo "built: ${store}/${built_name}-{base,batch}"
    ;;
  use)
    variant="${2:-}"
    case "${variant}" in
      base | batch) ;;
      *)
        echo "usage: spike.sh use base|batch [fandhe|fandhe-counters]" >&2
        exit 2
        ;;
    esac
    name="${3:-fandhe}"
    case "${name}" in
      fandhe | fandhe-counters) ;;
      *)
        echo "usage: spike.sh use base|batch [fandhe|fandhe-counters]" >&2
        exit 2
        ;;
    esac
    src="${store}/${name}-${variant}"
    if [ ! -d "${src}" ]; then
      echo "error: ${src} not found (run spike.sh build first; fandhe-counters needs BENCH_ALLOC_COUNTER=1)." >&2
      exit 1
    fi
    rm -rf "${dist:?}/${name}"
    mkdir -p "${dist}"
    cp -R "${src}" "${dist}/${name}"
    echo "using ${variant}: ${dist}/${name}"
    ;;
  *)
    echo "usage: spike.sh build | use base|batch [fandhe|fandhe-counters]" >&2
    exit 2
    ;;
esac
