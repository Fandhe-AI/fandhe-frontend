# shellcheck shell=bash
# patches/AUDITED・TESTED の照合（source して使う）。
# patch_recorded <パッチのファイル> <名前> <記録のファイル>: 「<sha256>  <名前>」の行が記録にあれば 0。
# patch_sha <パッチのファイル>: 64 桁の sha256 を出す。空・計算できない・64 桁の hex でないときは、何も出さずに 1 を返す。
# patch_unchanged <sha256> <ファイル>...: どのファイルの中身も、その sha256 のままなら 0。
patch_sha() {
  local h
  [ -s "$1" ] || return 1
  h="$(set -o pipefail; shasum -a 256 "$1" | awk '{print $1}')" || return 1
  [[ "${h}" =~ ^[0-9a-f]{64}$ ]] || return 1
  echo "${h}"
}
patch_unchanged() {
  local want="$1" f h
  shift
  for f in "$@"; do
    h="$(patch_sha "${f}")" && [ "${h}" = "${want}" ] || return 1
  done
}
patch_recorded() {
  local h
  h="$(patch_sha "$1")" || return 1
  grep -qxF "${h}  $2" "$3" 2>/dev/null || return 1
}
