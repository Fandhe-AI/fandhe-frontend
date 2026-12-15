// bench/jfb/aggregate.mjs — bench/results/jfb/run<k>/*.json（JFB の結果 JSON）を集計する。
// 規則は bench/PROTOCOL.md §7 に従う（外部依存なし、Node 組み込みのみ）。
//
//   ラン内: サンプル配列のソート済み floor(q*(n-1)) 番目を p50 / p95 とする
//   ラン間: 中央値 = N ラン分の p50 の中央値、p95 = N ラン分の p95 の中央値
//   サイズ（41・42）は決定的なので 1 値として扱う
//
// 入力ディレクトリは本ファイルの隣接 bench/results/jfb/ に固定する。引数は受け付けない。
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

if (process.argv.length > 2) {
  console.error("error: aggregate.mjs takes no arguments (input is fixed to bench/results/jfb/).");
  process.exit(2);
}

// 報告対象は CPU 01〜06・08・09（07 は対象外）とサイズ 41・42（43 first paint は範囲外）。
const REPORTED = /^(0[1-689]_|41_|42_)/;
// 全 framework が各ランで必ず持つ benchmark の接頭辞（run.sh の 01〜06・08・09 + 40_sizes 由来の 41・42）。
const REQUIRED_PREFIXES = ["01_", "02_", "03_", "04_", "05_", "06_", "08_", "09_", "41_", "42_"];

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "results", "jfb");

/** ソート済み配列の floor(q*(n-1)) 番目。 */
export function quantile(values, q) {
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.floor(q * (sorted.length - 1))];
}

/** JFB の結果 JSON から { metric -> サンプル配列 } を取り出す。CPU は total、サイズは DEFAULT。 */
export function samplesOf(result) {
  const values = result?.values;
  if (typeof values !== "object" || values === null) return null;
  const picked = result.type === "cpu" ? values.total : values.DEFAULT;
  if (!picked || !Array.isArray(picked.values) || picked.values.length === 0) return null;
  if (!picked.values.every((v) => typeof v === "number" && Number.isFinite(v))) return null;
  return picked.values;
}

function main() {
  const runDirs = readdirSync(root, { withFileTypes: true })
    .filter((d) => d.isDirectory() && /^run[0-9]+$/.test(d.name))
    .map((d) => d.name)
    .sort((a, b) => Number(a.slice(3)) - Number(b.slice(3)));
  if (runDirs.length < 5) {
    console.error(`error: ${runDirs.length} run(s) found; at least 5 are required (PROTOCOL §7).`);
    process.exit(1);
  }
  // 期待 framework 数は run.sh が env.txt に書いた frameworks 行から得る（実在結果からは導かない）。
  let expectedFrameworks = 0;
  try {
    const line = readFileSync(join(root, "env.txt"), "utf8")
      .split("\n")
      .find((l) => l.startsWith("frameworks="));
    expectedFrameworks = line ? line.slice("frameworks=".length).split(/\s+/).filter(Boolean).length : 0;
  } catch {
    // 下で fail-closed にする
  }
  if (expectedFrameworks < 1) {
    console.error("error: env.txt has no frameworks= line; cannot determine the expected framework set.");
    process.exit(1);
  }
  // key = framework\tbenchmark -> { type, perRun: [{p50, p95}] }
  const table = new Map();
  const seen = new Map(); // dir -> Map(key -> 件数)
  for (const dir of runDirs) {
    seen.set(dir, new Map());
    for (const file of readdirSync(join(root, dir)).filter((f) => f.endsWith(".json"))) {
      const result = JSON.parse(readFileSync(join(root, dir, file), "utf8"));
      if (!REPORTED.test(result.benchmark)) continue;
      const samples = samplesOf(result);
      if (samples === null) {
        console.error(`error: unreadable result in ${dir}/${file}`);
        process.exit(1);
      }
      const key = `${result.framework}\t${result.benchmark}`;
      seen.get(dir).set(key, (seen.get(dir).get(key) ?? 0) + 1);
      if (!table.has(key)) table.set(key, { type: result.type, perRun: [] });
      table.get(key).perRun.push({ p50: quantile(samples, 0.5), p95: quantile(samples, 0.95) });
    }
  }
  // 全ランが同じ（framework × benchmark）集合を 1 件ずつ持つことを出力前に検証する（PROTOCOL §7）。
  const expected = new Set([...seen.values()].flatMap((m) => [...m.keys()]));
  const problems = [];
  const frameworks = new Set([...expected].map((k) => k.split("\t")[0]));
  if (frameworks.size !== expectedFrameworks) {
    problems.push(`found ${frameworks.size} framework(s) in results, expected ${expectedFrameworks} (env.txt)`);
  }
  for (const [dir, m] of seen) {
    for (const fw of frameworks) {
      for (const prefix of REQUIRED_PREFIXES) {
        const has = [...m.keys()].some((k) => k.startsWith(`${fw}\t${prefix}`));
        if (!has) problems.push(`${dir}: ${fw} has no ${prefix}* result`);
      }
    }
    for (const key of expected) {
      const n = m.get(key) ?? 0;
      if (n !== 1) problems.push(`${dir}: ${key.replace("\t", " / ")} has ${n} result(s), expected 1`);
    }
  }
  if (problems.length > 0) {
    console.error(`error: incomplete or duplicated results:\n${problems.join("\n")}`);
    process.exit(1);
  }
  for (const [key, { type, perRun }] of [...table].sort()) {
    const [framework, benchmark] = key.split("\t");
    const p50s = perRun.map((r) => r.p50);
    const row = { framework, benchmark, type, runs: perRun.length };
    if (type === "size") {
      row.value_kb = quantile(p50s, 0.5);
    } else {
      row.median_ms = quantile(p50s, 0.5);
      row.p95_ms = quantile(perRun.map((r) => r.p95), 0.5);
      row.p50_min_ms = Math.min(...p50s);
      row.p50_max_ms = Math.max(...p50s);
    }
    console.log(JSON.stringify(row));
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
