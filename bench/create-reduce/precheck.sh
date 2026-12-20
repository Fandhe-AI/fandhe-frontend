#!/usr/bin/env bash
# bench/create-reduce/precheck.sh: ビルド直後の決定的な確認（#4594、§70）。時間は測らない。1 つでも落ちれば計測へ進まない。
# - 使うパッチが variants.sh test に合格した版であること（patches/TESTED の sha256 と一致）
# - fandhe の全構成が、固定した版の wasm-opt で最適化してあること（meta.json。#4593 の check-opt.mjs）
# - create 後の DOM の形が base と同じこと、短いラン（reps 3）で rows_ok・escape_ok が真であること
# - 計測アプリの create が、1,000 行すべてを一括の経路で作ること（batch-path.mjs）
# - rows-safety.mjs（XSS ペイロード・非 ASCII・壊した複製・壊れた引数）が、一括の経路で全構成とも通り、base と同じ結果になること
# - adopt では、引き継いだ行の計測アプリも check.mjs（DOM の一致・配線・ハイドレーション・既定エスケープ）と短いランに通すこと
# - 使い方: bash bench/create-reduce/precheck.sh <parts|adopt> <出力ディレクトリ>（CR_ONLY・CR_PATCH_DIR は variants.sh と同じ）
# - 終了コード: 0 = 合格、1 = 不合格
set -uo pipefail
script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)" || exit 1
stage="${1:?usage: precheck.sh <parts|adopt> <out-dir>}"
O="${2:?usage: precheck.sh <parts|adopt> <out-dir>}"
D="${repo_root}/bench/.tmp/create-reduce/${stage}"
patch_dir="${CR_PATCH_DIR:-${script_dir}/patches}"
mkdir -p "${O}"
rc=0
fail() { echo "FAIL: $*" >&2; rc=1; }
names() {
  local n
  while IFS= read -r n; do
    case " ${CR_ONLY:-${n}} " in *" ${n} "*) echo "${n}" ;; esac
  done < <(node "${script_dir}/config.mjs" list "$1")
}
built=()
while IFS= read -r n; do built+=("${n}"); done < <(names "${stage}")
[ "${#built[@]}" -gt 0 ] || { echo "FAIL: no config selected" >&2; exit 1; }

# shellcheck source=patch-record.sh
. "${script_dir}/patch-record.sh"
# shellcheck source=../wasm-opt-pin.sh
. "${repo_root}/bench/wasm-opt-pin.sh"
check_opt() { node "${repo_root}/bench/batch-dist-effect/check-opt.mjs" "$1" "${WASM_OPT_EXPECTED_VERSION}" "${@:2}" || fail "wasm_opt is not the pinned version in $1"; }
wasm=()
for n in "${built[@]}"; do [ "${n}" = vanilla-base ] || wasm+=("${n}"); done
check_opt "${D}" "${wasm[@]}"

safety=""
batch=()
for n in "${built[@]}"; do
  case "${n}" in
    base | base-aa | vanilla-base) ;;
    *) patch_recorded "${patch_dir}/${n}.patch" "${n}" "${patch_dir}/TESTED" || fail "${n}.patch is not recorded in patches/TESTED (run variants.sh test)" ;;
  esac
  node "${repo_root}/bench/stage-timing/run.mjs" --profile create --mode plain --reps 3 --dist "${D}/${n}" --out "${O}/quick-${n}.jsonl" || fail "quick run ${n}"
  node "${script_dir}/validate-run.mjs" "${O}/quick-${n}.jsonl" "${n}" mount 3 || fail "quick run ${n} is invalid"
  # vanilla のページは空白のテキストノードの置き方が違うので、形は比べない（§60）。
  [ "${n}" = vanilla-base ] && continue
  node "${repo_root}/bench/create-stage-timing/dom-shape.mjs" "${D}/${n}" --out "${O}/shape-${n}.json" || fail "shape ${n}"
  node "${repo_root}/bench/create-stage-timing/dom-shape.mjs" --diff "${O}/shape-base.json" "${O}/shape-${n}.json" || fail "shape of ${n} differs from base"
  batch+=("${D}/${n}")
  [ "${n}" = base-aa ] || safety="${safety:+${safety},}${n}"
done
node "${script_dir}/batch-path.mjs" "${batch[@]}" || fail "batch-path.mjs"
if bash "${script_dir}/variants.sh" safety "${stage}"; then
  node "${repo_root}/bench/create-batch/rows-safety.mjs" "${D}-safety" --batched "${safety}" || fail "rows-safety.mjs"
else
  fail "safety build"
fi

if [ "${stage}" = adopt ]; then
  hyd=""
  while IFS= read -r n; do
    hyd="${hyd:+${hyd},}${n}"
    node "${repo_root}/bench/batch-dist-effect/run-hydrated.mjs" --dist "${D}-hyd/${n}" --reps 3 --out "${O}/quick-h-${n}.jsonl" || fail "quick hydrated run ${n}"
    node "${script_dir}/validate-run.mjs" "${O}/quick-h-${n}.jsonl" "${n}" hydrated 3 || fail "quick hydrated run ${n} is invalid"
  done < <(names hydrated)
  IFS=, read -ra hyd_names <<<"${hyd}"
  check_opt "${D}-hyd" "${hyd_names[@]}"
  node "${repo_root}/bench/batch-dist-effect/check.mjs" "${D}-hyd" --configs "${hyd}" || fail "check.mjs"
fi
echo "precheck rc=${rc}"
exit "${rc}"
