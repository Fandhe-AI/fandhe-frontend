#!/usr/bin/env bash
# bench/create-stage-timing/session.sh: 報告 §50.1 の規則どおりに静かさの確認・ビルド・セッションを回す計測ドライバー（#4530）。
# - 前提: 共有計測機上の本リポジトリの clone。PATH に pin の wasm-bindgen / wasm-opt / node、BENCH_CHROMIUM を設定済み
# - 使い方: bash bench/create-stage-timing/session.sh <出力ディレクトリ>
#   再開時は同じ出力ディレクトリを渡すと build-sha.txt のビルドを使い回す（sha はセッションの前後で照合する）。WAITED_S（待った秒）・START_ATTEMPT（次の試行番号）・LAST_END（前の試行の終了 epoch。無ければ events.log から取る）で上限と間隔を引き継ぐ
# - SESSION_SET: clone-method（#4557、複製方法の 4 構成）・layout-cause（#4573、layout の差の帰属。trace・relayout は layout-probe.mjs）。未指定は §50 の 14 ラン
#   batch-stage（#4591、一括生成の経路の段分解。1 ラウンド 8 ラン）・batch-stage-xcheck（同、直接のマークとの突き合わせ。1 ラウンド 4 ラン。任意）。この 2 つは新しい BASE（spike.sh の SPIKE_SET=batch）、他は §60 までの BASE（legacy）でビルドする
# - 出力: raw/（ランごとの JSONL・events.log・quiet.log）、agg/（採ったセッションの構成別 JSONL と aggregate.md）。SESSION_SET=clone-method では shape-*.json と raw/shape-diff.log も出す
# - 終了コード: 0 = 完了（採れたセッション数は events.log の DRIVE_DONE）、2 = 確かめたビルドの無い出力での再開・前のセッションの終わりが分からない再開、3 = 待ちの上限、4 = ビルド失敗、5 = 集計失敗、7 = ビルドの sha が採れない・再開の最初に build-sha.txt と合わない、8 = BENCH_SKIP_WASM_OPT が設定されている、10 = 有効なセッションが 2 未満（集計しない）
# - 他の利用者のプロセスは止めない。quiet.log は規則・当たり・CPU%・ラン番号だけを書き、名前・利用者・ホスト・パスは書かない（規則は bench/quiet/README.md）
set -uo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)" || exit 1
# shellcheck source=../dist-sha.sh
. "${repo_root}/bench/dist-sha.sh" || exit 1
# shellcheck source=../session-resume.sh
. "${repo_root}/bench/session-resume.sh" || exit 1
OUT="${1:?usage: session.sh <out-dir>}"
RAW="${OUT}/raw"
EV="${RAW}/events.log"
QL="${RAW}/quiet.log"
D="${repo_root}/bench/.tmp/create-stage-timing"
WAIT_BUDGET_S=14400
GAP_S=1260
waited="${WAITED_S:-0}"
mkdir -p "${RAW}" "${OUT}/agg"

# 1 ラウンドのラン（構成:profile:mode）。SESSION_SET で縮小できる（下）。plain 11・marks 2・full 1 の計 14 ラン。ラウンド k では k−1 回転させる。
RUNS=(
  "fandhe-base:create:plain"
  "fandhe-timed:create:marks"
  "fandhe-timed:create:full"
  "vanilla-base:vanilla-create:plain"
  "vanilla-timed:vanilla-create:marks"
  "vanilla-clone:vanilla-create:plain"
  "fandhe-clonex8:create:plain"
  "fandhe-resolvex8:create:plain"
  "fandhe-writex8:create:plain"
  "fandhe-callx8:create:plain"
  "fandhe-callnoargx8:create:plain"
  "fandhe-allocx8:create:plain"
  "vanilla-shape:vanilla-create:plain"
  "vanilla-page:vanilla-create:plain"
)

# SESSION_SET=clone-method（#4557）: 複製方法の 4 構成だけを plain で回す（1 ラウンド 4 ラン）。判定は clone-method.mjs。
if [ "${SESSION_SET:-}" = "clone-method" ]; then
  RUNS=(
    "fandhe-base:create:plain"
    "fandhe-createel:create:plain"
    "fandhe-createel-direct:create:plain"
    "fandhe-importnode:create:plain"
  )
fi

# SESSION_SET=layout-cause（#4573）: 4 構成の plain・trace と 3 構成の relayout（1 ラウンド 11 ラン）。判定は layout-cause.mjs（§64.1）。
if [ "${SESSION_SET:-}" = "layout-cause" ]; then
  RUNS=(
    "fandhe-base:create:plain"
    "vanilla-base:vanilla-create:plain"
    "vanilla-page:vanilla-create:plain"
    "vanilla-clone:vanilla-create:plain"
    "fandhe-base:-:trace"
    "vanilla-base:-:trace"
    "vanilla-page:-:trace"
    "vanilla-clone:-:trace"
    "fandhe-base:-:relayout"
    "vanilla-page:-:relayout"
    "vanilla-clone:-:relayout"
  )
