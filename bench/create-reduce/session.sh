#!/usr/bin/env bash
# bench/create-reduce/session.sh: create の操作時間を縮める案の計測ドライバー（#4594、§70）。静かさの確認・ビルド・確認・セッション・判定までを回す。
# 回し方（静かさの gate・やり直し・再開）は bench/create-batch/rows-session.sh と bench/batch-dist-effect/session.sh と同じ。
# - 使い方: bash bench/create-reduce/session.sh <screen|adopt> <出力ディレクトリ>
#   screen: 9 構成の create だけ。plain の全ラウンドの後に、参考の trace ランを構成ごとに 1 回足す
#   adopt: 4 構成の create・update・clear と、vanilla 以外の 3 構成の引き継いだ行の update。環境変数 CR_KEPT に段階 1 の kept.json を渡す
#   CR_PRINT_ORDER=1 なら計測せず、構成の順だけを出す
# - 再開: 同じ出力ディレクトリを渡すと build-sha.txt のビルドを使い回す。WAITED_S・START_ATTEMPT・LAST_END で上限と間隔を引き継ぐ
# - 手元の試走だけ: CR_NO_QUIET=1・CR_ONLY・CR_PATCH_DIR・CR_SESSIONS・CR_ROUNDS・CR_REPS・CR_GAP_S。使うと events.log に RELAXED が残り、判定を出さない
# - 出力: env.txt（OS・CPU・道具と Chrome の版・コミット）、raw/（ランごとの JSONL・events.log・quiet.log）、build.json（大きさ・パッチの sha256）、agg/（構成別の JSONL・build.json・judge.md・result.json）、precheck/
# - 終了コード: 0 = 完了、2 = 使い方、3 = 待ちの上限、4 = パッチや #4593 の道具の不足・ビルド失敗、5 = 集計失敗、6 = ビルド直後の確認に不合格、7 = ビルドの sha の不一致、8 = all の中身が段階 1 の結果と合わない、9 = 作業ツリーに変更がある・環境の値が取れない・再開で環境が前と違う
set -uo pipefail
script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)"
STAGE="${1:-}"
OUT="${2:-}"
case "${STAGE}" in screen | adopt) ;; *) OUT="" ;; esac
[ -n "${OUT}" ] || { echo "usage: session.sh <screen|adopt> <out-dir>" >&2; exit 2; }
RAW="${OUT}/raw"
EV="${RAW}/events.log"
QL="${RAW}/quiet.log"
D="${repo_root}/bench/.tmp/create-reduce/${STAGE}"
cfg() { node "${script_dir}/config.mjs" "$@"; }

relaxed=()
for v in CR_NO_QUIET CR_ONLY CR_PATCH_DIR CR_SESSIONS CR_ROUNDS CR_REPS CR_GAP_S; do [ -n "${!v:-}" ] && relaxed+=("${v}"); done
RUNS=()
while IFS= read -r n; do
  case " ${CR_ONLY:-${n}} " in *" ${n} "*) RUNS+=("${n}") ;; esac
done < <(cfg list "${STAGE}")
SESSIONS="${CR_SESSIONS:-$(cfg sessions "${STAGE}")}"
ROUNDS="${CR_ROUNDS:-$(cfg rounds "${STAGE}")}"
GAP_S="${CR_GAP_S:-1200}"
REPS="${CR_REPS:-300}"
TRACE_REPS="${CR_REPS:-100}"
[ "${#RUNS[@]}" -gt 0 ] && [ -n "${SESSIONS}" ] && [ -n "${ROUNDS}" ] || { echo "error: could not read config.mjs." >&2; exit 2; }
MAX_ATTEMPTS=$((SESSIONS + 2))
WAIT_BUDGET_S=14400
# gate の最短時間（10 回の通過 = 確認 10 回 + 30 秒の待ち 9 回）。
GATE_MIN_S=420
waited="${WAITED_S:-0}"
rot_base=0

