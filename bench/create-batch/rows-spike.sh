#!/usr/bin/env bash
# bench/create-batch/rows-spike.sh: create の行の一括生成を測るための構成のビルド（#4575・#4582）。
# - ROWS_SET=batch（既定）は rows.patch の 3 構成、ROWS_SET=split は rows-split.patch の 4 構成。
# - 固定 BASE を一時ディレクトリへ展開し、構成ごとのパッチを当てて同一パスで順にビルドする（パスが変わると wasm の関数の並びも変わりうる）。
# - 成果物は bench/.tmp/create-rows[-split]/<構成>/ へ置く。追跡ファイル・crates/ は変えない。
# - パッチを当てた構成だけ snippets/（inline_js の別ファイル）が出る。他の JS と同じ esbuild で minify する。
#
# 使い方:
#   bash bench/create-batch/rows-spike.sh check      # ビルドせず、全パッチが BASE に当たり印が付くかだけ確かめる
#   bash bench/create-batch/rows-spike.sh build      # 全構成をビルドし sha256 を表示（SPIKE_ONLY="<構成> ..." で絞る）
#   bash bench/create-batch/rows-spike.sh counters   # 構成ごとに BENCH_ALLOC_COUNTER=1 の別ビルドを作り、確保・DOM 呼び出しの件数を採る
#   bash bench/create-batch/rows-spike.sh test       # パッチを当てた構成ごとに wasm-client・wasm-full の cargo test と clippy（ホスト・wasm32）を回す
#                                                    （wasm-bindgen は bench の lock ではなくルートの Cargo.lock と同じ版が要る）
#   bash bench/create-batch/rows-spike.sh safety     # 安全面の確認用アプリ（safety/）を構成ごとに bench/.tmp/create-rows[-split]-safety/ へビルドする
# 前提: bench/create-revert-check/spike.sh と同じ（pin の wasm-bindgen / wasm-opt、bench/csr の npm ci --ignore-scripts）。
set -euo pipefail

# 構成名:当てるパッチ（空白区切り、左から順）。main-aa は main の成果物の複製（版の印だけ違う A/A 対照）。
case "${ROWS_SET:-batch}" in
  batch)
    BASE="96bb3cf1104f6f6ce4bf09667b17363d0b184130"
    VARIANTS=("main:-" "main-aa:-" "batch:rows")
    stash_name=create-rows
    ;;
  split)
    BASE="e6289ff4aaa3bbab5f331b934e64b93e2fef1392"
    VARIANTS=("main:-" "main-aa:-" "split:rows-split" "inert:rows-split rows-inert")
    stash_name=create-rows-split
    ;;
  *)
    echo "error: ROWS_SET must be batch or split." >&2
    exit 2
    ;;
esac

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)"
stash_dir="${repo_root}/bench/.tmp/${stash_name}"

sha() { shasum -a 256 "$1" | awk '{print $1}'; }

# 構成を識別する版数の印（rows-validate-run.mjs の suffixOf と同じ）。
suffix_of() { echo "+spike-$1"; }

# BASE を ${tmp}/work へ展開し、パッチを順に当てる。tree は fandhe（ビルド用）か full（counters 用）。
prepare_work() {
  local patches="$1" tmp="$2" tree="${3:-fandhe}" p
  rm -rf "${tmp:?}/work"
  mkdir -p "${tmp}/work"
  if [ "${tree}" = full ]; then
    git -C "${repo_root}" archive "${BASE}" crates bench Cargo.toml Cargo.lock rust-toolchain.toml .cargo | tar -x -C "${tmp}/work"
  else
    git -C "${repo_root}" archive "${BASE}" crates bench/csr/fandhe bench/wasm-opt-pin.sh bench/wasm-path-remap.sh bench/wasm-sections.mjs \
      Cargo.toml Cargo.lock clippy.toml rust-toolchain.toml .cargo | tar -x -C "${tmp}/work"
  fi
  # 展開先を独立した repo にする（親の作業ツリー配下だと git apply が対象外パスを黙って飛ばす）。
  git -C "${tmp}/work" init -q
  [ "${patches}" = "-" ] && return 0
  for p in ${patches}; do
    git -C "${tmp}/work" apply "${script_dir}/${p}.patch"
  done
}

# 一括のコードを含む構成なら真。
has_rows() { case "$1" in batch | split | inert) true ;; *) false ;; esac; }

