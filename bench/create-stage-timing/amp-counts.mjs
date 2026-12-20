#!/usr/bin/env node
// create 1 回あたりの DOM 呼び出しと JS import の呼び出し回数を数える（#4591、§67。時間の計測ではない）。
//
//   node bench/create-stage-timing/amp-counts.mjs <dist>
//
// 増幅（x8）の構成で、対象の仕事だけが 8 倍になり他は base と同じことを確かめるための決定的な補助。
// DOM のメソッド・getter・setter を数えるラッパーを被せるので、このラン自体の時間は使わない。BENCH_CHROMIUM が要る。
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { resolveChromiumPath, settleOp, startStaticServer } from "../csr/lib/harness.mjs";

/** ページ内の初期化。`window.__cnt` に呼び出し回数を貯める（`window.__counting` が真の間だけ）。 */
function pageInit() {
  const C = {};
  window.__cnt = C;
  window.__counting = false;
  window.__fwStage = { mark() {} };
  const inc = (k) => {
    if (window.__counting) C[k] = (C[k] ?? 0) + 1;
  };
  for (const name of ["cloneNode", "appendChild", "insertBefore"]) {
    const orig = Node.prototype[name];
    Node.prototype[name] = function (...a) {
      inc(name);
      return orig.apply(this, a);
    };
  }
  for (const name of ["firstChild", "nextSibling", "nodeType"]) {
    const d = Object.getOwnPropertyDescriptor(Node.prototype, name);
    Object.defineProperty(Node.prototype, name, {
      ...d,
      get() {
        inc(name);
        return d.get.call(this);
      },
    });
  }
  const nv = Object.getOwnPropertyDescriptor(Node.prototype, "nodeValue");
  Object.defineProperty(Node.prototype, "nodeValue", {
    ...nv,
    set(v) {
      inc("nodeValue_set");
      nv.set.call(this, v);
    },
  });
  // wasm の import のうち一括生成の JS 関数だけを数える（名前は wasm-bindgen が付ける）。
  const wrap = (imports) => {
    for (const mod of Object.values(imports ?? {})) {
      if (typeof mod !== "object" || mod === null) continue;
      for (const name of Object.keys(mod)) {
        const m = /fw_?(build_?rows|noop_?args|last_?rows|clear_?last)/i.exec(name);
        if (typeof mod[name] !== "function" || !m) continue;
        const fn = mod[name];
        const key = `import_${m[1].replace("_", "").toLowerCase()}`;
        mod[name] = function (...a) {
          inc(key);
          return fn.apply(this, a);
        };
      }
    }
    return imports;
  };
  const inst = WebAssembly.instantiate;
  WebAssembly.instantiate = (src, imports) => inst.call(WebAssembly, src, wrap(imports));
  const stream = WebAssembly.instantiateStreaming;
  if (stream) WebAssembly.instantiateStreaming = (src, imports) => stream.call(WebAssembly, src, wrap(imports));
}

async function main() {
  const dist = process.argv[2];
  if (!dist) throw new Error("usage: amp-counts.mjs <dist>");
  const { chromium } = createRequire(new URL("../csr/", import.meta.url))("playwright-core");
  const server = await startStaticServer(dist);
  let browser;
  try {
    browser = await chromium.launch({ executablePath: resolveChromiumPath(), headless: true, args: ["--no-sandbox", "--disable-dev-shm-usage"] });
    const page = await browser.newPage();
    await page.addInitScript(pageInit);
    await page.goto(`http://127.0.0.1:${server.address().port}/index.html`, { waitUntil: "load" });
    await page.waitForFunction(() => typeof window.__bench === "object");
    for (let i = 0; i < 3; i += 1) {
      await settleOp(page, "create");
      await settleOp(page, "clear");
    }
    await page.evaluate(() => {
      for (const k of Object.keys(window.__cnt)) delete window.__cnt[k];
      window.__counting = true;
    });
    await settleOp(page, "create");
    const counts = await page.evaluate(() => {
      window.__counting = false;
      return { ...window.__cnt, rows: document.querySelectorAll("#bench-table tbody tr").length };
    });
    const sorted = Object.fromEntries(Object.entries(counts).sort(([a], [b]) => a.localeCompare(b)));
    process.stdout.write(`${JSON.stringify(sorted)}\n`);
  } finally {
    await browser?.close();
    await new Promise((r) => server.close(r));
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((e) => {
    console.error(`[create-amp-counts] ${e.message ?? e}`);
    process.exitCode = 1;
  });
}
