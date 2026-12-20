#!/usr/bin/env bash
# bench/batch-dist-effect/app/build.sh — 計測アプリを wasm32 へビルドし、bench/batch-dist-effect/dist/ へ配置する。
#
# 手順は bench/csr/fandhe/build.sh と同じ（wasm-bindgen の版を Cargo.lock と照合、wasm-opt を pin の版で適用、
# glue・bootstrap・snippets/ の JS を同じ esbuild で minify、name / producers セクションとビルド機のパスの混入を検査）。
# 違いは、ページ（index.html・hydrated.html）を page.mjs が作ること、alloc-counter・BENCH_FANDHE_API を持たないことだけ。
# 前提のどれかが欠ければ停止する（黙ってスキップしない）。シェル変数はすべてクォートする。
#
# 環境: PATH に Cargo.lock と同じ版の wasm-bindgen と pin の wasm-opt、bench/csr で `npm ci --ignore-scripts` 済みの esbuild。
#       BENCH_SKIP_WASM_OPT=1 は手元の動作確認専用（meta.json に skipped が残り、数値は報告に使わない）。
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
# shellcheck source=../../wasm-opt-pin.sh
. "${script_dir}/../../wasm-opt-pin.sh"
# shellcheck source=../../wasm-path-remap.sh
. "${script_dir}/../../wasm-path-remap.sh"
manifest="${script_dir}/Cargo.toml"
lock="${script_dir}/Cargo.lock"
out_dir="${script_dir}/../dist"
target_dir="${CARGO_TARGET_DIR:-${script_dir}/target}"
esbuild_bin="${script_dir}/../../csr/node_modules/.bin/esbuild"

for tool in rustup wasm-bindgen node; do
  command -v "${tool}" >/dev/null 2>&1 || { echo "error: ${tool} not found on PATH." >&2; exit 1; }
done
rustup target list --installed | grep -qx "wasm32-unknown-unknown" || { echo "error: rustup target wasm32-unknown-unknown is not installed." >&2; exit 1; }
[ -f "${lock}" ] || { echo "error: ${lock} not found (the lock is seeded from bench/csr/fandhe/Cargo.lock)." >&2; exit 1; }
[ -x "${esbuild_bin}" ] || { echo "error: esbuild not found at ${esbuild_bin}. fix: (cd bench/csr && npm ci --ignore-scripts)" >&2; exit 1; }

expected_version="$(awk '
  /^\[\[package\]\]$/ { in_pkg = 1; name = ""; next }
  in_pkg && /^name = "wasm-bindgen"$/ { name = "wasm-bindgen"; next }
  in_pkg && name == "wasm-bindgen" && /^version = / { gsub(/^version = "|"$/, ""); print; exit }
' "${lock}")"
installed_version="$(wasm-bindgen --version | awk '{print $2}')"
if [ -z "${expected_version}" ] || [ "${installed_version}" != "${expected_version}" ]; then
  echo "error: wasm-bindgen-cli ${installed_version} does not match Cargo.lock (${expected_version:-unknown})." >&2
  exit 1
fi

bench_wasm_path_remap_init "${script_dir}/../../.." "${target_dir}"
cargo build --locked \
  "${BENCH_WASM_REMAP_CARGO_ARGS[@]}" \
  --manifest-path "${manifest}" \
  --target wasm32-unknown-unknown \
  --release

wasm_artifact="${target_dir}/wasm32-unknown-unknown/release/fandhe_bench_dist_wasm.wasm"
[ -f "${wasm_artifact}" ] || { echo "error: expected build artifact not found: ${wasm_artifact}" >&2; exit 1; }

rm -rf "${out_dir:?}"
mkdir -p "${out_dir}"
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section --out-dir "${out_dir}" --out-name fandhe_bench "${wasm_artifact}"

bg_wasm="${out_dir}/fandhe_bench_bg.wasm"
if [ "${BENCH_SKIP_WASM_OPT:-0}" = "1" ]; then
  echo "warning: BENCH_SKIP_WASM_OPT=1 — wasm-opt skipped (not production-equivalent)." >&2
  wasm_opt_meta="skipped"
