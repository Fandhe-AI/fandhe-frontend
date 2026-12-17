// spike.sh 専用: 展開した vanilla アプリ（パッチ済み）を bench/csr/build.mjs と同じ設定で esbuild にかける。
//   node vanilla-build.mjs <work> <node_modules の親（bench/csr 相当）> <出力先> <version>
import { createRequire } from "node:module";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const [work, csrDir, outDir, version] = process.argv.slice(2);
if (!work || !csrDir || !outDir || !version) throw new Error("usage: vanilla-build.mjs <work> <csrDir> <outDir> <version>");
const { build } = createRequire(`${resolve(csrDir)}/`)("esbuild");
mkdirSync(outDir, { recursive: true });
await build({
  entryPoints: [join(work, "bench/csr/apps/vanilla/main.js")],
  outfile: join(outDir, "bundle.js"),
  bundle: true,
  minify: true,
  format: "iife",
  platform: "browser",
  target: ["es2020"],
  define: { "process.env.NODE_ENV": '"production"' },
  logLevel: "warning",
});
const html = readFileSync(join(work, "bench/csr/common/index.template.html"), "utf8");
writeFileSync(join(outDir, "index.html"), html.replace("__FRAMEWORK_NAME__", "vanilla"));
writeFileSync(join(outDir, "meta.json"), `${JSON.stringify({ framework: "vanilla", version }, null, 2)}\n`);
