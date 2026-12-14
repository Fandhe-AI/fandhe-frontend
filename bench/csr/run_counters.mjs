#!/usr/bin/env node
// CSR 境界呼び出し数・割り当て数カウンタの実行スクリプト（bench/PROTOCOL.md §10、#4191）。
//
// 診断用。create/update/clear の 1 操作ごとに DOM API 呼び出し数（種類別）と、fandhe のみ Rust 側の
// 割り当て数を数えて 1 フレームワーク 1 行の JSON で出力する。時間は出力しない（カウンタ込みの時間は
// 信頼できないため）。fandhe は BENCH_ALLOC_COUNTER=1 bash bench/csr/fandhe/build.sh が作る
// dist/fandhe-counters/ を配信する。--stages で工程別の内訳も出す（PROTOCOL §10.6）。
import { chromium } from "playwright-core";
import { existsSync } from "node:fs";
import { join } from "node:path";
import { ALL_FRAMEWORKS, parseFrameworkCliArgs } from "./frameworks.mjs";
import {
  frameworkDistDir,
  readMeta,
  resolveChromiumPath,
  settleOp,
  startStaticServer,
  validate,
  warmup,
} from "./lib/harness.mjs";
import { CATEGORY_BY_KEY, domCountersInitScript } from "./lib/dom-counters.mjs";
import { summarize } from "./lib/counter-stats.mjs";
import { summarizeStages } from "./lib/stage-stats.mjs";

const REPS = 5;
// 配信 root の対応表（固定値のみ。外部入力からパスを組み立てない）。
// fandhe-legacy は旧 API の比較構成（#4378、`BENCH_FANDHE_API=legacy`）。工程別（--stages）は旧 API のビルドだけが持つ。
const COUNTER_DIST = { fandhe: "fandhe-counters", "fandhe-legacy": "fandhe-legacy-counters" };
const ALLOC_FIELDS = ["allocs", "deallocs", "reallocs", "bytes"];

async function waitBench(page) {
  await page.waitForFunction(
    () =>
      typeof window.__bench === "object" &&
      ["create", "update", "clear"].every((op) => typeof window.__bench[op] === "function"),
  );
}

// 1 回の計測窓。alloc は fandhe のみ（hasAlloc）。
async function measureWindow(page, op, hasAlloc) {
  return page.evaluate(
    async ({ op, hasAlloc }) => {
      const c = window.__benchCounters;
      const mod = hasAlloc ? await import(new URL("fandhe_bench.js", location.href).href) : null;
      if (mod) mod.bench_alloc_reset();
      c.reset();
      c.enable();
      await window.__bench[op]();
      c.disable();
      const snap = c.snapshot();
      const alloc = mod
        ? {
            allocs: mod.bench_alloc_allocs(),
            deallocs: mod.bench_alloc_deallocs(),
            reallocs: mod.bench_alloc_reallocs(),
            bytes: mod.bench_alloc_bytes(),
          }
        : null;
      return { dom: snap.dom, unwrapped: snap.unwrapped, alloc };
    },
    { op, hasAlloc },
  );
}

const OPS = ["create", "update", "clear"];

// 1 工程ぶんの計測窓（--stages、PROTOCOL §10.6）。工程名は Rust 側（bench_stage_name）が正。
async function measureStages(page, opIndex) {
  return page.evaluate(async (opIndex) => {
    const c = window.__benchCounters;
    const mod = await import(new URL("fandhe_bench.js", location.href).href);
    if (typeof mod.bench_stage_name !== "function") {
      throw new Error("stage counters exist only in the legacy-API build (BENCH_FANDHE_API=legacy)");
    }
    const names = [];
    for (let i = 0; ; i += 1) {
      const n = mod.bench_stage_name(opIndex, i);
      if (n === "") break;
      names.push(n);
    }
    const stages = {};
    for (let i = 0; i < names.length; i += 1) {
      mod.bench_alloc_reset();
      c.reset();
      c.enable();
      mod.bench_stage_run(opIndex, i);
      c.disable();
      stages[names[i]] = {
        dom: c.snapshot().dom,
        alloc: {
          allocs: mod.bench_alloc_allocs(),
          deallocs: mod.bench_alloc_deallocs(),
          reallocs: mod.bench_alloc_reallocs(),
          bytes: mod.bench_alloc_bytes(),
        },
      };
    }
    return stages;
  }, opIndex);
}