fi

# SESSION_SET=batch-stage / batch-stage-xcheck（#4591）: 一括生成の経路。判定は batch-stage.mjs（§67.1）。
if [ "${SESSION_SET:-}" = "batch-stage" ]; then
  RUNS=(
    "fandhe-base:create:plain"
    "fandhe-batch-timed:create-batch:marks"
    "vanilla-base:vanilla-create:plain"
    "vanilla-timed:vanilla-create:marks"
    "fandhe-batch-clonex8:create:plain"
    "fandhe-batch-appendx8:create:plain"
    "fandhe-batch-walkx8:create:plain"
    "fandhe-batch-writex8:create:plain"
  )
fi
if [ "${SESSION_SET:-}" = "batch-stage-xcheck" ]; then
  RUNS=(
    "fandhe-base:create:plain"
    "fandhe-batch-timed:create-batch:marks"
    "fandhe-batch-argsx64:create:plain"
    "fandhe-batch-handlex8:create:plain"
  )
fi
is_batch() { case "${SESSION_SET:-}" in batch-stage | batch-stage-xcheck) return 0 ;; *) return 1 ;; esac; }
# spike.sh の世代。batch 系は新しい BASE、他は §60 までの BASE。
if is_batch; then export SPIKE_SET=batch; else export SPIKE_SET=legacy; fi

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

# このセッションで測る構成（重複なし）。
run_names() {
  local s n
  for s in "${RUNS[@]}"; do IFS=: read -r n _ <<<"${s}"; echo "${n}"; done | awk '!seen[$0]++'
}
# 全構成の成果物一式（wasm・glue・snippets・HTML など）の sha256。
# shellcheck disable=SC2046 # 構成名に空白は無い
sha_all() { dist_sha_all "${D}" $(run_names); }
# 1 つでも sha が採れなければ、何も一致とみなさない。
sha_ok() {
  local cur
  if ! cur="$(sha_all)"; then ev "SHA_FAIL $1"; return 1; fi
  if [ "${cur}" = "$(cat "${OUT}/build-sha.txt")" ]; then ev "SHA_OK $1"; return 0; fi
  ev "SHA_MISMATCH $1"; return 1
}

# 無効ランの判定。trace・relayout は layout-cause.mjs、それ以外は validate-run.mjs。
validate_run() {
  case "$3" in
    trace | relayout) node "${script_dir}/layout-cause.mjs" --validate "$1" "$2" "$3" ;;
    *) node "${script_dir}/validate-run.mjs" "$1" "$2" "$3" ;;
  esac
}

# one_run <attempt> <round> <spec> <sfx>: 0 = 有効、1 = 静かさに当たった、2 = 無効
one_run() {
  local a="$1" k="$2" sfx="$4" name profile mode f rc
  IFS=: read -r name profile mode <<<"$3"
  f="${RAW}/t${a}-r${k}-${name}-${mode}${sfx}.jsonl"
  settle "t${a} r${k} ${name}-${mode}${sfx}" || return 1
  rm -f "${f}"
  case "${mode}" in
    trace | relayout)
      node "${script_dir}/layout-probe.mjs" "${D}/${name}" --mode "${mode}" --reps 100 --out "${f}" 2> "${f%.jsonl}.stderr"
      ;;
    *)
      node "${repo_root}/bench/stage-timing/run.mjs" --profile "${profile}" --mode "${mode}" --reps 100 \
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