# パッチが実際に効いた印（row_batch.rs の有無、inert の実行しない印）を両方向で確かめる。当たっていなければ失敗する。
verify_applied() {
  local name="$1" w="$2/work"
  local has=0 got=0 gate=0 want_gate=0
  has_rows "${name}" && has=1
  [ "${name}" = inert ] && want_gate=1
  grep -q 'black_box(false)' "${w}/crates/wasm-client/src/template_list.rs" && gate=1
  [ -f "${w}/crates/wasm-client/src/row_batch.rs" ] && grep -q 'fw_build_rows' "${w}/crates/wasm-client/src/row_batch.rs" && got=1
  if [ "${got}" -ne "${has}" ] || [ "${gate}" -ne "${want_gate}" ]; then
    echo "error: patch state of ${name} is wrong (row_batch=${got} want ${has}, gate=${gate} want ${want_gate})." >&2
    exit 1
  fi
}

stamp_meta() {
  local out="$1" name="$2"
  sed -i.bak "s/\"version\":\"\([^\"]*\)\"/\"version\":\"\1$(suffix_of "${name}")\"/" "${out}/meta.json"
  rm -f "${out}/meta.json.bak"
}

# snippets/ の JS を glue と同じ esbuild（--minify --format=esm）で minify する。
# 一括のコードを含む構成だけ、snippets/ と wasm の import があることを両方向で確かめる（inert で最適化により消えていないことの確認を兼ねる）。
minify_snippets() {
  local out="$1" f n=0 t
  if [ -d "${out}/snippets" ]; then
    while IFS= read -r f; do
      t="$(mktemp "${out}/.snip.XXXXXX")"
      "${node_modules}/.bin/esbuild" "${f}" --minify --format=esm --outfile="${t}" --allow-overwrite --log-level=warning
      mv "${t}" "${f}"
      n=$((n + 1))
    done < <(find "${out}/snippets" -type f -name '*.js')
  fi
  local want=0 imports
  has_rows "${out##*/}" && want=1
  imports="$(node -e '
    const m = new WebAssembly.Module(require("fs").readFileSync(process.argv[1]));
    console.log(WebAssembly.Module.imports(m).filter((i) => i.name.includes("fw_build_rows")).length);
  ' "${out}/fandhe_bench_bg.wasm")"
  if [ "${n}" -ne "${want}" ] || [ "${imports}" -ne "${want}" ]; then
    echo "error: ${out##*/} has snippets=${n} imports=${imports} (want ${want})." >&2
    exit 1
  fi
}

# 安全面の確認用アプリで bench/csr/fandhe の実装を置き換える（lock・プロファイル・ビルド手順は同じものを使う）。
overlay_safety() {
  local app="$1/work/bench/csr/fandhe"
  rm "${app}/src/owned.rs"
  cp "${script_dir}/safety/lib.rs" "${app}/src/lib.rs"
  cp "${script_dir}/safety/bootstrap.js" "${app}/bootstrap.js"
}

build_one() {
  local name="$1" patches="$2" tmp="$3" out="${stash_dir}/$1"
  rm -rf "${out:?}"
  mkdir -p "${out}"
  if [ "${name}" = main-aa ]; then
    [ -d "${stash_dir}/main" ] || { echo "error: build main before main-aa." >&2; exit 1; }
    cp -R "${stash_dir}/main/." "${out}/"
    # main の印を A/A の印へ差し替える。
    sed -i.bak "s/+spike-main\"/$(suffix_of main-aa)\"/" "${out}/meta.json"
    rm -f "${out}/meta.json.bak"
  else
    prepare_work "${patches}" "${tmp}"
    verify_applied "${name}" "${tmp}"
    [ "${safety}" -eq 0 ] || overlay_safety "${tmp}"
    ln -s "${node_modules}" "${tmp}/work/bench/csr/node_modules"
    (cd "${tmp}/work" && env -u CARGO_TARGET_DIR bash bench/csr/fandhe/build.sh)
    cp -R "${tmp}/work/bench/csr/dist/fandhe/." "${out}/"
    # 関数名つきの wasm（wasm-bindgen・wasm-opt の前）。構成どうしの関数の比較に使う。
    mkdir -p "${stash_dir}-raw"
    cp "${tmp}/work/bench/csr/fandhe/target/wasm32-unknown-unknown/release/fandhe_bench_csr_wasm.wasm" "${stash_dir}-raw/${name}.wasm"
    minify_snippets "${out}"
    stamp_meta "${out}" "${name}"
  fi
  printf '%s  %s wasm\n' "$(sha "${out}/fandhe_bench_bg.wasm")" "${name}"
  printf '%s  %s glue\n' "$(sha "${out}/fandhe_bench.js")" "${name}"
  printf '%s  %s bootstrap\n' "$(sha "${out}/bootstrap.js")" "${name}"
  if [ -d "${out}/snippets" ]; then
    find "${out}/snippets" -type f -name '*.js' | sort | while IFS= read -r f; do printf '%s  %s snippet\n' "$(sha "${f}")" "${name}"; done
  fi
}

