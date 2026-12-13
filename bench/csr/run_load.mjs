#!/usr/bin/env node
// CSR の初期化・取得計測（bench/PROTOCOL.md §2.4）。run_csr.mjs の KPI 計測とは分けた別ランナーで、
// 空 HTTP キャッシュからの読み込みで「wasm の取得開始が JS 評価に先行するか」と「二重取得がないか」を測る。
//
// 計測点はハーネス側のみ（window.__bench の最初の代入時刻、Resource Timing、CDP の要求数）で、
// fandhe 専用の分岐は持たない（公平性、PROTOCOL §4）。make bench・CI には含めない（PROTOCOL §5）。
import { chromium } from "playwright-core";
import { existsSync } from "node:fs";
import { join } from "node:path";
import { ALL_FRAMEWORKS, PAYLOAD_FRAMEWORKS, parseFrameworkCliArgs } from "./frameworks.mjs";
import {
  frameworkDistDir,
  readMeta,
  resolveChromiumPath,
  startStaticServer,
  statsFromDurations,
} from "./lib/harness.mjs";

const SCENARIOS = { rtt0: 0, rtt100: 100 };
const DEFAULT_REPS = 10;
const MAX_REPS = 100;

function parseArgs(argv) {
  const rest = [];
  let reps = DEFAULT_REPS;
  for (let i = 0; i < argv.length; i += 1) {
    if (argv[i] === "--reps") {
      const n = Number(argv[i + 1]);
      if (!Number.isInteger(n) || n < 1 || n > MAX_REPS) {
        return { error: `--reps requires an integer in 1..${MAX_REPS}` };
      }
      reps = n;
      i += 1;
    } else {
      rest.push(argv[i]);
    }
  }
  const parsed = parseFrameworkCliArgs(rest, PAYLOAD_FRAMEWORKS);
  return parsed.error ? { error: parsed.error } : { only: parsed.only, reps };
}

// window.__bench の最初の代入時刻（timeOrigin 基準 ms）を記録する。
const INIT_SCRIPT = `(() => {
  let v;
  Object.defineProperty(window, "__bench", {
    configurable: true,
    get() { return v; },
    set(x) { if (v === undefined) window.__benchReadyAt = performance.now(); v = x; },
  });
})();`;

async function once(browser, baseUrl, latencyMs) {
  const context = await browser.newContext();
  try {
    await context.addInitScript(INIT_SCRIPT);
    const page = await context.newPage();
    const cdp = await context.newCDPSession(page);
    await cdp.send("Network.enable");
    await cdp.send("Network.emulateNetworkConditions", {
      offline: false,
      latency: latencyMs,
      downloadThroughput: -1,
      uploadThroughput: -1,
    });
    let wasmRequests = 0;
    cdp.on("Network.requestWillBeSent", (e) => {
      if (new URL(e.request.url).pathname.endsWith(".wasm")) wasmRequests += 1;
    });
    let unusedWarnings = 0;
    page.on("console", (m) => {
      if (/preloaded using link preload but not used/.test(m.text())) unusedWarnings += 1;
    });
    await page.goto(`${baseUrl}/index.html`, { waitUntil: "load" });
    await page.waitForFunction(
      () => {
        const b = window.__bench;
        return b && typeof b.create === "function" && typeof b.update === "function" && typeof b.clear === "function";
      },
      undefined,
      { timeout: 30_000 },
    );
    const data = await page.evaluate(() => ({
      readyAt: window.__benchReadyAt,
      res: performance.getEntriesByType("resource").map((e) => ({
        name: e.name,
        initiatorType: e.initiatorType,
        fetchStart: e.fetchStart,
        responseEnd: e.responseEnd,
      })),
    }));
    const wasm = data.res.find((e) => new URL(e.name).pathname.endsWith(".wasm")) ?? null;
    const jsEnds = data.res
      .filter((e) => new URL(e.name).pathname.endsWith(".js"))
      .map((e) => e.responseEnd);
    return {
      init: data.readyAt,
      wasm,
      wasmStartMinusJsEnd: wasm && jsEnds.length ? wasm.fetchStart - Math.max(...jsEnds) : null,
      wasmRequests,
      unusedWarnings,
    };
  } finally {
    await context.close();
  }
}

const nullable = (xs) => (xs.some((x) => x === null || x === undefined) ? null : statsFromDurations(xs));

async function main() {
  const parsed = parseArgs(process.argv.slice(2));
  if (parsed.error) {
    console.error(`[load] ${parsed.error}`);
    process.exitCode = 1;
    return;
  }
  const targets = parsed.only ? [parsed.only] : ALL_FRAMEWORKS;
  const chromiumPath = resolveChromiumPath();
  const browser = await chromium.launch({
    executablePath: chromiumPath,
    headless: true,
    // 127.0.0.1 配信の自前ページのみを開くローカル専用ツールのため許容する（run_csr.mjs と同じ）。
    args: ["--no-sandbox", "--disable-dev-shm-usage"],
  });
  const note = `chromium ${chromiumPath} version ${browser.version()}`;
  let failed = false;
  const measured = [];
  try {
    for (const name of targets) {
      const distDir = frameworkDistDir(name);
      if (!existsSync(join(distDir, "index.html"))) {
        console.error(`[load] ${name}: skip (not built)`);
        continue;
      }
      const meta = readMeta(distDir);
      const server = await startStaticServer(distDir);
      const baseUrl = `http://127.0.0.1:${server.address().port}`;
      try {
        for (const [scenario, latency] of Object.entries(SCENARIOS)) {
          const runs = [];
          for (let i = 0; i < parsed.reps; i += 1) runs.push(await once(browser, baseUrl, latency));
          const wasmRuns = runs.filter((r) => r.wasm);
          const singleFetch = runs.every((r) => r.wasmRequests <= 1);
          if (!singleFetch) failed = true;
          console.log(
            JSON.stringify({
              framework: name,
              version: meta.version,
              scenario,
              reps: parsed.reps,
              init_ms: statsFromDurations(runs.map((r) => r.init)),
              wasm_fetch_start_ms: nullable(wasmRuns.length === runs.length ? runs.map((r) => r.wasm.fetchStart) : [null]),
              wasm_response_end_ms: nullable(wasmRuns.length === runs.length ? runs.map((r) => r.wasm.responseEnd) : [null]),
              wasm_start_minus_js_end_ms: nullable(runs.map((r) => r.wasmStartMinusJsEnd)),
              wasm_initiator_types: [...new Set(wasmRuns.map((r) => r.wasm.initiatorType))].sort(),
              wasm_requests_max: Math.max(...runs.map((r) => r.wasmRequests)),
              preload_unused_warnings: runs.reduce((a, r) => a + r.unusedWarnings, 0),
              wasm_single_fetch_ok: singleFetch,
              notes: note,
            }),
          );
        }
        measured.push(name);
      } finally {
        server.close();
      }
    }
  } finally {
    await browser.close();
  }
  if (!parsed.only && measured.length !== ALL_FRAMEWORKS.length) {
    console.error(`[load] missing framework(s) under default full run (${measured.length}/${ALL_FRAMEWORKS.length} measured)`);
    failed = true;
  }
  if (measured.length === 0) failed = true;
  if (failed) process.exitCode = 1;
}

main().catch((err) => {
  console.error(`[load] ${err.message ?? err}`);
  process.exitCode = 1;
});
