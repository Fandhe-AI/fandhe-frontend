#!/usr/bin/env bash
# bench/intern/spike.sh: wasm-bindgen の文字列 intern の損益を測るための計測専用スパイク（#4319）。
# - 製品コードは変えない。固定 BASE を git archive で一時ディレクトリへ展開し、そのコピーにだけパッチを当てる。
# - 使い方: spike.sh build | spike.sh use <base|feat|intern|intern-nofeat> | spike.sh restore
#   build: 4 版を bench/.tmp/intern/<variant>/ へビルド（追跡外）し wasm の sha256 を出力する
#   use:   bench/csr/dist/fandhe を指定版へ差し替える（計測後は restore で通常版へ戻す）
# - 前提: PATH 上の wasm-bindgen-cli / wasm-opt が bench/csr/fandhe/build.sh の pin と一致、bench/csr で npm ci --ignore-scripts 済み
set -euo pipefail

BASE="${INTERN_SPIKE_BASE:-e9b27268652f2ab34ac28439f177c6337fcef5aa}"
here="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd -- "${here}/../.." && pwd)"
out_root="${repo}/bench/.tmp/intern"
variants=(base feat intern intern-nofeat)

build_variant() (
  # サブシェルで実行し、失敗時（errexit）も EXIT トラップで一時ディレクトリを消す
  local v="$1" work
  work="$(mktemp -d)"
  # shellcheck disable=SC2064
  trap "rm -rf '${work:?}'" EXIT
  git -C "${repo}" archive "${BASE}" crates bench/csr/fandhe bench/wasm-opt-pin.sh Cargo.toml Cargo.lock rust-toolchain.toml .cargo | tar -x -C "${work}"
  mkdir -p "${work}/bench/csr/dist"
  ln -s "${repo}/bench/csr/node_modules" "${work}/bench/csr/node_modules"
  case "${v}" in
    base) ;;
    feat) (cd "${work}" && git apply "${here}/feat.patch") ;;
    intern) (cd "${work}" && git apply "${here}/feat.patch" "${here}/intern-calls.patch") ;;
    intern-nofeat) (cd "${work}" && git apply "${here}/intern-calls.patch") ;;
  esac
  (cd "${work}" && CARGO_TARGET_DIR="${work}/target" bash bench/csr/fandhe/build.sh)
  rm -rf "${out_root:?}/${v}"
  mkdir -p "${out_root}/${v}"
  cp -R "${work}/bench/csr/dist/fandhe/." "${out_root}/${v}/"
  sed -i.bak "s/\"version\":\"\([^\"]*\)\"/\"version\":\"\1+spike-${v}\"/" "${out_root}/${v}/meta.json"
  rm -f "${out_root}/${v}/meta.json.bak"
  echo "wasm-sha256 ${v} $(shasum -a 256 "${out_root}/${v}/fandhe_bench_bg.wasm" | awk '{print $1}')"
)

case "${1:-}" in
  build) for v in "${variants[@]}"; do build_variant "${v}"; done ;;
  use)
    v="${2:?variant required}"
    case "${v}" in
      base|feat|intern|intern-nofeat) ;;
      *) echo "error: unknown variant: ${v}" >&2; exit 2 ;;
    esac
    [ -d "${out_root}/${v}" ] || { echo "error: run build first (${out_root}/${v} missing)" >&2; exit 1; }
    rm -rf "${repo}/bench/csr/dist/fandhe"
    mkdir -p "${repo}/bench/csr/dist/fandhe"
    cp -R "${out_root}/${v}/." "${repo}/bench/csr/dist/fandhe/"
    ;;
  restore) bash "${repo}/bench/csr/fandhe/build.sh" ;;
  *) echo "usage: spike.sh build | use <variant> | restore" >&2; exit 2 ;;
esac
