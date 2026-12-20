#!/usr/bin/env bash
# bench/create-reduce/variants.sh: create の操作時間を縮める案の構成のビルド（#4594、§70）。
# - 固定 BASE を一時ディレクトリへ展開し、構成ごとに patches/<構成>.patch を当て、同じパスで順にビルドする。追跡ファイル・crates/ は変えない
# - 構成の一覧は config.mjs が正。組は adopt（計測する base・base-aa・all・vanilla-base）か parts（案ごとの確認に使う base と 7 案。時間は測らない）
# - base-aa は base の複製ではなく、同じソースをもう一度ビルドしたもの。中身が base と同じになったかを表示する
# - パッチが 1 つでも無ければ、無いものをすべて表示して止まる（飛ばさない）
#
# 使い方:
#   bash bench/create-reduce/variants.sh check <parts|adopt>    ビルドせず、パッチの有無・触るファイル・BASE に当たるかを確かめる
#   bash bench/create-reduce/variants.sh build <parts|adopt>    計測用の配布物。adopt は引き継いだ行の計測アプリ（<出力>-hyd/）も作る
#   bash bench/create-reduce/variants.sh safety <parts|adopt>   安全面の確認用アプリ（<出力>-safety/）
#   bash bench/create-reduce/variants.sh test <parts|adopt>     パッチごとに fmt・cargo test・clippy（ホスト・wasm32）を回し、合格したパッチの sha256 を patches/TESTED へ書く
#   bash bench/create-reduce/variants.sh record adopt            all に対して、契約テスト（ホストの全テスト）とブラウザの XSS 回帰テストを手元で走らせ、結果とパッチの sha256 を patches/all.safety.json へ書く
#                                                                CR_ONLY=base なら無変更の BASE で走らせ、基準の safety-baseline.json を作り直す
# 出力: bench/.tmp/create-reduce/<組>/<構成>/
# 環境: CR_ONLY="<構成> ..." で絞る、CR_PATCH_DIR で別の場所のパッチを使う（どちらも手元の試走専用。session.sh が RELAXED を残す）、CR_TMPDIR でビルドの場所を決める（空の専用ディレクトリを指す）
# 前提: pin の wasm-bindgen / wasm-opt、bench/csr の npm ci --ignore-scripts。adopt は bench/batch-dist-effect/（#4593）が要る
#   test・record だけは、bench の lock ではなくルートの Cargo.lock と同じ版の wasm-bindgen（BASE では 0.2.128）を PATH に置く。record は Chrome と、同じ版の chromedriver（環境変数 CHROMEDRIVER）も要る
set -euo pipefail

BASE="ab1e135bdca3424bab639ecc7e92a49b43f8e1f2"
script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)"
patch_dir="${CR_PATCH_DIR:-${script_dir}/patches}"
tested="${patch_dir}/TESTED"
# shellcheck source=patch-record.sh
. "${script_dir}/patch-record.sh"
hyd_app="bench/batch-dist-effect"

usage() { echo "usage: variants.sh check|build|safety|test parts|adopt, or record adopt" >&2; exit 2; }
cmd="${1:-}"
stage="${2:-}"
case "${cmd}" in check | build | safety | test | record) ;; *) usage ;; esac
case "${stage}" in parts | adopt) ;; *) usage ;; esac
[ "${cmd}:${stage}" != record:parts ] || usage
stash_dir="${repo_root}/bench/.tmp/create-reduce/${stage}"

sha() { shasum -a 256 "$1" | awk '{print $1}'; }
suffix_of() { echo "+cr-$1"; }
selected() {
  [ -z "${CR_ONLY:-}" ] || case " ${CR_ONLY} " in *" $1 "*) true ;; *) false ;; esac
}
names() { # <一覧の名前>
  local n
  while IFS= read -r n; do
    if selected "${n}"; then echo "${n}"; fi
  done < <(node "${script_dir}/config.mjs" list "$1")
}
has_patch() { case "$1" in base | base-aa | vanilla-base) false ;; *) true ;; esac; }

# 必要なパッチがすべてあること。無いものは全部まとめて表示する。
require_patches() {
  local n missing=0
  while IFS= read -r n; do
    has_patch "${n}" || continue
    [ -s "${patch_dir}/${n}.patch" ] && continue
    echo "error: ${n}: 無し (patches/${n}.patch not found)." >&2
    missing=1
  done < <(names "${stage}")
  [ "${missing}" -eq 0 ] || { echo "error: some patches are missing; nothing was built." >&2; exit 1; }
}
# all は、セキュリティ監査に合格した版（patches/AUDITED の sha256）だけを計測に使う。
require_audited() { # <パッチのファイル>
  patch_recorded "$1" all "${patch_dir}/AUDITED" || { echo "error: all.patch ($(sha "$1")) is not the audited version in patches/AUDITED." >&2; exit 1; }
}
require_hyd() {
  [ -f "${repo_root}/${hyd_app}/app/build.sh" ] && [ -f "${repo_root}/${hyd_app}/run-hydrated.mjs" ] && [ -f "${repo_root}/${hyd_app}/check-opt.mjs" ] ||
    { echo "error: ${hyd_app}/ (#4593) is not in this tree. Merge main first." >&2; exit 1; }
}

