#!/usr/bin/env node
// フレームワーク横断 CSR ビルド成果物の payload サイズ計測。
//
// bench/csr/dist/<name>/ 配下の JS（+ wasm 系（fandhe・leptos）の .wasm も対象）について
// raw・gzip（zlib level 9）・Brotli（quality 11・lgwin 22）のバイト数を計測する。index.html は
// 全フレームワーク共通の骨格（起動コードを持たないマークアップのみ）で
// あり比較対象として無意味なため除外する。fandhe の起動コードは独立
// ファイル bootstrap.js（.js のため自動的に計測対象）として dist に
// 置かれる（bench/PROTOCOL.md §2.3）。
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, extname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
// 比較対象一覧は run_csr.mjs と共有する正本（bench/csr/frameworks.mjs）を
// import して使う。dist に現存するディレクトリを動的列挙する方式は、
// 9 種中 1 件でもビルド済みなら成功扱いになる fail-open のため使わない。
import { EXPLICIT_FRAMEWORKS, PAYLOAD_FRAMEWORKS, parseFrameworkCliArgs } from "../csr/frameworks.mjs";
import { measureBuffer, summarizeFiles } from "./lib/sizes.mjs";

const ROOT = dirname(fileURLToPath(import.meta.url));
const DIST = join(ROOT, "..", "csr", "dist");

// join(DIST, name) の第 2 層防御（許可リスト照合が主、これは多層防御）:
// resolve 結果が DIST 配下でなければ即エラーにする。name は
// parseFrameworkCliArgs で EXPLICIT_FRAMEWORKS と完全一致済みのため通常は
// 到達しないが、将来の呼び出し経路追加でパストラバーサルが再発しない
// よう構築点でも遮断する（.claude/rules/security.md A01）。
function frameworkDistDir(name) {
  const distRoot = resolve(DIST);
  const dir = resolve(distRoot, name);
  if (!dir.startsWith(distRoot + sep)) {
    throw new Error(`refusing to access a directory outside dist root: ${dir}`);
  }
  return dir;
}

const TARGET_EXTENSIONS = new Set([".js", ".mjs", ".wasm"]);
const EXCLUDE_BASENAMES = new Set(["index.html", "meta.json"]);

// dir 配下を再帰的に走査し、計測対象ファイル（.js/.mjs + .wasm）の
// 絶対パス一覧を返す。node_modules 等の巨大ディレクトリは dist 配下に
// 存在しない前提のため特別な除外は行わない。
function collectTargetFiles(dir) {
  const results = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const fullPath = join(dir, entry.name);
    if (entry.isDirectory()) {
      results.push(...collectTargetFiles(fullPath));
      continue;
    }
    if (EXCLUDE_BASENAMES.has(entry.name)) continue;
    if (extname(entry.name) === ".map") continue;
    if (!TARGET_EXTENSIONS.has(extname(entry.name))) continue;
    results.push(fullPath);
  }
  return results;
}

// wasm を配る構成（fandhe / fandhe-thin / leptos）の dist/<name>/meta.json から wasm-opt 適用状態を読む。
// 各 build.sh が書く契約フィールド "wasm_opt"（適用時はバージョン文字列、BENCH_SKIP_WASM_OPT=1
// ビルド時は "skipped"）を検証し、meta.json 不在・パース不能・フィールド不在は fail-closed で
// エラー文字列を返す（wasm-opt の有無で payload の計測条件が変わることをサイレントに
// 見過ごさないため。bench/PROTOCOL.md §2.3）。
const WASM_FRAMEWORKS = ["fandhe", "fandhe-legacy", "fandhe-thin", "leptos", "owned-dom"];

// build.sh の置き場が bench/csr/<name>/ ではない構成。
const BUILD_SCRIPT_PATHS = {
  "owned-dom": "bench/owned-dom/build.sh",
  "fandhe-legacy": "BENCH_FANDHE_API=legacy bash bench/csr/fandhe/build.sh",
};

function readWasmOptState(name, dir) {
  const metaPath = join(dir, "meta.json");
  const rebuild = `rebuild with ${BUILD_SCRIPT_PATHS[name] ?? `bench/csr/${name}/build.sh`}`;
  if (!existsSync(metaPath)) {
    return { error: `${name} meta.json not found: ${metaPath} — ${rebuild} (it records the wasm-opt state required by bench/PROTOCOL.md §2.3)` };
  }
  let meta;
  try {
    meta = JSON.parse(readFileSync(metaPath, "utf8"));
  } catch {
    return { error: `${name} meta.json is not valid JSON: ${metaPath} — ${rebuild}` };
  }
  if (typeof meta.wasm_opt !== "string" || meta.wasm_opt === "") {
    return { error: `${name} meta.json lacks the "wasm_opt" field: ${metaPath} — the artifact predates the wasm-opt contract (bench/PROTOCOL.md §2.3); ${rebuild}` };
  }
  // 割り当てカウンタ入りビルド（bench/PROTOCOL.md §10）は payload 計測へ混ぜない。
  if (meta.alloc_counter !== undefined) {
    return { error: `${name} meta.json marks an alloc-counter build: ${metaPath} — payload must be measured on the plain build (bench/csr/${name}/build.sh without BENCH_ALLOC_COUNTER)` };
  }
  return { wasmOpt: meta.wasm_opt };
}

