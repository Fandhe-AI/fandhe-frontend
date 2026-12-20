#!/usr/bin/env node
// create 後の `#bench-table` の HTML の sha256 を出す（段階 2 の構成が DOM を変えていないことの確認、§68.10 以降）。
//   node bench/create-marking/stage2/dom-hash.mjs <dist>   （BENCH_CHROMIUM が要る）
import { createHash } from "node:crypto";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { resolveChromiumPath, settleOp, startStaticServer } from "../../csr/lib/harness.mjs";

/** 文字列の sha256（16 進）。 */
export const sha256 = (s) => createHash("sha256").update(s).digest("hex");

async function main() {
  const dist = process.argv[2];
  if (!dist) throw new Error("usage: dom-hash.mjs <dist>");
  const { chromium } = createRequire(new URL("../../csr/", import.meta.url))("playwright-core");
  const server = await startStaticServer(dist);
  let browser;
  try {
    browser = await chromium.launch({ executablePath: resolveChromiumPath(), headless: true, args: ["--no-sandbox", "--disable-dev-shm-usage"] });
    const page = await browser.newPage();
    await page.goto(`http://127.0.0.1:${server.address().port}/index.html`, { waitUntil: "load" });
    await page.waitForFunction(() => typeof window.__bench === "object");
    await settleOp(page, "clear");
    await settleOp(page, "create");
    const html = await page.evaluate(() => document.querySelector("#bench-table").outerHTML);
    // 2 回目の create・clear の後でも同じ HTML になること（状態の持ち越しがないこと）も確かめる。
    await settleOp(page, "clear");
    await settleOp(page, "create");
    const again = await page.evaluate(() => document.querySelector("#bench-table").outerHTML);
    if (again !== html) throw new Error("the table differs after the second create");
    console.log(sha256(html));
  } finally {
    await browser?.close();
    await new Promise((r) => server.close(r));
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((e) => {
    console.error(`[create-dom-hash] ${e.message ?? e}`);
    process.exitCode = 1;
  });
}
