#!/usr/bin/env node
// ビルド直後の決定的な確認（#4593）。時間は測らない。
//
//   BENCH_CHROMIUM=<chrome> node bench/batch-dist-effect/check.mjs <variants.sh build の出力ディレクトリ> [--configs batch,rowwise]
//
// 構成ごとに実際の Chrome で次を確かめ、構成どうしの結果が一致することも確かめる。終了コード 0 = 合格、1 = 不合格。
// - 一括の経路: batch は create・side の fill で 1 回以上通り、rowwise は 0 回（引き継いだ行は両方とも 0 回）
// - DOM: create 後の #bench-table、fill 後の #side、再作成後の引き継ぎページが、構成どうしで同じ（値を含む全木の sha256）
// - 配線: #bench-table の中・#side の中の data-action 要素への実クリックで状態が変わる
// - ハイドレーション: hydrated.html は 1,000 行、#side の両方を作り直さず引き継ぐ（ノードの同一性）
// - 既定エスケープ: ラベルは文字として入り、script・img・svg が増えない
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { resolveChromiumPath, startStaticServer } from "../csr/lib/harness.mjs";
import { listAssets } from "../create-batch/rows-sizes.mjs";

const SCRIPT = "<script>alert(1)</script>";

/** 一括の関数を包み、呼び出しごとの行数を window.__batchRows へ記録する（確認専用。計測のビルドは触らない）。 */
export function wrapSnippet(body) {
  const out = body.replace(/export\s*\{\s*([\w$]+) as fw_build_rows\s*\};?/, "const __orig = $1;");
  assert.notEqual(out, body, "snippet export not found");
  return `${out}
export function fw_build_rows(proto, plan, text, ends, fragment) {
  const nodes = __orig(proto, plan, text, ends, fragment);
  window.__batchRows.push(ends.length / plan[0]);
  return nodes;
}
`;
}

/** ページ内: id の要素の全木（タグ・属性・テキストノードの分け方と値）を 1 本の文字列にする。 */
function inPageTree(id) {
  const ser = (n) => {
    if (n.nodeType === 3) return JSON.stringify(n.nodeValue);
    if (n.nodeType === 8) return `<!--${n.nodeValue}-->`;
    const attrs = n.getAttributeNames().sort().map((a) => `${a}=${JSON.stringify(n.getAttribute(a))}`).join(" ");
    return `<${n.localName} ${attrs}>${[...n.childNodes].map(ser).join(",")}</${n.localName}>`;
  };
  return ser(document.getElementById(id));
}

const sha = (s) => createHash("sha256").update(s).digest("hex");

