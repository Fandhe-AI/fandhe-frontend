#!/usr/bin/env bash
# bench/csr-rejudge/session.sh: 報告 §59.1（#4560）・§66.1（#4577）の規則どおりに静かさの確認・ビルド・組 F・組 S を回す計測ドライバー。規則は同じで、payload の基準だけを PAYLOAD_BASELINE で選ぶ。
# - 前提: 共有計測機上の本リポジトリの展開（git archive 可）。PATH に pin の wasm-bindgen / wasm-opt / node、BENCH_CHROMIUM を設定済み
# - 使い方: PAYLOAD_BASELINE=<s52|s59> bash bench/csr-rejudge/session.sh <出力ディレクトリ>（§66 の計測は s59 と SCOPE=leaders。必須で、渡し忘れは黙って旧基準にならないよう 2 で終える。基準の値は aggregate.mjs の BASELINES）
#   再開時は同じ出力ディレクトリを渡すと build-sha.txt のビルドを使い回す（sha は組・セッションの前後で照合する）。
#   WAITED_S（待った秒）・START_ATTEMPT（次の試行番号）・LAST_END（前の終了 epoch）・GOOD（採れた試行番号の空白区切り）・SKIP_F=1（組 F を飛ばし、採る組は raw/F*.status から決める）で状態を引き継ぐ
# - 出力: raw/（ランごとの JSONL・run-events.log・run-status.log・quiet.log）、agg/（採った組 F・組 S のファイル、F-hits.txt と aggregate.md）
# - 終了コード: 0 = 完了、2 = 使い方の誤り（PAYLOAD_BASELINE が未指定・未知）、3 = 待ちの上限、4 = ビルド失敗、5 = 回収・集計失敗、6 = 有効なセッションが必要数に届かない（判定なし）
# - 他の利用者のプロセスは止めない（kill・pkill・killall を使わない）。quiet.log は規則・当たり・CPU%・ラン番号だけを書く（規則は bench/quiet/README.md）
# - 試験用の短縮: SETTLE_S・F_RUNS・ROUNDS_N・SESSIONS_WANTED・GAP_S・GATE_PASSES・GATE_SLEEP_S・QUIET_ARGS（既定が §59.1・§66.1 の値）
set -uo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel 2>/dev/null || (cd "${script_dir}/../.." && pwd))"
OUT="${1:?usage: PAYLOAD_BASELINE=<s52|s59> session.sh <out-dir>}"
# payload の非退行の基準（§66.1 の 5）。既定を置かず、未指定・未知は計測を始める前に止める。
case "${PAYLOAD_BASELINE:-}" in
  s52 | s59) ;;
  *) echo "session.sh: PAYLOAD_BASELINE must be s52 or s59 (got '${PAYLOAD_BASELINE:-}')" >&2; exit 2 ;;
esac
# 対象の範囲。all = 全 7 種と組 F（§59.1）、leaders = 前回の 1 位の相手だけ（§66.1 の 3）。組 F の代わりに payload だけを測る。
SCOPE="${SCOPE:-all}"
scope_fws="$(node "${script_dir}/order.mjs" 1 1 "${SCOPE}")" || { echo "session.sh: SCOPE must be all or leaders (got '${SCOPE}')" >&2; exit 2; }
RAW="${OUT}/raw"
EV="${RAW}/run-events.log"
ST="${RAW}/run-status.log"
QL="${RAW}/quiet.log"
CSR="${repo_root}/bench/csr"
DIST="${CSR}/dist/fandhe"
WAIT_BUDGET_S=14400
GAP_S="${GAP_S:-1200}"
MIN_BUILD_GAP_S=420
SESSIONS_WANTED="${SESSIONS_WANTED:-3}"
MAX_ATTEMPTS=6
LIT_CLEAR_REPS=5
F_RUNS="${F_RUNS:-5}"
ROUNDS_N="${ROUNDS_N:-5}"
GATE_PASSES="${GATE_PASSES:-10}"
GATE_SLEEP_S="${GATE_SLEEP_S:-30}"
SETTLE_S="${SETTLE_S:-120}"
waited="${WAITED_S:-0}"
mkdir -p "${RAW}" "${OUT}/agg"
: >> "${RAW}/valid.list"

