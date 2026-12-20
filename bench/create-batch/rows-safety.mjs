#!/usr/bin/env node
// 一括生成の安全面を実際の Chrome で確かめる（#4582）。時間は測らない。
//
//   BENCH_CHROMIUM=<chrome> node bench/create-batch/rows-safety.mjs <rows-spike.sh safety の出力ディレクトリ> [--batched <構成>,...]
//
// --batched は、すべての構成が一括で作る版どうしを比べるときに使う（#4594。先頭が基準）。省略時は #4582 の 3 構成。
// - 構成（main・split・inert）ごとに同じ手順を流し、各手順の DOM が期待値と一致し、構成どうしで DOM・エラー・書き込み件数が一致することを確かめる
// - 複製したノードを壊して束縛点の型違い・欠落を起こし、一覧が空になって次の更新で復旧することを確かめる
// - 終了コード: 0 = すべて合格、1 = 不合格
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { resolveChromiumPath, startStaticServer } from "../csr/lib/harness.mjs";
import { listAssets } from "./rows-sizes.mjs";
import { FAULTS, SCENARIO } from "./safety/cases.mjs";
import { installPage } from "./safety/page.mjs";

const ci = process.argv.indexOf("--batched");
const BATCHED = ci > 0 ? (process.argv[ci + 1] ?? "").split(",").filter(Boolean) : null;
const CONFIGS = BATCHED ?? ["main", "split", "inert"];
/** 一括の JS が配布物に入る構成。 */
const hasSnippet = (name) => BATCHED !== null || name !== "main";
/** 一括の JS が実際に呼ばれる構成。 */
const isBatched = (name) => BATCHED !== null || name === "split";
const TEXT = 0;

/** 一括の関数を包み、呼び出しごとの行数を記録する。`window.__rowsShort` が真なら戻り値を 1 個減らす。 */
export function wrapSnippet(body) {
  const out = body.replace(/export\s*\{\s*([\w$]+) as fw_build_rows\s*\};?/, "const __orig = $1;");
  assert.notEqual(out, body, "snippet export not found");
  return `${out}
export function fw_build_rows(proto, plan, text, ends, fragment) {
  const nodes = __orig(proto, plan, text, ends, fragment);
  window.__batchRows.push(ends.length / plan[0]);
  // 配列でも、prototype の無い object（#4594 の案 B）でも、個数だけを 1 減らす。
  if (window.__rowsShort) {
    const n = nodes.length;
    nodes.length = n - 1;
    window.__rowsShortened = nodes.length === n - 1;
  }
  return nodes;
}
`;
}

const snippetOf = (dir) => listAssets(dir).find((f) => f.startsWith("snippets/"));

/** snippet を直接呼び、正しい入力だけが通り、壊れた入力は固定文言で投げることを確かめる。 */
async function checkSnippet(page, path) {
  const results = await page.evaluate(async (url) => {
    const { fw_build_rows: build } = await import(url);
    const proto = document.createElement("tr");
    for (let i = 0; i < 2; i += 1) proto.appendChild(document.createElement("td")).append(" ");
    const plan = [2, 1, 0, 2, 0, 0, 2, 1, 1, 0];
    const good = { proto, plan, text: "a𠮷b", ends: [1, 4] };
    const cases = {
      good: {},
      // Rust は文字の途中を指す終端を作らない。JS は確かめず、分かれた文字がそのまま入るだけ。
      mid_surrogate: { ends: [2, 4] },
      unset: { text: "a𠮷", ends: [4294967295, 3] },
      no_bindings: { plan: [0] },
      ends_not_multiple: { ends: [1, 4, 4] },
      proto_is_text: { proto: document.createTextNode("x") },
      path_out_of_range: { plan: [2, 1, 0, 2, 5, 0, 2, 1, 1, 0] },
      sibling_out_of_range: { plan: [2, 1, 0, 2, 0, 0, 2, 7, 1, 0] },
      plan_too_short: { plan: [2, 1, 0, 2, 0, 0] },
      plan_too_long: { plan: [2, 1, 0, 2, 0, 0, 2, 1, 1, 0, 0] },
      binding_is_element: { plan: [2, 1, 0, 1, 0, 2, 1, 1, 0] },
      end_goes_back: { ends: [4, 1] },
      end_past_text: { ends: [1, 9] },
      text_left_over: { ends: [1, 2] },
    };
    const out = {};
    for (const [name, over] of Object.entries(cases)) {
      const c = { ...good, ...over };
      const fragment = document.createDocumentFragment();
      try {
        const nodes = build(c.proto, new Uint32Array(c.plan), c.text, new Uint32Array(c.ends), fragment);
        out[name] = `ok:${nodes.length}:${[...fragment.firstChild.childNodes].map((n) => n.textContent).join("|")}`;
      } catch (e) {
        out[name] = e.message;
      }
    }
    return out;
  }, `/${path}`);
  const { good, unset, mid_surrogate, ...bad } = results;
  assert.equal(good, "ok:3:a|𠮷b");
  assert.equal(unset, "ok:3: |a𠮷", "値を書かない束縛は雛形の文字のまま");
  assert.equal(mid_surrogate, "ok:3:a\ud842|\udfb7b");
  for (const [name, message] of Object.entries(bad)) assert.match(message, /^rows: [a-z ]+$/, `snippet ${name}`);
  return Object.keys(bad).length;
}

