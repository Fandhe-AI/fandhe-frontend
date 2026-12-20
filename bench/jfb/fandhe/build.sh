#!/usr/bin/env bash
# bench/jfb/fandhe/build.sh — js-framework-benchmark（bench/PROTOCOL.md §9）向け
# fandhe-frontend keyed 実装のビルド。
#
# 独立ワークスペース（fandhe-bench-jfb）を wasm32 へビルドし、wasm-bindgen・wasm-opt・
# esbuild（minify）を通して dist/ へ index.html・bootstrap.js・glue JS・.wasm を置く。
# 正しさに関わる前提は fail-closed（wasm-bindgen-cli は Cargo.lock と版一致、wasm-opt は
# bench/wasm-opt-pin.sh の WASM_OPT_EXPECTED_VERSION と一致。BENCH_SKIP_WASM_OPT=1 の明示時のみ skip）。
# esbuild は bench/csr/node_modules のものを使う。
# 環境変数: BENCH_SKIP_WASM_OPT, CARGO_TARGET_DIR。シェル変数はすべてクォートする。
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
# wasm-opt の版 pin は bench/wasm-opt-pin.sh が唯一の定義（csr/fandhe/build.sh と共有）。
# shellcheck source=../../wasm-opt-pin.sh
. "${script_dir}/../../wasm-opt-pin.sh"
# ビルド機の絶対パスを wasm へ残さない remap と漏れ検査（bench/wasm-path-remap.sh）。
# shellcheck source=../../wasm-path-remap.sh
. "${script_dir}/../../wasm-path-remap.sh"
manifest="${script_dir}/Cargo.toml"
lock="${script_dir}/Cargo.lock"
out_dir="${script_dir}/dist"
target_dir="${CARGO_TARGET_DIR:-${script_dir}/target}"
esbuild_bin="${script_dir}/../../csr/node_modules/.bin/esbuild"
out_name="fandhe_bench_jfb"

fail() { echo "error: $*" >&2; exit 1; }

[ -f "${manifest}" ] || fail "${manifest} not found."
[ -f "${lock}" ] || fail "${lock} not found (regenerate: cargo metadata --manifest-path ${manifest} --format-version 1)."
command -v rustup >/dev/null 2>&1 || fail "rustup not found on PATH."
rustup target list --installed | grep -qx "wasm32-unknown-unknown" \
  || fail "rustup target wasm32-unknown-unknown is not installed (fix: rustup target add wasm32-unknown-unknown)."
command -v wasm-bindgen >/dev/null 2>&1 || fail "wasm-bindgen-cli not found on PATH."
[ -x "${esbuild_bin}" ] \
  || fail "esbuild not found at ${esbuild_bin} (fix: cd bench/csr && npm ci --ignore-scripts)."

expected_version="$(awk '
  /^\[\[package\]\]$/ { name = ""; next }
  /^name = "wasm-bindgen"$/ { name = "wasm-bindgen"; next }
  name == "wasm-bindgen" && /^version = / { gsub(/^version = "|"$/, ""); print; exit }
' "${lock}")"
[ -n "${expected_version}" ] || fail "could not read the wasm-bindgen version from ${lock}"
installed_version="$(wasm-bindgen --version | awk '{print $2}')"
[ "${installed_version}" = "${expected_version}" ] \
  || fail "wasm-bindgen-cli ${installed_version} != Cargo.lock ${expected_version} (fix: cargo install wasm-bindgen-cli --version ${expected_version} --locked)."

wasm_opt_meta="skipped"
if [ "${BENCH_SKIP_WASM_OPT:-0}" != "1" ]; then
  command -v wasm-opt >/dev/null 2>&1 || fail "wasm-opt ${WASM_OPT_EXPECTED_VERSION} not found (or set BENCH_SKIP_WASM_OPT=1 for a non-production-equivalent build)."
  wasm_opt_meta="$(wasm-opt --version | awk '{print $3}')"
  [ "${wasm_opt_meta}" = "${WASM_OPT_EXPECTED_VERSION}" ] \
    || fail "wasm-opt ${wasm_opt_meta} != pinned ${WASM_OPT_EXPECTED_VERSION} (PROTOCOL §5)."