# テストの記録は、当てたパッチ（applied_sha）に対するもの。テストの間に元のパッチか写しが変わっていれば、記録せずに止める。
require_unchanged() { # <構成>
  patch_unchanged "${applied_sha}" "${tmp}/applied.patch" "${patch_dir}/$1.patch" ||
    { echo "error: $1.patch changed while it was being tested; nothing was recorded." >&2; exit 1; }
}

# パッチが触ってよいのは crates/ の中だけ。計測アプリ・依存・build.rs は変えさせない（構成の差を製品コードだけに保つ）。
verify_patch_paths() { # <構成> <パッチのファイル>
  local n="$1" f bad=0
  while IFS= read -r f; do
    case "${f}" in
      */Cargo.toml | */Cargo.lock | */build.rs) bad=1 ;;
      crates/*) continue ;;
      *) bad=1 ;;
    esac
    echo "error: ${n}.patch touches ${f} (only crates/ sources are allowed)." >&2
  done < <(git apply --numstat "$2" | cut -f3)
  [ "${bad}" -eq 0 ] || exit 1
}

# BASE を ${tmp}/work へ展開し、パッチがあれば当てる。tree は csr・hyd・vanilla・full（test 用）。
prepare_work() {
  local name="$1" tmp="$2" tree="$3"
  rm -rf "${tmp:?}/work"
  mkdir -p "${tmp}/work"
  local w="${tmp}/work"
  local common=(crates bench/wasm-opt-pin.sh bench/wasm-path-remap.sh bench/wasm-sections.mjs Cargo.toml Cargo.lock clippy.toml rust-toolchain.toml .cargo)
  case "${tree}" in
    csr) git -C "${repo_root}" archive "${BASE}" "${common[@]}" bench/csr/fandhe | tar -x -C "${w}" ;;
    hyd)
      git -C "${repo_root}" archive "${BASE}" "${common[@]}" | tar -x -C "${w}"
      tar -C "${repo_root}" -cf - --exclude=target --exclude=dist "${hyd_app}" | tar -x -C "${w}"
      ;;
    vanilla) git -C "${repo_root}" archive "${BASE}" bench/csr/apps/vanilla bench/csr/common | tar -x -C "${w}" ;;
    full) git -C "${repo_root}" archive "${BASE}" | tar -x -C "${w}" ;;
  esac
  # 展開先を独立した repo にする（親の作業ツリー配下だと git apply が対象外パスを黙って飛ばす）。
  git -C "${w}" init -q
  if has_patch "${name}"; then
    # 写しを 1 つ作り、照合・適用・記録を同じ中身で行う。
    cp "${patch_dir}/${name}.patch" "${tmp}/applied.patch"
    applied_sha="$(patch_sha "${tmp}/applied.patch")" || { echo "error: ${name}.patch: sha256 could not be computed." >&2; exit 1; }
    verify_patch_paths "${name}" "${tmp}/applied.patch"
    case "${cmd}:${name}" in test:* | record:*) ;; *:all) require_audited "${tmp}/applied.patch" ;; esac
    git -C "${w}" apply "${tmp}/applied.patch"
  fi
  # test・record は target を使い回す。展開したファイルはコミット時刻のままなので、今の時刻にしないと cargo が前の構成のビルドを使ってしまう。
  [ "${tree}" != full ] || find "${w}/crates" -type f -exec touch {} +
}

stamp_meta() {
  sed -i.bak "s/\"version\":\"\([^\"]*\)\"/\"version\":\"\1$(suffix_of "$2")\"/" "$1/meta.json"
  rm -f "$1/meta.json.bak"
}

# 実際に当てたパッチの sha256 を meta.json に残す（build-info.mjs が照合する）。
stamp_patch() {
  node -e 'const fs = require("fs"); const [f, patch] = process.argv.slice(1); fs.writeFileSync(f, JSON.stringify({ ...JSON.parse(fs.readFileSync(f, "utf8")), patch }) + "\n")' "$1/meta.json" "$2"
}

# 配布物のうち meta.json（構成の印が入る）以外の内容の sha256。
dist_sha() {
  (cd "$1" && find . -type f \( -name '*.wasm' -o -name '*.js' -o -name '*.html' \) | LC_ALL=C sort | while IFS= read -r f; do shasum -a 256 "${f}"; done) | shasum -a 256 | awk '{print $1}'
}

# パッチが wasm か JS に届いていること（届かなければ base と同じものを別の案として測ってしまう）。
verify_dist() {
  local root="$1" name="$2"
  [ "${name}" = base ] || [ ! -d "${root}/base" ] && return 0
  local a b
  a="$(dist_sha "${root}/base")"
  b="$(dist_sha "${root}/${name}")"
  if [ "${name}" = base-aa ]; then
    if [ "${a}" = "${b}" ]; then echo "aa: base-aa is byte-identical to base"; else echo "aa: base-aa differs from base (the build is not deterministic)"; fi
  elif [ "${a}" = "${b}" ]; then
    echo "error: ${name} is byte-identical to base (the patch does not reach the build)." >&2
    exit 1
  fi
}

# build_one <構成> <tmp> <tree> <出力の親>
build_one() {
  local name="$1" tmp="$2" tree="$3" root="$4" out="$4/$1" w="$2/work" applied_sha=none
  prepare_work "${name}" "${tmp}" "${tree}"
  rm -rf "${out:?}"
  mkdir -p "${out}"
  if [ "${tree}" = vanilla ]; then
    node "${repo_root}/bench/create-stage-timing/vanilla-build.mjs" "${w}" "${repo_root}/bench/csr" "${out}" "n/a$(suffix_of "${name}")"
  else
    if [ "${cmd}" = safety ]; then
      # 計測アプリの実装だけを、安全面の確認用アプリ（create-batch/safety/）に置き換える。
      rm "${w}/bench/csr/fandhe/src/owned.rs"
      cp "${repo_root}/bench/create-batch/safety/lib.rs" "${w}/bench/csr/fandhe/src/lib.rs"
      cp "${repo_root}/bench/create-batch/safety/bootstrap.js" "${w}/bench/csr/fandhe/bootstrap.js"
    fi
    mkdir -p "${w}/bench/csr"
    ln -s "${node_modules}" "${w}/bench/csr/node_modules"
    if [ "${tree}" = hyd ]; then
      (cd "${w}" && env -u CARGO_TARGET_DIR bash "${hyd_app}/app/build.sh")
      cp -R "${w}/${hyd_app}/dist/." "${out}/"
    else
      (cd "${w}" && env -u CARGO_TARGET_DIR bash bench/csr/fandhe/build.sh)
      cp -R "${w}/bench/csr/dist/fandhe/." "${out}/"
    fi
    [ -n "$(find "${out}/snippets" -type f -name '*.js' 2>/dev/null)" ] || { echo "error: ${name} has no snippets/ (the batch JS is missing)." >&2; exit 1; }
    stamp_meta "${out}" "${name}"
    stamp_patch "${out}" "${applied_sha}"
  fi
  grep -q "$(suffix_of "${name}")\"" "${out}/meta.json" || { echo "error: ${name}: the version mark is missing in meta.json." >&2; exit 1; }
  echo "built: ${root##*/}/${name} $(dist_sha "${out}")"
  verify_dist "${root}" "${name}"
}