# 採ったラウンドの有効なラン（valid.list の最後の行）を、構成ごとに (セッション, ラウンド) 順で 1 ファイルへ集める。
assemble() {
  local a k spec name mode f
  for spec in "${RUNS[@]}"; do
    IFS=: read -r name _ mode <<<"${spec}"
    : > "${OUT}/agg/${name}-${mode}.jsonl"
  done
  for a in "$@"; do
    for k in 1 2 3 4 5; do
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
  sha_ok reuse || exit 7
else
gate pre-build
ev "BUILD_START"
# 前の試行のビルドを測らないよう、測る構成の置き場を先に消す。
for name in $(run_names); do rm -rf "${D:?}/${name:?}"; done
# ビルドする構成（空は全構成）。bash 3.2 は二重引用符内の $(case ...) を誤って解釈するので、置換の外で決める。
spike_only=""
if [ "${SESSION_SET:-}" = "clone-method" ]; then
  spike_only="fandhe-base fandhe-createel fandhe-createel-direct fandhe-importnode"
elif [ "${SESSION_SET:-}" = "layout-cause" ]; then
  spike_only="fandhe-base vanilla-base vanilla-page vanilla-clone"
elif is_batch; then
  spike_only="$(run_names | tr '\n' ' ')"
fi
if ! { (cd "${repo_root}/bench/csr" && npm ci --ignore-scripts) && SPIKE_ONLY="${SPIKE_ONLY:-${spike_only}}" bash "${script_dir}/spike.sh" build; } > "${RAW}/build.log" 2>&1; then
  ev "BUILD_FAIL"; exit 4
fi
if ! shas="$(sha_all)"; then ev "SHA_FAIL build"; exit 7; fi
printf '%s\n' "${shas}" > "${OUT}/build-sha.txt"
ev "BUILD_DONE"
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
  sha_ok "attempt${a}-start" || { last_end=$(date +%s); ev "SESSION_DISCARD attempt=${a} (sha)"; continue; }
  ev "SESSION_START attempt=${a}"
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
  if is_batch; then
    node "${script_dir}/batch-stage.mjs" --dir "${G}" > "${G}/batch-stage.md" 2> "${G}/aggregate.stderr"
  elif [ "${SESSION_SET:-}" = "layout-cause" ]; then
    node "${script_dir}/layout-cause.mjs" --dir "${G}" > "${G}/layout-cause.md" 2> "${G}/aggregate.stderr"
  elif [ "${SESSION_SET:-}" = "clone-method" ]; then
    # 決定的な前提（§56.1）: dom-shape が fandhe-base と same の構成だけを --shape-same で渡す。取得・比較に失敗した構成は除外する。
    # 取得の stderr はパスを含みうるので残さない（失敗は events.log の SHAPE_FAIL・SHAPE_DIFF）。
    same=()
    if node "${script_dir}/dom-shape.mjs" "${D}/fandhe-base" --out "${OUT}/shape-fandhe-base.json" 2>/dev/null; then
      for pair in fandhe-createel:createel fandhe-createel-direct:direct fandhe-importnode:importnode; do
        IFS=: read -r v k <<<"${pair}"
        if node "${script_dir}/dom-shape.mjs" "${D}/${v}" --out "${OUT}/shape-${v}.json" 2>/dev/null \
          && node "${script_dir}/dom-shape.mjs" --diff "${OUT}/shape-fandhe-base.json" "${OUT}/shape-${v}.json" >> "${RAW}/shape-diff.log" 2>/dev/null; then
          same+=("${k}"); ev "SHAPE_SAME ${v}"
        else
          ev "SHAPE_DIFF ${v}"
        fi
      done
    else
      ev "SHAPE_FAIL fandhe-base"
    fi
    same_csv="$(IFS=,; echo "${same[*]:-}")"
    node "${script_dir}/clone-method.mjs" --base "${G}/fandhe-base-plain.jsonl" --createel "${G}/fandhe-createel-plain.jsonl" \
      --direct "${G}/fandhe-createel-direct-plain.jsonl" --importnode "${G}/fandhe-importnode-plain.jsonl" \
      --shape-same "${same_csv}" > "${G}/clone-method.md" 2> "${G}/aggregate.stderr"
  else
  node "${script_dir}/aggregate.mjs" --fandhe-base "${G}/fandhe-base-plain.jsonl" --fandhe-marks "${G}/fandhe-timed-marks.jsonl" \
    --vanilla-base "${G}/vanilla-base-plain.jsonl" --vanilla-marks "${G}/vanilla-timed-marks.jsonl" \
    --fandhe-full "${G}/fandhe-timed-full.jsonl" --vanilla-clone "${G}/vanilla-clone-plain.jsonl" --vanilla-shape "${G}/vanilla-shape-plain.jsonl" --vanilla-page "${G}/vanilla-page-plain.jsonl" \
    --clonex8 "${G}/fandhe-clonex8-plain.jsonl" --resolvex8 "${G}/fandhe-resolvex8-plain.jsonl" --writex8 "${G}/fandhe-writex8-plain.jsonl" \
    --callx8 "${G}/fandhe-callx8-plain.jsonl" --callnoargx8 "${G}/fandhe-callnoargx8-plain.jsonl" --allocx8 "${G}/fandhe-allocx8-plain.jsonl" > "${G}/aggregate.md" 2> "${G}/aggregate.stderr"
  fi
  agg_rc=$?
  ev "AGGREGATE rc=${agg_rc}"
  if [ "${agg_rc}" -ne 0 ]; then ev "AGGREGATE_FAIL"; exit 5; fi
else
  ev "INSUFFICIENT_SESSIONS good=${#good[@]}"
  exit 10
fi
ev "ALL_DONE"
