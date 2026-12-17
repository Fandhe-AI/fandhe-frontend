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
    *'"'* | *'\'* | *$'\n'* | *$'\r'* | *$'\t'*)
      echo "error: ${label} contains a character that cannot be embedded in --config (quote, backslash or control character)." >&2
      return 1
      ;;
  esac
}

bench_wasm_path_remap_init() {
  local repo_root="$1" target_dir="$2"
  if [ -n "${RUSTFLAGS:-}" ] || [ -n "${CARGO_ENCODED_RUSTFLAGS:-}" ]; then
    echo "error: RUSTFLAGS / CARGO_ENCODED_RUSTFLAGS must be unset for bench builds (they override .cargo/config.toml rustflags and change the measured conditions)." >&2
    return 1
  fi
  local home="${HOME:-}" cargo_home="${CARGO_HOME:-${HOME:-}/.cargo}"
  local sysroot commit rustc_vv
  sysroot="$(rustc --print sysroot)"
  rustc_vv="$(rustc -vV)"
  commit="$(printf '%s\n' "${rustc_vv}" | awk '/^commit-hash: /{print $2; exit}')"

  local roots=() r
  roots+=("$(cd -- "${repo_root}" && pwd)")
  r="$(cd -- "${repo_root}" && pwd -P)"
  if [ "${r}" != "${roots[0]}" ]; then roots+=("${r}"); fi

  local flags=() needles=()
  local p
  for p in "${home}" "${cargo_home}" "${sysroot}" "${target_dir}" "${roots[@]}"; do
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
  if [ -n "${target_dir}" ] && [ "${target_dir}" != "/" ]; then
    flags+=("--remap-path-prefix=${target_dir%/}/=/target/")
    needles+=("TARGET_DIR:${target_dir%/}/")
  fi

  local joined="" f
  for f in "${flags[@]}"; do
    joined="${joined:+${joined},}\"${f}\""
  done
  BENCH_WASM_REMAP_CARGO_ARGS=(--config "target.wasm32-unknown-unknown.rustflags=[${joined}]")
  BENCH_WASM_LEAK_NEEDLES=("${needles[@]}")
}

bench_wasm_assert_no_build_paths() {
  local wasm="$1" entry label needle
  for entry in "${BENCH_WASM_LEAK_NEEDLES[@]}"; do
    label="${entry%%:*}"
    needle="${entry#*:}"
    if LC_ALL=C grep -a -F -q -e "${needle}" -- "${wasm}"; then
      echo "error: a build machine path (${label}) remains in ${wasm}." >&2
      echo "fix: build through bench/wasm-path-remap.sh so --remap-path-prefix is applied." >&2
      return 1
    fi
  done
}