else
  echo "warning: BENCH_SKIP_WASM_OPT=1 — the artifact is NOT production-equivalent." >&2
fi

bench_wasm_path_remap_init "${script_dir}/../../.." "${target_dir}"
cargo build "${BENCH_WASM_REMAP_CARGO_ARGS[@]}" --locked --manifest-path "${manifest}" --target wasm32-unknown-unknown --release
wasm_artifact="${target_dir}/wasm32-unknown-unknown/release/${out_name}.wasm"
[ -f "${wasm_artifact}" ] || fail "build artifact not found: ${wasm_artifact}"

# 削除は固定パスのみ・glob なし。
rm -rf "${out_dir:?}"
mkdir -p "${out_dir}"
wasm-bindgen --target web --out-dir "${out_dir}" --out-name "${out_name}" "${wasm_artifact}"

work_dir="$(mktemp -d)"
trap 'rm -rf "${work_dir:?}"' EXIT

if [ "${wasm_opt_meta}" != "skipped" ]; then
  wasm-opt -Os "${out_dir}/${out_name}_bg.wasm" -o "${work_dir}/opt.wasm"
  cp "${work_dir}/opt.wasm" "${out_dir}/${out_name}_bg.wasm"
fi

# glue と bootstrap を同じ esbuild で minify する（バンドルなし。import 指定子は保たれる）。
cp "${out_dir}/${out_name}.js" "${work_dir}/glue.js"
"${esbuild_bin}" "${work_dir}/glue.js" --minify --format=esm --outfile="${out_dir}/${out_name}.js" --allow-overwrite --log-level=warning
# `inline_js`（wasm-client の `fw_build_rows`）があると wasm-bindgen は `snippets/<crate>-<hash>/inline<n>.js` を出し、
# glue が相対 import する。同じ esbuild で minify し、glue が import する snippet の実在を確かめる。
if [ -d "${out_dir}/snippets" ]; then
  while IFS= read -r snippet_js; do
    "${esbuild_bin}" "${snippet_js}" --minify --format=esm --outfile="${work_dir}/snippet.min.js" --allow-overwrite --log-level=warning
    cp "${work_dir}/snippet.min.js" "${snippet_js}"
  done < <(find "${out_dir}/snippets" -type f -name '*.js' | sort)
fi
while IFS= read -r snippet_ref; do
  [ -f "${out_dir}/${snippet_ref#./}" ] || fail "${out_name}.js imports ${snippet_ref}, but the file is missing under ${out_dir}."
done < <(grep -o '\./snippets/[A-Za-z0-9._/-]*' "${out_dir}/${out_name}.js" | sort -u)
sed "s/__WASM_GLUE__/${out_name}.js/" "${script_dir}/bootstrap.js" >"${work_dir}/bootstrap.js"
"${esbuild_bin}" "${work_dir}/bootstrap.js" --minify --format=esm --outfile="${out_dir}/bootstrap.js" --log-level=warning
cp "${script_dir}/index.html" "${out_dir}/index.html"

# ビルド機の絶対パスが残っていないこと（wasm-opt を skip した経路も検査する）。
bench_wasm_assert_no_build_paths "${out_dir}/${out_name}_bg.wasm"

# dist/ は JFB のサイズ計測対象になるため、メタ情報は dist/ の外へ置く。
printf '{"wasm_opt":"%s"}\n' "${wasm_opt_meta}" >"${script_dir}/target-meta.json.tmp"
mkdir -p "${target_dir}"
mv "${script_dir}/target-meta.json.tmp" "${target_dir}/jfb-build-meta.json"

echo "fandhe-frontend JFB build complete: ${out_dir} (wasm-opt=${wasm_opt_meta})"
