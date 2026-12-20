#!/usr/bin/env bash
# bench/create-marking/stage2/session.sh: create の後の GC の重なりの原因の確保の特定（段階 2、§68.10 以降）を、静かさの確認つきで回す計測ドライバー（#4592）。
# - 前提: 共有計測機上の本リポジトリの clone。PATH に pin の wasm-bindgen / wasm-opt / node、BENCH_CHROMIUM を設定済み
# - 使い方: bash bench/create-marking/stage2/session.sh <出力ディレクトリ>
#   再開時は同じ出力ディレクトリを渡すと build-sha.txt のビルドを使い回す（全構成の sha256 と wasm-opt の版を最初に照合し、セッションの前後でも sha を照合する）。build-sha.txt は DOM の一致を確かめた後にだけ書く。WAITED_S（待った秒）・START_ATTEMPT（次の試行番号）・LAST_END（前の試行の終了 epoch。無ければ events.log から取る）で上限と間隔を引き継ぐ
# - 1 ラウンド 14 ラン（trace 12・plain 2）× 8 ラウンド × 2 セッション。判定は judge.mjs（§68.10 以降）
# - 出力: raw/（ランごとの JSONL・events.log・quiet.log）、agg/（採ったセッションの構成別 JSONL と marking-stage2.md）、build-sha.txt、env.txt（Chrome・wasm-opt・node の版とコミット）
# - 終了コード: 0 = 集計まで完了（判定の状態は events.log の JUDGE。undecided などでも 0）、2 = 確かめたビルドの無い出力での再開・前のセッションの終わりが分からない再開、3 = 待ちの上限、4 = ビルド失敗、5 = 集計失敗、6 = Chrome の版が 155 でない、7 = 構成の DOM が base と違う、8 = wasm-opt を省いた・版が pin と違う、9 = ビルドの sha256 が採れない・そろわない・記録と違う、10 = 有効なセッションが 2 未満（未完・未検証）
# - 手元の動作確認だけ、MARKING_CHROME_MAJOR（Chrome のメジャー版）・MARKING_SESSIONS・MARKING_ROUNDS・MARKING_GAP_S・MARKING_ATTEMPTS・MARKING_NO_QUIET=1・MARKING_SKIP_GAP=1 で規則を緩められる（計測では設定しない。設定すると events.log に RELAXED が残る）
# - 他の利用者のプロセスは止めない。quiet.log は規則・当たり・CPU%・ラン番号だけを書き、名前・利用者・ホスト・パスは書かない（規則は bench/quiet/README.md）
set -uo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd -P)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)" || exit 1
spike="${script_dir}/spike.sh"
OUT="${1:?usage: session.sh <out-dir>}"
RAW="${OUT}/raw"
EV="${RAW}/events.log"
QL="${RAW}/quiet.log"
D="${repo_root}/bench/.tmp/create-marking"
# shellcheck source=SCRIPTDIR/../../wasm-opt-pin.sh
. "${repo_root}/bench/wasm-opt-pin.sh"
# shellcheck source=SCRIPTDIR/../../session-resume.sh
. "${repo_root}/bench/session-resume.sh" || exit 1
# 構成を絞る指定が環境に残っていると、一部だけ新しいビルドになる。計測では常に全構成を作る。
unset SPIKE_ONLY
WAIT_BUDGET_S=14400
GAP_S="${MARKING_GAP_S:-1260}"
SESSIONS="${MARKING_SESSIONS:-2}"
ROUNDS="${MARKING_ROUNDS:-8}"
MAX_ATTEMPTS="${MARKING_ATTEMPTS:-4}"
REPS=100
CHROME_WANT="${MARKING_CHROME_MAJOR:-155}"
waited="${WAITED_S:-0}"
mkdir -p "${RAW}" "${OUT}/agg"

# 1 ラウンドのラン（構成:profile:mode）。plain は元の差の (G1) だけに使う。ラウンド k では k−1 回転させる。
RUNS=(
  "fandhe-base:create:plain"
  "vanilla-base:vanilla-create:plain"
  "fandhe-base:-:trace"
  "fandhe-keep3:-:trace"
  "fandhe-noroot:-:trace"
  "fandhe-notext:-:trace"
  "fandhe-noret:-:trace"
  "fandhe-noout:-:trace"
  "fandhe-nowrap:-:trace"
  "vanilla-base:-:trace"
  "vanilla-addwrap:-:trace"
  "vanilla-addtable:-:trace"
  "vanilla-addout:-:trace"
  "vanilla-addstr:-:trace"
)

