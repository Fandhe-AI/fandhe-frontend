# shellcheck shell=bash
# patches/AUDITED・TESTED の照合（source して使う）。
# patch_recorded <パッチのファイル> <名前> <記録のファイル>: 「<sha256>  <名前>」の行が記録にあれば 0。
# sha256 を計算できない・64 桁の hex でないときは、記録を見ずに 1 を返す。
patch_recorded() {
  local h
  [ -s "$1" ] || return 1
  h="$(set -o pipefail; shasum -a 256 "$1" | awk '{print $1}')" || return 1
  [[ "${h}" =~ ^[0-9a-f]{64}$ ]] || return 1
  grep -qxF "${h}  $2" "$3" 2>/dev/null || return 1
}
