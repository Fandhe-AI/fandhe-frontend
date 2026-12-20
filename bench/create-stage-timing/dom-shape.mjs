#!/usr/bin/env node
// create 後の #bench-table の形（ノード数・コメント・属性・テキストノードの分け方）を決定的な JSON で出す（#4530）。
//
//   node bench/create-stage-timing/dom-shape.mjs <dist> [--out file]      形を出す（BENCH_CHROMIUM が要る）
//   node bench/create-stage-timing/dom-shape.mjs --diff <a.json> <b.json> 2 つの形の差を出す（0 = 同じ、1 = 違う）
import { createRequire } from "node:module";
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { resolveChromiumPath, settleOp, startStaticServer } from "../csr/lib/harness.mjs";

/** 木 `{k:"e"|"t"|"c", n?, a?, v?, c?}` から形の要約を出す純関数（k: 要素・テキスト・コメント）。 */
export function summarizeShape(tree) {
  const count = { element: 0, text: 0, comment: 0, whitespace_only_text: 0 };
  const tags = {};
  const attrSets = {};
  const childKinds = {};
  const walk = (n) => {
    if (n.k === "t") {
      count.text += 1;
      if (/^\s*$/.test(n.v ?? "") && (n.v ?? "") !== "") count.whitespace_only_text += 1;
      return;
    }
    if (n.k === "c") {
      count.comment += 1;
      return;
    }
    count.element += 1;
    tags[n.n] = (tags[n.n] ?? 0) + 1;
    const key = `${n.n}[${(n.a ?? []).slice().sort().join(",")}]`;
    attrSets[key] = (attrSets[key] ?? 0) + 1;
    const kinds = (n.c ?? []).map((c) => c.k).join("").replace(/(.)\1+/g, (m, ch) => `${ch}*${m.length}`);
    const ck = `${n.n}:${kinds}`;
    childKinds[ck] = (childKinds[ck] ?? 0) + 1;
    for (const c of n.c ?? []) walk(c);
  };
  walk(tree);
  return { count, tags, attr_sets: attrSets, child_kinds: childKinds, root_attrs: (tree.a ?? []).slice().sort() };
}

/** 2 つの要約の差（キーごと）。同じなら空配列。 */
export function diffShape(a, b) {
  const out = [];
  const cmp = (path, x, y) => {
    if (typeof x === "object" && x !== null && typeof y === "object" && y !== null) {
      for (const k of new Set([...Object.keys(x), ...Object.keys(y)])) cmp(`${path}.${k}`, x[k], y[k]);
    } else if (JSON.stringify(x) !== JSON.stringify(y)) out.push(`${path}: ${JSON.stringify(x)} != ${JSON.stringify(y)}`);
  };
  cmp("$", a, b);
  return out;
}

function inPageTree() {
  const ser = (n) => {
    if (n.nodeType === 3) return { k: "t", v: n.nodeValue.length > 0 && /^\s*$/.test(n.nodeValue) ? n.nodeValue : n.nodeValue === "" ? "" : "x" };
    if (n.nodeType === 8) return { k: "c" };
    return { k: "e", n: n.localName, a: n.getAttributeNames(), c: [...n.childNodes].map(ser) };
  };
  return ser(document.getElementById("bench-table"));
}

async function main() {
  const [first, ...rest] = process.argv.slice(2);
  if (first === "--diff") {
    const d = diffShape(JSON.parse(readFileSync(rest[0], "utf8")), JSON.parse(readFileSync(rest[1], "utf8")));
    console.log(d.length === 0 ? "same" : d.join("\n"));
    process.exitCode = d.length === 0 ? 0 : 1;
    return;
  }
  if (!first) throw new Error("usage: dom-shape.mjs <dist> [--out file] | --diff a b");
  const outIdx = rest.indexOf("--out");
  const { chromium } = createRequire(new URL("../csr/", import.meta.url))("playwright-core");
  const server = await startStaticServer(first);
  // 探索・起動の失敗でもサーバーを閉じてプロセスを終わらせるため、try の内側で起動する。
  let browser;
  try {
    browser = await chromium.launch({ executablePath: resolveChromiumPath(), headless: true, args: ["--no-sandbox", "--disable-dev-shm-usage"] });
    const page = await browser.newPage();
    // マーク入りの構成も形を採れるように、何もしない `__fwStage` を置く。
    await page.addInitScript(() => {
      window.__fwStage = { mark() {} };
    });
    await page.goto(`http://127.0.0.1:${server.address().port}/index.html`, { waitUntil: "load" });
    await page.waitForFunction(() => typeof window.__bench === "object");
    await settleOp(page, "clear");
    await settleOp(page, "create");
    const tree = await page.evaluate(inPageTree);
    const rows = await page.evaluate(() => document.querySelectorAll("#bench-table tbody tr").length);
    const summary = { rows, ...summarizeShape(tree) };
    const text = `${JSON.stringify(summary, null, 2)}\n`;
    if (outIdx >= 0) writeFileSync(rest[outIdx + 1], text);
    else process.stdout.write(text);
  } finally {
    await browser?.close();
    await new Promise((r) => server.close(r));
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((e) => {
    console.error(`[create-dom-shape] ${e.message ?? e}`);
    process.exitCode = 1;
  });
}
