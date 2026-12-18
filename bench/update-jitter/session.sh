#!/usr/bin/env bash
# bench/update-jitter/session.sh: 報告 §54.1 の規則どおりに静かさの確認・ビルド・セッションを回す計測ドライバー（#4553）。
# - 前提: 共有計測機上の本リポジトリの clone。PATH に pin の wasm-bindgen / wasm-opt / node、BENCH_CHROMIUM を設定済み
# - 使い方: bash bench/update-jitter/session.sh <出力ディレクトリ>
#   再開時は同じ出力ディレクトリを渡すと build-sha.txt のビルドを使い回す（sha はセッションの前後で照合する）。
#   WAITED_S（待った秒）・START_ATTEMPT（次の試行番号）・LAST_END（前の試行の終了 epoch）・GOOD（採れた試行番号の空白区切り）で状態を引き継ぐ
# - 出力: raw/（ランごとの JSONL・run-events.log・quiet.log）、agg/（採ったセッションの s<試行>-r<ラウンド>-<fw>.jsonl と aggregate.md）
# - 終了コード: 0 = 完了（採れたセッション数は run-events.log の DRIVE_DONE）、3 = 待ちの上限（gate・settle の待ちの合計）、4 = ビルド失敗、5 = 回収・集計失敗
# - 他の利用者のプロセスは止めない（kill・pkill・killall を使わない）。quiet.log は規則・当たり・CPU%・ラン番号だけを書き、名前・利用者・ホスト・パスは書かない（規則は bench/quiet/README.md）
set -uo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel 2>/dev/null || (cd "${script_dir}/../.." && pwd))"
OUT="${1:?usage: session.sh <out-dir>}"
RAW="${OUT}/raw"
EV="${RAW}/run-events.log"
QL="${RAW}/quiet.log"
CSR="${repo_root}/bench/csr"
DIST="${CSR}/dist/fandhe"
WAIT_BUDGET_S=14400
GAP_S=1200
MIN_BUILD_GAP_S=420
SESSIONS_WANTED=3
MAX_ATTEMPTS=6
waited="${WAITED_S:-0}"
mkdir -p "${RAW}" "${OUT}/agg"

ev() { echo "$(date '+%F %T') $*" >> "${EV}"; }

# 静かさの確認（3 標本 × 5 秒）。0 以外は静かでない（fail-closed）。
quiet3() { node "${repo_root}/bench/quiet/check.mjs" --label "$1" --log "${QL}" >/dev/null; }

# 静かさの待ちを waited へ計上する唯一の入口。合計が上限に達したら UNVERIFIED を記録して 3 で終える。
charge() {
  waited=$((waited + $2))
  if [ "${waited}" -ge "${WAIT_BUDGET_S}" ]; then ev "UNVERIFIED at=$1 waited=${waited}s (quiet budget exhausted)"; ev "GATE_ABORT $1 waited=${waited}s"; exit 3; fi
}

# ラン直前: 直前のランの後始末が収まるのを最大 SETTLE_S 秒待ち、通れば 0。当たってから通るまでの実時間を計上する。
SETTLE_S=120
settle() {
  local t0 end hit=0
  t0=$(date +%s)
  end=$((t0 + SETTLE_S))
  until quiet3 "$1"; do
    hit=1
    if [ "$(date +%s)" -ge "${end}" ]; then charge "$1" $(($(date +%s) - t0)); return 1; fi
    sleep 5
  done
  [ "${hit}" -eq 1 ] && charge "$1" $(($(date +%s) - t0))
  return 0
}

# 静かな状態が GATE_PASSES 回（30 秒おき）続くまで待つ。待った実時間は charge で計上する。
GATE_PASSES=10
gate() {
  local n=0 t
  while [ "${n}" -lt "${GATE_PASSES}" ]; do
    t=$(date +%s)
    if quiet3 "$1"; then
      n=$((n + 1))
      [ "${n}" -lt "${GATE_PASSES}" ] && { sleep 30; charge "$1" $(($(date +%s) - t)); }
      continue
    fi
    n=0
    sleep 60
    charge "$1" $(($(date +%s) - t))
  done
  ev "QUIET_OK $1 waited=${waited}s"
}

