// bench/glue-loader/init_time.mjs: 構成ごとの「初期化までの時間」を交互に計測する（#4323）。
// 使い方: node init_time.mjs --out <jsonl> [--runs 5] [--navs 20] [--ids A,B,C,C0,D]
// - 配信は bench/.tmp/glue-loader/fandhe-<id>（spike.sh build の成果物）を harness の静的サーバーで行う。
// - 成果物へ計測コードを足さないため、window.__bench への代入時刻を addInitScript の setter で拾う。
// - ready_ms: ナビゲーション開始から代入までの performance.now()。
//   inst_ms: .wasm の resource timing responseEnd から代入までの差（instantiate + start の近似）。
// - 各ナビゲーションは新しい context（キャッシュなし）。1 ランは navs 回の中央値。
// chromium は harness の解決規則（BENCH_CHROMIUM 等）に従い、解決できなければ fail-closed。
import { appendFileSync, existsSync, writeFileSync } from "node:fs";
import { loadavg } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";
import { resolveChromiumPath, startStaticServer } from "../csr/lib/harness.mjs";

// playwright-core は bench/csr の node_modules（npm ci --ignore-scripts 済み）から解決する。
const { chromium } = createRequire(join(dirname(fileURLToPath(import.meta.url)), "..", "csr", "package.json"))("playwright-core");
const ALLOWED = ["A", "B", "C", "C0", "D"];
const here = dirname(fileURLToPath(import.meta.url));
const store = join(here, "..", ".tmp", "glue-loader");

function parseArgs(argv) {
  const o = { out: null, runs: 5, navs: 20, ids: ALLOWED };
  for (let i = 0; i < argv.length; i += 2) {
    const v = argv[i + 1];
    if (v === undefined) throw new Error(`missing value for ${argv[i]}`);
    if (argv[i] === "--out") o.out = v;
    else if (argv[i] === "--runs") o.runs = Number(v);
    else if (argv[i] === "--navs") o.navs = Number(v);
    else if (argv[i] === "--ids") o.ids = v.split(",");
    else throw new Error(`unknown argument ${argv[i]}`);
  }
  if (!o.out) throw new Error("--out is required");
  if (!Number.isInteger(o.runs) || o.runs < 1 || !Number.isInteger(o.navs) || o.navs < 1) {
    throw new Error("--runs and --navs must be positive integers");
  }
  for (const id of o.ids) if (!ALLOWED.includes(id)) throw new Error(`unknown id ${id}`);
  return o;
}

const median = (xs) => {
  const s = [...xs].sort((a, b) => a - b);
  return s[Math.floor((s.length - 1) / 2)];
};

const INIT_SCRIPT = () => {
  let v;
  Object.defineProperty(window, "__bench", {
    configurable: true,
    get: () => v,
    set: (x) => {
      const ready = performance.now();
      const wasm = performance.getEntriesByType("resource").find((e) => e.name.endsWith(".wasm"));
      window.__t = { ready, wasmEnd: wasm ? wasm.responseEnd : null };
      v = x;
    },
  });
};

async function oneNav(browser, port) {
  const context = await browser.newContext();
  try {
    const page = await context.newPage();
    await page.addInitScript(INIT_SCRIPT);
    await page.goto(`http://127.0.0.1:${port}/index.html`, { waitUntil: "load" });
    await page.waitForFunction(() => window.__bench && typeof window.__bench.create === "function");
    const t = await page.evaluate(() => window.__t);
    return { ready: t.ready, inst: t.wasmEnd === null ? null : t.ready - t.wasmEnd };
  } finally {
    await context.close();
  }
}

async function main() {
  const o = parseArgs(process.argv.slice(2));
  writeFileSync(o.out, "");
  const browser = await chromium.launch({
    executablePath: resolveChromiumPath(),
    headless: true,
    args: ["--no-sandbox", "--disable-dev-shm-usage"],
  });
  const servers = {};
  try {
    for (const id of o.ids) {
      const dir = join(store, `fandhe-${id}`);
      if (!existsSync(join(dir, "index.html"))) throw new Error(`${dir} not built (spike.sh build)`);
      servers[id] = await startStaticServer(dir);
    }
    // 正しさの確認: create() を 1 回呼び 1,000 行になること。
    const checks = {};
    for (const id of o.ids) {
      const context = await browser.newContext();
      const page = await context.newPage();
      await page.goto(`http://127.0.0.1:${servers[id].address().port}/index.html`, { waitUntil: "load" });
      await page.waitForFunction(() => window.__bench && typeof window.__bench.create === "function");
      await page.evaluate(() => window.__bench.create());
      checks[id] = await page.evaluate(() => document.querySelectorAll("#bench-body tr").length);
      await context.close();
      if (checks[id] !== 1000) throw new Error(`${id}: expected 1000 rows, got ${checks[id]}`);
    }
    appendFileSync(o.out, JSON.stringify({ kind: "rows_check", rows: checks }) + "\n");
    for (let run = 1; run <= o.runs; run++) {
      for (const id of o.ids) {
        const load1 = loadavg()[0];
        const ready = [];
        const inst = [];
        for (let n = 0; n < o.navs; n++) {
          const r = await oneNav(browser, servers[id].address().port);
          ready.push(r.ready);
          if (r.inst !== null) inst.push(r.inst);
        }
        const rec = {
          kind: "run",
          run,
          id,
          loadavg1: Number(load1.toFixed(2)),
          ready_ms_median: Number(median(ready).toFixed(2)),
          ready_ms_min: Number(Math.min(...ready).toFixed(2)),
          inst_ms_median: inst.length ? Number(median(inst).toFixed(2)) : null,
        };
        appendFileSync(o.out, JSON.stringify(rec) + "\n");
        console.error(JSON.stringify(rec));
      }
    }
    appendFileSync(o.out, JSON.stringify({ kind: "env", chromium: browser.version() }) + "\n");
  } finally {
    await browser.close();
    for (const s of Object.values(servers)) await new Promise((r) => s.close(r));
  }
}

main().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
