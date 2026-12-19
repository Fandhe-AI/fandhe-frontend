#!/usr/bin/env bash
# bench/create-batch/rows-session.sh: create の行の一括生成（rows.patch）を測る 3 構成のセッションを、静かさの確認つきで回す計測ドライバー（#4575）。
# - 前提: 共有計測機上の本リポジトリの clone。PATH に pin の wasm-bindgen / wasm-opt / node、BENCH_CHROMIUM を設定済み
# - 使い方: bash bench/create-batch/rows-session.sh <出力ディレクトリ>
#   再開時は同じ出力ディレクトリを渡すと build-sha.txt（ビルド直後の確認に合格したときだけ書く）のビルドを使い回す（sha はセッションの前後で照合する）。WAITED_S・START_ATTEMPT・LAST_END で上限と間隔を引き継ぐ
# - 出力: raw/（ランごとの JSONL・events.log・quiet.log）、agg/（採ったセッションの構成別 JSONL と judge.md）
# - 終了コード: 0 = 完了（採れたセッション数は events.log の DRIVE_DONE）、3 = 待ちの上限、4 = ビルド失敗、5 = 集計失敗、6 = ビルド直後の確認に失敗
# - 他の利用者のプロセスは止めない。quiet.log は規則・当たり・CPU%・ラン番号だけを書く（規則は bench/quiet/README.md）
set -uo pipefail
script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)"
OUT="${1:?usage: rows-session.sh <out-dir>}"
RAW="${OUT}/raw"
EV="${RAW}/events.log"
QL="${RAW}/quiet.log"
D="${repo_root}/bench/.tmp/create-rows"
WAIT_BUDGET_S=14400
GAP_S=1260
waited="${WAITED_S:-0}"
mkdir -p "${RAW}" "${OUT}/agg"

# 1 ラウンドのラン（構成）。回転は「採れたセッション数 × 5 + ラウンド − 1」を 3 で割った余りで、15 ラウンドで各構成が各位置に 5 回ずつ来る。
RUNS=(main main-aa batch)
rot_base=0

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

# 構成の成果物（wasm・glue・bootstrap・snippets/ の JS）全体の sha256。
sha_of() {
  (cd "${D}/$1" && find . -type f \( -name '*.wasm' -o -name '*.js' \) | LC_ALL=C sort | while IFS= read -r f; do shasum -a 256 "${f}"; done) | shasum -a 256 | awk '{print $1}'
}
sha_all() {
  local v
  for v in "${RUNS[@]}"; do echo "${v} $(sha_of "${v}")"; done
}
sha_ok() {
  if sha_all | diff -q - "${OUT}/build-sha.txt" >/dev/null; then ev "SHA_OK $1"; return 0; fi
  ev "SHA_MISMATCH $1"; return 1
}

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
    spec="${RUNS[$(((i + rot_base + k - 1) % n))]}"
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

if [ -s "${OUT}/build-sha.txt" ]; then
  ev "BUILD_REUSE"
else
gate pre-build
ev "BUILD_START"
if ! { (cd "${repo_root}/bench/csr" && npm ci --ignore-scripts) && bash "${script_dir}/rows-spike.sh" build; } > "${RAW}/build.log" 2>&1; then
  ev "BUILD_FAIL"; exit 4
fi
ev "BUILD_DONE"
if ! bash "${script_dir}/rows-precheck.sh" "${D}" "${OUT}/precheck" > "${RAW}/precheck.log" 2>&1; then
  ev "PRECHECK_FAIL"; exit 6
fi
ev "PRECHECK_OK"
# 使い回しの印になる build-sha.txt は、確認に合格したビルドにだけ書く（不合格の後の再実行はビルドからやり直す）。
sha_all > "${OUT}/build-sha.txt"
fi

good=()
start_attempt="${START_ATTEMPT:-1}"
# 再開時は、それより前の試行で採ったセッションを events.log の SESSION_OK から引き継ぐ。
if [ "${start_attempt}" -gt 1 ] && [ -f "${EV}" ]; then
  while read -r prev; do good+=("${prev}"); done < <(awk -v s="${start_attempt}" '$3=="SESSION_OK" && $4 ~ /^attempt=[0-9]+$/ {n=substr($4, 9)+0; if (n < s) print n}' "${EV}" | sort -un)
  ev "RESUME start=${start_attempt} good=[${good[*]:-}]"
fi
last_end="${LAST_END:-0}"
for ((a = start_attempt; a <= 5; a++)); do
  [ "${#good[@]}" -ge 3 ] && break
  if [ "${last_end}" -ne 0 ]; then
    need=$((last_end + GAP_S - $(date +%s)))
    [ "${need}" -gt 0 ] && { ev "GAP wait ${need}s"; sleep "${need}"; }
  fi
  gate "attempt${a}-pre"
  sha_ok "attempt${a}-start" || { last_end=$(date +%s); ev "SESSION_DISCARD attempt=${a} (sha)"; continue; }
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
  if [ "${fail}" -eq 0 ] && sha_ok "attempt${a}-end"; then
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
  node "${script_dir}/rows-judge.mjs" --main "${G}/main.jsonl" --main-aa "${G}/main-aa.jsonl" --batch "${G}/batch.jsonl" > "${G}/judge.md" 2> "${G}/judge.stderr"
  agg_rc=$?
  ev "AGGREGATE rc=${agg_rc}"
  if [ "${agg_rc}" -ne 0 ]; then ev "AGGREGATE_FAIL"; exit 5; fi
fi
ev "ALL_DONE"
