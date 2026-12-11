# bench/jfb/ の共通定義（setup.sh / run.sh が source する）。
# shellcheck shell=bash disable=SC2034

# 取得する js-framework-benchmark の固定コミット。更新したら全 framework を再計測する（PROTOCOL §5）。
JFB_REPO="https://github.com/krausest/js-framework-benchmark"
JFB_COMMIT="c821254606a2450de0d90f5c95042ab4ab862e0b"

jfb_script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(cd -- "${jfb_script_dir}/../.." >/dev/null 2>&1 && pwd)"
# JFB 本体の置き場。bench/ の外（git 管理外の _/）を既定とし、check-bench-locks.sh の走査に入れない。
JFB_DIR="${JFB_DIR:-${repo_root}/_/jfb/js-framework-benchmark}"
JFB_REFERENCES="${JFB_REFERENCES:-vanillajs wasm-bindgen solid leptos}"
JFB_PORT="${JFB_PORT:-8080}"

fail() { echo "error: $*" >&2; exit 1; }

# framework 名は keyed/ 配下のディレクトリ名として安全な文字だけ受理する。
validate_framework_name() {
  case "$1" in
    "" | -* | *[!a-z0-9-]*) fail "invalid framework name: '$1'" ;;
  esac
}

# システムの Chrome / Chromium を探す（ブラウザはダウンロードしない）。
detect_chrome() {
  local c
  if [ -n "${BENCH_CHROMIUM:-}" ]; then
    [ -x "${BENCH_CHROMIUM}" ] || fail "BENCH_CHROMIUM is not executable: ${BENCH_CHROMIUM}"
    printf '%s\n' "${BENCH_CHROMIUM}"
    return 0
  fi
  for c in \
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" \
    "$(command -v google-chrome 2>/dev/null || true)" \
    "$(command -v google-chrome-stable 2>/dev/null || true)" \
    "$(command -v chromium 2>/dev/null || true)" \
    "$(command -v chromium-browser 2>/dev/null || true)"; do
    if [ -n "${c}" ] && [ -x "${c}" ]; then
      printf '%s\n' "${c}"
      return 0
    fi
  done
  fail "no Chrome/Chromium found (set BENCH_CHROMIUM=/path/to/chrome)."
}