# ラウンド $1 の $2 番目（0 始まり）に走らせる構成。回転は「採れたセッション数 × ラウンド数 + ラウンド − 1」を構成数で割った余り。
spec_at() { echo "${RUNS[$((($2 + rot_base + $1 - 1) % ${#RUNS[@]}))]}"; }
if [ "${CR_PRINT_ORDER:-0}" = 1 ]; then
  for ((s = 0; s < SESSIONS; s++)); do
    rot_base=$((s * ROUNDS))
    for ((k = 1; k <= ROUNDS; k++)); do
      line=""
      for ((i = 0; i < ${#RUNS[@]}; i++)); do line="${line} $(spec_at "${k}" "${i}")"; done
      echo "${line# }"
    done
  done
  exit 0
fi
# 段階 2 の all は、段階 1 で残った案（と規則で外した案）だけでできていること。
if [ "${STAGE}" = adopt ] && [ "${#relaxed[@]}" -eq 0 ]; then
  cfg check-all "${CR_KEPT:?set CR_KEPT to the stage 1 result (kept.json)}" "${script_dir}/patches/all.list" || exit 8
fi
PATCH_DIR="${CR_PATCH_DIR:-${script_dir}/patches}"
mkdir -p "${RAW}" "${OUT}/agg"
ev() { echo "$(date '+%F %T') $*" >> "${EV}"; }
# 途中から緩めた出力も試走として扱う。
[ "${#relaxed[@]}" -gt 0 ] && ev "RELAXED ${relaxed[*]}"
is_relaxed() { grep -q ' RELAXED ' "${EV}" 2>/dev/null; }

# 静かさの確認（3 標本 × 5 秒）。規則・ログ書式は bench/quiet/README.md を正とする。0 以外は静かでない（fail-closed）。
quiet3() {
  [ "${CR_NO_QUIET:-0}" = 1 ] && return 0
  node "${repo_root}/bench/quiet/check.mjs" --label "$1" --log "${QL}" >/dev/null
}
# ラン直前: 直前のランの後始末（fseventsd 等）が収まるのを最大 SETTLE_S 秒待つ。
SETTLE_S=120
settle() {
  local end=$(($(date +%s) + SETTLE_S))
  until quiet3 "$1"; do
    [ "$(date +%s)" -ge "${end}" ] && return 1
    sleep 5
  done
  return 0
}
# 静かな状態が GATE_PASSES 回（30 秒おき）続くまで待つ。待ちの合計が上限に達したら 3 で終える。
GATE_PASSES=10
gate() {
  local n=0
  [ "${CR_NO_QUIET:-0}" = 1 ] && return 0
  while [ "${n}" -lt "${GATE_PASSES}" ]; do
    if quiet3 "$1"; then
      n=$((n + 1))
      [ "${n}" -lt "${GATE_PASSES}" ] && { sleep 30; waited=$((waited + 40)); }
      continue
    fi
    n=0
    if [ "${waited}" -ge "${WAIT_BUDGET_S}" ]; then ev "UNVERIFIED gate=$1 waited=${waited}s (quiet budget exhausted)"; ev "GATE_ABORT $1 waited=${waited}s"; exit 3; fi
    sleep 60
    waited=$((waited + 70))
  done
  ev "QUIET_OK $1 waited=${waited}s"
}

# 計測するビルド（adopt は引き継いだ行のアプリも含む）の中身の sha256。
dirs() {
  local n
  for n in "${RUNS[@]}"; do
    echo "${D}/${n}"
    if [ "${STAGE}" = adopt ] && [ "${n}" != vanilla-base ]; then echo "${D}-hyd/${n}"; fi
  done
}
sha_all() {
  local d
  while IFS= read -r d; do
    echo "${d#"${D%/*}/"} $(cd "${d}" && find . -type f \( -name '*.wasm' -o -name '*.js' -o -name '*.html' -o -name meta.json \) | LC_ALL=C sort | while IFS= read -r f; do shasum -a 256 "${f}"; done | shasum -a 256 | awk '{print $1}')"
  done < <(dirs)
}
# 合わなければ、以後の試行も同じビルドを測れないので止める。
require_sha() {
  if sha_all | diff -q - "${OUT}/build-sha.txt" >/dev/null; then ev "SHA_OK $1"; return 0; fi
  ev "SHA_MISMATCH $1"
  exit 7
}

run_kind() { # <kind> <構成> <出力>
  case "$1" in
    create) node "${repo_root}/bench/stage-timing/run.mjs" --profile create --mode plain --ops create --reps "${REPS}" --dist "${D}/$2" --out "$3" ;;
    mount) node "${repo_root}/bench/stage-timing/run.mjs" --profile create --mode plain --reps "${REPS}" --dist "${D}/$2" --out "$3" ;;
    hydrated) node "${repo_root}/bench/batch-dist-effect/run-hydrated.mjs" --reps "${REPS}" --dist "${D}-hyd/$2" --out "$3" ;;
    trace) node "${repo_root}/bench/create-stage-timing/layout-probe.mjs" "${D}/$2" --mode trace --reps "${TRACE_REPS}" --out "$3" ;;
  esac
}
# 1 回の計測と検証。0 = 有効、2 = 無効。
measure() { # <kind> <構成> <出力>
  local f="$3" rc reps="${REPS}"
  [ "$1" = trace ] && reps="${TRACE_REPS}"
  rm -f "${f}"
  run_kind "$1" "$2" "${f}" 2> "${f%.jsonl}.stderr"
  rc=$?
  ev "RUN ${f##*/} rc=${rc}"
  [ "${rc}" -eq 0 ] && node "${script_dir}/validate-run.mjs" "${f}" "$2" "$1" "${reps}" 2>> "${f%.jsonl}.stderr" && return 0
  ev "INVALID ${f##*/}"
  return 2
}

# one_run <attempt> <round> <構成> <sfx>: 0 = 有効、1 = 静かさに当たった、2 = 無効。adopt は mount と引き継いだ行を続けて採り、両方が有効なときだけ採る。
one_run() {
  local key="t$1-r$2-$3" name="$3" f kind=create
  f="${RAW}/${key}$4.jsonl"
  settle "${key}$4" || return 1
  [ "${STAGE}" = adopt ] && kind=mount
  measure "${kind}" "${name}" "${f}" || return 2
  if [ "${STAGE}" = adopt ] && [ "${name}" != vanilla-base ]; then
    measure hydrated "${name}" "${f%.jsonl}-h.jsonl" || return 2
    echo "h-${key} ${f%.jsonl}-h.jsonl" >> "${RAW}/valid.list"
  fi
  echo "${key} ${f}" >> "${RAW}/valid.list"
  return 0
}

# round <attempt> <round> <sfx>: 0 = 完了、1 = 静かさに当たった、2 = 無効が 2 回続いた
round() {
  local i r spec
  for ((i = 0; i < ${#RUNS[@]}; i++)); do
    spec="$(spec_at "$2" "${i}")"
    one_run "$1" "$2" "${spec}" "$3"; r=$?
    if [ "${r}" -eq 2 ]; then
      one_run "$1" "$2" "${spec}" "$3-redo"; r=$?
      [ "${r}" -eq 2 ] && return 2
    fi
    [ "${r}" -ne 0 ] && return 1
  done
  return 0
}

# 参考の trace ラン。plain の対の間隔を伸ばさないよう、セッションの最後にまとめる。失敗してもセッションは捨てない。
trace_block() {
  local n f
  for n in "${RUNS[@]}"; do
    f="${RAW}/t$1-trace-${n}.jsonl"
    settle "t$1-trace-${n}" || { ev "TRACE_SKIP t$1 ${n} (quiet)"; continue; }
    measure trace "${n}" "${f}" && echo "trace-t$1-${n} ${f}" >> "${RAW}/valid.list"
  done
}

# 採ったランを、構成ごとに (セッション, ラウンド) 順で 1 ファイルへ集める。valid.list は同じ名前の最後の行を採る。
pick() { awk -v key="$1" '$1==key {f=$2} END{print f}' "${RAW}/valid.list"; }
assemble() {
  local a k n pre f
  rm -f "${OUT}/agg/"*.jsonl
  for a in "$@"; do
    for ((k = 1; k <= ROUNDS; k++)); do
      for n in "${RUNS[@]}"; do
        for pre in "" "h-"; do
          if [ -n "${pre}" ] && { [ "${STAGE}" != adopt ] || [ "${n}" = vanilla-base ]; }; then continue; fi
          f="$(pick "${pre}t${a}-r${k}-${n}")"
          [ -s "${f:-/nonexistent}" ] || { ev "ASSEMBLE_MISSING ${pre}t${a}-r${k}-${n}"; return 1; }
          cat "${f}" >> "${OUT}/agg/${pre}${n}.jsonl"
        done
      done
    done
    for n in "${RUNS[@]}"; do
      f="$(pick "trace-t${a}-${n}")"
      if [ -s "${f:-/nonexistent}" ]; then cat "${f}" >> "${OUT}/agg/trace-${n}.jsonl"; fi
    done
  done
}

# パッチや #4593 の道具の不足は、静かさを待つ前に見つけて理由を出す（使い回しでも確かめる）。
bash "${script_dir}/variants.sh" check "${STAGE}" > "${RAW}/check.log" 2>&1 || { cat "${RAW}/check.log" >&2; ev "CHECK_FAIL $(grep -m1 '^error' "${RAW}/check.log")"; exit 4; }
# 規則 6 の記録は計測の後でも足せる（judge.mjs を回し直す）。無いままなら判定は「未確定」になる。
if [ "${STAGE}" = adopt ] && [ ! -s "${PATCH_DIR}/all.safety.json" ]; then
  echo "warning: patches/all.safety.json is missing; the result will be undecided until it is recorded (variants.sh record adopt)." >&2
  ev "NO_SAFETY_RECORD"
fi
# 環境の控え。作業ツリーに変更があるか、値が取れなければ始めない。ビルドを使い回す再開では、前と同じ環境であることも確かめる。
env_now="$(node "${script_dir}/env-info.mjs")" || { ev "ENV_FAIL"; exit 9; }
if [ -s "${OUT}/build-sha.txt" ] && [ "${env_now}" != "$(cat "${OUT}/env.txt" 2>/dev/null)" ]; then
  echo "error: the environment differs from env.txt (use a new output directory)." >&2
  ev "ENV_MISMATCH"
  exit 9
fi
printf '%s\n' "${env_now}" > "${OUT}/env.txt"
ev "ENV_OK"
if [ -s "${OUT}/build-sha.txt" ]; then
  ev "BUILD_REUSE"
  require_sha reuse
else
  gate pre-build
  ev "BUILD_START"
  if ! { (cd "${repo_root}/bench/csr" && npm ci --ignore-scripts) && bash "${script_dir}/variants.sh" build "${STAGE}"; } > "${RAW}/build.log" 2>&1; then
    ev "BUILD_FAIL"; exit 4
  fi
  ev "BUILD_DONE $(grep -h '^aa: ' "${RAW}/build.log" | tr '\n' ';')"
  bash "${script_dir}/precheck.sh" "${STAGE}" "${OUT}/precheck" > "${RAW}/precheck.log" 2>&1 || { ev "PRECHECK_FAIL"; exit 6; }
  ev "PRECHECK_OK"
  node "${script_dir}/build-info.mjs" "${D}" "${PATCH_DIR}" "${RUNS[@]}" > "${OUT}/build.json" || { ev "BUILD_FAIL (build info)"; exit 4; }
  # 使い回しの印になる build-sha.txt は、確認に合格したビルドにだけ書く。
  sha_all > "${OUT}/build-sha.txt"
fi

good=()
start_attempt="${START_ATTEMPT:-1}"
# 再開時は、それより前の試行で採ったセッションを events.log の SESSION_OK から引き継ぐ。
if [ "${start_attempt}" -gt 1 ]; then
  while read -r prev; do good+=("${prev}"); done < <(awk -v s="${start_attempt}" '$3=="SESSION_OK" && $4 ~ /^attempt=[0-9]+$/ {n=substr($4, 9)+0; if (n < s) print n}' "${EV}" | sort -un)
  ev "RESUME start=${start_attempt} good=[${good[*]:-}]"
fi
last_end="${LAST_END:-0}"
for ((a = start_attempt; a <= MAX_ATTEMPTS; a++)); do
  [ "${#good[@]}" -ge "${SESSIONS}" ] && break
  # 間隔は前のセッションの終わりから数える。静かさの確認（最短 GATE_MIN_S）は間隔の中で行い、足りなければ後で埋める。
  if [ "${last_end}" -ne 0 ]; then
    need=$((last_end + GAP_S - GATE_MIN_S - $(date +%s)))
    [ "${need}" -gt 0 ] && { ev "GAP wait ${need}s"; sleep "${need}"; }
  fi
  gate "attempt${a}-pre"
  if [ "${last_end}" -ne 0 ]; then
    need=$((last_end + GAP_S - $(date +%s)))
    [ "${need}" -gt 0 ] && { ev "GAP wait (rest) ${need}s"; sleep "${need}"; }
  fi
  require_sha "attempt${a}-start"
  ev "SESSION_START attempt=${a}"
  rot_base=$((${#good[@]} * ROUNDS))
  fail=0
  deferred=""
  for ((k = 1; k <= ROUNDS; k++)); do
    round "${a}" "${k}" ""; r=$?
    if [ "${r}" -eq 1 ]; then
      ev "ROUND_DISCARD t${a} r${k} (quiet)"
      for f in "${RAW}/t${a}-r${k}-"*.jsonl; do [ -e "${f}" ] && mv "${f}" "${f}.discarded"; done
      deferred="${deferred} ${k}"
    elif [ "${r}" -eq 2 ]; then
      ev "SESSION_ABORT t${a} r${k} (invalid x2)"; fail=1; break
    fi
  done
  if [ "${fail}" -eq 0 ]; then
    for k in ${deferred}; do
      ev "ROUND_RETRY t${a} r${k}"
      round "${a}" "${k}" "-retry" || { ev "SESSION_ABORT t${a} r${k} (retry failed)"; fail=1; break; }
    done
  fi
  [ "${fail}" -eq 0 ] && trace_block "${a}"
  last_end=$(date +%s)
  require_sha "attempt${a}-end"
  if [ "${fail}" -eq 0 ]; then
    good+=("${a}")
    ev "SESSION_OK attempt=${a} session=${#good[@]}"
  else
    ev "SESSION_DISCARD attempt=${a}"
  fi
done
ev "DRIVE_DONE good=${#good[@]} attempts=[${good[*]:-}]"
[ "${#good[@]}" -ge 1 ] || { ev "NO_JUDGE good=0"; exit 5; }

# 集計。対の数が足りるかは judge.mjs が判断する。安全面は、ビルド直後の確認に合格したビルドだけがここまで来る。
G="${OUT}/agg"
opts=()
[ "${STAGE}" = adopt ] && opts+=(--precheck ok --record "${PATCH_DIR}/all.safety.json")
is_relaxed && opts+=(--relaxed)
if assemble "${good[@]}" && cp "${OUT}/build.json" "${G}/build.json" &&
  node "${script_dir}/judge.mjs" "${STAGE}" --dir "${G}" --json "${G}/result.json" ${opts[@]+"${opts[@]}"} > "${G}/judge.md" 2> "${G}/judge.stderr"; then
  ev "ALL_DONE"
else
  ev "AGGREGATE_FAIL"; exit 5
fi
