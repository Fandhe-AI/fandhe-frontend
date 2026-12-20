#!/usr/bin/env bash
# bench/batch-dist-effect/session.sh: 行の一括生成（ADR-4）の効果を配布物に近い wasm で測るセッションを、静かさの確認つきで回す計測ドライバー（#4593）。
# - 構成: batch・batch-aa・rowwise（variants.sh）。1 ランは「mount の run.mjs（create・update・clear）」と「引き継いだ行の run-hydrated.mjs（update）」の 2 回
# - 前提: 共有計測機上の本リポジトリの clone。PATH に pin の wasm-bindgen / wasm-opt / node、BENCH_CHROMIUM を設定済み
# - 使い方: bash bench/batch-dist-effect/session.sh <出力ディレクトリ>
#   BDE_PRINT_ORDER=1 なら計測せず、3 セッション × 5 ラウンドの構成の順だけを出す
#   再開時は同じ出力ディレクトリを渡すと build-sha.txt（ビルド直後の確認に合格したときだけ書く）のビルドを使い回す（sha はセッションの前後で照合する）。WAITED_S・START_ATTEMPT・LAST_END で上限と間隔を引き継ぐ（LAST_END が無ければ events.log から取る）
# - 間隔: 前のセッションの終わりから次の開始まで 20 分以上（静かさの確認を間隔の中で行うので、実際は約 20 分）
# - 出力: raw/（ランごとの JSONL・events.log・quiet.log）、agg/（採ったセッションの構成別 JSONL・sizes.md・judge.md）、raw-wasm/（関数名つきの wasm）、precheck/
# - 終了コード: 0 = 完了（採れたセッション数は events.log の DRIVE_DONE）、2 = 確かめたビルドの無い出力での再開・前のセッションの終わりが分からない再開、3 = 待ちの上限、4 = ビルド失敗、5 = 集計失敗、6 = ビルド直後の確認に失敗、または wasm-opt の版が pin と違う（再開時も確かめる）、7 = ビルドの sha が採れない・build-sha.txt と合わない（間隔を待たずに止める）、10 = 有効なセッションが 2 未満（未検証）
# - 他の利用者のプロセスは止めない。quiet.log は規則・当たり・CPU%・ラン番号だけを書く（規則は bench/quiet/README.md）
set -uo pipefail
script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)" || exit 1
# shellcheck source=../wasm-opt-pin.sh
. "${repo_root}/bench/wasm-opt-pin.sh"
# shellcheck source=../dist-sha.sh
. "${repo_root}/bench/dist-sha.sh"
# shellcheck source=../session-resume.sh
. "${repo_root}/bench/session-resume.sh" || exit 1
OUT="${1:?usage: session.sh <out-dir>}"
RAW="${OUT}/raw"
EV="${RAW}/events.log"
QL="${RAW}/quiet.log"
# 1 ラウンドのラン（構成）。回転は「採れたセッション数 × 5 + ラウンド − 1」を構成数 3 で割った余り。
# 15 ラウンドで、各構成が各位置に 5 回ずつ来る。
RUNS=(batch batch-aa rowwise)
D="${repo_root}/bench/.tmp/batch-dist-effect"
WAIT_BUDGET_S=14400
GAP_S=1200
# gate の最短時間（10 回の通過 = 確認 10 回 + 30 秒の待ち 9 回）。
GATE_MIN_S=420
waited="${WAITED_S:-0}"
rot_base=0

# ラウンド $1 の $2 番目（0 始まり）に走らせる構成。
spec_at() { echo "${RUNS[$((($2 + rot_base + $1 - 1) % ${#RUNS[@]}))]}"; }

