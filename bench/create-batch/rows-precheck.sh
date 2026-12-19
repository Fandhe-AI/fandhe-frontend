#!/usr/bin/env bash
# bench/create-batch/rows-precheck.sh: ビルド直後の決定的な確認（#4575）。時間は測らない。
# - main と batch の create 後の DOM の形が同じこと、batch の短いラン（reps 3）で rows_ok・escape_ok が真であること
# - 使い方: bash bench/create-batch/rows-precheck.sh <ビルド出力ディレクトリ（bench/.tmp/create-rows）> <出力ディレクトリ>
# - 終了コード: 0 = 合格、1 = 不合格
set -uo pipefail
script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(git -C "${script_dir}" rev-parse --show-toplevel)"
D="${1:?usage: rows-precheck.sh <build-dir> <out-dir>}"
O="${2:?usage: rows-precheck.sh <build-dir> <out-dir>}"
mkdir -p "${O}"
rc=0
for c in main batch; do
  node "${repo_root}/bench/create-stage-timing/dom-shape.mjs" "${D}/${c}" --out "${O}/shape-${c}.json" || rc=1
done
node "${repo_root}/bench/create-stage-timing/dom-shape.mjs" --diff "${O}/shape-main.json" "${O}/shape-batch.json" > "${O}/shape-diff.txt" || rc=1
for c in main batch; do
  node "${repo_root}/bench/stage-timing/run.mjs" --profile create --mode plain --reps 3 --dist "${D}/${c}" --out "${O}/quick-${c}.jsonl" || rc=1
  node -e '
    const r = JSON.parse(require("fs").readFileSync(process.argv[1], "utf8").trim().split("\n")[0]);
    if (r.rows_ok !== true || r.escape_ok !== true) { console.error("rows_ok/escape_ok false:", process.argv[1]); process.exit(1); }
  ' "${O}/quick-${c}.jsonl" || rc=1
done
echo "precheck rc=${rc}"
exit "${rc}"