ev() { echo "$(date '+%F %T') $*" >> "${EV}"; }

# 静かさの確認（3 標本 × 5 秒）。規則・ログ書式は bench/quiet/README.md を正とする。0 以外は静かでない（fail-closed）。
quiet3() { [ "${MARKING_NO_QUIET:-}" = 1 ] && return 0; node "${repo_root}/bench/quiet/check.mjs" --label "$1" --log "${QL}" >/dev/null; }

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
  [ "${MARKING_NO_QUIET:-}" = 1 ] && { ev "QUIET_SKIPPED $1 (local smoke only)"; return 0; }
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

# 構成の成果物一式（wasm・glue・snippets・bootstrap・HTML・meta.json）の、相対パスと内容をまとめた sha256。
# 本体が無い・空、通常のファイル以外が混ざる、計算に失敗、64 桁の hex でないときは 1 を返す。
sha_of() {
  local f h odd list
  case "$1" in
    fandhe-*) f="${D}/$1/fandhe_bench_bg.wasm" ;;
    *) f="${D}/$1/bundle.js" ;;
  esac
  [ -s "${f}" ] || return 1
  odd="$(find "${D}/$1" ! -type f ! -type d)" || return 1
  [ -z "${odd}" ] || return 1
  list="$(cd "${D}/$1" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 shasum -a 256)" || return 1
  h="$(printf '%s\n' "${list}" | shasum -a 256 | awk '{print $1}')" || return 1
  [[ "${h}" =~ ^[0-9a-f]{64}$ ]] || return 1
  echo "${h}"
}
sha_all() {
  local spec name h
  for spec in "${RUNS[@]}"; do
    IFS=: read -r name _ <<<"${spec}"
    h="$(sha_of "${name}")" || return 1
    echo "${name} ${h}"
  done
}
# 記録（build-sha.txt）と今の全構成が一致するか。今の側は全行 64 桁の hex なので、行の欠け・壊れた記録も不一致になる。
sha_ok() {
  local cur
  if ! cur="$(sha_all)"; then ev "SHA_FAIL $1"; return 1; fi
  if [ "${cur}" = "$(cat "${OUT}/build-sha.txt")" ]; then ev "SHA_OK $1"; return 0; fi
  ev "SHA_MISMATCH $1"; return 1
}

# fandhe の全構成が pin の版の wasm-opt を通っていること。sha の一致は版の正しさを示さないので、再利用でも確かめる。
opt_gate() {
  local spec name mode
  local -a names=()
  for spec in "${RUNS[@]}"; do
    IFS=: read -r name _ mode <<<"${spec}"
    if [ "${mode}" = trace ] && [ "${name#fandhe-}" != "${name}" ]; then names+=("${name}"); fi
  done
  if ! node "${repo_root}/bench/batch-dist-effect/check-opt.mjs" "${D}" "${WASM_OPT_EXPECTED_VERSION}" "${names[@]}" > "${RAW}/opt.log" 2>&1; then
    ev "WASM_OPT_ABORT"; exit 8
  fi
  ev "WASM_OPT_OK version=${WASM_OPT_EXPECTED_VERSION} configs=${#names[@]}"
}

# 無効ランの判定（judge.mjs。plain・trace の検証は layout-cause.mjs / validate-run.mjs のものを使う）。
validate_run() { node "${script_dir}/judge.mjs" --validate "$1" "$2" "$3"; }

# one_run <attempt> <round> <spec> <sfx>: 0 = 有効、1 = 静かさに当たった、2 = 無効
one_run() {
  local a="$1" k="$2" sfx="$4" name profile mode f rc
  IFS=: read -r name profile mode <<<"$3"
  f="${RAW}/t${a}-r${k}-${name}-${mode}${sfx}.jsonl"
  settle "t${a} r${k} ${name}-${mode}${sfx}" || return 1
  rm -f "${f}"
  case "${mode}" in
    trace)
      node "${script_dir}/probe.mjs" "${D}/${name}" --reps "${REPS}" --out "${f}" 2> "${f%.jsonl}.stderr"
      ;;
    *)
      node "${repo_root}/bench/stage-timing/run.mjs" --profile "${profile}" --mode "${mode}" --reps "${REPS}" \
        --dist "${D}/${name}" --out "${f}" 2> "${f%.jsonl}.stderr"
      ;;
  esac
  rc=$?
  ev "RUN t${a} r${k} ${name}-${mode}${sfx} rc=${rc}"
  if [ "${rc}" -ne 0 ] || ! validate_run "${f}" "${name}" "${mode}" 2>> "${f%.jsonl}.stderr"; then
    ev "INVALID t${a} r${k} ${name}-${mode}${sfx}"
    return 2
  fi
  echo "t${a}-r${k}-${name}-${mode} ${f}" >> "${RAW}/valid.list"
  return 0
}