if [ "${BDE_PRINT_ORDER:-0}" = 1 ]; then
  for s in 0 1 2; do
    rot_base=$((s * 5))
    for k in 1 2 3 4 5; do
      line=""
      for ((i = 0; i < ${#RUNS[@]}; i++)); do line="${line} $(spec_at "${k}" "${i}")"; done
      echo "${line# }"
    done
  done
  exit 0
fi
mkdir -p "${RAW}" "${OUT}/agg"

ev() { echo "$(date '+%F %T') $*" >> "${EV}"; }

# 静かさの確認（3 標本 × 5 秒）。規則・ログ書式は bench/quiet/README.md を正とする。0 以外は静かでない（fail-closed）。
quiet3() { node "${repo_root}/bench/quiet/check.mjs" --label "$1" --log "${QL}" >/dev/null; }

# ラン直前: 直前のランの後始末（fseventsd 等）が収まるのを最大 SETTLE_S 秒待ち、3 回続けて静かなら 0。
SETTLE_S=120
settle() {
  local end=$(($(date +%s) + SETTLE_S))
  until quiet3 "$1"; do
    [ "$(date +%s)" -ge "${end}" ] && return 1
    sleep 5
  done
  return 0
}

# 静かな状態が GATE_PASSES 回（30 秒おき）続くまで待つ。断続的な他の負荷でセッションをすぐ捨てないため。
# 待ちの合計が上限に達したら 3 で終える。
GATE_PASSES=10
gate() {
  local n=0
  while [ "${n}" -lt "${GATE_PASSES}" ]; do
    if quiet3 "$1"; then
      n=$((n + 1))
      [ "${n}" -lt "${GATE_PASSES}" ] && { sleep 30; waited=$((waited + 40)); }
      continue
    fi
    n=0
    if [ "${waited}" -ge "${WAIT_BUDGET_S}" ]; then ev "UNVERIFIED gate=$1 waited=${waited}s (quiet budget exhausted)"; ev "GATE_ABORT $1 waited=${waited}s"; exit 3; fi
    sleep 60
    # 当たった確認自体の約 10 秒（3 標本 × 5 秒）も待ちに数える。
    waited=$((waited + 70))
  done
  ev "QUIET_OK $1 waited=${waited}s"
}

# 全構成の成果物一式の sha256。1 つでも採れなければ 1 を返し、何も一致とみなさない。
sha_all() {
  local v h
  for v in "${RUNS[@]}"; do
    h="$(dist_sha "${D}/${v}")" || return 1
    echo "${v} ${h}"
  done
}
sha_ok() {
  local cur
  if ! cur="$(sha_all)"; then ev "SHA_FAIL $1"; return 1; fi
  if [ "${cur}" = "$(cat "${OUT}/build-sha.txt")" ]; then ev "SHA_OK $1"; return 0; fi
  ev "SHA_MISMATCH $1"; return 1
}
# 合わなければ、以後の試行も同じビルドを測れないので止める。
require_sha() { sha_ok "$1" || { ev "SHA_ABORT $1"; exit 7; }; }

# one_run <attempt> <round> <構成> <sfx>: 0 = 有効、1 = 静かさに当たった、2 = 無効。
# 同じ構成について mount の系列（create・update・clear）と引き継いだ行の系列（update）を続けて採る。どちらかが無効ならこのランは無効。
one_run() {
  local a="$1" k="$2" name="$3" sfx="$4" f h rc rh
  f="${RAW}/t${a}-r${k}-${name}${sfx}.jsonl"
  h="${RAW}/t${a}-r${k}-${name}${sfx}-h.jsonl"
  settle "t${a} r${k} ${name}${sfx}" || return 1
  rm -f "${f}" "${h}"
  node "${repo_root}/bench/stage-timing/run.mjs" --profile create --mode plain --reps 300 \
    --dist "${D}/${name}" --out "${f}" 2> "${f%.jsonl}.stderr"
  rc=$?
  node "${script_dir}/run-hydrated.mjs" --dist "${D}/${name}" --reps 300 --out "${h}" 2> "${h%.jsonl}.stderr"
  rh=$?
  ev "RUN t${a} r${k} ${name}${sfx} rc=${rc} rc_h=${rh}"
  if [ "${rc}" -ne 0 ] || [ "${rh}" -ne 0 ] \
    || ! node "${script_dir}/validate-run.mjs" "${f}" "${name}" mount 2>> "${f%.jsonl}.stderr" \
    || ! node "${script_dir}/validate-run.mjs" "${h}" "${name}" hydrated 2>> "${h%.jsonl}.stderr"; then
    ev "INVALID t${a} r${k} ${name}${sfx}"
    return 2
  fi
  echo "t${a}-r${k}-${name} ${f}" >> "${RAW}/valid.list"
  echo "t${a}-r${k}-h-${name} ${h}" >> "${RAW}/valid.list"
  return 0
}

# round <attempt> <round> <sfx>: 0 = 完了、1 = 静かさに当たった、2 = 無効が 2 回続いた
round() {
  local a="$1" k="$2" sfx="$3" n="${#RUNS[@]}" i r spec
  for ((i = 0; i < n; i++)); do
    spec="$(spec_at "${k}" "${i}")"
    one_run "${a}" "${k}" "${spec}" "${sfx}"; r=$?
    if [ "${r}" -eq 2 ]; then
      one_run "${a}" "${k}" "${spec}" "${sfx}-redo"; r=$?
      [ "${r}" -eq 2 ] && return 2
    fi
    [ "${r}" -ne 0 ] && return 1
  done
  return 0
}

# 採ったラウンドの有効なラン（valid.list の最後の行）を、構成ごとに (セッション, ラウンド) 順で 1 ファイルへ集める。
# mount の系列は agg/<構成>.jsonl、引き継いだ行の系列は agg/h-<構成>.jsonl。
assemble() {
  local a k name pre f key
  for name in "${RUNS[@]}"; do : > "${OUT}/agg/${name}.jsonl"; : > "${OUT}/agg/h-${name}.jsonl"; done
  for a in "$@"; do
    for k in 1 2 3 4 5; do
      for name in "${RUNS[@]}"; do
        for pre in "" "h-"; do
          key="t${a}-r${k}-${pre}${name}"
          f="$(awk -v key="${key}" '$1==key {f=$2} END{print f}' "${RAW}/valid.list")"
          if [ -z "${f}" ] || [ ! -s "${f}" ]; then ev "ASSEMBLE_MISSING ${key}"; return 1; fi
          cat "${f}" >> "${OUT}/agg/${pre}${name}.jsonl"
        done
      done
    done
  done
}

# 前のセッションを引き継ぐのは、同じビルドを使い回すときだけ。
if [ ! -s "${OUT}/build-sha.txt" ] && { [ "${START_ATTEMPT:-1}" != 1 ] || [ -e "${RAW}/valid.list" ]; }; then
  echo "error: no verified build in <out-dir>, but it has earlier sessions (use a new output directory)." >&2
  ev "RESUME_WITHOUT_BUILD"
  exit 2
fi
if [ -s "${OUT}/build-sha.txt" ]; then
  ev "BUILD_REUSE"
  require_sha reuse
else
gate pre-build
ev "BUILD_START"
if ! { (cd "${repo_root}/bench/csr" && npm ci --ignore-scripts) && bash "${script_dir}/variants.sh" build; } > "${RAW}/build.log" 2>&1; then
  ev "BUILD_FAIL"; exit 4
fi
ev "BUILD_DONE"
mkdir -p "${OUT}/raw-wasm"
if ! cp "${D}-raw/"*.wasm "${OUT}/raw-wasm/"; then ev "BUILD_FAIL (raw wasm)"; exit 4; fi
if ! bash "${script_dir}/precheck.sh" "${D}" "${OUT}/precheck" > "${RAW}/precheck.log" 2>&1; then
  ev "PRECHECK_FAIL"; exit 6
fi
ev "PRECHECK_OK"
# 使い回しの印になる build-sha.txt は、確認に合格したビルドにだけ書く（不合格の後の再実行はビルドからやり直す）。
if ! shas="$(sha_all)"; then ev "SHA_FAIL build"; exit 7; fi
printf '%s\n' "${shas}" > "${OUT}/build-sha.txt"
fi
# sha の一致は版の正しさを示さないので、再開でも wasm-opt の版を確かめる。
if ! node "${script_dir}/check-opt.mjs" "${D}" "${WASM_OPT_EXPECTED_VERSION}" "${RUNS[@]}" > "${RAW}/opt.log" 2>&1; then
  ev "WASM_OPT_ABORT"; exit 6
fi
ev "WASM_OPT_OK version=${WASM_OPT_EXPECTED_VERSION}"

good=()
start_attempt="${START_ATTEMPT:-1}"
# 再開時は、それより前の試行で採ったセッションを events.log の SESSION_OK から引き継ぐ。
if [ "${start_attempt}" -gt 1 ] && [ -f "${EV}" ]; then
  while read -r prev; do good+=("${prev}"); done < <(awk -v s="${start_attempt}" '$3=="SESSION_OK" && $4 ~ /^attempt=[0-9]+$/ {n=substr($4, 9)+0; if (n < s) print n}' "${EV}" | sort -un)
  ev "RESUME start=${start_attempt} good=[${good[*]:-}]"
fi
# 前のセッションの終わりが分からないまま、間隔を空けずに続けない。
if ! last_end="$(resume_last_end "${EV}" "${start_attempt}")"; then
  echo "error: the end of the previous session is unknown; set LAST_END (epoch seconds)." >&2
  ev "RESUME_NO_LAST_END"
  exit 2
fi
for ((a = start_attempt; a <= 5; a++)); do
  [ "${#good[@]}" -ge 3 ] && break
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
  rot_base=$((${#good[@]} * 5))
  fail=0
  deferred=""
  for k in 1 2 3 4 5; do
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

if [ "${#good[@]}" -ge 2 ]; then
  assemble "${good[@]}" || { ev "AGGREGATE_FAIL (assemble)"; exit 5; }
  G="${OUT}/agg"
  # 安全面は、ビルド直後の確認（check.mjs を含む）に合格したビルドだけがここまで来る。
  node "${repo_root}/bench/create-batch/rows-sizes.mjs" "${D}" --configs batch,batch-aa,rowwise --json > "${G}/sizes.md" 2> "${G}/judge.stderr" &&
    payload="$(tail -n 1 "${G}/sizes.md" | node -p 'const s = JSON.parse(require("fs").readFileSync(0, "utf8")); `${s.batch}:${s.rowwise}`')" &&
    node "${script_dir}/judge.mjs" --batch "${G}/batch.jsonl" --batch-aa "${G}/batch-aa.jsonl" --rowwise "${G}/rowwise.jsonl" \
      --h-batch "${G}/h-batch.jsonl" --h-batch-aa "${G}/h-batch-aa.jsonl" --h-rowwise "${G}/h-rowwise.jsonl" \
      --payload "${payload}" --safety ok > "${G}/judge.md" 2>> "${G}/judge.stderr"
  agg_rc=$?
  ev "AGGREGATE rc=${agg_rc}"
  if [ "${agg_rc}" -ne 0 ]; then ev "AGGREGATE_FAIL"; exit 5; fi
else
  echo "- 判定: undecided（有効なセッションが ${#good[@]} で 2 未満。未検証）" > "${OUT}/agg/judge.md"
  ev "INSUFFICIENT_SESSIONS good=${#good[@]}"
  exit 10
fi
ev "ALL_DONE"