function measureFramework(name, dir) {
  const files = collectTargetFiles(dir).sort();
  const fileStats = files.map((filePath) =>
    measureBuffer(relative(dir, filePath), readFileSync(filePath)),
  );

  return {
    framework: name,
    mode: "payload",
    files: fileStats,
    ...summarizeFiles(fileStats),
  };
}

function main() {
  // 引数検証は共通パーサへ委譲する（値必須・EXPLICIT_FRAMEWORKS との完全一致・
  // 重複/未知引数の拒否、bench/PROTOCOL.md §3）。パス構築より前に不正値を
  // 拒否することがパストラバーサル遮断の主防御になる。
  const parsed = parseFrameworkCliArgs(process.argv.slice(2), EXPLICIT_FRAMEWORKS);
  if (parsed.error) {
    console.error(`[payload] ${parsed.error}`);
    process.exitCode = 1;
    return;
  }
  const only = parsed.only;
  const targets = only ? [only] : PAYLOAD_FRAMEWORKS;

  if (!existsSync(DIST)) {
    console.error(`[payload] dist directory not found: ${DIST} (run bench/csr/build.mjs first)`);
    process.exitCode = 1;
    return;
  }

  // dist に存在する任意のディレクトリではなく、PAYLOAD_FRAMEWORKS（run_csr.mjs
  // と共有する正本）に載っている名前だけを対象にする。dist 配下に紛れ込んだ
  // 一覧外ディレクトリ（例: 手動デバッグ用の一時出力）は対象外として無視し、
  // stderr へ警告のみ出す（測定結果には含めない）。
  const knownDirNames = new Set(readdirSync(DIST, { withFileTypes: true }).filter((e) => e.isDirectory()).map((e) => e.name));
  for (const dirName of knownDirNames) {
    if (!EXPLICIT_FRAMEWORKS.includes(dirName)) {
      console.error(`[payload] warning: ignoring unlisted directory under dist: ${dirName}`);
    }
  }

  const measured = [];
  const missing = [];
  for (const name of targets) {
    const dir = frameworkDistDir(name);
    if (!existsSync(dir) || !statSync(dir).isDirectory()) {
      missing.push(name);
      continue;
    }
    const files = collectTargetFiles(dir);
    if (files.length === 0) {
      // ディレクトリはあるが計測対象ファイルが 1 件もない（ビルド途中の
      // 空ディレクトリ等）も欠落扱いにする。
      missing.push(name);
      continue;
    }
    measured.push(name);
  }

  // 既定実行（--framework 未指定）では PAYLOAD_FRAMEWORKS 全 9 種の dist と
  // 各 1 件以上の計測対象ファイルが揃うことを必須とする。1 件でも欠落が
  // あれば fail-closed で終了コード 1 にする（run_csr.mjs と同じ契約、
  // bench/PROTOCOL.md §2.2 参照）。--framework <name> による明示的な
  // 部分実行のときだけ、その 1 件のみの成功を許可する。
  if (!only && missing.length > 0) {
    console.error(
      `[payload] missing framework(s) under default full run (${measured.length}/${PAYLOAD_FRAMEWORKS.length} built): ` +
        `${missing.join(", ")} — build them first (bench/csr/build.mjs, bench/csr/fandhe/build.sh, bench/csr/fandhe-thin/build.sh, bench/csr/leptos/build.sh), ` +
        `or pass --framework <name> for an explicit partial run`,
    );
    process.exitCode = 1;
    return;
  }
  if (measured.length === 0) {
    console.error(`[payload] no framework was measured (target: ${targets.join(", ")})`);
    process.exitCode = 1;
    return;
  }

  // wasm 系を計測対象に含む実行では meta.json の wasm-opt 状態検証を出力前に
  // fail-closed で通す。"skipped"（BENCH_SKIP_WASM_OPT=1 ビルド）の場合は計測自体は
  // 続行するが、未最適化条件であることを結果 JSON の wasm_opt と stderr 警告で明示する
  // （他フレームワークの production 相当ビルドとの直接比較には使えないため）。
  const wasmOptByName = new Map();
  for (const name of WASM_FRAMEWORKS.filter((n) => measured.includes(n))) {
    const state = readWasmOptState(name, frameworkDistDir(name));
    if (state.error) {
      console.error(`[payload] ${state.error}`);
      process.exitCode = 1;
      return;
    }
    wasmOptByName.set(name, state.wasmOpt);
    if (state.wasmOpt === "skipped") {
      console.error(
        `[payload] warning: ${name} was built with BENCH_SKIP_WASM_OPT=1 (wasm-opt skipped). ` +
          "Its payload is NOT production-equivalent and must not be compared against the optimized builds (bench/PROTOCOL.md §2.3).",
      );
    }
  }

  for (const name of measured.sort()) {
    const dir = frameworkDistDir(name);
    const result = measureFramework(name, dir);
    if (wasmOptByName.get(name) === "skipped") {
      result.wasm_opt = "skipped";
    }
    console.log(JSON.stringify(result));
  }
}

main();
