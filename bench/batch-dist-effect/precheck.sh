#!/usr/bin/env bash
# bench/batch-dist-effect/precheck.sh: ビルド直後の決定的な確認（#4593）。時間は測らない。
# - 3 構成とも pin の版の wasm-opt を通したビルドであること（BENCH_SKIP_WASM_OPT=1 のビルドは不合格）
# - 配布する wasm に公開名・イベント配線・一括の JS の import が残っていること（LTO で消えていない）、
#   関数名つきの wasm に Bench・Side それぞれの反映・新規行の挿入の関数があること（更新箇所が 2 つ以上）
# - batch と batch-aa は同じ wasm、rowwise だけ違うこと
# - check.mjs（一括の経路・DOM の一致・配線・ハイドレーション・既定エスケープ）
# - 短いラン（reps 3）で rows_ok・escape_ok が真、引き継ぎの系列は引き継いだ行のままであること
# - 使い方: bash bench/batch-dist-effect/precheck.sh <ビルド出力ディレクトリ（bench/.tmp/batch-dist-effect）> <出力ディレクトリ>
# - 終了コード: 0 = 合格、1 = 不合格
set -uo pipefail
script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)" || exit 1
D="${1:?usage: precheck.sh <build-dir> <out-dir>}"
O="${2:?usage: precheck.sh <build-dir> <out-dir>}"
mkdir -p "${O}"
rc=0
fail() { echo "FAIL: $*" >&2; rc=1; }

# shellcheck source=../wasm-opt-pin.sh
. "${repo_root}/bench/wasm-opt-pin.sh"
node "${script_dir}/check-opt.mjs" "${D}" "${WASM_OPT_EXPECTED_VERSION}" batch batch-aa rowwise > "${O}/opt.log" || fail "wasm_opt is not the pinned version"

for c in batch batch-aa rowwise; do
  node "${script_dir}/wasm-surface.mjs" --check "${D}/${c}/fandhe_bench_bg.wasm" > "${O}/surface-${c}.json" || fail "surface ${c}"
done
for c in batch rowwise; do
  node "${script_dir}/wasm-funcs.mjs" "${D}-raw/${c}.wasm" > "${O}/funcs-${c}.json" || fail "funcs ${c}"
done
sha() { shasum -a 256 "$1" | awk '{print $1}'; }
[ "$(sha "${D}/batch/fandhe_bench_bg.wasm")" = "$(sha "${D}/batch-aa/fandhe_bench_bg.wasm")" ] || fail "batch and batch-aa wasm differ"
[ "$(sha "${D}/batch/fandhe_bench_bg.wasm")" != "$(sha "${D}/rowwise/fandhe_bench_bg.wasm")" ] || fail "batch and rowwise wasm are identical"

node "${script_dir}/check.mjs" "${D}" --configs batch,rowwise > "${O}/check.log" 2>&1 || { fail "check.mjs"; cat "${O}/check.log" >&2; }

for c in batch rowwise; do
  node "${repo_root}/bench/stage-timing/run.mjs" --profile create --mode plain --reps 3 --dist "${D}/${c}" --out "${O}/quick-${c}.jsonl" || fail "run.mjs ${c}"
  node "${script_dir}/run-hydrated.mjs" --dist "${D}/${c}" --reps 3 --out "${O}/quick-h-${c}.jsonl" || fail "run-hydrated.mjs ${c}"
  for f in "${O}/quick-${c}.jsonl" "${O}/quick-h-${c}.jsonl"; do
    node -e '
      const r = JSON.parse(require("fs").readFileSync(process.argv[1], "utf8").trim().split("\n")[0]);
      if (r.rows_ok !== true || r.escape_ok !== true) { console.error("rows_ok/escape_ok false:", process.argv[1]); process.exit(1); }
    ' "${f}" || fail "rows_ok/escape_ok ${f##*/}"
  done
done
echo "precheck rc=${rc}"
exit "${rc}"
