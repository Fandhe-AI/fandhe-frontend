#!/usr/bin/env bash
# bench/create-batch/rows-session.sh: create の行の一括生成を測るセッションを、静かさの確認つきで回す計測ドライバー（#4575・#4582）。
# - 構成: ROWS_SET=batch（既定）は main・main-aa・batch、ROWS_SET=split は main・main-aa・split・inert
# - 前提: 共有計測機上の本リポジトリの clone。PATH に pin の wasm-bindgen / wasm-opt / node、BENCH_CHROMIUM を設定済み
# - 使い方: bash bench/create-batch/rows-session.sh <出力ディレクトリ>
#   ROWS_PRINT_ORDER=1 なら計測せず、3 セッション × 5 ラウンドの構成の順だけを出す
#   再開時は同じ出力ディレクトリを渡すと build-sha.txt（ビルド直後の確認に合格したときだけ書く）のビルドを使い回す（sha はセッションの前後で照合する）。WAITED_S・START_ATTEMPT・LAST_END（無ければ events.log から取る）で上限と間隔を引き継ぐ
# - 出力: raw/（ランごとの JSONL・events.log・quiet.log）、agg/（採ったセッションの構成別 JSONL と judge.md）、raw-wasm/（計測したビルドの関数名つきの wasm。rows-wasm-diff.mjs の入力）
# - 終了コード: 0 = 完了（採れたセッション数は events.log の DRIVE_DONE）、2 = 確かめたビルドの無い出力での再開・前のセッションの終わりが分からない再開、3 = 待ちの上限、4 = ビルド失敗、5 = 集計失敗、6 = ビルド直後の確認に失敗、7 = ビルドの sha が採れない・build-sha.txt と合わない（間隔を待たずに止める）、8 = BENCH_SKIP_WASM_OPT が設定されている、10 = 有効なセッションが 2 未満（集計しない）
# - 他の利用者のプロセスは止めない。quiet.log は規則・当たり・CPU%・ラン番号だけを書く（規則は bench/quiet/README.md）
set -uo pipefail
script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)" || exit 1
# shellcheck source=../dist-sha.sh
. "${repo_root}/bench/dist-sha.sh" || exit 1
# shellcheck source=../session-resume.sh
. "${repo_root}/bench/session-resume.sh" || exit 1
OUT="${1:?usage: rows-session.sh <out-dir>}"
RAW="${OUT}/raw"
EV="${RAW}/events.log"
QL="${RAW}/quiet.log"
export ROWS_SET="${ROWS_SET:-batch}"
# 1 ラウンドのラン（構成）。回転は「採れたセッション数 × 5 + ラウンド − 1」を構成数で割った余り。
# 15 ラウンドで、3 構成なら各位置に 5 回ずつ、4 構成なら 4 回ずつ（構成ごとに 1 つの位置だけ 3 回）来る。
case "${ROWS_SET}" in
  batch)
    RUNS=(main main-aa batch)
    D="${repo_root}/bench/.tmp/create-rows"
    ;;
  split)
    RUNS=(main main-aa split inert)
    D="${repo_root}/bench/.tmp/create-rows-split"
    ;;
  *)
    echo "error: ROWS_SET must be batch or split." >&2
    exit 2
    ;;
esac
# leptos の合計 gzip（規則 4 の上限）。
LEPTOS_GZIP=41572
WAIT_BUDGET_S=14400
GAP_S=1260
waited="${WAITED_S:-0}"
rot_base=0

# ラウンド $1 の $2 番目（0 始まり）に走らせる構成。
spec_at() { echo "${RUNS[$((($2 + rot_base + $1 - 1) % ${#RUNS[@]}))]}"; }

if [ "${ROWS_PRINT_ORDER:-0}" = 1 ]; then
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

# 全構成の成果物一式（wasm・glue・snippets・HTML など）の sha256。
sha_all() { dist_sha_all "${D}" "${RUNS[@]}"; }
# 1 つでも sha が採れなければ、何も一致とみなさない。
sha_ok() {
  local cur
  if ! cur="$(sha_all)"; then ev "SHA_FAIL $1"; return 1; fi
  if [ "${cur}" = "$(cat "${OUT}/build-sha.txt")" ]; then ev "SHA_OK $1"; return 0; fi
  ev "SHA_MISMATCH $1"; return 1
}
# 合わなければ、以後の試行も同じビルドを測れないので止める。
require_sha() { sha_ok "$1" || { ev "SHA_ABORT $1"; exit 7; }; }

