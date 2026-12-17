#!/usr/bin/env bash
# tools/wasm/build.sh — CSR wasm ビルド手順（イシュー #503。
# templates/app/tools/wasm/build.sh を下敷きにした examples 版）。
#
# 役割: `examples/interactive-view-transitions/wasm`（独立ワークスペース、
# glue クレート `interactive-vt-wasm`）を wasm32-unknown-unknown へビルドし、
# wasm-bindgen CLI で `static/wasm/fandhe_frontend_wasm_full.js` /
# `fandhe_frontend_wasm_full_bg.wasm` を生成する。`static/embed.html` の
# `import ... from "./wasm/fandhe_frontend_wasm_full.js"`（無改変）と整合
# させるため `--out-name fandhe_frontend_wasm_full` を固定する。
#
# 前提（正しさに関わる前提は fail-closed。黙示的にスキップしない、
# `.claude/rules/ci.md`）:
#   - rustup ターゲット wasm32-unknown-unknown が追加済みであること
#   - wasm-bindgen-cli が PATH 上にあり、`wasm/Cargo.lock` が解決した
#     wasm-bindgen クレートのバージョンと完全一致すること
#     （`dist-server/build.rs::expected_wasm_bindgen_version` と同一の
#     契約。バージョン不一致は wasm-bindgen 自体の既知の制約により実行時に
#     壊れるため、ここで停止する）。
#
# 上記 2 点は成果物の正しさに関わるため欠落時は明示エラーで停止する
# （fail-closed）。一方、後段の wasm-opt（size optimization、イシュー
# #1327）は成果物の**正しさに影響しない**サイズ最適化のみを担うため、
# 未導入環境では停止せず `warning:` を出して素通りする（**soft-skip**。
# 「正しいが大きい出力のまま」で continue する）。CI（`ci.yml` の
# `template-app-wasm-smoke` ジョブ）はバージョン固定 + SHA256 検証済み
# wasm-opt を常設導入するため、この経路のドリフトはそちらで検知する
# （詳細は `docs/ci/wasm-opt-adoption-evaluation.md`）。
#
# ビルド機の絶対パスは `--remap-path-prefix` で wasm へ残さず、最終 `_bg.wasm` を fail-closed で検査する。
#
# サンプルルート（この build.sh の 2 階層上）から実行する固定コマンド列。
# ユーザー入力を受け取らず、シェル変数はすべてクォートする
# （`.claude/rules/security.md` A01/A03）。
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
project_root="$(cd -- "${script_dir}/../.." >/dev/null 2>&1 && pwd)"
wasm_manifest="${project_root}/wasm/Cargo.toml"
wasm_lock="${project_root}/wasm/Cargo.lock"
out_dir="${project_root}/static/wasm"
# `CARGO_TARGET_DIR` が呼び出し側（CI のフィクスチャ専用ディレクトリ指定等、
# `.claude/rules/ci.md` の共有 CARGO_TARGET_DIR 対策）で設定されている場合は
# それを尊重してアーティファクトパスを解決する。未設定時は cargo の既定挙動
# （`${wasm_manifest}` と同階層の `target/`）に合わせて `wasm/target` を使う。
target_dir="${CARGO_TARGET_DIR:-${project_root}/wasm/target}"
# 相対の `CARGO_TARGET_DIR` は cargo と同じく cwd 基準で絶対パスにする（remap と漏れ検査に使うため）。
case "${target_dir}" in
  /*) ;;
  *) target_dir="${PWD%/}/${target_dir}" ;;
esac

if [ ! -f "${wasm_manifest}" ]; then
  echo "error: ${wasm_manifest} not found. Run this script from examples/interactive-view-transitions/." >&2
  exit 1
fi

# --- (a) 前提ツールの存在チェック ---
if ! command -v rustup >/dev/null 2>&1; then
  echo "error: rustup not found on PATH. Install rustup: https://rustup.rs/" >&2
  exit 1
fi

if ! rustup target list --installed | grep -qx "wasm32-unknown-unknown"; then
  echo "error: rustup target \`wasm32-unknown-unknown\` is not installed." >&2
  echo "fix: rustup target add wasm32-unknown-unknown" >&2
  exit 1
fi

if ! command -v wasm-bindgen >/dev/null 2>&1; then
  echo "error: wasm-bindgen-cli not found on PATH." >&2
  echo "fix: cargo install wasm-bindgen-cli --version <version-matching-wasm/Cargo.lock> --locked" >&2
  exit 1
fi

# --- (b) wasm-bindgen クレートのバージョンと CLI のバージョンの完全一致検証 ---
# `wasm/Cargo.lock` から動的に読むため、バージョン pin 箇所を新設しない
# （`.claude/rules/ci.md` の pin ドリフト検知運用と同じ考え方）。
expected_version="$(awk '
  /^\[\[package\]\]$/ { in_pkg = 1; name = ""; next }
  in_pkg && /^name = "wasm-bindgen"$/ { name = "wasm-bindgen"; next }
  in_pkg && name == "wasm-bindgen" && /^version = / {
    gsub(/^version = "|"$/, "");
    print;
    exit
  }
  /^\[\[package\]\]$/ { next }
' "${wasm_lock}")"

if [ -z "${expected_version}" ]; then
  echo "error: could not determine the required wasm-bindgen-cli version from ${wasm_lock}" >&2
  echo "fix: verify wasm/Cargo.lock contains a [[package]] entry named \"wasm-bindgen\"" >&2
  exit 1
fi

installed_version="$(wasm-bindgen --version | awk '{print $2}')"

if [ "${installed_version}" != "${expected_version}" ]; then
  echo "error: wasm-bindgen-cli version mismatch: wasm/Cargo.lock resolves wasm-bindgen ${expected_version}, but \`wasm-bindgen --version\` reports ${installed_version}." >&2
  echo "fix: cargo install wasm-bindgen-cli --version ${expected_version} --locked" >&2
  exit 1
fi

# --- (c) wasm32 ビルド ---
# ビルド機の絶対パス（ホーム・cargo home・rust-src・プロジェクト）を wasm へ残さないため
# `--remap-path-prefix` を付ける。一致が複数なら後ろが優先なので、一般的なものを先に並べる。
# TOML へ埋めるため、引用符・バックスラッシュ・制御文字を含むパスは fail-closed で拒否する。
# 空白は `RUSTFLAGS` へ空白区切りで足す経路でだけ拒否する（`--config` の文字列には入れられる）。
if [ -n "${CARGO_ENCODED_RUSTFLAGS:-}" ]; then
  echo "error: CARGO_ENCODED_RUSTFLAGS is set; unset it so the path remap can be applied." >&2
  exit 1
fi
remap_home="${HOME:-}"
remap_cargo_home="${CARGO_HOME:-${HOME:-}/.cargo}"
remap_sysroot="$(rustc --print sysroot)"
remap_rustc_vv="$(rustc -vV)"
remap_commit="$(printf '%s\n' "${remap_rustc_vv}" | awk '/^commit-hash: /{print $2; exit}')"
remap_roots=("${project_root}")
remap_real_root="$(cd -- "${project_root}" && pwd -P)"
if [ "${remap_real_root}" != "${project_root}" ]; then remap_roots+=("${remap_real_root}"); fi
mkdir -p -- "${target_dir}"
remap_target_dirs=("${target_dir}")
remap_real_target_dir="$(cd -- "${target_dir}" && pwd -P)"
if [ "${remap_real_target_dir%/}" != "${target_dir%/}" ]; then remap_target_dirs+=("${remap_real_target_dir}"); fi
remap_flags=()
leak_needles=()
for p in "${remap_home}" "${remap_cargo_home}" "${remap_sysroot}" "${remap_target_dirs[@]}" "${remap_roots[@]}"; do
  case "${p}" in
    *'"'* | *'\'* | *[[:cntrl:]]*)
      echo "error: a build machine path contains a character that cannot be remapped safely (quote, backslash or control character)." >&2
      exit 1
      ;;
  esac
done
if [ -n "${remap_home}" ] && [ "${remap_home}" != "/" ]; then
  remap_flags+=("--remap-path-prefix=${remap_home%/}/=~/")
  leak_needles+=("HOME:${remap_home%/}/")
fi
if [ -n "${remap_cargo_home}" ] && [ "${remap_cargo_home}" != "/" ] && [ "${remap_cargo_home}" != "/.cargo" ]; then
  remap_flags+=("--remap-path-prefix=${remap_cargo_home%/}/=/cargo/")
  leak_needles+=("CARGO_HOME:${remap_cargo_home%/}/registry/")
fi
if [ -n "${remap_sysroot}" ] && [ "${remap_sysroot}" != "/" ]; then
  if [ -n "${remap_commit}" ]; then
    remap_flags+=("--remap-path-prefix=${remap_sysroot%/}/lib/rustlib/src/rust/=/rustc/${remap_commit}/")
  fi
  leak_needles+=("SYSROOT:${remap_sysroot%/}/lib/rustlib/")
fi
for p in "${remap_roots[@]}"; do
  if [ "${p}" != "/" ]; then
    remap_flags+=("--remap-path-prefix=${p%/}/=")
    leak_needles+=("PROJECT_ROOT:${p%/}/")
  fi
done
for p in "${remap_target_dirs[@]}"; do
  if [ "${p}" != "/" ]; then
    remap_flags+=("--remap-path-prefix=${p%/}/=/target/")
    leak_needles+=("TARGET_DIR:${p%/}/")
  fi
done
# remap の置き換え先と前方一致で重なる needle は、remap 後の値と区別できず漏れる情報もないため検査しない。
remap_targets=("/cargo/" "/target/")
if [ -n "${remap_commit}" ]; then remap_targets+=("/rustc/${remap_commit}/"); fi
kept_needles=()
for entry in "${leak_needles[@]}"; do
  collides=0
  for t in "${remap_targets[@]}"; do
    case "${entry#*:}" in "${t}"*) collides=1 ;; esac
    case "${t}" in "${entry#*:}"*) collides=1 ;; esac
  done
  if [ "${collides}" -eq 0 ]; then kept_needles+=("${entry}"); fi
done
# 設定ファイルの `build.rustflags` を持つか（`[build]` 表の `rustflags`・最上位の `build.rustflags`・インライン表）。
# 行末コメント・空白・キーの引用符（`[build] # x`・`["build"]`・`"rustflags" =`）を除いてから照合する。
config_has_build_rustflags() {
  awk '
    { line = $0; sub(/#.*/, "", line); gsub(/[[:space:]"\047]/, "", line) }
    line ~ /^\[/ { seen = 1; in_build = (line == "[build]"); next }
    in_build && line ~ /^rustflags=/ { found = 1 }
    !seen && line ~ /^build\.rustflags=/ { found = 1 }
    !seen && line ~ /^build=\{.*rustflags/ { found = 1 }
    END { exit found ? 0 : 1 }
  ' "$1"
}
# 設定ファイルの `target.wasm32-unknown-unknown.rustflags` が文字列か。配列なら cargo が `--config` の配列と連結するが、
# 文字列は配列と連結できず cargo が設定の統合エラーで止まるため、配列への書き換えを案内して先に停止する。
config_has_string_target_rustflags() {
  awk '
    { line = $0; sub(/#.*/, "", line); gsub(/[[:space:]]/, "", line) }
    line ~ /^\[/ { h = line; gsub(/["\047]/, "", h); seen = 1; in_t = (h == "[target.wasm32-unknown-unknown]"); in_target = (h == "[target]"); next }
    {
      i = index(line, "="); if (i == 0) next
      key = substr(line, 1, i - 1); gsub(/["\047]/, "", key); val = substr(line, i + 1)
      if (val !~ /^["\047]/) next
      if (in_t && key == "rustflags") found = 1
      if (in_target && key == "wasm32-unknown-unknown.rustflags") found = 1
      if (!seen && key == "target.wasm32-unknown-unknown.rustflags") found = 1
    }
    END { exit found ? 0 : 1 }
  ' "$1"
}
remap_cargo_args=()
if [ -n "${RUSTFLAGS:-}" ]; then
  # RUSTFLAGS があると config の rustflags は無視されるため、利用者の値の末尾へ足す。
  for p in "${remap_home}" "${remap_cargo_home}" "${remap_sysroot}" "${remap_target_dirs[@]}" "${remap_roots[@]}"; do
    case "${p}" in
      *[[:space:]]*)
        echo "error: a build machine path contains whitespace, which cannot be appended to RUSTFLAGS safely." >&2
        echo "fix: unset RUSTFLAGS (put the flags in [target.wasm32-unknown-unknown] rustflags of .cargo/config.toml as an array instead)." >&2
        exit 1
        ;;
    esac
  done
  export RUSTFLAGS="${RUSTFLAGS} ${remap_flags[*]}"
else
  # cargo は target 別の rustflags があると `build.rustflags` を使わない。黙って落とさないよう停止する。
  build_rustflags_found=0
  string_target_rustflags_found=0
  if [ -n "${CARGO_BUILD_RUSTFLAGS:-}" ]; then build_rustflags_found=1; fi
  config_files=()
  config_dir="${PWD}"
  while :; do
    config_files+=("${config_dir%/}/.cargo/config.toml" "${config_dir%/}/.cargo/config")
    if [ "${config_dir}" = "/" ]; then break; fi
    config_dir="$(dirname -- "${config_dir}")"
  done
  config_files+=("${remap_cargo_home%/}/config.toml" "${remap_cargo_home%/}/config")
  for f in "${config_files[@]}"; do
    if [ ! -f "${f}" ]; then continue; fi
    if config_has_build_rustflags "${f}"; then build_rustflags_found=1; fi
    if config_has_string_target_rustflags "${f}"; then string_target_rustflags_found=1; fi
  done
  if [ "${build_rustflags_found}" -ne 0 ]; then
    echo "error: build.rustflags is set (CARGO_BUILD_RUSTFLAGS or a [build] table in .cargo/config.toml); cargo would ignore it once this script adds target rustflags for the path remap." >&2
    echo "fix: move the flags to [target.wasm32-unknown-unknown] rustflags in .cargo/config.toml as an array (rustflags = [\"...\"]), or pass them via RUSTFLAGS." >&2
    exit 1
  fi
  if [ "${string_target_rustflags_found}" -ne 0 ]; then
    echo "error: [target.wasm32-unknown-unknown] rustflags in .cargo/config.toml is a string; cargo cannot merge it with the array this script adds for the path remap." >&2
    echo "fix: write it as an array (rustflags = [\"...\"]), or pass the flags via RUSTFLAGS." >&2
    exit 1
  fi
  remap_joined=""
  for f in "${remap_flags[@]}"; do remap_joined="${remap_joined:+${remap_joined},}\"${f}\""; done
  remap_cargo_args=(--config "target.wasm32-unknown-unknown.rustflags=[${remap_joined}]")
fi

cargo build \
  ${remap_cargo_args[@]+"${remap_cargo_args[@]}"} \
  --manifest-path "${wasm_manifest}" \
  --target wasm32-unknown-unknown \
  --release

wasm_artifact="${target_dir}/wasm32-unknown-unknown/release/interactive_vt_wasm.wasm"
if [ ! -f "${wasm_artifact}" ]; then
  echo "error: expected build artifact not found: ${wasm_artifact}" >&2
  exit 1
fi

# --- (d) wasm-bindgen 後処理 ---
mkdir -p "${out_dir}"
wasm-bindgen --target web --out-dir "${out_dir}" --out-name fandhe_frontend_wasm_full "${wasm_artifact}"

# --- (e) wasm-opt によるサイズ最適化（イシュー #1327、soft-skip） ---
# `wasm-bindgen` が出力した `_bg.wasm` に binaryen の `wasm-opt -Os` を
# 適用し、意味論を変えずにサイズのみを削減する（採否判断・実測は
# `docs/ci/wasm-opt-adoption-evaluation.md` 参照）。上記 (a)/(b) の前提と
# 異なり、wasm-opt は成果物の**正しさに影響しない**ため未導入環境でも
# ビルドを止めない（soft-skip、`.claude/rules/ci.md` のツール前提明示に
# 従い理由を明示コメント化）。
bg_wasm="${out_dir}/fandhe_frontend_wasm_full_bg.wasm"
if command -v wasm-opt >/dev/null 2>&1; then
  # 出力先へ直接上書きせず一時ファイル経由で `mv` する。wasm-opt が
  # 失敗・中断した場合に `_bg.wasm` を壊れた/空の状態で残さないため
  # （`mv` はファイルシステム内であれば atomic に置換される）。
  opt_tmp="$(mktemp "${out_dir}/.fandhe_frontend_wasm_full_bg.wasm-opt.XXXXXX")"
  if wasm-opt -Os "${bg_wasm}" -o "${opt_tmp}"; then
    # `mktemp` は既定で 0600 を作るため、他の wasm-bindgen 出力
    # （0644）とパーミッションを揃える。
    chmod 644 "${opt_tmp}"
    mv "${opt_tmp}" "${bg_wasm}"
  else
    rm -f "${opt_tmp}"
    echo "error: wasm-opt failed while optimizing ${bg_wasm}" >&2
    exit 1
  fi
else
  echo "warning: wasm-opt not found on PATH; skipping size optimization (output correctness unaffected, but bundle size will be larger than optimized builds). See docs/ci/wasm-opt-adoption-evaluation.md for optional local installation." >&2
fi

# --- (f) ビルド機の絶対パスが残っていないこと（fail-closed。wasm-opt を skip した経路も検査） ---
# 照合は位置を問わない部分一致（`&'static str` は NUL 終端されず他の文字列と隣接しうる）。
# 単一セグメントの needle（`/root/` 等）は相対パスの途中にも現れうるため、照合時点の直下の項目ごとの
# 2 セグメントへ広げる（漏れるパスは実在する項目を通る。列挙できなければ needle のまま照合する）。
# grep は 1 だけを漏れなしとし、2 以上は検査エラーで止める。
for entry in ${kept_needles[@]+"${kept_needles[@]}"}; do
  needle="${entry#*:}"
  inner="${needle#/}"
  inner="${inner%/}"
  patterns=()
  case "${inner}" in
    */*) patterns=(-e "${needle}") ;;
    *)
      dir="${needle%/}"
      if [ ! -d "${dir}" ] || [ ! -r "${dir}" ] || [ ! -x "${dir}" ]; then
        patterns=(-e "${needle}")
      else
        for e in "${dir}"/* "${dir}"/.[!.]* "${dir}"/..?*; do
          if [ ! -e "${e}" ] && [ ! -L "${e}" ]; then continue; fi
          if [ -d "${e}" ]; then patterns+=(-e "${e}/"); else patterns+=(-e "${e}"); fi
        done
      fi
      ;;
  esac
  if [ "${#patterns[@]}" -eq 0 ]; then continue; fi
  rc=0
  LC_ALL=C grep -a -F -q "${patterns[@]}" -- "${bg_wasm}" || rc=$?
  case "${rc}" in
    0)
      echo "error: a build machine path (${entry%%:*}) remains in ${bg_wasm}." >&2
      exit 1
      ;;
    1) ;;
    *)
      echo "error: failed to scan ${bg_wasm} for build machine paths (grep exit ${rc})." >&2
      exit 1
      ;;
  esac
done

echo "wasm build complete: ${out_dir}/fandhe_frontend_wasm_full.js, ${out_dir}/fandhe_frontend_wasm_full_bg.wasm"
