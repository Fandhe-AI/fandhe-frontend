#!/usr/bin/env bash
# bench/wasm-path-remap.sh: bench の wasm からビルド機の絶対パスを除く helper（source 用）。
# - bench_wasm_path_remap_init <repo_root> <target_dir>: cargo へ渡す `--config` を
#   BENCH_WASM_REMAP_CARGO_ARGS へ、漏れ検査の needle を BENCH_WASM_LEAK_NEEDLES へ組み立てる
# - bench_wasm_assert_no_build_paths <wasm>: 最終 wasm に needle が無いことを検査する（値は出さずラベルだけ報告）
# shellcheck disable=SC2034  # 配列は source 側（各 build.sh）が参照する
# RUSTFLAGS は `.cargo/config.toml` の opt-level=s を無視させ計測条件を変えるため、設定されていれば停止する。
# 一致する remap は後ろが優先されるので、一般的なものを先に並べる。

_bench_remap_reject_unsafe() {
  # TOML の basic string へ埋めるため、引用符・バックスラッシュ・制御文字を含むパスは fail-closed で拒否する。
  local label="$1" value="$2"
  case "${value}" in
    *'"'* | *'\'* | *[[:cntrl:]]*)
      echo "error: ${label} contains a character that cannot be embedded in --config (quote, backslash or control character)." >&2
      return 1
      ;;
  esac
}

_bench_remap_ere_escape() {
  # ERE のメタ文字を 1 文字ずつ `\` で逃がす（sed のブラケット解釈は BSD と GNU で揃わないため使わない）。
  local in="$1" out="" c i
  for ((i = 0; i < ${#in}; i++)); do
    c="${in:i:1}"
    case "${c}" in
      [].[*^\$+?\(\){}\|]) out="${out}\\${c}" ;;
      *) out="${out}${c}" ;;
    esac
  done
  printf '%s' "${out}"
}

_bench_remap_needle_collides() {
  # remap の置き換え先と前方一致で重なる needle は、remap 後の値と区別できず漏れる情報もないため使わない。
  local needle="$1" t
  shift
  for t in "$@"; do
    case "${needle}" in "${t}"*) return 0 ;; esac
    case "${t}" in "${needle}"*) return 0 ;; esac
  done
  return 1
}