else
  command -v wasm-opt >/dev/null 2>&1 || { echo "error: wasm-opt not found on PATH (pin: ${WASM_OPT_EXPECTED_VERSION})." >&2; exit 1; }
  wasm_opt_meta="$(wasm-opt --version | awk '{print $3}')"
  if [ "${wasm_opt_meta}" != "${WASM_OPT_EXPECTED_VERSION}" ]; then
    echo "error: wasm-opt ${wasm_opt_meta} does not match the pin ${WASM_OPT_EXPECTED_VERSION}." >&2
    exit 1
  fi
  opt_tmp="$(mktemp "${out_dir}/.fandhe_bench_bg.wasm-opt.XXXXXX")"
  if wasm-opt -Os --strip-debug --strip-producers "${bg_wasm}" -o "${opt_tmp}"; then
    chmod 644 "${opt_tmp}"
    mv "${opt_tmp}" "${bg_wasm}"
  else
    rm -f "${opt_tmp}"
    echo "error: wasm-opt failed." >&2
    exit 1
  fi
fi

# glue・snippets/ の JS・bootstrap.js を同じ esbuild（--minify --format=esm）で minify する。
work_dir="$(mktemp -d)"
trap 'rm -rf "${work_dir:?}"' EXIT
minify() { # <入力> <出力>
  "${esbuild_bin}" "$1" --minify --format=esm --outfile="$2" --allow-overwrite --log-level=warning
}
minify "${out_dir}/fandhe_bench.js" "${work_dir}/glue.js"
mv "${work_dir}/glue.js" "${out_dir}/fandhe_bench.js"
if [ -d "${out_dir}/snippets" ]; then
  while IFS= read -r snippet_js; do
    minify "${snippet_js}" "${work_dir}/snippet.js"
    mv "${work_dir}/snippet.js" "${snippet_js}"
  done < <(find "${out_dir}/snippets" -type f -name '*.js' | sort)
fi
# glue が import する snippet が実在すること（欠けると glue 全体が読み込めない）。
while IFS= read -r snippet_ref; do
  [ -f "${out_dir}/${snippet_ref#./}" ] || { echo "error: glue imports ${snippet_ref}, which is missing." >&2; exit 1; }
done < <(grep -o '\./snippets/[A-Za-z0-9._/-]*' "${out_dir}/fandhe_bench.js" | sort -u)
sed 's/__WASM_GLUE__/fandhe_bench.js/' "${script_dir}/bootstrap.js" >"${work_dir}/bootstrap.js"
minify "${work_dir}/bootstrap.js" "${out_dir}/bootstrap.js"
chmod 644 "${out_dir}/bootstrap.js" "${out_dir}/fandhe_bench.js"

node "${script_dir}/../page.mjs" "${out_dir}"
for page in index.html hydrated.html; do
  [ -s "${out_dir}/${page}" ] || { echo "error: ${page} was not generated." >&2; exit 1; }
done

node "${script_dir}/../../wasm-sections.mjs" --forbid name,producers "${bg_wasm}" || { echo "error: ${bg_wasm} still has a name / producers custom section." >&2; exit 1; }
bench_wasm_assert_no_build_paths "${bg_wasm}"

wasm_client_version="$(awk -F'"' '/^version = /{print $2; exit}' "${script_dir}/../../../crates/wasm-client/Cargo.toml")"
wasm_full_version="$(awk -F'"' '/^version = /{print $2; exit}' "${script_dir}/../../../crates/wasm-full/Cargo.toml")"
[ -n "${wasm_client_version}" ] && [ -n "${wasm_full_version}" ] || { echo "error: could not read the crate versions." >&2; exit 1; }
printf '{"framework":"fandhe-frontend","version":"%s","wasm_opt":"%s","api":"owned","wasm_full_version":"%s"}\n' "${wasm_client_version}" "${wasm_opt_meta}" "${wasm_full_version}" >"${out_dir}/meta.json"
echo "batch-dist-effect build complete: ${out_dir}"