# round <attempt> <round> <sfx>: 0 = 完了、1 = 静かさに当たった、2 = 無効が 2 回続いた
round() {
  local a="$1" k="$2" sfx="$3" n="${#RUNS[@]}" i r spec
  for ((i = 0; i < n; i++)); do
    spec="${RUNS[$(((i + k - 1) % n))]}"
    one_run "${a}" "${k}" "${spec}" "${sfx}"; r=$?
    if [ "${r}" -eq 2 ]; then
      one_run "${a}" "${k}" "${spec}" "${sfx}-redo"; r=$?
      [ "${r}" -eq 2 ] && return 2
    fi
    [ "${r}" -ne 0 ] && return 1
  done
  return 0
}

# 1 セッション分の元の差（fandhe-base − vanilla-base の (G1)(G2)(R)）が全ラウンドで再現するか（§68.14）。
session_gap_ok() {
  [ "${MARKING_SKIP_GAP:-}" = 1 ] && return 0
  local a="$1" k f i
  local -a files=("${RAW}/gap-fp.tmp" "${RAW}/gap-vp.tmp" "${RAW}/gap-ft.tmp" "${RAW}/gap-vt.tmp")
  local -a keys=("fandhe-base-plain" "vanilla-base-plain" "fandhe-base-trace" "vanilla-base-trace")
  for f in "${files[@]}"; do : > "${f}"; done
  for ((k = 1; k <= ROUNDS; k++)); do
    for i in 0 1 2 3; do
      f="$(awk -v key="t${a}-r${k}-${keys[$i]}" '$1==key {f=$2} END{print f}' "${RAW}/valid.list")"
      [ -n "${f}" ] && [ -s "${f}" ] || { ev "GAP_CHECK_MISSING t${a} r${k} ${keys[$i]}"; return 1; }
      cat "${f}" >> "${files[$i]}"
    done
  done
  node "${script_dir}/judge.mjs" --check-session "${files[@]}" 2>> "${RAW}/gap-check.log"
}

# 採ったラウンドの有効なラン（valid.list の最後の行）を、構成ごとに (セッション, ラウンド) 順で 1 ファイルへ集める。
assemble() {
  local a k spec name mode f
  for spec in "${RUNS[@]}"; do
    IFS=: read -r name _ mode <<<"${spec}"
    : > "${OUT}/agg/${name}-${mode}.jsonl"
  done
  for a in "$@"; do
    for ((k = 1; k <= ROUNDS; k++)); do
      for spec in "${RUNS[@]}"; do
        IFS=: read -r name _ mode <<<"${spec}"
        # valid.list のキーは接尾辞（-redo・-retry）を含まないので、最後の行が採るラン。
        f="$(awk -v key="t${a}-r${k}-${name}-${mode}" '$1==key {f=$2} END{print f}' "${RAW}/valid.list")"
        if [ -z "${f}" ] || [ ! -s "${f}" ]; then ev "ASSEMBLE_MISSING t${a}-r${k}-${name}-${mode}"; return 1; fi
        cat "${f}" >> "${OUT}/agg/${name}-${mode}.jsonl"
      done
    done
  done
}

# 最適化を省いたビルドは計測しない。値によらず、設定されていたら始めない。
if [ -n "${BENCH_SKIP_WASM_OPT+x}" ]; then ev "WASM_OPT_SKIP_SET"; exit 8; fi

# 計測の最初に Chrome の版を確かめる。155 でなければ、待ちもビルドも始めない（版違いのランは無効になり、数時間が無駄になる）。
chrome_ver="$("${BENCH_CHROMIUM:?BENCH_CHROMIUM is required}" --version 2>/dev/null | grep -Eo '[0-9]+\.[0-9]+\.[0-9]+(\.[0-9]+)?' | head -1)"
ev "CHROME ${chrome_ver:-unknown} want=${CHROME_WANT}"
if [ "${chrome_ver%%.*}" != "${CHROME_WANT}" ]; then ev "CHROME_MISMATCH"; exit 6; fi
if [ -n "${MARKING_CHROME_MAJOR:-}${MARKING_SESSIONS:-}${MARKING_ROUNDS:-}${MARKING_GAP_S:-}${MARKING_ATTEMPTS:-}${MARKING_NO_QUIET:-}${MARKING_SKIP_GAP:-}" ]; then ev "RELAXED (local smoke only: not a measurement)"; fi

