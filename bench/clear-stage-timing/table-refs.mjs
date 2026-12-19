#!/usr/bin/env node
// create の後に externref テーブルが持つ参照の種類を数える（参照の持ち方を変えた構成が意図どおりかの確認。時間は測らない）。
//
//   node bench/clear-stage-timing/table-refs.mjs <dist>   {"tables","row_nodes","other_nodes"} を 1 行で出す（BENCH_CHROMIUM が要る）
//
// row_nodes は #bench-table の tbody の内側のノード、other_nodes はそれ以外のノード（同じノードの重複も枠ごとに数える）。
import { createRequire } from "node:module";
import { resolveChromiumPath, settleOp, startStaticServer } from "../csr/lib/harness.mjs";

// wasm の export と `new WebAssembly.Table` の両方からテーブルを集める。
function hookTables() {
  const tables = new Set();
  window.__spikeTables = tables;
  const collect = (r) => {
    for (const v of Object.values((r.instance ?? r).exports)) if (v instanceof WebAssembly.Table) tables.add(v);
    return r;
  };
  for (const name of ["instantiate", "instantiateStreaming"]) {
    const f = WebAssembly[name];
    WebAssembly[name] = (...a) => f.apply(WebAssembly, a).then(collect);
  }
  WebAssembly.Table = new Proxy(WebAssembly.Table, {
    construct(T, a) {
      const t = new T(...a);
      tables.add(t);
      return t;
    },
  });
}

function countRefs() {
  const tbody = document.querySelector("#bench-table tbody");
  const out = { tables: window.__spikeTables.size, row_nodes: 0, other_nodes: 0 };
  for (const t of window.__spikeTables) {
    for (let i = 0; i < t.length; i += 1) {
      const v = t.get(i);
      if (!(v instanceof Node)) continue;
      if (v !== tbody && tbody.contains(v)) out.row_nodes += 1;
      else out.other_nodes += 1;
    }
  }
  return out;
}

async function main() {
  const dist = process.argv[2];
  if (!dist) throw new Error("usage: table-refs.mjs <dist>");
  const { chromium } = createRequire(new URL("../csr/", import.meta.url))("playwright-core");
  const server = await startStaticServer(dist);
  let browser;
  try {
    browser = await chromium.launch({ executablePath: resolveChromiumPath(), headless: true, args: ["--no-sandbox", "--disable-dev-shm-usage"] });
    const page = await browser.newPage();
    // マーク入りの構成が参照する `__fwStage` の空実装。
    await page.addInitScript(() => { window.__fwStage = { mark() {} }; });
    await page.addInitScript(hookTables);
    await page.goto(`http://127.0.0.1:${server.address().port}/index.html`, { waitUntil: "load" });
    await page.waitForFunction(() => typeof window.__bench === "object");
    await settleOp(page, "clear");
    await settleOp(page, "create");
    console.log(JSON.stringify(await page.evaluate(countRefs)));
  } finally {
    await browser?.close();
    await new Promise((r) => server.close(r));
  }
}

main().catch((e) => {
  console.error(`[clear-table-refs] ${e.message ?? e}`);
  process.exitCode = 1;
});
