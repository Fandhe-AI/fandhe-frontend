#!/usr/bin/env node
// 段階 2（§68.10 以降）の trace ラン。create-stage-timing/layout-probe.mjs の trace と同じ窓・縮約で、検証だけ create に限る。
//   node bench/create-marking/stage2/probe.mjs <dist> [--reps 100] [--out file] [--names]   （BENCH_CHROMIUM が要る）
// mstart: marking の開始回数（全 100 反復の範囲。marking-starts.mjs。参考値）。
// 検証を create に限る理由: 参照を持ち帰らない構成は update を実行できない（update で例外になる）。update を含む検証は段階 1 で済んでいる。
import { createRequire } from "node:module";
import { appendFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { callBench, readMeta, resolveChromiumPath, settleOp, startStaticServer, warmup } from "../../csr/lib/harness.mjs";
import { eventNames, reduceTrace } from "../../create-stage-timing/trace-attr.mjs";
import { markingStarts, START_EVENT } from "./marking-starts.mjs";

const TRACE_CATEGORIES = ["-*", "devtools.timeline", "blink.user_timing", "v8", "disabled-by-default-v8.gc", "cppgc", "blink_gc"];

/** wasm の memory を控える（fandhe だけ取れる）。 */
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

/** create の検証: 行数・先頭と中ほどの行の値・タグ様文字列がテキストのままであること・clear で空になること。 */
export async function validateCreate(page) {
  await callBench(page, "clear");
  const scriptsBefore = await page.evaluate(() => document.scripts.length);
  await callBench(page, "create");
  const seen = await page.evaluate(() => {
    const trs = document.querySelectorAll("#bench-table tbody tr");
    const at = (i) => [trs[i]?.children[0]?.textContent ?? null, trs[i]?.children[1]?.textContent ?? null];
    return {
      count: trs.length,
      rows: [at(0), at(500), at(999)],
      scripts: document.scripts.length,
      injected: document.querySelector("#bench-table script, #bench-table img, #bench-table svg") !== null,
    };
  });
  await callBench(page, "clear");
  const afterClear = await page.evaluate(() => document.querySelectorAll("#bench-table tbody tr").length);
  const label = (i) => `Row ${i} & "quoted" 'single' <script>alert(1)</script>`;
  const rowsOk = seen.count === 1000 && afterClear === 0 && [0, 500, 999].every((id, k) => seen.rows[k][0] === String(id) && seen.rows[k][1] === label(id));
  const escapeOk = seen.scripts === scriptsBefore && !seen.injected;
  return { rowsOk, escapeOk };
}

async function main() {
  const args = process.argv.slice(2);
  const dist = args[0];
  if (!dist) throw new Error("usage: probe.mjs <dist> [--reps n] [--out file] [--names]");
  const opt = (k, d) => (args.includes(k) ? args[args.indexOf(k) + 1] : d);
  const reps = Number.parseInt(opt("--reps", "100"), 10);
  const out = opt("--out", null);
  const names = args.includes("--names");
  const { chromium } = createRequire(new URL("../../csr/", import.meta.url))("playwright-core");
  const server = await startStaticServer(dist);
  let browser;
  try {
    browser = await chromium.launch({ executablePath: resolveChromiumPath(), headless: true, args: ["--no-sandbox", "--disable-dev-shm-usage"] });
    const context = await browser.newContext();
    // 計測ページだけを cross-origin isolated にする（段階 1 と同じ）。
    await context.route("**/*", async (route) => {
      const resp = await route.fetch();
      await route.fulfill({ response: resp, headers: { ...resp.headers(), "cross-origin-opener-policy": "same-origin", "cross-origin-embedder-policy": "require-corp" } });
    });
    const page = await context.newPage();
    await page.addInitScript(memInit);
    await page.goto(`http://127.0.0.1:${server.address().port}/index.html`, { waitUntil: "load" });
    await page.waitForFunction(() => typeof window.__bench === "object");
    const { rowsOk, escapeOk } = await validateCreate(page);
    await warmup(page, 5);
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
      const parsed = JSON.parse((await browser.stopTracing()).toString("utf8"));
      events = Array.isArray(parsed) ? parsed : parsed.traceEvents;
    }
    if (names) {
      console.log(eventNames(events).join("\n"));
      const found = reduceTrace(events, reps).problems;
      const ms = markingStarts(events, reps);
      console.log(`marking_start_event\t${START_EVENT}\t${ms === null ? "marks missing" : `n_total=${ms.n_total} n_cppgc=${ms.n_cppgc}`}`);
      console.log(`problems\t${found.length}\t${found[0] ?? ""}`);
      return;
    }
    const { rows, problems } = reduceTrace(events, reps);
    const wasm = mem.every((m) => m !== null);
    const mstart = markingStarts(events, reps);
    if (mstart === null) problems.push("marking start counts: marks missing");
    const rec = { version: readMeta(dist).version ?? "", chrome: browser.version(), mode: "trace", reps, rows_ok: rowsOk, escape_ok: escapeOk, problems, mem: wasm ? mem : null, mstart, rows };
    if (out) appendFileSync(out, `${JSON.stringify(rec)}\n`);
    else console.log(JSON.stringify(rec));
  } finally {
    await browser?.close();
    await new Promise((r) => server.close(r));
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((e) => {
    console.error(`[marking-stage2-probe] ${e.message ?? e}`);
    process.exitCode = 1;
  });
}