async function runFramework(browser, name, chromiumNote, withStages) {
  const isFandhe = name === "fandhe" || name === "fandhe-legacy";
  const distDir = isFandhe ? frameworkDistDir(COUNTER_DIST[name]) : frameworkDistDir(name);
  const buildEnv = name === "fandhe-legacy" ? "BENCH_FANDHE_API=legacy BENCH_ALLOC_COUNTER=1" : "BENCH_ALLOC_COUNTER=1";
  if (!existsSync(join(distDir, "index.html"))) {
    throw new Error(
      isFandhe
        ? `dist/${COUNTER_DIST[name]} not built — run: ${buildEnv} bash bench/csr/fandhe/build.sh`
        : `dist/${name} not built — run bench/csr/build.mjs`,
    );
  }
  const meta = readMeta(distDir);
  if (isFandhe && meta.alloc_counter !== "enabled") {
    throw new Error(
      `dist/${COUNTER_DIST[name]} is not an alloc-counter build — run: ${buildEnv} bash bench/csr/fandhe/build.sh`,
    );
  }
  const server = await startStaticServer(distDir);
  const { port } = server.address();
  const context = await browser.newContext();
  const page = await context.newPage();
  try {
    await page.addInitScript({ content: domCountersInitScript({ receiver: withStages }) });
    await page.goto(`http://127.0.0.1:${port}/index.html`, { waitUntil: "load" });
    await waitBench(page);
    const { rowsOk, escapeOk } = await validate(page);
    await warmup(page, 5);

    const before = { create: "clear", update: "create", clear: "create" };
    if (withStages) {
      const stagesOut = {};
      let unwrapped = [];
      for (const [opIndex, op] of OPS.entries()) {
        const reps = [];
        for (let i = 0; i < REPS; i += 1) {
          await settleOp(page, before[op]);
          const bulk = await measureWindow(page, op, isFandhe);
          unwrapped = bulk.unwrapped;
          let stages = null;
          if (isFandhe) {
            await settleOp(page, before[op]);
            stages = await measureStages(page, opIndex);
          }
          reps.push({ bulk: { dom: bulk.dom, alloc: bulk.alloc }, stages });
        }
        if (isFandhe) {
          stagesOut[op] = summarizeStages(reps, CATEGORY_BY_KEY);
        } else {
          const only = summarizeStages(
            reps.map((r) => ({ bulk: r.bulk, stages: { all: r.bulk } })),
            CATEGORY_BY_KEY,
          );
          stagesOut[op] = { bulk_classes: only.bulk_classes, bulk: only.bulk };
        }
      }
      return {
        framework: name,
        version: meta.version,
        mode: "csr-counters-stages",
        stages_schema_version: 2,
        reps: REPS,
        ...stagesOut,
        stage_sum_matches: isFandhe ? OPS.every((op) => stagesOut[op].stage_sum_matches) : null,
        unwrapped,
        rows_ok: rowsOk,
        escape_ok: escapeOk,
        notes: chromiumNote,
      };
    }
    const result = {};
    let unwrapped = [];
    for (const op of ["create", "update", "clear"]) {
      const snaps = [];
      for (let i = 0; i < REPS; i += 1) {
        await settleOp(page, before[op]);
        const s = await measureWindow(page, op, isFandhe);
        unwrapped = s.unwrapped;
        snaps.push({ dom: s.dom, alloc: s.alloc });
      }
      if (isFandhe && snaps.every((s) => s.alloc.allocs === 0)) {
        throw new Error(`${name}: ${op} allocs is 0 — the alloc counter instance may differ from the app's`);
      }
      result[op] = summarize(snaps, CATEGORY_BY_KEY);
    }
    const { create, update, clear } = result;
    return {
      framework: name,
      version: meta.version,
      mode: "csr-counters",
      counters_schema_version: 1,
      reps: REPS,
      create,
      update,
      clear,
      deterministic: [create, update, clear].every((r) => r.deterministic),
      unwrapped,
      rows_ok: rowsOk,
      escape_ok: escapeOk,
      notes: chromiumNote,
    };
  } finally {
    await context.close();
    await new Promise((resolve) => server.close(resolve));
  }
}

async function main() {
  const parsed = parseFrameworkCliArgs(process.argv.slice(2), [...ALL_FRAMEWORKS, "fandhe-legacy"], { extraFlags: ["--stages"] });
  if (parsed.error) {
    console.error(`[counters] ${parsed.error}`);
    process.exitCode = 1;
    return;
  }
  const targets = parsed.only ? [parsed.only] : ALL_FRAMEWORKS;
  const chromiumPath = resolveChromiumPath();
  const browser = await chromium.launch({
    executablePath: chromiumPath,
    headless: true,
    // 127.0.0.1 配信の自前ページのみを開くローカル専用ツールのため許容（run_csr.mjs と同じ）。
    args: ["--no-sandbox", "--disable-dev-shm-usage"],
  });
  const chromiumNote = `chromium ${chromiumPath} version ${browser.version()}`;
  let anyFailed = false;
  try {
    for (const name of targets) {
      try {
        const r = await runFramework(browser, name, chromiumNote, parsed.flags.has("--stages"));
        console.log(JSON.stringify(r));
        if (!r.rows_ok || !r.escape_ok || r.stage_sum_matches === false) anyFailed = true;
      } catch (err) {
        console.error(`[counters] ${name}: FAILED (${err.message ?? err})`);
        anyFailed = true;
      }
    }
  } finally {
    await browser.close();
  }
  if (anyFailed) process.exitCode = 1;
}

main().catch((err) => {
  console.error(err);
  process.exitCode = 1;
});
