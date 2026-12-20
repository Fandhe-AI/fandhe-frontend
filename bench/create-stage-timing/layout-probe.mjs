#!/usr/bin/env node
// create の前後で CDP の Performance.getMetrics を取り、style 再計算・layout の回数と時間の差分を JSONL で出す（#4530）。
// --mode metrics（既定）の CDP 値は時間の判定に使わない補助（計測自体が負荷を足す）。時間の判定に使うランとは別のプロセスで回す。
// --mode trace・relayout（#4573）は §64.1 の規則（plain の差の再現と trace の窓の差の再現を条件にする）で判定に使う。
//
//   node bench/create-stage-timing/layout-probe.mjs <dist> [--mode metrics|trace|relayout] [--reps 30] [--out file] [--names]   （BENCH_CHROMIUM が要る）
// --names は trace のイベント名・カテゴリ・件数と無効ランの理由だけを出す（時間は出さない）。trace 本体はファイルに残さない。
import { createRequire } from "node:module";
import { appendFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readMeta, resolveChromiumPath, settleOp, startStaticServer, validate, warmup } from "../csr/lib/harness.mjs";
import { eventNames, reduceTrace } from "./trace-attr.mjs";

const TRACE_CATEGORIES = ["-*", "devtools.timeline", "blink.user_timing", "v8", "disabled-by-default-v8.gc", "cppgc", "blink_gc"];

/** wasm の memory を控える（fandhe だけ取れる）。読み取りは mark の外で行う。 */
function memInit() {
  const grab = (r) => {
    const inst = r?.instance ?? r;
    if (inst?.exports?.memory instanceof WebAssembly.Memory) window.__lcMem = inst.exports.memory;
    return r;
  };
  const inst = WebAssembly.instantiate;
  WebAssembly.instantiate = function (...a) {
    return inst.apply(this, a).then(grab);
  };
  const stream = WebAssembly.instantiateStreaming;
  if (stream) {
    WebAssembly.instantiateStreaming = function (...a) {
      return stream.apply(this, a).then(grab);
    };
  }
}
const readPages = (page) => page.evaluate(() => (window.__lcMem ? window.__lcMem.buffer.byteLength / 65536 : null));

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

/** trace・relayout の 1 ラン。names のときは名前表を stdout へ出して null を返す。 */
async function probeTraceOrRelayout({ browser, page, mode, reps, names, version }) {
  const { rowsOk, escapeOk } = await validate(page);
  await warmup(page, 5);
  if (mode === "relayout") {
    const rows = [];
    for (let i = 0; i < reps; i += 1) {
      await settleOp(page, "clear");
      rows.push(
        await page.evaluate(async () => {
          const t = document.getElementById("bench-table");
          const t0 = performance.now();
          await window.__bench.create();
          const t1 = performance.now();
          void t.offsetHeight;
          const t2 = performance.now();
          t.style.display = "none";
          void t.offsetHeight;
          t.style.display = "";
          const t3 = performance.now();
          void t.offsetHeight;
          const t4 = performance.now();
          return { op_ms: t1 - t0, layout_ms: t2 - t1, relayout_ms: t4 - t3 };
        }),
      );
    }
    return { version, chrome: browser.version(), mode, reps, rows_ok: rowsOk, escape_ok: escapeOk, rows };
  }
  const mem = [];
  await browser.startTracing(page, { categories: TRACE_CATEGORIES });
  let events;
  try {
    for (let i = 0; i < reps; i += 1) {
      await settleOp(page, "clear");
      const before = await readPages(page);
      await page.evaluate(async (n) => {
        performance.mark(`lc:a:${n}`);
        await window.__bench.create();
        performance.mark(`lc:b:${n}`);
        void document.getElementById("bench-table").offsetHeight;
        performance.mark(`lc:c:${n}`);
      }, i);
      const after = await readPages(page);
      mem.push(before === null || after === null ? null : after - before);
    }
  } finally {
    const buf = await browser.stopTracing();
    const parsed = JSON.parse(buf.toString("utf8"));
    events = Array.isArray(parsed) ? parsed : parsed.traceEvents;
  }
  if (names) {
    console.log(eventNames(events).join("\n"));
    const found = reduceTrace(events, reps).problems;
    console.log(`problems\t${found.length}\t${found[0] ?? ""}`);
    return null;
  }
  const { rows, problems } = reduceTrace(events, reps);
  const wasm = mem.every((m) => m !== null);
  return { version, chrome: browser.version(), mode, reps, rows_ok: rowsOk, escape_ok: escapeOk, problems, mem: wasm ? mem : null, rows };
}

async function main() {
  const args = process.argv.slice(2);
  const dist = args[0];
  if (!dist) throw new Error("usage: layout-probe.mjs <dist> [--reps n] [--out file]");
  const opt = (k, d) => (args.includes(k) ? args[args.indexOf(k) + 1] : d);
  const reps = Number.parseInt(opt("--reps", "30"), 10);
  const out = opt("--out", null);
  const mode = opt("--mode", "metrics");
  const names = args.includes("--names");
  if (!["metrics", "trace", "relayout"].includes(mode)) throw new Error("--mode must be metrics|trace|relayout");
  const { chromium } = createRequire(new URL("../csr/", import.meta.url))("playwright-core");
  const server = await startStaticServer(dist);
  // 探索・起動の失敗でもサーバーを閉じてプロセスを終わらせるため、try の内側で起動する。
  let browser;
  try {
    browser = await chromium.launch({ executablePath: resolveChromiumPath(), headless: true, args: ["--no-sandbox", "--disable-dev-shm-usage"] });
    const context = await browser.newContext();
    // 計測ページだけを cross-origin isolated にする（stage-timing/run.mjs と同じ）。
    if (mode !== "metrics") await context.route("**/*", async (route) => {
      const resp = await route.fetch();
      await route.fulfill({ response: resp, headers: { ...resp.headers(), "cross-origin-opener-policy": "same-origin", "cross-origin-embedder-policy": "require-corp" } });
    });
    const page = await context.newPage();
    if (mode === "trace") await page.addInitScript(memInit);
    await page.goto(`http://127.0.0.1:${server.address().port}/index.html`, { waitUntil: "load" });
    await page.waitForFunction(() => typeof window.__bench === "object");
    if (mode !== "metrics") {
      const rec = await probeTraceOrRelayout({ browser, page, mode, reps, names, version: readMeta(dist).version ?? "" });
      if (rec !== null) {
        if (out) appendFileSync(out, `${JSON.stringify(rec)}\n`);
        else console.log(JSON.stringify(rec));
      }
      return;
    }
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
