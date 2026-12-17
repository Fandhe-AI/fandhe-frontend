#!/usr/bin/env node
// create の前後で CDP の Performance.getMetrics を取り、style 再計算・layout の回数と時間の差分を JSONL で出す（#4530）。
// 時間の判定には使わない補助（CDP の計測自体が負荷を足す）。時間の判定に使うランとは別のプロセスで回す。
//
//   node bench/create-stage-timing/layout-probe.mjs <dist> [--reps 30] [--out file]   （BENCH_CHROMIUM が要る）
import { createRequire } from "node:module";
import { appendFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readMeta, resolveChromiumPath, settleOp, startStaticServer, warmup } from "../csr/lib/harness.mjs";

const KEYS = ["RecalcStyleCount", "RecalcStyleDuration", "LayoutCount", "LayoutDuration", "ScriptDuration"];

/** getMetrics の戻り値（`[{name, value}]`）を名前の表にする。 */
export function toMap(metrics) {
  return Object.fromEntries(metrics.map((m) => [m.name, m.value]));
}

/** 前後の差分（KEYS だけ。秒は ms へ換算）。 */
export function delta(before, after) {
  const out = {};
  for (const k of KEYS) {
    const d = (after[k] ?? 0) - (before[k] ?? 0);
    out[k.endsWith("Duration") ? `${k}_ms` : k] = k.endsWith("Duration") ? d * 1000 : d;
  }
  return out;
}

async function main() {
  const args = process.argv.slice(2);
  const dist = args[0];
  if (!dist) throw new Error("usage: layout-probe.mjs <dist> [--reps n] [--out file]");
  const opt = (k, d) => (args.includes(k) ? args[args.indexOf(k) + 1] : d);
  const reps = Number.parseInt(opt("--reps", "30"), 10);
  const out = opt("--out", null);
  const { chromium } = createRequire(new URL("../csr/", import.meta.url))("playwright-core");
  const server = await startStaticServer(dist);
  // 探索・起動の失敗でもサーバーを閉じてプロセスを終わらせるため、try の内側で起動する。
  let browser;
  try {
    browser = await chromium.launch({ executablePath: resolveChromiumPath(), headless: true, args: ["--no-sandbox", "--disable-dev-shm-usage"] });
    const page = await browser.newPage();
    await page.goto(`http://127.0.0.1:${server.address().port}/index.html`, { waitUntil: "load" });
    await page.waitForFunction(() => typeof window.__bench === "object");
    const cdp = await page.context().newCDPSession(page);
    await cdp.send("Performance.enable");
    await warmup(page, 5);
    const rows = [];
    for (let i = 0; i < reps; i += 1) {
      await settleOp(page, "clear");
      const before = toMap((await cdp.send("Performance.getMetrics")).metrics);
      await page.evaluate(async () => {
        await window.__bench.create();
        void document.getElementById("bench-table").offsetHeight;
      });
      const after = toMap((await cdp.send("Performance.getMetrics")).metrics);
      rows.push(delta(before, after));
    }
    const line = JSON.stringify({ version: readMeta(dist).version ?? "", reps, rows });
    if (out) appendFileSync(out, `${line}\n`);
    else console.log(line);
  } finally {
    await browser?.close();
    await new Promise((r) => server.close(r));
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((e) => {
    console.error(`[create-layout-probe] ${e.message ?? e}`);
    process.exitCode = 1;
  });
}
