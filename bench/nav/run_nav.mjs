// ナビゲーション計測ハーネス（Speculation Rules / bfcache、#4210、bench/PROTOCOL.md §12）。
// 1 ラン = このプロセス 1 回。off / prefetch / prerender を rtt0 / rtt100 で交互に測り、JSONL を stdout へ出す。
// 使い方: BENCH_CHROMIUM=<chrome> [BENCH_NAV_PW_FROM=<package.json>] node bench/nav/run_nav.mjs <run#> [iters] [warmup]
import { createRequire } from "node:module";
import { spawn, spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import path from "node:path";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "../..");
const pwFrom = process.env.BENCH_NAV_PW_FROM ?? path.join(root, "bench/csr/package.json");
const { chromium } = createRequire(pwFrom)("playwright-core");

const run = Number(process.argv[2] ?? 1);
const ITERS = Number(process.argv[3] ?? 30);
const WARMUP = Number(process.argv[4] ?? 3);
const HOVER_WAIT_MS = 1000;
const MODES = ["off", "prefetch", "prerender"];
const SCENARIOS = { rtt0: null, rtt100: { latency: 100 } };
const targetDir = path.join(root, "target/bench-nav");
const headed = process.env.BENCH_NAV_HEADED === "1";

function buildServer() {
  const r = spawnSync("cargo", ["build", "--release", "-p", "fandhe-frontend-dist-server", "--target-dir", targetDir], {
    cwd: root, stdio: "inherit", env: { ...process.env, FANDHE_FRONTEND_WASM_BUILD: "0" },
  });
  if (r.status !== 0) throw new Error("server build failed");
  return path.join(targetDir, "release/dist-server");
}

function startServer(bin, mode) {
  const env = { ...process.env, FANDHE_FRONTEND_BIND_ADDR: "127.0.0.1:0", FANDHE_FRONTEND_SPECULATION_RULES: mode };
  delete env.PORT;
  const child = spawn(bin, [], { env, stdio: ["ignore", "ignore", "pipe"] });
  return new Promise((resolve, reject) => {
    let buf = "";
    child.stderr.on("data", (d) => {
      buf += d;
      // チャンク分割で行の途中を判定しないよう、行末まで揃ってからアドレスを見る。
      const line = buf.match(/listening on ([^\n]+)\n/);
      if (!line) return;
      const m = line[1].match(/^(127\.0\.0\.1:\d+)\s*$/);
      if (m) resolve({ child, origin: `http://${m[1]}` });
      else { child.kill(); reject(new Error("non-loopback bind")); }
    });
    child.on("exit", () => reject(new Error("server exited")));
  });
}

const INIT = `
  window.__lcp = 0; window.__persisted = [];
  new PerformanceObserver((l) => { for (const e of l.getEntries()) window.__lcp = e.startTime; })
    .observe({ type: "largest-contentful-paint", buffered: true });
  addEventListener("pageshow", (e) => window.__persisted.push(e.persisted));
`;

const ITER_TIMEOUT_MS = 30000;
// ctx はここで所有し、成功・失敗・タイムアウトのいずれでも finally で閉じる（閉じると残った body は reject する）。
async function iteration(browser, origin, scenario) {
  const ctx = await browser.newContext();
  let timer;
  const limit = new Promise((_, rej) => { timer = setTimeout(() => rej(new Error("iteration timeout")), ITER_TIMEOUT_MS); });
  const body = iterationBody(ctx, origin, scenario);
  body.catch(() => {});
  try {
    return await Promise.race([body, limit]);
  } finally {
    clearTimeout(timer);
    await ctx.close().catch(() => {});
  }
}

async function iterationBody(ctx, origin, scenario) {
  ctx.setDefaultTimeout(10000);
  await ctx.addInitScript(INIT);
  const page = await ctx.newPage();
  const cdp = await ctx.newCDPSession(page);
  await cdp.send("Network.enable");
  if (SCENARIOS[scenario]) {
    await cdp.send("Network.emulateNetworkConditions", { offline: false, latency: SCENARIOS[scenario].latency, downloadThroughput: -1, uploadThroughput: -1 });
  }
  let bytes = 0;
  cdp.on("Network.loadingFinished", (e) => { bytes += e.encodedDataLength; });
  await page.goto(`${origin}/`, { waitUntil: "load" });
  const link = page.locator('a[href="/items/1"]').first();
  await link.hover();
  await page.waitForTimeout(HOVER_WAIT_MS);
  await link.click();
  await page.waitForURL(`${origin}/items/1`);
  await page.waitForLoadState("load");
  await page.waitForTimeout(300);
  const nav = await page.evaluate(() => {
    const n = performance.getEntriesByType("navigation")[0];
    return { activationStart: n.activationStart ?? 0, deliveryType: n.deliveryType ?? "", lcp: window.__lcp };
  });
  const hit = nav.activationStart > 0 || nav.deliveryType === "navigational-prefetch";
  const transition = nav.activationStart > 0 ? Math.max(0, nav.lcp - nav.activationStart) : nav.lcp;
  await page.goBack({ waitUntil: "load" }).catch(() => {});
  await page.waitForTimeout(200);
  const back = await page.evaluate(() => ({
    persisted: window.__persisted.at(-1) === true,
    reasons: performance.getEntriesByType("navigation")[0]?.notRestoredReasons ?? null,
  })).catch(() => ({ persisted: false, reasons: "evaluate-failed" }));
  return {
    transition_ms: transition, prerender_hit: nav.activationStart > 0,
    prefetch_hit: nav.deliveryType === "navigational-prefetch", hit,
    bytes_total: bytes, bfcache_restored: back.persisted,
    not_restored: back.persisted ? null : JSON.stringify(back.reasons),
  };
}

const bin = buildServer();
const launch = {
  executablePath: process.env.BENCH_CHROMIUM, headless: !headed,
  ignoreDefaultArgs: ["--disable-back-forward-cache"],
};
let browser = await chromium.launch(launch);
const order = MODES.map((_, i) => MODES[(i + run) % MODES.length]);
console.error(`chrome=${browser.version()} headed=${headed} ignoreDefaultArgs=${JSON.stringify(launch.ignoreDefaultArgs)}`);
for (const scenario of Object.keys(SCENARIOS)) {
  for (const mode of order) {
    const { child, origin } = await startServer(bin, mode);
    // 組ごとに新しいブラウザで測る（headless Chrome の異常終了が後続の組へ波及しないように）。
    await browser.close().catch(() => {});
    browser = await chromium.launch(launch);
    try {
      for (let i = 0; i < WARMUP; i++) {
        try {
          await iteration(browser, origin, scenario);
        } catch (e) {
          if (!browser.isConnected()) browser = await chromium.launch(launch);
          console.error(`warmup failed mode=${mode} scenario=${scenario} iter=${i}: ${String(e.message).split("\n")[0]}`);
        }
      }
      for (let i = 0; i < ITERS; i++) {
        try {
          const r = await iteration(browser, origin, scenario);
          console.log(JSON.stringify({ run, mode, scenario, iter: i, ...r }));
        } catch (e) {
          if (!browser.isConnected()) browser = await chromium.launch(launch);
          console.error(`iteration failed mode=${mode} scenario=${scenario} iter=${i}: ${String(e.message).split("\n")[0]}`);
        }
      }
    } finally { child.kill(); }
  }
}
await browser.close();