# 前のセッションを引き継ぐのは、同じビルドを使い回すときだけ。
if ! resume_has_build "${OUT}"; then
  echo "error: no verified build in <out-dir>, but it has earlier sessions (use a new output directory)." >&2
  ev "RESUME_WITHOUT_BUILD"
  exit 2
fi
if [ -s "${OUT}/build-sha.txt" ]; then
  ev "BUILD_REUSE"
  opt_gate
  sha_ok reuse || exit 9
else
gate pre-build
ev "BUILD_START"
# 前回のビルドを計測しないよう、この道具が作る構成の置き場だけを先に消す。
for spec in "${RUNS[@]}"; do
  IFS=: read -r name _ <<<"${spec}"
  rm -rf "${D:?}/${name:?}"
done
if ! { (cd "${repo_root}/bench/csr" && npm ci --ignore-scripts) && bash "${spike}" build; } > "${RAW}/build.log" 2>&1; then
  ev "BUILD_FAIL"; exit 4
fi
ev "BUILD_DONE"
opt_gate
if ! shas="$(sha_all)"; then ev "SHA_FAIL build"; exit 9; fi
# 全構成の create 後の表の HTML が、同じ種別の base と一致すること。違えば計測しない。
if ! bash "${spike}" shape > "${RAW}/shape.log" 2>&1; then ev "SHAPE_MISMATCH"; exit 7; fi
ev "SHAPE_OK"
# 再利用の条件になるので、すべての確認の後に書く。
if ! { printf '%s\n' "${shas}" > "${OUT}/build-sha.txt.tmp" && mv "${OUT}/build-sha.txt.tmp" "${OUT}/build-sha.txt"; }; then ev "SHA_FAIL write"; exit 9; fi
fi
{
  echo "# 計測の環境（ホスト名・利用者名・パスは記録しない）"
  echo "commit: $(git -C "${repo_root}" rev-parse HEAD 2>/dev/null || echo unknown)"
  echo "chrome: ${chrome_ver}"
  echo "wasm-opt: ${WASM_OPT_EXPECTED_VERSION}（fandhe の全構成の meta.json で確認）"
  echo "node: $(node --version)"
} > "${OUT}/env.txt"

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
for ((a = start_attempt; a <= MAX_ATTEMPTS; a++)); do
  [ "${#good[@]}" -ge "${SESSIONS}" ] && break
  if [ "${last_end}" -ne 0 ]; then
    need=$((last_end + GAP_S - $(date +%s)))
    [ "${need}" -gt 0 ] && { ev "GAP wait ${need}s"; sleep "${need}"; }
  fi
  gate "attempt${a}-pre"
  sha_ok "attempt${a}-start" || { last_end=$(date +%s); ev "SESSION_DISCARD attempt=${a} (sha)"; continue; }
  ev "SESSION_START attempt=${a}"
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
  last_end=$(date +%s)
  if [ "${fail}" -eq 0 ] && ! session_gap_ok "${a}"; then ev "SESSION_DISCARD attempt=${a} (base gap not reproduced)"; continue; fi
  if [ "${fail}" -eq 0 ] && sha_ok "attempt${a}-end"; then
    good+=("${a}")
    ev "SESSION_OK attempt=${a} session=${#good[@]}"
  else
    ev "SESSION_DISCARD attempt=${a}"
  fi
done
ev "DRIVE_DONE good=${#good[@]} attempts=[${good[*]:-}]"

if [ "${#good[@]}" -lt 2 ]; then ev "INSUFFICIENT_SESSIONS good=${#good[@]}"; exit 10; fi
assemble "${good[@]}" || { ev "AGGREGATE_FAIL (assemble)"; exit 5; }
G="${OUT}/agg"
# 緩めた実行は、再開で環境変数を外しても events.log に残るので、結果にも必ず出す。
judge_args=(--dir "${G}")
grep -q ' RELAXED ' "${EV}" && judge_args+=(--relaxed)
node "${script_dir}/judge.mjs" "${judge_args[@]}" > "${G}/marking-stage2.md" 2> "${G}/aggregate.stderr"
agg_rc=$?
ev "AGGREGATE rc=${agg_rc}"
if [ "${agg_rc}" -ne 0 ]; then ev "AGGREGATE_FAIL"; exit 5; fi
judge_state="$(grep -Eo 'status=[a-z-]+ n=[0-9]+' "${G}/aggregate.stderr")" || { ev "AGGREGATE_FAIL (no status)"; exit 5; }
ev "JUDGE ${judge_state}"
ev "ALL_DONE"