resolve_node_modules() {
  node_modules="${BENCH_NODE_MODULES:-${repo_root}/bench/csr/node_modules}"
  if [ ! -x "${node_modules}/.bin/esbuild" ]; then
    echo "error: esbuild not found under ${node_modules}. Run: (cd bench/csr && npm ci --ignore-scripts)" >&2
    exit 1
  fi
  node_modules="$(cd -- "${node_modules}" && pwd)"
}

require_patches
if [ -n "${CR_TMPDIR:-}" ]; then
  tmp="${CR_TMPDIR}"
  mkdir -p "${tmp}"
else
  tmp="$(mktemp -d)"
  trap 'rm -rf "${tmp:?}"' EXIT
fi

case "${cmd}" in
  check)
    [ "${stage}" = parts ] || require_hyd
    while IFS= read -r n; do
      if ! has_patch "${n}"; then echo "ok: ${n} (no patch)"; continue; fi
      prepare_work "${n}" "${tmp}" csr
      if patch_recorded "${patch_dir}/${n}.patch" "${n}" "${tested}"; then t="tested"; else t="NOT tested"; fi
      echo "ok: ${n} applies to ${BASE:0:9} (${t})"
    done < <(names "${stage}")
    ;;
  build | safety)
    if [ -n "${BENCH_ALLOC_COUNTER:-}" ] && [ "${BENCH_ALLOC_COUNTER}" != "0" ]; then
      echo "error: BENCH_ALLOC_COUNTER is not supported (counting allocator distorts timings)." >&2
      exit 1
    fi
    resolve_node_modules
    if [ "${cmd}" = safety ]; then
      while IFS= read -r n; do
        case "${n}" in base-aa | vanilla-base) continue ;; esac
        build_one "${n}" "${tmp}" csr "${stash_dir}-safety" </dev/null
      done < <(names "${stage}")
      exit 0
    fi
    [ "${stage}" = parts ] || require_hyd
    while IFS= read -r n; do
      tree=csr
      [ "${n}" = vanilla-base ] && tree=vanilla
      build_one "${n}" "${tmp}" "${tree}" "${stash_dir}" </dev/null
    done < <(names "${stage}")
    if [ "${stage}" = adopt ]; then
      while IFS= read -r n; do build_one "${n}" "${tmp}" hyd "${stash_dir}-hyd" </dev/null; done < <(names hydrated)
    fi
    ;;
  test)
    while IFS= read -r n; do
      has_patch "${n}" || continue
      prepare_work "${n}" "${tmp}" full
      echo "== test ${n}"
      (
        cd "${tmp}/work"
        export CARGO_TARGET_DIR="${tmp}/target"
        pkgs=(-p fandhe-frontend-core -p fandhe-frontend-wasm-client -p fandhe-frontend-wasm-full)
        wasm_pkgs=(-p fandhe-frontend-wasm-client -p fandhe-frontend-wasm-full)
        cargo fmt "${pkgs[@]}" --check
        cargo test "${pkgs[@]}" --locked
        cargo clippy "${pkgs[@]}" --locked --all-targets -- -D warnings
        cargo clippy "${wasm_pkgs[@]}" --locked --all-targets --target wasm32-unknown-unknown -- -D warnings
      ) </dev/null
      require_unchanged "${n}"
      touch "${tested}"
      { grep -v "  ${n}\$" "${tested}" || true; echo "${applied_sha}  ${n}"; } | LC_ALL=C sort -k2 > "${tested}.new"
      mv "${tested}.new" "${tested}"
      echo "tested: ${n}"
    done < <(names "${stage}")
    ;;
  record)
    name=all
    [ "${CR_ONLY:-}" = base ] && name=base
    [ -x "${CHROMEDRIVER:-}" ] || { echo "error: set CHROMEDRIVER to a chromedriver that matches the installed Chrome." >&2; exit 1; }
    command -v wasm-bindgen-test-runner >/dev/null 2>&1 || { echo "error: wasm-bindgen-test-runner not found on PATH." >&2; exit 1; }
    prepare_work "${name}" "${tmp}" full
    phases=()
    # phase <名前> <cargo test の引数...>: 落ちても残りを走らせ、終了コードとログを記録へ渡す。
    phase() {
      local n="$1" rc=0
      shift
      (cd "${tmp}/work" && cargo test --locked --no-fail-fast "$@") > "${tmp}/${n}.log" 2>&1 </dev/null || rc=$?
      echo "phase ${n}: rc=${rc}"
      [ "${rc}" -eq 0 ] || grep -E '^test result: FAILED|^error|^Failed to detect|panicked at' "${tmp}/${n}.log" | head -20 >&2 || true
      phases+=(--phase "${n}:${rc}:${tmp}/${n}.log")
    }
    export CARGO_TARGET_DIR="${tmp}/target" CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner
    wasm=(--target wasm32-unknown-unknown)
    full=()
    while IFS= read -r t; do full+=(--test "${t}"); done < <(node "${script_dir}/config.mjs" list browser-full)
    min=()
    while IFS= read -r t; do min+=(--test "${t}"); done < <(node "${script_dir}/config.mjs" list browser-min)
    # wasm-client と wasm-full を 1 回にまとめると公開名がぶつかるので、crate ごとに分ける。
    phase host -p fandhe-frontend-core -p fandhe-frontend-wasm-client -p fandhe-frontend-wasm-full
    phase browser-client "${wasm[@]}" -p fandhe-frontend-wasm-client --tests
    phase browser-full "${wasm[@]}" -p fandhe-frontend-wasm-full "${full[@]}"
    phase browser-min "${wasm[@]}" -p fandhe-frontend-wasm-full --no-default-features --features wasm-bindgen-exports "${min[@]}"
    phase browser-nav-xss "${wasm[@]}" -p fandhe-frontend-wasm-full --test nav_browser -- xss_payload_item
    record="${patch_dir}/all.safety.json"
    patch="${tmp}/applied.patch"
    if [ "${name}" = base ]; then record="${script_dir}/safety-baseline.json"; patch="-"; else require_unchanged all; fi
    node "${script_dir}/safety-record.mjs" --name "${name}" --base "${BASE}" --patch "${patch}" --chrome "$("${CHROMEDRIVER}" --version | awk '{print $2}')" "${phases[@]}" --out "${record}"
    ;;
esac