ev() { echo "$(date '+%F %T') $*" >> "${EV}"; }
status() { echo "$(date '+%F %T') $*" >> "${ST}"; }

# 静かさの確認（3 標本 × 5 秒）。0 以外は静かでない（fail-closed）。QUIET_ARGS は試験用。
# shellcheck disable=SC2086
quiet3() { node "${repo_root}/bench/quiet/check.mjs" --label "$1" --log "${QL}" ${QUIET_ARGS:-} >/dev/null; }

# 静かさの待ちを waited へ計上する唯一の入口。合計が上限に達したら UNVERIFIED を記録して 3 で終える。
charge() {
  waited=$((waited + $2))
  if [ "${waited}" -ge "${WAIT_BUDGET_S}" ]; then ev "UNVERIFIED at=$1 waited=${waited}s (quiet budget exhausted)"; ev "GATE_ABORT $1 waited=${waited}s"; exit 3; fi
}

# ラン直前: 直前のランの後始末が収まるのを最大 SETTLE_S 秒待ち、通れば 0。当たってから通るまでの実時間を計上する。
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

# 静かな状態が GATE_PASSES 回続くまで待つ。待った実時間は charge で計上する。
gate() {
  local n=0 t
  while [ "${n}" -lt "${GATE_PASSES}" ]; do
    t=$(date +%s)
    if quiet3 "$1"; then
      n=$((n + 1))
      [ "${n}" -lt "${GATE_PASSES}" ] && { sleep "${GATE_SLEEP_S}"; charge "$1" $(($(date +%s) - t)); }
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

toml_version() { grep -m1 '^version' "$1" | sed 's/.*"\(.*\)".*/\1/'; }
client_ver="$(toml_version "${repo_root}/crates/wasm-client/Cargo.toml")"
full_ver="$(toml_version "${repo_root}/crates/wasm-full/Cargo.toml")"
thin_ver="$(toml_version "${repo_root}/crates/wasm-thin/Cargo.toml")"
meta_args=(--meta "${DIST}/meta.json" --client "${client_ver}" --full "${full_ver}")

# 環境（PROTOCOL §7）。ホスト名・利用者名・絶対パスは書かない。
write_env() {
  {
    echo "date: $(date '+%F %T %z')"
    echo "model: $(sysctl -n hw.model 2>/dev/null)  cpu: $(sysctl -n machdep.cpu.brand_string 2>/dev/null)  ncpu: $(sysctl -n hw.ncpu 2>/dev/null)  mem_bytes: $(sysctl -n hw.memsize 2>/dev/null)"
    echo "os: $(uname -sr)  macOS $(sw_vers -productVersion 2>/dev/null) ($(sw_vers -buildVersion 2>/dev/null))"
    echo "commit: ${MEASURE_COMMIT:-unknown}"
    echo "rustc: $(rustc --version 2>/dev/null)"
    echo "cargo: $(cargo --version 2>/dev/null)"
    echo "node: $(node --version)  npm: $(npm --version 2>/dev/null)"
    echo "wasm-bindgen-cli: $(wasm-bindgen --version 2>/dev/null)"
    echo "wasm-opt (PATH first, used): $(wasm-opt --version 2>/dev/null)"
    echo "chrome: $("${BENCH_CHROMIUM:-chrome}" --version 2>/dev/null)"
    echo "power: $(pmset -g batt 2>/dev/null | head -1)"
    pmset -g 2>/dev/null | grep -i lowpowermode
    echo "wasm sha256 (fandhe / leptos / fandhe-thin):"
    for p in fandhe/fandhe_bench_bg.wasm leptos/leptos_bench_bg.wasm fandhe-thin/fandhe_thin_bench_bg.wasm; do
      shasum -a 256 "${CSR}/dist/${p}" | awk -v n="${p}" '{print $1 "  " n}'
    done
    echo "versions: wasm-client ${client_ver}  wasm-full ${full_ver}  wasm-thin ${thin_ver}"
  } > "${OUT}/env-and-sha.txt"
  {
    for n in fandhe leptos fandhe-thin; do echo "${n}: $(tr -d '\n' < "${CSR}/dist/${n}/meta.json")"; done
  } > "${OUT}/meta.txt"
}

# ---- 組 F ----

# one_f <組> <k> <sfx>: 0 = 有効、1 = 静かさに当たった、2 = 無効。fandhe-thin は有効なランの直後に参考として 1 回測る。
one_f() {
  local n="$1" k="$2" sfx="$3" f rc
  f="${RAW}/csr-F${n}-run${k}${sfx}.jsonl"
  settle "F${n} run${k}${sfx}" || return 1
  rm -f "${f}"
  node "${CSR}/run_csr.mjs" > "${f}" 2> "${f%.jsonl}.stderr"
  rc=$?
  ev "RUN F${n} run${k}${sfx} rc=${rc}"
  if [ "${rc}" -ne 0 ] || ! node "${script_dir}/validate-run.mjs" "${f}" ALL --reps 25 "${meta_args[@]}" 2>> "${f%.jsonl}.stderr"; then
    ev "INVALID F${n} run${k}${sfx}"
    return 2
  fi
  echo "F${n}-run${k} ${f##*/}" >> "${RAW}/valid.list"
  node "${CSR}/run_csr.mjs" --framework fandhe-thin > "${RAW}/csr-thin-F${n}-run${k}.jsonl" 2> "${RAW}/csr-thin-F${n}-run${k}.stderr"
  ev "RUN_THIN F${n} run${k} rc=$?"
  return 0
}

# one_f_redo <組> <k> <sfx>: one_f が無効（2）なら同じ位置で 1 回だけやり直す（§59.1 の 6）。戻り値は one_f と同じ。
one_f_redo() {
  local r
  one_f "$1" "$2" "$3"; r=$?
  if [ "${r}" -eq 2 ]; then one_f "$1" "$2" "$3-redo"; r=$?; fi
  return "${r}"
}

# fset <組>: F_RUNS ラン + 末尾の再試行 + payload。結果は raw/F<組>.status（当たり数・有効数・採用可 1/0）。
# 無効が 2 回続いた組は捨てる（§59.1 の 6）。payload は測らず、status の第 3 欄を 0 にして choose_f の対象から外す。
# payload の計測が非 0 で終わった組、終了時の sha が一致しない組も第 3 欄を 0 にする。
fset() {
  local n="$1" k r hits=0 deferred="" valid shaok=1 aborted=0
  # 再開時に前回の同じ組の行を数えないよう、開始時に除く。
  grep -v "^F${n}-run" "${RAW}/valid.list" > "${RAW}/valid.list.tmp" 2>/dev/null; mv "${RAW}/valid.list.tmp" "${RAW}/valid.list" 2>/dev/null
  gate "F${n}-pre"
  if ! sha_ok "F${n}-start"; then echo "0 0 0" > "${RAW}/F${n}.status"; return; fi
  status "F${n} start"
  for ((k = 1; k <= F_RUNS; k++)); do
    one_f_redo "${n}" "${k}" ""; r=$?
    if [ "${r}" -eq 2 ]; then ev "F_ABORT F${n} run${k} (invalid x2)"; aborted=1; break; fi
    if [ "${r}" -eq 1 ]; then hits=$((hits + 1)); deferred="${deferred} ${k}"; ev "F_RUN_DISCARD F${n} run${k} (quiet)"; fi
  done
  if [ "${aborted}" -eq 0 ]; then
    for k in ${deferred}; do
      ev "F_RETRY F${n} run${k}"
      one_f_redo "${n}" "${k}" "-retry"; r=$?
      if [ "${r}" -eq 2 ]; then ev "F_ABORT F${n} run${k}-retry (invalid x2)"; aborted=1; break; fi
      [ "${r}" -eq 1 ] && hits=$((hits + 1))
    done
  fi
  if [ "${aborted}" -eq 1 ]; then
    valid=$(grep -c "^F${n}-run" "${RAW}/valid.list")
    echo "${hits} ${valid} 0" > "${RAW}/F${n}.status"
    ev "F_DONE F${n} hits=${hits} valid=${valid} sha=0 (set discarded: invalid x2)"
    status "F${n} end (discarded)"
    return
  fi
  node "${repo_root}/bench/payload/measure.mjs" > "${RAW}/payload-F${n}.jsonl" 2> "${RAW}/payload-F${n}.stderr"
  r=$?
  ev "PAYLOAD F${n} rc=${r}"
  [ "${r}" -eq 0 ] || { ev "PAYLOAD_FAIL F${n} (set not usable)"; shaok=0; }
  sha_ok "F${n}-end" || shaok=0
  valid=$(grep -c "^F${n}-run" "${RAW}/valid.list")
  echo "${hits} ${valid} ${shaok}" > "${RAW}/F${n}.status"
  ev "F_DONE F${n} hits=${hits} valid=${valid} sha=${shaok}"
  status "F${n} end"
}

# payload だけを測る（SCOPE=leaders）。値は決定的で画面の計測を含まないため、静かさの確認はしない。失敗は 5 で終える。
payload_only() {
  node "${repo_root}/bench/payload/measure.mjs" > "${RAW}/payload.jsonl" 2> "${RAW}/payload.stderr" || { ev "PAYLOAD_FAIL"; exit 5; }
  sha_ok "payload-end" || exit 5
  ev "PAYLOAD rc=0"
}

# 採る組: 採用可（第 3 欄 1）で有効なランが 1 以上の組のうち、有効なランが多い方、同数なら当たりが少ない方、なお同じなら先の組。無ければ 0。
choose_f() {
  local best=0 bh=0 bv=0 n h v s
  for n in 1 2; do
    [ -s "${RAW}/F${n}.status" ] || continue
    read -r h v s < "${RAW}/F${n}.status"
    [ "${s}" = 1 ] || continue
    [ "${v}" -gt 0 ] || continue
    if [ "${best}" -eq 0 ] || [ "${v}" -gt "${bv}" ] || { [ "${v}" -eq "${bv}" ] && [ "${h}" -lt "${bh}" ]; }; then best="${n}"; bh="${h}"; bv="${v}"; fi
  done
  echo "${best}"
}

# ---- 組 S ----

run_key() { echo "s$1-r$2-$3"; }

# one_run <試行> <ラウンド> <fw> <sfx>: 0 = 有効、1 = 静かさに当たった、2 = 無効
one_run() {
  local a="$1" k="$2" fw="$3" sfx="$4" f rc
  local extra=() reps=(--reps 100)
  # lit の clear だけ LIT_CLEAR_REPS 回（§66.1 の 3）。clear は最後に測るため create・update の手順は同じ。
  [ "${fw}" = "lit" ] && reps+=(--clear-reps "${LIT_CLEAR_REPS}")
  f="${RAW}/s${a}-r${k}-${fw}${sfx}.jsonl"
  settle "s${a} r${k} ${fw}${sfx}" || return 1
  rm -f "${f}"
  node "${CSR}/run_csr.mjs" --framework "${fw}" "${reps[@]}" > "${f}" 2> "${f%.jsonl}.stderr"
  rc=$?
  ev "RUN s${a} r${k} ${fw}${sfx} rc=${rc}"
  [ "${fw}" = "fandhe" ] && extra=("${meta_args[@]}")
  if [ "${rc}" -ne 0 ] || ! node "${script_dir}/validate-run.mjs" "${f}" "${fw}" --reps 100 ${extra[@]+"${extra[@]}"} 2>> "${f%.jsonl}.stderr"; then
    ev "INVALID s${a} r${k} ${fw}${sfx}"
    return 2
  fi
  echo "$(run_key "${a}" "${k}" "${fw}") ${f##*/}" >> "${RAW}/valid.list"
  return 0
}

# round <試行> <ラウンド> <sfx>: 0 = 完了、1 = 静かさに当たった、2 = 無効が 2 回続いた
round() {
  local a="$1" k="$2" sfx="$3" fw r
  for fw in $(node "${script_dir}/order.mjs" "${a}" "${k}" "${SCOPE}"); do
    one_run "${a}" "${k}" "${fw}" "${sfx}"; r=$?
    if [ "${r}" -eq 2 ]; then
      one_run "${a}" "${k}" "${fw}" "${sfx}-redo"; r=$?
      [ "${r}" -eq 2 ] && return 2
    fi
    [ "${r}" -ne 0 ] && return 1
  done
  return 0
}

# 採った組・試行の有効なラン（valid.list の最後の行）を agg/ へ集める。欠け・コピー失敗は 5 で終える。
lookup() { awk -v key="$1" '$1==key {f=$2} END{print f}' "${RAW}/valid.list" 2>/dev/null; }
assemble() {
  local pf="$1" a k fw key f
  shift
  # 採れる組 F が無いまま集計すると payload の判定が aggregate.md から黙って抜けるため、失敗として止める。
  if [ "${SCOPE}" != all ]; then
    cp "${RAW}/payload.jsonl" "${OUT}/leptos-sha.txt" "${OUT}/agg/" || { ev "ASSEMBLE_FAIL payload"; exit 5; }
    assemble_s "$@"; return
  fi
  if [ "${pf}" -eq 0 ]; then ev "ASSEMBLE_FAIL no usable F set (F_PICK=0)"; exit 5; fi
  for ((k = 1; k <= F_RUNS; k++)); do
    f="$(lookup "F${pf}-run${k}")"
    [ -n "${f}" ] || continue
    cp "${RAW}/${f}" "${OUT}/agg/csr-F${pf}-run${k}.jsonl" || { ev "ASSEMBLE_FAIL F${pf}-run${k}"; exit 5; }
    [ -s "${RAW}/csr-thin-F${pf}-run${k}.jsonl" ] && cp "${RAW}/csr-thin-F${pf}-run${k}.jsonl" "${OUT}/agg/"
  done
  cp "${RAW}/payload-F${pf}.jsonl" "${OUT}/agg/" || { ev "ASSEMBLE_FAIL payload"; exit 5; }
  cp "${OUT}/leptos-sha.txt" "${OUT}/agg/" || { ev "ASSEMBLE_FAIL leptos-sha"; exit 5; }
  # 採った組の当たり数。aggregate.mjs が 1 以上なら組 F を「条件付き」と書く（§59.1 の 2）。
  cut -d' ' -f1 "${RAW}/F${pf}.status" > "${OUT}/agg/F-hits.txt" || { ev "ASSEMBLE_FAIL F-hits"; exit 5; }
  assemble_s "$@"
}
assemble_s() {
  local a k fw key f
  for a in "$@"; do
    for ((k = 1; k <= ROUNDS_N; k++)); do
      for fw in ${scope_fws}; do
        key="$(run_key "${a}" "${k}" "${fw}")"
        f="$(lookup "${key}")"
        if [ -z "${f}" ] || ! cp "${RAW}/${f}" "${OUT}/agg/${key}.jsonl"; then
          ev "ASSEMBLE_FAIL ${key} file=${f:-none} keys=[$(awk '{print $1}' "${RAW}/valid.list" 2>/dev/null | sort -u | tr '\n' ' ')]"; exit 5
        fi
      done
    done
  done
}

if [ -s "${OUT}/build-sha.txt" ]; then
  ev "BUILD_REUSE"
else
  gate pre-build
  ev "BUILD_START"
  if ! { (cd "${CSR}" && npm ci --ignore-scripts) && bash "${CSR}/fandhe/build.sh" && node "${CSR}/build.mjs" && bash "${CSR}/leptos/build.sh" && bash "${CSR}/fandhe-thin/build.sh"; } > "${RAW}/build.log" 2>&1; then
    ev "BUILD_FAIL"; exit 4
  fi
  wasm_sha > "${OUT}/build-sha.txt"
  shasum -a 256 "${CSR}/dist/leptos/leptos_bench_bg.wasm" | awk '{print $1}' > "${OUT}/leptos-sha.txt"
  write_env
  ev "BUILD_DONE sha=$(cat "${OUT}/build-sha.txt")"
  last_end=$(($(date +%s) - GAP_S + MIN_BUILD_GAP_S))
fi

pf=0
ev "SCOPE ${SCOPE}"
if [ "${SCOPE}" != all ]; then
  payload_only
elif [ "${SKIP_F:-0}" != 1 ]; then
  fset 1
  if [ "$(cut -d' ' -f1 "${RAW}/F1.status")" -ne 0 ] || [ "$(cut -d' ' -f2 "${RAW}/F1.status")" -ne "${F_RUNS}" ] || [ "$(cut -d' ' -f3 "${RAW}/F1.status")" != 1 ]; then
    ev "F_SECOND (first set had a quiet hit, was incomplete or not usable)"
    fset 2
  fi
  pf="$(choose_f)"
  ev "F_PICK set=${pf}"
  last_end=$(date +%s)
else
  # 再開時は前回の raw/F*.status から同じ規則で採る組を決める。
  pf="$(choose_f)"
  ev "F_PICK set=${pf} (resume, SKIP_F=1)"
fi

# shellcheck disable=SC2206
good=(${GOOD:-})
last_end="${LAST_END:-${last_end:-0}}"
for ((a = ${START_ATTEMPT:-1}; a <= MAX_ATTEMPTS; a++)); do
  [ "${#good[@]}" -ge "${SESSIONS_WANTED}" ] && break
  if [ "${last_end}" -ne 0 ]; then
    need=$((last_end + GAP_S - $(date +%s)))
    [ "${need}" -gt 0 ] && { ev "GAP wait ${need}s"; status "gap ${need}s before attempt ${a}"; sleep "${need}"; }
  fi
  gate "attempt${a}-pre"
  sha_ok "attempt${a}-start" || { last_end=$(date +%s); ev "SESSION_DISCARD attempt=${a} (sha)"; continue; }
  ev "SESSION_START attempt=${a}"
  status "session attempt=${a} start"
  fail=0
  deferred=""
  for ((k = 1; k <= ROUNDS_N; k++)); do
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
  status "session attempt=${a} end good=${#good[@]}"
done
ev "DRIVE_DONE good=${#good[@]} attempts=[${good[*]:-}]"

if [ "${#good[@]}" -ge "${SESSIONS_WANTED}" ]; then
  assemble "${pf}" "${good[@]}"
  node "${script_dir}/aggregate.mjs" "${OUT}/agg" --payload-baseline "${PAYLOAD_BASELINE}" --scope "${SCOPE}" > "${OUT}/agg/aggregate.md" 2> "${OUT}/agg/aggregate.stderr"
  agg_rc=$?
  ev "AGGREGATE rc=${agg_rc} payload_baseline=${PAYLOAD_BASELINE}"
  if [ "${agg_rc}" -ne 0 ]; then ev "AGGREGATE_FAIL"; exit 5; fi
else
  ev "INCOMPLETE good=${#good[@]} (need ${SESSIONS_WANTED}; no verdict)"
  exit 6
fi
ev "ALL_DONE"