resolve_node_modules() {
  node_modules="${BENCH_NODE_MODULES:-${repo_root}/bench/csr/node_modules}"
  if [ ! -x "${node_modules}/.bin/esbuild" ]; then
    echo "error: esbuild not found under ${node_modules}. Run: (cd bench/csr && npm ci --ignore-scripts)" >&2
    exit 1
  fi
  node_modules="$(cd -- "${node_modules}" && pwd)"
}

selected() {
  [ -z "${SPIKE_ONLY:-}" ] || case " ${SPIKE_ONLY} " in *" $1 "*) true ;; *) false ;; esac
}

safety=0
case "${1:-}" in
  check)
    tmp="$(mktemp -d)"
    trap 'rm -rf "${tmp:?}"' EXIT
    for v in "${VARIANTS[@]}"; do
      IFS=: read -r name patches <<<"${v}"
      [ "${name}" = main-aa ] && continue
      prepare_work "${patches}" "${tmp}"
      verify_applied "${name}" "${tmp}"
      echo "ok: ${name} (${patches}) applies to ${BASE:0:9}"
    done
    ;;
  build | safety)
    if [ "$1" = safety ]; then
      safety=1
      stash_dir="${stash_dir}-safety"
    fi
    if [ -n "${BENCH_ALLOC_COUNTER:-}" ] && [ "${BENCH_ALLOC_COUNTER}" != "0" ]; then
      echo "error: BENCH_ALLOC_COUNTER is not supported for timing builds (use the counters subcommand)." >&2
      exit 1
    fi
    resolve_node_modules
    if [ -n "${SPIKE_TMPDIR:-}" ]; then
      tmp="${SPIKE_TMPDIR}"
      mkdir -p "${tmp}"
    else
      tmp="$(mktemp -d)"
      trap 'rm -rf "${tmp:?}"' EXIT
    fi
    mkdir -p "${stash_dir}"
    for v in "${VARIANTS[@]}"; do
      IFS=: read -r name patches <<<"${v}"
      selected "${name}" || continue
      [ "${safety}" -eq 1 ] && [ "${name}" = main-aa ] && continue
      build_one "${name}" "${patches}" "${tmp}"
    done
    ;;
  counters)
    resolve_node_modules
    tmp="$(mktemp -d)"
    trap 'rm -rf "${tmp:?}"' EXIT
    for v in "${VARIANTS[@]}"; do
      IFS=: read -r name patches <<<"${v}"
      [ "${name}" = main-aa ] && continue
      selected "${name}" || continue
      prepare_work "${patches}" "${tmp}" full
      verify_applied "${name}" "${tmp}"
      ln -s "${node_modules}" "${tmp}/work/bench/csr/node_modules"
      (cd "${tmp}/work" && env -u CARGO_TARGET_DIR BENCH_ALLOC_COUNTER=1 bash bench/csr/fandhe/build.sh >/dev/null)
      echo "== counters ${name}"
      (cd "${tmp}/work" && node bench/csr/run_counters.mjs --framework fandhe)
    done
    ;;
  test)
    tmp="$(mktemp -d)"
    trap 'rm -rf "${tmp:?}"' EXIT
    for v in "${VARIANTS[@]}"; do
      IFS=: read -r name patches <<<"${v}"
      [ "${patches}" = "-" ] && continue
      selected "${name}" || continue
      prepare_work "${patches}" "${tmp}"
      verify_applied "${name}" "${tmp}"
      echo "== test ${name}"
      (
        cd "${tmp}/work"
        export CARGO_TARGET_DIR="${tmp}/target"
        pkgs=(-p fandhe-frontend-wasm-client -p fandhe-frontend-wasm-full --locked)
        cargo fmt -p fandhe-frontend-wasm-client -p fandhe-frontend-wasm-full --check
        cargo test "${pkgs[@]}"
        cargo clippy "${pkgs[@]}" --all-targets -- -D warnings
        cargo clippy "${pkgs[@]}" --all-targets --target wasm32-unknown-unknown -- -D warnings
      )
    done
    ;;
  *)
    echo "usage: rows-spike.sh check | build | counters | test | safety" >&2
    exit 2
    ;;
esac
