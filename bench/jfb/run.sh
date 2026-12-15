#!/usr/bin/env bash
# bench/jfb/run.sh — JFB の CPU ベンチ 01〜06・08・09（07 は対象外、PROTOCOL §9.4）とサイズ 41・42（40_sizes 経由）を N ラン実行する。
# 手順の正は bench/PROTOCOL.md §9。事前に setup.sh を実行しておくこと。
#
# 使い方: bash bench/jfb/run.sh [--runs N] [--skip-references] [--clean]
#   --runs N            ラン数（既定 5、5 未満は拒否）
#   --skip-references   fandhe だけ測る（JFB_REFERENCES を測らない）
#   --clean             bench/results/jfb/ の既存ランを消してから始める
# 環境変数: JFB_DIR, JFB_REFERENCES, JFB_PORT, BENCH_CHROMIUM
# 出力: bench/results/jfb/run<k>/*.json と env.txt。集計は node bench/jfb/aggregate.mjs。
set -euo pipefail

# shellcheck source=bench/jfb/lib.sh
source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"

runs=5
skip_references=0
clean=0
while [ "$#" -gt 0 ]; do
  case "$1" in
    --runs)
      [ "$#" -ge 2 ] || fail "--runs requires a value."
      runs="$2"
      shift 2
      ;;
    --skip-references) skip_references=1; shift ;;
    --clean) clean=1; shift ;;
    *) fail "unknown argument: $1" ;;
  esac
done
case "${runs}" in
  "" | *[!0-9]*) fail "--runs must be a positive integer." ;;
esac
[ "${runs}" -ge 5 ] || fail "--runs must be >= 5 (PROTOCOL §7)."

case "${JFB_PORT}" in
  "" | *[!0-9]*) fail "JFB_PORT must be numeric." ;;
esac
[ -d "${JFB_DIR}/webdriver-ts/dist" ] || fail "JFB is not set up: run bash bench/jfb/setup.sh first."
[ -d "${JFB_DIR}/frameworks/keyed/fandhe/dist" ] || fail "fandhe is not deployed to JFB: run bash bench/jfb/setup.sh first."
[ "$(git -C "${JFB_DIR}" rev-parse HEAD)" = "${JFB_COMMIT}" ] || fail "JFB HEAD does not match the pinned commit."

frameworks=("keyed/fandhe")
if [ "${skip_references}" -eq 0 ]; then
  for name in ${JFB_REFERENCES}; do
    validate_framework_name "${name}"
    [ -d "${JFB_DIR}/frameworks/keyed/${name}" ] || fail "reference not found: keyed/${name}"
    frameworks+=("keyed/${name}")
  done
fi

chrome="$(detect_chrome)"
results_root="${repo_root}/bench/results/jfb"
if [ "${clean}" -eq 1 ]; then
  for d in "${results_root}"/run*; do
    if [ -d "${d}" ]; then rm -rf "${d:?}"; fi
  done
  rm -f "${results_root:?}/env.txt"
fi
if compgen -G "${results_root}/run*" >/dev/null; then
  fail "${results_root} already has runs (use --clean)."
fi
mkdir -p "${results_root}"

# 環境記録（ホスト名・ユーザー名・絶対パスは書かない。PROTOCOL §7）。
{
  echo "os=$(uname -sr)"
  if [ "$(uname -s)" = "Darwin" ]; then
    echo "cpu=$(sysctl -n machdep.cpu.brand_string)"
  else
    echo "cpu=$(lscpu | awk -F': *' '/Model name/{print $2; exit}')"
  fi
  echo "rustc=$(rustc -V)"
  echo "node=$(node -v)"
  echo "chrome=$("${chrome}" --version | sed 's/[[:space:]]*$//')"
  echo "jfb_commit=${JFB_COMMIT}"
  echo "runs=${runs}"
  echo "frameworks=${frameworks[*]}"
} >"${results_root}/env.txt"

# JFB server（既定の待ち受けは localhost のみ。信頼できないネットワークで動かさない）。
if curl -fs "http://localhost:${JFB_PORT}/ls" >/dev/null 2>&1; then
  fail "port ${JFB_PORT} is already serving; stop it or set JFB_PORT."
fi
server_pid=""
cleanup() {
  if [ -n "${server_pid}" ]; then
    pkill -P "${server_pid}" 2>/dev/null || true
    kill "${server_pid}" 2>/dev/null || true
  fi
}
trap cleanup EXIT
(cd "${JFB_DIR}/server" && PORT="${JFB_PORT}" exec npm start) >/dev/null 2>&1 &
server_pid=$!
ready=0
for _ in $(seq 1 60); do
  if curl -fs "http://localhost:${JFB_PORT}/ls" >/dev/null 2>&1; then
    ready=1
    break
  fi
  sleep 1
done
[ "${ready}" -eq 1 ] || fail "JFB server did not start on port ${JFB_PORT}."

# 01〜06・08・09 = CPU（07 は OwnedRuntime の一覧上限を超えるため除く）、40_ = サイズ（JFB は 40_sizes 1 件で 41・42・43 を出す。43 は集計で除く）。
# JFB は benchmark 名を id の部分一致で選ぶ。メモリ系 21〜25 は対象外。
benchmarks=(01_ 02_ 03_ 04_ 05_ 06_ 08_ 09_ 40_)

# keyed 判定（fandhe が keyed として扱われなければ停止）。
(cd "${JFB_DIR}/webdriver-ts" && PORT="${JFB_PORT}" node dist/isKeyed.js --headless --framework keyed/fandhe --chromeBinary "${chrome}") \
  || fail "keyed check failed for keyed/fandhe."

results_src="${JFB_DIR}/webdriver-ts/results"
for k in $(seq 1 "${runs}"); do
  mkdir -p "${results_src}"
  find "${results_src}" -maxdepth 1 -name '*.json' -delete
  echo "== run ${k}/${runs} =="
  (cd "${JFB_DIR}/webdriver-ts" && PORT="${JFB_PORT}" node dist/benchmarkRunner.js --headless \
    --chromeBinary "${chrome}" --framework "${frameworks[@]}" --benchmark "${benchmarks[@]}")
  run_dir="${results_root}/run${k}"
  mkdir -p "${run_dir}"
  find "${results_src}" -maxdepth 1 -name '*.json' -exec mv {} "${run_dir}/" \;
done

echo "JFB runs complete: ${results_root} (aggregate: node bench/jfb/aggregate.mjs)"
