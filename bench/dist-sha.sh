# bench/dist-sha.sh — 計測するビルドの成果物一式の sha256（source して使う）。create-reduce/ と batch-dist-effect/ の session.sh が共用する。
# dist_sha <ディレクトリ>: 全ファイル（wasm・glue・snippets・bootstrap・HTML・meta.json）の相対パスと中身をまとめた 64 桁を出す。
# 失敗（戻り値 1、出力なし）: 本体（wasm か bundle.js）が無い・空、通常のファイル以外が混ざる、読めない・計算できない。
# shellcheck shell=bash
dist_sha() {
  local d="$1" odd list h
  [ -s "${d}/fandhe_bench_bg.wasm" ] || [ -s "${d}/bundle.js" ] || return 1
  odd="$(find "${d}" ! -type f ! -type d)" || return 1
  [ -z "${odd}" ] || return 1
  list="$(set -o pipefail; cd "${d}" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 shasum -a 256)" || return 1
  h="$(set -o pipefail; printf '%s\n' "${list}" | shasum -a 256 | awk '{print $1}')" || return 1
  [[ "${h}" =~ ^[0-9a-f]{64}$ ]] || return 1
  echo "${h}"
}