wasm_sha() { shasum -a 256 "${DIST}/fandhe_bench_bg.wasm" | awk '{print $1}'; }
sha_ok() {
  if [ "$(wasm_sha)" = "$(cat "${OUT}/build-sha.txt")" ]; then ev "SHA_OK $1"; return 0; fi
  ev "SHA_MISMATCH $1"; return 1
}

client_ver="$(grep -m1 '^version' "${repo_root}/crates/wasm-client/Cargo.toml" | sed 's/.*"\(.*\)".*/\1/')"
full_ver="$(grep -m1 '^version' "${repo_root}/crates/wasm-full/Cargo.toml" | sed 's/.*"\(.*\)".*/\1/')"

# valid.list の第 1 列の正規キー。sfx（-retry・-redo）を含めない。書く側（one_run）と引く側（assemble）はこれだけを使う。
run_key() { echo "s$1-r$2-$3"; }

# one_run <attempt> <round> <fw> <sfx>: 0 = 有効、1 = 静かさに当たった、2 = 無効
one_run() {
  local a="$1" k="$2" fw="$3" sfx="$4" f rc
  f="${RAW}/s${a}-r${k}-${fw}${sfx}.jsonl"
  settle "s${a} r${k} ${fw}${sfx}" || return 1
  rm -f "${f}"
  node "${CSR}/run_csr.mjs" --framework "${fw}" --reps 100 > "${f}" 2> "${f%.jsonl}.stderr"
  rc=$?
  ev "RUN s${a} r${k} ${fw}${sfx} rc=${rc}"
  local extra=()
  [ "${fw}" = "fandhe" ] && extra=(--meta "${DIST}/meta.json" --client "${client_ver}" --full "${full_ver}")
  if [ "${rc}" -ne 0 ] || ! node "${script_dir}/validate-run.mjs" "${f}" "${fw}" ${extra[@]+"${extra[@]}"} 2>> "${f%.jsonl}.stderr"; then
    ev "INVALID s${a} r${k} ${fw}${sfx}"
    return 2
  fi
  # 第 1 列は sfx を除いた正規キー、第 2 列は sfx 付きの RAW からの相対名（空白を含まない）。同じキーが複数行あれば assemble は最後の行を採る。
  echo "$(run_key "${a}" "${k}" "${fw}") ${f##*/}" >> "${RAW}/valid.list"
  return 0
}

# round <attempt> <round> <sfx>: 0 = 完了、1 = 静かさに当たった、2 = 無効が 2 回続いた
round() {
  local a="$1" k="$2" sfx="$3" fw r
  for fw in $(node "${script_dir}/order.mjs" "${a}" "${k}"); do
    one_run "${a}" "${k}" "${fw}" "${sfx}"; r=$?
    if [ "${r}" -eq 2 ]; then
      one_run "${a}" "${k}" "${fw}" "${sfx}-redo"; r=$?
      [ "${r}" -eq 2 ] && return 2
    fi
    [ "${r}" -ne 0 ] && return 1
  done
  return 0
}

# 採った試行の有効なラン（valid.list の最後の行）を agg/ へ集める。欠け・コピー失敗は 5 で終える。
assemble() {
  local a k fw f key
  for a in "$@"; do
    for k in 1 2 3 4 5; do
      for fw in fandhe preact lit react vanilla; do
        key="$(run_key "${a}" "${k}" "${fw}")"
        f="$(awk -v key="${key}" '$1==key {f=$2} END{print f}' "${RAW}/valid.list" 2>/dev/null)"
        if [ -z "${f}" ] || ! cp "${RAW}/${f}" "${OUT}/agg/${key}.jsonl"; then
          ev "ASSEMBLE_FAIL ${key} file=${f:-none} keys=[$(awk '{print $1}' "${RAW}/valid.list" 2>/dev/null | sort -u | tr '\n' ' ')]"; exit 5
        fi
      done
    done
  done
}