# one_run <attempt> <round> <構成> <sfx>: 0 = 有効、1 = 静かさに当たった、2 = 無効
one_run() {
  local a="$1" k="$2" name="$3" sfx="$4" f rc
  f="${RAW}/t${a}-r${k}-${name}${sfx}.jsonl"
  settle "t${a} r${k} ${name}${sfx}" || return 1
  rm -f "${f}"
  node "${repo_root}/bench/stage-timing/run.mjs" --profile create --mode plain --reps 300 \
    --dist "${D}/${name}" --out "${f}" 2> "${f%.jsonl}.stderr"
  rc=$?
  ev "RUN t${a} r${k} ${name}${sfx} rc=${rc}"
  if [ "${rc}" -ne 0 ] || ! node "${script_dir}/rows-validate-run.mjs" "${f}" "${name}" 2>> "${f%.jsonl}.stderr"; then
    ev "INVALID t${a} r${k} ${name}${sfx}"
    return 2
  fi
  echo "t${a}-r${k}-${name} ${f}" >> "${RAW}/valid.list"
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
assemble() {
  local a k name f
  for name in "${RUNS[@]}"; do : > "${OUT}/agg/${name}.jsonl"; done
  for a in "$@"; do
    for k in 1 2 3 4 5; do
      for name in "${RUNS[@]}"; do
        f="$(awk -v key="t${a}-r${k}-${name}" '$1==key {f=$2} END{print f}' "${RAW}/valid.list")"
        if [ -z "${f}" ] || [ ! -s "${f}" ]; then ev "ASSEMBLE_MISSING t${a}-r${k}-${name}"; return 1; fi
        cat "${f}" >> "${OUT}/agg/${name}.jsonl"
      done
    done
  done
}

# 最適化を省いたビルドは測らない。
if [ -n "${BENCH_SKIP_WASM_OPT+x}" ]; then ev "WASM_OPT_SKIP_SET"; exit 8; fi
# 前のセッションを引き継ぐのは、同じビルドを使い回すときだけ。
if ! resume_has_build "${OUT}"; then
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
# 前の試行のビルドを測らないよう、測る構成の置き場を先に消す。
for name in "${RUNS[@]}"; do rm -rf "${D:?}/${name:?}"; done
if ! { (cd "${repo_root}/bench/csr" && npm ci --ignore-scripts) && bash "${script_dir}/rows-spike.sh" build; } > "${RAW}/build.log" 2>&1; then
  ev "BUILD_FAIL"; exit 4
fi
ev "BUILD_DONE"
mkdir -p "${OUT}/raw-wasm"
if ! cp "${D}-raw/"*.wasm "${OUT}/raw-wasm/"; then ev "BUILD_FAIL (raw wasm)"; exit 4; fi
if ! bash "${script_dir}/rows-precheck.sh" "${D}" "${OUT}/precheck" > "${RAW}/precheck.log" 2>&1; then
  ev "PRECHECK_FAIL"; exit 6
fi
ev "PRECHECK_OK"
# 使い回しの印になる build-sha.txt は、確認に合格したビルドにだけ書く（不合格の後の再実行はビルドからやり直す）。
if ! shas="$(sha_all)"; then ev "SHA_FAIL build"; exit 7; fi
printf '%s\n' "${shas}" > "${OUT}/build-sha.txt"
fi

good=()
start_attempt="${START_ATTEMPT:-1}"
# 再開時は、それより前の試行で採ったセッションを events.log の SESSION_OK から引き継ぐ。
if [ "${start_attempt}" -gt 1 ] && [ -f "${EV}" ]; then
  while read -r prev; do good+=("${prev}"); done < <(resume_good "${EV}" "${start_attempt}")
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
  if [ "${last_end}" -ne 0 ]; then
    need=$((last_end + GAP_S - $(date +%s)))
    [ "${need}" -gt 0 ] && { ev "GAP wait ${need}s"; sleep "${need}"; }
  fi
  gate "attempt${a}-pre"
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
  if [ "${ROWS_SET}" = split ]; then
    # 安全面は、ビルド直後の確認（rows-safety.mjs を含む）に合格したビルドだけがここまで来る。
    node "${script_dir}/rows-sizes.mjs" "${D}" --configs main,split,inert --json > "${G}/sizes.md" 2> "${G}/judge.stderr" &&
      split_gzip="$(tail -n 1 "${G}/sizes.md" | node -p 'JSON.parse(require("fs").readFileSync(0, "utf8")).split')" &&
      node "${script_dir}/rows-split-judge.mjs" --main "${G}/main.jsonl" --main-aa "${G}/main-aa.jsonl" --split "${G}/split.jsonl" --inert "${G}/inert.jsonl" \
        --payload "${split_gzip}:${LEPTOS_GZIP}" --safety ok > "${G}/judge.md" 2>> "${G}/judge.stderr"
  else
    node "${script_dir}/rows-judge.mjs" --main "${G}/main.jsonl" --main-aa "${G}/main-aa.jsonl" --batch "${G}/batch.jsonl" > "${G}/judge.md" 2> "${G}/judge.stderr"
  fi
  agg_rc=$?
  ev "AGGREGATE rc=${agg_rc}"
  if [ "${agg_rc}" -ne 0 ]; then ev "AGGREGATE_FAIL"; exit 5; fi
else
  echo "- 判定: undecided（有効なセッションが ${#good[@]} で 2 未満。未検証）" > "${OUT}/agg/judge.md"
  ev "INSUFFICIENT_SESSIONS good=${#good[@]}"
  exit 10
fi
ev "ALL_DONE"