async function runConfig(browser, root, name) {
  const dir = join(root, name);
  const snippet = snippetOf(dir);
  assert.equal(snippet !== undefined, hasSnippet(name), `${name}: snippet presence`);
  if (snippet) {
    const src = readFileSync(join(dir, snippet), "utf8");
    assert.doesNotMatch(src, /HTML|setAttribute|\beval\b|\bFunction\b|\bdocument\b|\bwindow\b|\bimport\b/, `${name}: snippet uses a forbidden API`);
  }
  const server = await startStaticServer(dir);
  const page = await browser.newPage();
  const problems = [];
  page.on("dialog", (d) => {
    problems.push(`dialog ${d.type()}`);
    d.dismiss();
  });
  page.on("pageerror", (e) => problems.push(`pageerror ${e.message}`));
  try {
    if (snippet) {
      await page.route(`**/${snippet}`, (route) =>
        route.fulfill({ contentType: "text/javascript", body: wrapSnippet(readFileSync(join(dir, snippet), "utf8")) }),
      );
    }
    await page.addInitScript(installPage);
    await page.goto(`http://127.0.0.1:${server.address().port}/index.html`, { waitUntil: "load" });
    await page.waitForFunction(() => typeof window.__safetySet === "function");

    const steps = [];
    for (const step of SCENARIO) {
      const r = await page.evaluate((s) => window.__step(s), step);
      const label = `${name}: ${step.name}`;
      assert.equal(r.error === null, !step.fails, `${label}: error=${r.error}`);
      assert.equal(r.actual, r.expected, `${label}: DOM differs from the expected tree`);
      // 同じ値をもう一度流しても書かない（一括で作った行の前回値が正しいことの確認）。
      if (step.region === TEXT && !step.fails) assert.deepEqual(r.again, {}, `${label}: rewrote unchanged values`);
      const batched = isBatched(name) ? (step.batch ?? []) : [];
      assert.deepEqual(r.batchRows, batched, `${label}: batched rows`);
      steps.push({ name: step.name, actual: r.actual, error: r.error, writes: r.writes, again: r.again });
    }
    for (const fault of FAULTS) {
      const r = await page.evaluate((f) => window.__fault(f), fault);
      const label = `${name}: fault ${fault.name}`;
      const hit = !fault.batchOnly || isBatched(name);
      assert.equal(r.error !== null, hit, `${label}: error=${r.error}`);
      if (hit) assert.equal(r.left, 0, `${label}: the list must be empty after a failure`);
      // JS の中で落ちたのではなく、個数の足りない戻り値が Rust へ渡ってから止まったこと。
      if (hit && fault.kind === "short") assert.equal(r.shortened, true, `${label}: the short result did not reach Rust`);
      assert.equal(r.recovered, r.expected, `${label}: did not recover`);
      if (!fault.batchOnly) steps.push({ name: label.slice(name.length), error: r.error, left: r.left, recovered: r.recovered });
    }
    const snippetCases = snippet ? await checkSnippet(page, snippet) : 0;
    await page.waitForTimeout(300);
    assert.equal(await page.evaluate(() => window.__pwned), undefined, `${name}: a payload ran`);
    assert.deepEqual(problems, [], `${name}: dialog or page error`);
    // 番兵の確認: 同じペイロードを HTML として入れたときは検知できる。
    await page.evaluate(() => window.__positiveControl());
    await page.waitForFunction(() => window.__pwned === 1, null, { timeout: 5000 });
    return { steps, snippetCases };
  } finally {
    await page.close();
    await new Promise((r) => server.close(r));
  }
}

async function main() {
  const root = process.argv[2];
  if (!root || CONFIGS.length === 0) throw new Error("usage: rows-safety.mjs <dir> [--batched <config>,...]");
  const { chromium } = createRequire(new URL("../csr/", import.meta.url))("playwright-core");
  const browser = await chromium.launch({ executablePath: resolveChromiumPath(), headless: true, args: ["--no-sandbox", "--disable-dev-shm-usage"] });
  try {
    // 1 つの失敗でブラウザを先に閉じないよう、全構成の後始末を待つ。
    const settled = await Promise.allSettled(CONFIGS.map((c) => runConfig(browser, root, c)));
    const failed = settled.filter((r) => r.status === "rejected");
    if (failed.length > 0) throw new Error(failed.map((r) => r.reason.message).join("\n"));
    const results = settled.map((r) => r.value);
    for (const [i, c] of CONFIGS.entries()) {
      if (i > 0) assert.deepEqual(results[i].steps, results[0].steps, `${c} differs from ${CONFIGS[0]}`);
      console.log(`ok: ${c} (${SCENARIO.length} steps, ${FAULTS.length} faults, ${results[i].snippetCases} bad snippet inputs)`);
    }
    console.log(`chromium ${browser.version()}`);
  } finally {
    await browser.close();
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((e) => {
    console.error(`[rows-safety] ${e.message ?? e}`);
    process.exitCode = 1;
  });
}