# source されたとき（aggregate.test.mjs の assemble 検査）は関数の定義だけで戻る。
[ "${BASH_SOURCE[0]}" != "$0" ] && return 0

if [ -s "${OUT}/build-sha.txt" ]; then
  ev "BUILD_REUSE"
else
  gate pre-build
  ev "BUILD_START"
  if ! { (cd "${CSR}" && npm ci --ignore-scripts) && bash "${CSR}/fandhe/build.sh" && node "${CSR}/build.mjs"; } > "${RAW}/build.log" 2>&1; then
    ev "BUILD_FAIL"; exit 4
  fi
  wasm_sha > "${OUT}/build-sha.txt"
  cp "${DIST}/meta.json" "${OUT}/meta.json"
  ev "BUILD_DONE sha=$(cat "${OUT}/build-sha.txt")"
  # 最初の試行はビルドの終了から MIN_BUILD_GAP_S 秒空ける（ループ先頭の待ちで満たす）。
  last_end=$(($(date +%s) - GAP_S + MIN_BUILD_GAP_S))
fi

good=(${GOOD:-})
last_end="${LAST_END:-${last_end:-0}}"
for ((a = ${START_ATTEMPT:-1}; a <= MAX_ATTEMPTS; a++)); do
  [ "${#good[@]}" -ge "${SESSIONS_WANTED}" ] && break
  if [ "${last_end}" -ne 0 ]; then
    need=$((last_end + GAP_S - $(date +%s)))
    [ "${need}" -gt 0 ] && { ev "GAP wait ${need}s"; sleep "${need}"; }
  fi
  gate "attempt${a}-pre"
  sha_ok "attempt${a}-start" || { last_end=$(date +%s); ev "SESSION_DISCARD attempt=${a} (sha)"; continue; }
  ev "SESSION_START attempt=${a}"
  fail=0
  deferred=""
  for k in 1 2 3 4 5; do
    round "${a}" "${k}" ""; r=$?
    if [ "${r}" -eq 1 ]; then
      ev "ROUND_DISCARD s${a} r${k} (quiet)"
      for f in "${RAW}/s${a}-r${k}-"*.jsonl; do [ -e "${f}" ] && mv "${f}" "${f}.discarded"; done
      grep -v "^s${a}-r${k}-" "${RAW}/valid.list" > "${RAW}/valid.list.tmp" 2>/dev/null; mv "${RAW}/valid.list.tmp" "${RAW}/valid.list" 2>/dev/null
      deferred="${deferred} ${k}"
    elif [ "${r}" -eq 2 ]; then
      ev "SESSION_ABORT s${a} r${k} (invalid x2)"; fail=1; break
    fi
  done
  if [ "${fail}" -eq 0 ]; then
    for k in ${deferred}; do
      ev "ROUND_RETRY s${a} r${k}"
      round "${a}" "${k}" "-retry" || { ev "SESSION_ABORT s${a} r${k} (retry failed)"; fail=1; break; }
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

if [ "${#good[@]}" -ge "${SESSIONS_WANTED}" ]; then
  assemble "${good[@]}"
  node "${script_dir}/aggregate.mjs" "${OUT}/agg" > "${OUT}/agg/aggregate.md" 2> "${OUT}/agg/aggregate.stderr"
  agg_rc=$?
  ev "AGGREGATE rc=${agg_rc}"
  if [ "${agg_rc}" -ne 0 ]; then ev "AGGREGATE_FAIL"; exit 5; fi
else
  ev "INCOMPLETE good=${#good[@]} (need ${SESSIONS_WANTED}; no verdict)"
fi
ev "ALL_DONE"
