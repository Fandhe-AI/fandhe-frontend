#!/usr/bin/env node
// 計測アプリの create が一括の経路（`fw_build_rows`）を通り、1,000 行すべてをそこで作ることを確かめる（#4594）。時間は測らない。
// 案が一括の対象を狭めていると（A-doubling は根が form の雛形を外す）、行ごとの経路を測ってしまうため。
//
//   BENCH_CHROMIUM=<chrome> node bench/create-reduce/batch-path.mjs <配布物のディレクトリ> ...
//
// 終了コード: 0 = すべて合格、1 = 一括の行数が 1,000 でない構成がある
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { basename, join } from "node:path";
import { listAssets } from "../create-batch/rows-sizes.mjs";
import { wrapSnippet } from "../create-batch/rows-safety.mjs";
import { resolveChromiumPath, settleOp, startStaticServer } from "../csr/lib/harness.mjs";

const ROWS = 1000;

/** 1 回の create で、`fw_build_rows` の呼び出しごとに作った行数。 */
async function batchedRows(browser, dir) {
  const snippet = listAssets(dir).find((f) => f.startsWith("snippets/"));
  if (!snippet) throw new Error("no snippets/ (the batch JS is missing)");
  const server = await startStaticServer(dir);
  const page = await browser.newPage();
  try {
    await page.route(`**/${snippet}`, (route) => route.fulfill({ contentType: "text/javascript", body: wrapSnippet(readFileSync(join(dir, snippet), "utf8")) }));
    await page.addInitScript(() => {
      window.__batchRows = [];
    });
    await page.goto(`http://127.0.0.1:${server.address().port}/index.html`, { waitUntil: "load" });
    await page.waitForFunction(() => typeof window.__bench === "object");
    await settleOp(page, "clear");
    return await page.evaluate(async () => {
      window.__batchRows = [];
      await window.__bench.create();
      return window.__batchRows;
    });
  } finally {
    await page.close();
    await new Promise((r) => server.close(r));
  }
}

const dirs = process.argv.slice(2);
if (dirs.length === 0) throw new Error("usage: batch-path.mjs <dist> ...");
const { chromium } = createRequire(new URL("../csr/", import.meta.url))("playwright-core");
const browser = await chromium.launch({ executablePath: resolveChromiumPath(), headless: true, args: ["--no-sandbox", "--disable-dev-shm-usage"] });
try {
  for (const dir of dirs) {
    const rows = await batchedRows(browser, dir).catch((e) => e);
    const ok = Array.isArray(rows) && rows.reduce((a, b) => a + b, 0) === ROWS;
    console.log(`${ok ? "ok" : "NG"}: batch path ${basename(dir)}: ${Array.isArray(rows) ? `[${rows.join(", ")}] rows` : rows.message}`);
    if (!ok) process.exitCode = 1;
  }
} finally {
  await browser.close();
}