bench_wasm_path_remap_init() {
  local repo_root="$1" target_dir_arg="$2"
  if [ -n "${RUSTFLAGS:-}" ] || [ -n "${CARGO_ENCODED_RUSTFLAGS:-}" ]; then
    echo "error: RUSTFLAGS / CARGO_ENCODED_RUSTFLAGS must be unset for bench builds (they override .cargo/config.toml rustflags and change the measured conditions)." >&2
    return 1
  fi
  local home="${HOME:-}" cargo_home="${CARGO_HOME:-${HOME:-}/.cargo}"
  local sysroot commit rustc_vv
  sysroot="$(rustc --print sysroot)"
  rustc_vv="$(rustc -vV)"
  commit="$(printf '%s\n' "${rustc_vv}" | awk '/^commit-hash: /{print $2; exit}')"

  # 相対の target dir は cargo と同じく cwd 基準で絶対パスにし、物理パスが異なれば両方を対象にする。
  local target_dirs=() target_dir physical
  if [ -n "${target_dir_arg}" ]; then
    case "${target_dir_arg}" in
      /*) target_dir="${target_dir_arg}" ;;
      *) target_dir="${PWD%/}/${target_dir_arg}" ;;
    esac
    mkdir -p -- "${target_dir}" || return 1
    physical="$(cd -- "${target_dir}" && pwd -P)" || return 1
    target_dirs+=("${target_dir}")
    if [ "${physical%/}" != "${target_dir%/}" ]; then target_dirs+=("${physical}"); fi
  fi

  local roots=() r
  roots+=("$(cd -- "${repo_root}" && pwd)")
  r="$(cd -- "${repo_root}" && pwd -P)"
  if [ "${r}" != "${roots[0]}" ]; then roots+=("${r}"); fi

  local flags=() needles=()
  local p
  for p in "${home}" "${cargo_home}" "${sysroot}" ${target_dirs[@]+"${target_dirs[@]}"} "${roots[@]}"; do
    _bench_remap_reject_unsafe "a build machine path" "${p}" || return 1
  done

  if [ -n "${home}" ] && [ "${home}" != "/" ]; then
    flags+=("--remap-path-prefix=${home%/}/=~/")
    needles+=("HOME:${home%/}/")
  fi
  if [ -n "${cargo_home}" ] && [ "${cargo_home}" != "/" ] && [ "${cargo_home}" != "/.cargo" ]; then
    flags+=("--remap-path-prefix=${cargo_home%/}/=/cargo/")
    needles+=("CARGO_HOME:${cargo_home%/}/registry/")
  fi
  if [ -n "${sysroot}" ] && [ "${sysroot}" != "/" ]; then
    if [ -n "${commit}" ]; then
      flags+=("--remap-path-prefix=${sysroot%/}/lib/rustlib/src/rust/=/rustc/${commit}/")
    fi
    needles+=("SYSROOT:${sysroot%/}/lib/rustlib/")
  fi
  for p in "${roots[@]}"; do
    if [ "${p}" != "/" ]; then
      flags+=("--remap-path-prefix=${p%/}/=")
      needles+=("WORKSPACE_ROOT:${p%/}/")
    fi
  done
  for p in ${target_dirs[@]+"${target_dirs[@]}"}; do
    if [ "${p}" != "/" ]; then
      flags+=("--remap-path-prefix=${p%/}/=/target/")
      needles+=("TARGET_DIR:${p%/}/")
    fi
  done

  local targets=("/cargo/" "/target/") kept=() entry
  if [ -n "${commit}" ]; then targets+=("/rustc/${commit}/"); fi
  for entry in "${needles[@]}"; do
    _bench_remap_needle_collides "${entry#*:}" "${targets[@]}" || kept+=("${entry}")
  done

  local joined="" f
  for f in "${flags[@]}"; do
    joined="${joined:+${joined},}\"${f}\""
  done
  BENCH_WASM_REMAP_CARGO_ARGS=(--config "target.wasm32-unknown-unknown.rustflags=[${joined}]")
  BENCH_WASM_LEAK_NEEDLES=(${kept[@]+"${kept[@]}"})
}

bench_wasm_assert_no_build_paths() {
  # 2 セグメント以上の needle は位置を問わず一致とみなす（`&'static str` は NUL 終端されず他の文字列と隣接しうる）。
  # 単一セグメントの needle だけ、直前が先頭かパスに使わないバイトのときに漏れとみなす
  # （`/src` に置いた root が相対パス `crates/core/src/` に一致して止まらないため）。
  # grep の終了コードは 1 だけを漏れなしとし、2 以上（読み取り失敗等）は検査エラーで止める。
  local wasm="$1" entry label needle inner escaped rc
  for entry in ${BENCH_WASM_LEAK_NEEDLES[@]+"${BENCH_WASM_LEAK_NEEDLES[@]}"}; do
    label="${entry%%:*}"
    needle="${entry#*:}"
    inner="${needle#/}"
    inner="${inner%/}"
    rc=0
    case "${inner}" in
      */*) LC_ALL=C grep -a -F -q -e "${needle}" -- "${wasm}" || rc=$? ;;
      *)
        escaped="$(_bench_remap_ere_escape "${needle}")"
        LC_ALL=C grep -a -E -q -e "(^|[^[:alnum:]._~+@/-])${escaped}" -- "${wasm}" || rc=$?
        ;;
    esac
    case "${rc}" in
      0)
        echo "error: a build machine path (${label}) remains in ${wasm}." >&2
        echo "fix: build through bench/wasm-path-remap.sh so --remap-path-prefix is applied." >&2
        return 1
        ;;
      1) ;;
      *)
        echo "error: failed to scan ${wasm} for build machine paths (grep exit ${rc})." >&2
        return 1
        ;;
    esac
  done
}
