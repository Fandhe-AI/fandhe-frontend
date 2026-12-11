#!/usr/bin/env bash
# bench/jfb/setup.sh — js-framework-benchmark（JFB）を固定コミットで取得し、fandhe 実装を配置する。
# 手順の正は bench/PROTOCOL.md §9。
#
# 使い方: bash bench/jfb/setup.sh [--skip-references]
# 環境変数: JFB_DIR, JFB_REFERENCES, BENCH_SKIP_WASM_OPT, CARGO_TARGET_DIR
# npm は全箇所 `npm ci --ignore-scripts`（REQ-12）。
set -euo pipefail

# shellcheck source=bench/jfb/lib.sh
source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"

skip_references=0
for arg in "$@"; do
  case "${arg}" in
    --skip-references) skip_references=1 ;;
    *) fail "unknown argument: ${arg}" ;;
  esac
done

command -v git >/dev/null 2>&1 || fail "git not found."
command -v node >/dev/null 2>&1 || fail "node not found."
command -v npm >/dev/null 2>&1 || fail "npm not found."

# --- 1) JFB 本体の取得（40 桁 SHA の pin。一致しなければ停止） ---
if [ ! -d "${JFB_DIR}/.git" ]; then
  mkdir -p "${JFB_DIR}"
  git -C "${JFB_DIR}" init --quiet
  git -C "${JFB_DIR}" remote add origin "${JFB_REPO}"
fi
if [ "$(git -C "${JFB_DIR}" config --get remote.origin.url)" != "${JFB_REPO}" ]; then
  fail "${JFB_DIR} has an unexpected origin (expected ${JFB_REPO})."
fi
git -C "${JFB_DIR}" fetch --quiet --depth 1 origin "${JFB_COMMIT}"
git -C "${JFB_DIR}" checkout --quiet --force "${JFB_COMMIT}"
[ "$(git -C "${JFB_DIR}" rev-parse HEAD)" = "${JFB_COMMIT}" ] \
  || fail "JFB HEAD does not match the pinned commit ${JFB_COMMIT}."

# --- 2) JFB 側の依存導入（lockfile 固定・lifecycle script なし。計測に要るのは server と webdriver-ts） ---
(cd "${JFB_DIR}/server" && npm ci --ignore-scripts)
(cd "${JFB_DIR}/webdriver-ts" && npm ci --ignore-scripts && npm run compile)

# --- 3) fandhe のビルドと配置 ---
bash "${jfb_script_dir}/fandhe/build.sh"

fandhe_dest="${JFB_DIR}/frameworks/keyed/fandhe"
rm -rf "${fandhe_dest:?}"
mkdir -p "${fandhe_dest}"
cp -R "${jfb_script_dir}/fandhe/dist" "${fandhe_dest}/dist"
cp "${jfb_script_dir}/fandhe/package-lock.json" "${fandhe_dest}/package-lock.json"
wasm_full_version="$(awk -F'"' '/^version = /{print $2; exit}' "${repo_root}/crates/wasm-full/Cargo.toml")"
[ -n "${wasm_full_version}" ] || fail "could not read the fandhe-frontend-wasm-full version."
FANDHE_VERSION="${wasm_full_version}" node -e '
  const fs = require("node:fs");
  const pkg = JSON.parse(fs.readFileSync(process.argv[1], "utf8"));
  pkg["js-framework-benchmark"].frameworkVersion = process.env.FANDHE_VERSION;
  fs.writeFileSync(process.argv[2], JSON.stringify(pkg, null, 2) + "\n");
' "${jfb_script_dir}/fandhe/package.json" "${fandhe_dest}/package.json"

# --- 4) 比較相手のビルド（任意） ---
if [ "${skip_references}" -eq 0 ]; then
  for name in ${JFB_REFERENCES}; do
    validate_framework_name "${name}"
    ref_dir="${JFB_DIR}/frameworks/keyed/${name}"
    [ -d "${ref_dir}" ] || fail "reference framework not found in the pinned JFB: keyed/${name}"
    if ! (cd "${ref_dir}" && npm ci --ignore-scripts && npm run build-prod); then
      fail "failed to build reference keyed/${name} (check its prerequisites in the JFB README, or use --skip-references)."
    fi
  done
fi

echo "JFB setup complete: ${JFB_DIR} (commit ${JFB_COMMIT})"
