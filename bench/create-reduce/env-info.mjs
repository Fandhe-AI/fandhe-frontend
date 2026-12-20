#!/usr/bin/env node
// 計測の環境を「名前: 値」の行で出す（#4594。session.sh が <出力>/env.txt へ書く）。
//
//   BENCH_CHROMIUM=<chrome> node bench/create-reduce/env-info.mjs
//
// - 作業ツリーに変更（追跡外のファイルを含む）があるとき、値が 1 つでも取れないときは、理由を stderr へ出して終了コード 1 で止まる
// - ホスト名・利用者名・絶対パスは出さない（どのコマンドも版だけを出す。念のため、値に / を含む絶対パスが混じれば止まる）
import { execFileSync } from "node:child_process";
import { cpus, release } from "node:os";
import { fileURLToPath } from "node:url";
import { resolveChromiumPath } from "../csr/lib/harness.mjs";

const cwd = fileURLToPath(new URL("../..", import.meta.url));
const run = (cmd, ...args) => execFileSync(cmd, args, { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
const mac = process.platform === "darwin";

const ITEMS = {
  os: () => (mac ? `macOS ${run("sw_vers", "-productVersion")} (${run("sw_vers", "-buildVersion")})` : `${process.platform} ${release()}`),
  cpu: () => (mac ? run("sysctl", "-n", "machdep.cpu.brand_string") : cpus()[0].model),
  node: () => process.version,
  rustc: () => run("rustc", "--version"),
  "wasm-bindgen": () => run("wasm-bindgen", "--version"),
  "wasm-opt": () => run("wasm-opt", "--version"),
  chrome: () => run(resolveChromiumPath(), "--version"),
  commit: () => run("git", "rev-parse", "HEAD"),
  "working tree": () => {
    const dirty = run("git", "status", "--porcelain");
    if (dirty !== "") throw new Error(`not clean:\n${dirty}`);
    return "clean";
  },
};

const lines = [];
for (const [name, get] of Object.entries(ITEMS)) {
  let value;
  try {
    value = get();
    if (value === "" || value.includes("\n") || /(^|\s)\//.test(value)) throw new Error("unexpected output");
  } catch (e) {
    console.error(`error: env: ${name}: ${name === "working tree" ? e.message : "could not be read"}`);
    process.exitCode = 1;
    continue;
  }
  lines.push(`${name}: ${value}`);
}
if (!process.exitCode) console.log(lines.join("\n"));
