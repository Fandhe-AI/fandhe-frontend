#!/usr/bin/env node
// ハイドレーションで引き継いだ 1,000 行の update を測るランナー（#4593）。出力は bench/stage-timing/run.mjs と同じ 1 行の JSON。
//
//   BENCH_CHROMIUM=<chrome> node bench/batch-dist-effect/run-hydrated.mjs --dist <dir> [--reps 300] [--out <file>]
//
// run.mjs は冒頭で clear・create を行い、引き継いだ行を捨ててしまうため使えない。ここでは hydrated.html を 1 回だけ開き、
// 反復ごとに `reset`（状態を初期値へ戻す。行は作り直さず、変わった label だけを書き戻す）→ 測る `update` を繰り返す。
// 測る間は create・clear を呼ばないので、行は最後まで SSR が出したものを引き継いだままである。
// 計測ページは COOP/COEP を付けて cross-origin isolated にする（performance.now() の刻みを run.mjs と揃える）。
import { appendFileSync, existsSync } from "node:fs";
import { createRequire } from "node:module";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";
import { readMeta, resolveChromiumPath, startStaticServer } from "../csr/lib/harness.mjs";

const { chromium } = createRequire(new URL("../csr/", import.meta.url))("playwright-core");

export function parseArgs(argv) {
  const out = { reps: 300, dist: null, out: null };
  for (let i = 0; i < argv.length; i += 2) {
    const [k, v] = [argv[i], argv[i + 1]];
    if (v === undefined) throw new Error(`missing value for ${k}`);
    if (k === "--dist") out.dist = v;
    else if (k === "--reps") out.reps = Number.parseInt(v, 10);
    else if (k === "--out") out.out = v;
    else throw new Error(`unknown argument: ${k}`);
  }
  if (!out.dist) throw new Error("--dist is required");
  if (!Number.isInteger(out.reps) || out.reps < 1) throw new Error("--reps must be a positive integer");
  return out;
}

/** ページ内: bench/stage-timing/run.mjs の `__stageMeasure`（plain）と同じ区間で op と layout を測る。 */
function installMeasure() {
  window.__hydratedMeasure = async (op) => {
    const t0 = performance.now();
    await window.__bench[op]();
    const t1 = performance.now();
    void document.getElementById("bench-table").offsetHeight;
    const t2 = performance.now();
    return { op_ms: t1 - t0, layout_ms: t2 - t1 };
  };
  window.__hydratedSettle = async (op) => {
    await window.__bench[op]();
    void document.getElementById("bench-table").offsetHeight;
  };
}

/** 引き継いだ状態の確認（run_csr の validate に相当）。 */
async function validate(page) {
  const rows = () => page.evaluate(() => document.querySelectorAll("#bench-table tbody tr").length);
  const scriptsBefore = await page.evaluate(() => document.scripts.length);
  const rowsAtStart = await rows();
  const sample = await page.evaluate(() => document.querySelectorAll("#bench-table tbody tr")[500]?.children[1]?.textContent ?? null);
  await page.evaluate(() => window.__bench.update());
  const updated = await page.evaluate(
    () => [...document.querySelectorAll("#bench-table tbody tr")].filter((t) => (t.children[1]?.textContent ?? "").endsWith(" !!!")).length,
  );
  await page.evaluate(() => window.__bench.reset());
  const restored = await page.evaluate(
    () => [...document.querySelectorAll("#bench-table tbody tr")].filter((t) => (t.children[1]?.textContent ?? "").endsWith(" !!!")).length,
  );
  const rowsAtEnd = await rows();
  const injected = await page.evaluate(() => document.querySelector("#bench-table script, #bench-table img, #bench-table svg") !== null);
  const scriptsAfter = await page.evaluate(() => document.scripts.length);
  return {
    rowsOk: rowsAtStart === 1000 && updated === 100 && restored === 0 && rowsAtEnd === 1000,
    escapeOk: typeof sample === "string" && sample.includes("<script>alert(1)</script>") && !injected && scriptsAfter === scriptsBefore,
  };
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  if (!existsSync(join(args.dist, "hydrated.html"))) throw new Error("dist has no hydrated.html (run variants.sh build)");
  const meta = readMeta(args.dist);
  const server = await startStaticServer(args.dist);
  let browser;
  try {
    const chromiumPath = resolveChromiumPath();
    browser = await chromium.launch({ executablePath: chromiumPath, headless: true, args: ["--no-sandbox", "--disable-dev-shm-usage"] });
    const context = await browser.newContext();
    await context.route("**/*", async (route) => {
      const resp = await route.fetch();
      await route.fulfill({
        response: resp,
        headers: { ...resp.headers(), "cross-origin-opener-policy": "same-origin", "cross-origin-embedder-policy": "require-corp" },
      });
    });
    const page = await context.newPage();
    await page.addInitScript(installMeasure);
    await page.goto(`http://127.0.0.1:${server.address().port}/hydrated.html`, { waitUntil: "load" });
    await page.waitForFunction(() => typeof window.__bench === "object" && typeof window.__bench.update === "function" && typeof window.__bench.reset === "function");
    if (!(await page.evaluate(() => self.crossOriginIsolated === true))) throw new Error("page is not cross-origin isolated (COOP/COEP not applied)");
    // 引き継ぎで DOM が作り直されていないこと（測るのが mount ではなく引き継いだ行であることの前提）。
    const adopted = await page.evaluate(() => window.__bench.adopted());
    const { rowsOk, escapeOk } = await validate(page);
    for (let i = 0; i < 5; i += 1) {
      await page.evaluate(() => window.__hydratedSettle("reset"));
      await page.evaluate(() => window.__hydratedSettle("update"));
    }
    const series = { op_ms: [], layout_ms: [] };
    for (let i = 0; i < args.reps; i += 1) {
      await page.evaluate(() => window.__hydratedSettle("reset"));
      const m = await page.evaluate(() => window.__hydratedMeasure("update"));
      series.op_ms.push(m.op_ms);
      series.layout_ms.push(m.layout_ms);
    }
    // 測っている間も引き継いだ行のままであること（再確認）。
    const stillAdopted = await page.evaluate(() => window.__bench.adopted());
    const result = {
      mode: "plain",
      profile: "hydrated",
      version: meta.version,
      reps: args.reps,
      ops: { update: series },
      adopted,
      adopted_after: stillAdopted,
      rows_ok: rowsOk,
      escape_ok: escapeOk,
      notes: `chrome ${browser.version()} (${basename(chromiumPath)})`,
    };
    const line = JSON.stringify(result);
    if (args.out) appendFileSync(args.out, `${line}\n`);
    else console.log(line);
    if (!rowsOk || !escapeOk || ![adopted, stillAdopted].every((x) => x.main && x.side)) {
      console.error("[run-hydrated] validation failed (rows_ok / escape_ok / adopted / adopted_after)");
      process.exitCode = 1;
    }
  } finally {
    if (browser) await browser.close();
    await new Promise((resolve) => server.close(resolve));
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((err) => {
    console.error(`[run-hydrated] ${err.message ?? err}`);
    process.exitCode = 1;
  });
}