async function checkConfig(browser, root, name) {
  const dir = join(root, name);
  const snippet = listAssets(dir).find((f) => f.startsWith("snippets/"));
  assert.ok(snippet, `${name}: snippets/ is missing`);
  const server = await startStaticServer(dir);
  const port = server.address().port;
  const problems = [];
  const open = async (path) => {
    const page = await browser.newPage();
    page.on("dialog", (d) => {
      problems.push(`dialog ${d.type()}`);
      d.dismiss();
    });
    page.on("pageerror", (e) => problems.push(`pageerror ${e.message}`));
    page.on("console", (m) => m.type() === "error" && problems.push(`console ${m.text()}`));
    await page.route(`**/${snippet}`, (route) => route.fulfill({ contentType: "text/javascript", body: wrapSnippet(readFileSync(join(dir, snippet), "utf8")) }));
    await page.addInitScript(() => {
      window.__batchRows = [];
    });
    await page.goto(`http://127.0.0.1:${port}/${path}`, { waitUntil: "load" });
    await page.waitForFunction(() => typeof window.__bench === "object" && typeof window.__bench.create === "function");
    return page;
  };
  const rows = (page) => page.evaluate(() => document.querySelectorAll("#bench-table tbody tr").length);
  const tree = async (page, id) => sha(await page.evaluate(inPageTree, id));
  const calls = (page) => page.evaluate(() => window.__batchRows.length);
  const bench = (page, op) => page.evaluate((o) => window.__bench[o](), op);
  /** table の中に data-action つきの要素を置いてクリックする（`#bench-table` のルート委譲が実クリックで動くことの確認）。 */
  const clickInTable = (page, action) =>
    page.evaluate((a) => {
      const table = document.getElementById("bench-table");
      const cap = document.createElement("caption");
      const b = document.createElement("button");
      b.dataset.action = a;
      cap.append(b);
      table.append(cap);
      b.click();
      cap.remove();
    }, action);
  const clickSide = (page, action) => page.evaluate((a) => document.querySelector(`#side [data-action="${a}"]`).click(), action);
  const r = { name, problems };
  try {
    // 1) 空の一覧へ mount（index.html）
    const a = await open("index.html");
    const adopted = await a.evaluate(() => window.__bench.adopted());
    assert.deepEqual(adopted, { main: false, side: true }, `${name}: index.html adoption`);
    const scriptsBefore = await a.evaluate(() => document.scripts.length);
    assert.equal(await calls(a), 0, `${name}: batch ran before any create`);
    await bench(a, "create");
    assert.equal(await rows(a), 1000, `${name}: rows after create`);
    r.create_calls = await calls(a);
    r.tree_create = await tree(a, "bench-table");
    const esc = await a.evaluate(() => ({
      label: document.querySelectorAll("#bench-table tbody tr")[500].children[1].textContent,
      injected: document.querySelector("#bench-table script, #bench-table img, #bench-table svg, #side script, #side img, #side svg") !== null,
      scripts: document.scripts.length,
    }));
    assert.ok(esc.label.includes(SCRIPT), `${name}: label is not text`);
    assert.equal(esc.injected, false, `${name}: an element was injected`);
    assert.equal(esc.scripts, scriptsBefore, `${name}: script count changed`);
    await bench(a, "update");
    assert.equal(await a.evaluate(() => [...document.querySelectorAll("#bench-table tbody tr")].filter((t) => t.children[1].textContent.endsWith(" !!!")).length), 100, `${name}: update`);
    await clickInTable(a, "clear");
    assert.equal(await rows(a), 0, `${name}: click in #bench-table did not clear (wire_events)`);
    // 2) #side（hydrate 済み）のクリック。fill は連続する 5 行の新規行（テキストだけの feed は一括の対象）。
    const sideBefore = await calls(a);
    await clickSide(a, "fill");
    assert.equal(await a.evaluate(() => document.querySelectorAll("#feed li").length), 8, `${name}: fill`);
    assert.equal(await a.evaluate(() => document.querySelectorAll("#links a").length), 8, `${name}: fill links`);
    assert.equal(await a.evaluate(() => document.querySelector("#count p").textContent), "8", `${name}: count`);
    r.fill_calls = (await calls(a)) - sideBefore;
    r.tree_side = await tree(a, "side");
    assert.equal(await a.evaluate(() => document.querySelectorAll("#side script, #side img, #side svg").length), 0, `${name}: side injected`);
    assert.equal(await a.evaluate(() => [...document.querySelectorAll("#links a")].every((x) => x.getAttribute("href").startsWith("/docs/"))), true, `${name}: href`);
    await clickSide(a, "clear");
    assert.equal(await a.evaluate(() => document.querySelectorAll("#feed li, #links a").length), 0, `${name}: side clear`);
    await a.close();

    // 3) SSR 済みの 1,000 行を引き継ぐ（hydrated.html）
    const h = await open("hydrated.html");
    assert.deepEqual(await h.evaluate(() => window.__bench.adopted()), { main: true, side: true }, `${name}: hydrated.html adoption`);
    assert.equal(await rows(h), 1000, `${name}: hydrated rows`);
    assert.equal(await calls(h), 0, `${name}: batch ran while adopting`);
    r.tree_hydrated = await tree(h, "bench-table");
    await bench(h, "update");
    assert.equal(await h.evaluate(() => [...document.querySelectorAll("#bench-table tbody tr")].filter((t) => t.children[1].textContent.endsWith(" !!!")).length), 100, `${name}: hydrated update`);
    await bench(h, "reset");
    assert.equal(await tree(h, "bench-table"), r.tree_hydrated, `${name}: reset did not restore the adopted DOM`);
    assert.equal(await calls(h), 0, `${name}: batch ran on reset/update of adopted rows`);
    assert.deepEqual(await h.evaluate(() => window.__bench.adopted()), { main: true, side: true }, `${name}: the adopted rows were replaced`);
    // 引き継いだ行へ重ねて起きる更新（clear → create）。create は一括の対象。
    await bench(h, "clear");
    assert.equal(await rows(h), 0, `${name}: hydrated clear`);
    await bench(h, "create");
    assert.equal(await rows(h), 1000, `${name}: hydrated recreate`);
    r.hydrated_recreate_calls = await calls(h);
    r.tree_recreated = await tree(h, "bench-table");
    await h.close();
    await new Promise((res) => setTimeout(res, 200));
    assert.deepEqual(problems, [], `${name}: dialog or page error`);
  } finally {
    await new Promise((res) => server.close(res));
  }
  return r;
}

/** 構成ごとの結果を突き合わせる。問題の一覧を返す（無ければ空）。 */
export function compare(results) {
  const out = [];
  const [first, ...rest] = results;
  for (const r of rest) {
    for (const k of ["tree_create", "tree_side", "tree_hydrated", "tree_recreated"]) {
      if (r[k] !== first[k]) out.push(`${k}: ${r.name} differs from ${first.name}`);
    }
  }
  for (const r of results) {
    const batched = r.name !== "rowwise";
    const want = (n) => (batched ? n >= 1 : n === 0);
    for (const k of ["create_calls", "fill_calls", "hydrated_recreate_calls"]) {
      if (!want(r[k])) out.push(`${k}: ${r.name} ran the batch ${r[k]} times`);
    }
  }
  return out;
}

async function main() {
  const root = process.argv[2];
  const ci = process.argv.indexOf("--configs");
  const configs = (ci > 0 ? process.argv[ci + 1] : "batch,rowwise").split(",");
  if (!root) throw new Error("usage: check.mjs <dir> [--configs batch,rowwise]");
  const { chromium } = createRequire(new URL("../csr/", import.meta.url))("playwright-core");
  const browser = await chromium.launch({ executablePath: resolveChromiumPath(), headless: true, args: ["--no-sandbox", "--disable-dev-shm-usage"] });
  try {
    const results = [];
    for (const c of configs) results.push(await checkConfig(browser, root, c));
    for (const r of results) console.log(JSON.stringify(r));
    const problems = compare(results);
    if (problems.length > 0) throw new Error(problems.join("; "));
    console.log(`ok: ${configs.join(", ")} (chromium ${browser.version()})`);
  } finally {
    await browser.close();
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((e) => {
    console.error(`[check] ${e.message ?? e}`);
    process.exitCode = 1;
  });
}
