#!/usr/bin/env node
// CSR の create/update/clear を段階別に測るランナー（#4366、診断用。手順は README.md）。
//
//   node bench/stage-timing/run.mjs --mode plain|marks|full --dist <dir> [--reps 100] [--out <file>]
//
// plain: 区間マークなしの base ビルドで op_ms だけを測る（負荷の基準）。
// marks: timed ビルドの区間マークだけを記録する（import は包まない）。
// full : marks に加え、wasm の全 import を包んで区間 × 分類の時間と回数を記録する。
//
// 計測ページは COOP/COEP を付けて cross-origin isolated にし、performance.now() を約 5 µs 刻みにする。
// 区間マーク `__fwStage.mark` はこのランナーが定義する。run_csr.mjs の `__benchMeasure` とは触らない別計測点。
import { createRequire } from "node:module";
import { existsSync, appendFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  readMeta,
  resolveChromiumPath,
  settleOp,
  startStaticServer,
  validate,
  warmup,
} from "../csr/lib/harness.mjs";
import { CATEGORIES as LEGACY_CATEGORIES, IGNORED as LEGACY_IGNORED, RULES as LEGACY_RULES, baseName } from "./classify.mjs";
import * as owned from "../owned-stage-timing/profile.mjs";
import * as clear from "../clear-stage-timing/profile.mjs";
import * as create from "../create-stage-timing/profile.mjs";
import * as createBatch from "../create-stage-timing/batch-profile.mjs";
import * as update from "../update-stage-timing/profile.mjs";

// playwright-core は bench/csr の node_modules（npm ci --ignore-scripts 済み）から解決する。
const { chromium } = createRequire(new URL("../csr/", import.meta.url))("playwright-core");

export const LEGACY_SECTIONS = [
  "entry",
  "rows",
  "tree",
  "store_rows",
  "lookup",
  "prep_old",
  "prep_new",
  "ops",
  "parent_attrs",
  "cache",
  "old_drop",
  "compose",
  "commit",
  "exit",
];

/** `--profile owned` は新 API 用（bench/owned-stage-timing/profile.mjs）。既定は旧 API の表。 */
const PROFILES = {
  legacy: { sections: LEGACY_SECTIONS, categories: LEGACY_CATEGORIES, rules: LEGACY_RULES, ignored: LEGACY_IGNORED, timedMark: "+spike-timed" },
  owned: { sections: owned.SECTIONS, categories: owned.CATEGORIES, rules: owned.RULES, ignored: owned.IGNORED, timedMark: "+spike-owned-timed" },
  // clear の内訳（bench/clear-stage-timing）。fandhe と vanilla は区間表が違うので別名にする。
  clear: { sections: clear.SECTIONS, categories: clear.CATEGORIES, rules: clear.RULES, ignored: clear.IGNORED, timedMark: clear.TIMED_MARK },
  "vanilla-clear": { sections: clear.VANILLA_SECTIONS, categories: clear.CATEGORIES, rules: clear.RULES, ignored: clear.IGNORED, timedMark: clear.VANILLA_TIMED_MARK },
  // create の内訳（bench/create-stage-timing）。
  create: { sections: create.SECTIONS, categories: create.CATEGORIES, rules: create.RULES, ignored: create.IGNORED, timedMark: create.TIMED_MARK },
  // 行の一括生成の経路（#4591）。vanilla 側は `vanilla-create` を使う。
  "create-batch": { sections: createBatch.BATCH_SECTIONS, categories: createBatch.CATEGORIES, rules: createBatch.RULES, ignored: createBatch.IGNORED, timedMark: createBatch.BATCH_TIMED_MARK },
  "vanilla-create": { sections: create.VANILLA_SECTIONS, categories: create.CATEGORIES, rules: create.RULES, ignored: create.IGNORED, timedMark: create.VANILLA_TIMED_MARK },
  // update の Rust のみの部分の内訳（bench/update-stage-timing）。
  update: { sections: update.SECTIONS, categories: update.CATEGORIES, rules: update.RULES, ignored: update.IGNORED, timedMark: update.TIMED_MARK },
};

function parseArgs(argv) {
  const out = { reps: 100, mode: null, dist: null, out: null, profile: "legacy" };
  for (let i = 0; i < argv.length; i += 2) {
    const k = argv[i];
    const v = argv[i + 1];
    if (v === undefined) throw new Error(`missing value for ${k}`);
    if (k === "--mode") out.mode = v;
    else if (k === "--dist") out.dist = v;
    else if (k === "--reps") out.reps = Number.parseInt(v, 10);
    else if (k === "--out") out.out = v;
    else if (k === "--profile") out.profile = v;
    else throw new Error(`unknown argument: ${k}`);
  }
  if (!["plain", "marks", "full"].includes(out.mode)) throw new Error("--mode must be plain|marks|full");
  if (!Object.hasOwn(PROFILES, out.profile)) throw new Error("--profile must be legacy|owned|clear|vanilla-clear|create|create-batch|vanilla-create|update");
  if (!out.dist) throw new Error("--dist is required");
  if (!Number.isInteger(out.reps) || out.reps < 1) throw new Error("--reps must be a positive integer");
  return out;
}

// ページ内の初期化スクリプト（addInitScript）。mode が marks/full のとき __fwStage と計測関数を定義する。
function pageInit({ mode, sections, categories, rules, baseNameSrc, ignoredNames }) {
  const NC = categories.length;
  const NS = sections.length;
  const S = {
    cur: -1,
    last: 0,
    t: new Float64Array(NS),
    ct: new Float64Array(NS * NC),
    cn: new Float64Array(NS * NC),
    unclassified: {},
  };
  window.__stageState = S;
  // call-x8 の構成が呼ぶ空の import（`__fwStage` とは別の名前空間。他の構成は参照しない）。
  window.__fwNoop = { noop() {}, noopStr() {} };
  if (mode !== "plain") {
    window.__fwStage = {
      mark(id) {
        const n = performance.now();
        if (S.cur >= 0) S.t[S.cur] += n - S.last;
        S.cur = id;
        S.last = n;
      },
    };
  }
  if (mode === "full") {
    const base = new Function("return " + baseNameSrc)();
    const ignored = new Set(ignoredNames);
    const classify = (name) => {
      const b = base(name);
      if (ignored.has(b)) return -1;
      for (let c = 0; c < NC; c += 1) {
        const list = rules[categories[c]];
        if (list && list.includes(b)) return c;
      }
      if (b.startsWith("__wbindgen_")) return categories.indexOf("boundary_internal");
      return categories.indexOf("unclassified");
    };
    const wrapImports = (imports) => {
      for (const ns of Object.keys(imports)) {
        const mod = imports[ns];
        if (typeof mod !== "object" || mod === null) continue;
        for (const name of Object.keys(mod)) {
          const fn = mod[name];
          if (typeof fn !== "function") continue;
          const cat = classify(name);
          if (cat < 0) continue;
          if (cat === categories.indexOf("unclassified")) S.unclassified[name] = 0;
          mod[name] = function () {
            const t0 = performance.now();
            const r = fn.apply(this, arguments);
            const t1 = performance.now();
            const cur = S.cur;
            if (cur >= 0) {
              S.ct[cur * NC + cat] += t1 - t0;
              S.cn[cur * NC + cat] += 1;
              if (cat === categories.indexOf("unclassified")) S.unclassified[name] += 1;
            }
            return r;
          };
        }
      }
      return imports;
    };
    window.__stageWrap = wrapImports;
    const inst = WebAssembly.instantiate;
    const instStream = WebAssembly.instantiateStreaming;
    WebAssembly.instantiate = function (src, imports) {
      return inst.call(this, src, imports ? wrapImports(imports) : imports);
    };
    if (instStream) {
      WebAssembly.instantiateStreaming = function (src, imports) {
        return instStream.call(this, src, imports ? wrapImports(imports) : imports);
      };
    }
  }
  window.__stageMeasure = async (op) => {
    const withMarks = typeof window.__fwStage === "object";
    S.t.fill(0);
    S.ct.fill(0);
    S.cn.fill(0);
    const t0 = performance.now();
    if (withMarks) {
      S.cur = 0;
      S.last = t0;
    }
    await window.__bench[op]();
    const t1 = performance.now();
    if (withMarks) {
      S.t[S.cur] += t1 - S.last;
      S.cur = -1;
    }
    void document.getElementById("bench-table").offsetHeight;
    const t2 = performance.now();
    return {
      op_ms: t1 - t0,
      layout_ms: t2 - t1,
      t: withMarks ? Array.from(S.t) : null,
      ct: withMarks && window.__stageWrap ? Array.from(S.ct) : null,
      cn: withMarks && window.__stageWrap ? Array.from(S.cn) : null,
    };
  };
}

// 較正（ページ内）。分解能・ラッパーの 1 回あたり負荷・per-call 計時の偏り。
async function calibrate(page) {
  return page.evaluate(() => {
    const N = 100000;
    // 1. 実効分解能
    const diffs = [];
    let prev = performance.now();
    for (let i = 0; i < N; i += 1) {
      const n = performance.now();
      if (n > prev) diffs.push(n - prev);
      prev = n;
    }
    diffs.sort((a, b) => a - b);
    const resolution = {
      crossOriginIsolated: self.crossOriginIsolated === true,
      positive_diffs: diffs.length,
      min_ms: diffs[0] ?? null,
      p50_ms: diffs[Math.floor(diffs.length / 2)] ?? null,
    };
    // 2. ラッパーの負荷（no-op の素呼び出しと、前後で performance.now() を読む呼び出し）
    const noop = () => {};
    let acc = 0;
    const wrapped = () => {
      const t0 = performance.now();
      noop();
      const t1 = performance.now();
      acc += t1 - t0;
    };
    let s = performance.now();
    for (let i = 0; i < N; i += 1) noop();
    const rawNs = ((performance.now() - s) / N) * 1e6;
    acc = 0;
    s = performance.now();
    for (let i = 0; i < N; i += 1) wrapped();
    const wrappedNs = ((performance.now() - s) / N) * 1e6;
    const wrapper = {
      raw_ns_per_call: rawNs,
      wrapped_ns_per_call: wrappedNs,
      outer_overhead_ns_per_call: wrappedNs - rawNs,
      inner_recorded_ns_per_call: (acc / N) * 1e6,
    };
    // 3. 偏り: createTextNode をまとめて計った値と、1 回ごとに計って合計した値
    const M = 10000;
    const bulkRuns = [];
    const perCallRuns = [];
    for (let r = 0; r < 5; r += 1) {
      s = performance.now();
      for (let i = 0; i < M; i += 1) document.createTextNode("x");
      bulkRuns.push(performance.now() - s);
      let sum = 0;
      for (let i = 0; i < M; i += 1) {
        const t0 = performance.now();
        document.createTextNode("x");
        sum += performance.now() - t0;
      }
      perCallRuns.push(sum);
    }
    const med = (a) => [...a].sort((x, y) => x - y)[Math.floor(a.length / 2)];
    const bias = {
      calls: M,
      bulk_ms_median: med(bulkRuns),
      per_call_sum_ms_median: med(perCallRuns),
      ratio_per_call_over_bulk: med(perCallRuns) / med(bulkRuns),
    };
    return { resolution, wrapper, bias };
  });
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const distDir = args.dist;
  if (!existsSync(join(distDir, "index.html"))) throw new Error("dist has no index.html (run spike.sh build)");
  const meta = readMeta(distDir);
  const server = await startStaticServer(distDir);
  let browser;
  try {
    const { port } = server.address();
    const chromiumPath = resolveChromiumPath();
    browser = await chromium.launch({
      executablePath: chromiumPath,
      headless: true,
      args: ["--no-sandbox", "--disable-dev-shm-usage"],
    });
    const profile = PROFILES[args.profile];
    const context = await browser.newContext();
    // 計測ページだけを cross-origin isolated にする（ハーネスの配信実装は変えない）。
    await context.route("**/*", async (route) => {
      const resp = await route.fetch();
      await route.fulfill({
        response: resp,
        headers: {
          ...resp.headers(),
          "cross-origin-opener-policy": "same-origin",
          "cross-origin-embedder-policy": "require-corp",
        },
      });
    });
    const page = await context.newPage();
    await page.addInitScript(pageInit, {
      mode: args.mode,
      sections: profile.sections,
      categories: profile.categories,
      rules: profile.rules,
      baseNameSrc: baseName.toString(),
      ignoredNames: [...profile.ignored],
    });
    await page.goto(`http://127.0.0.1:${port}/index.html`, { waitUntil: "load" });
    await page.waitForFunction(
      () =>
        typeof window.__bench === "object" &&
        typeof window.__bench.create === "function" &&
        typeof window.__bench.update === "function" &&
        typeof window.__bench.clear === "function",
    );
    const isolated = await page.evaluate(() => self.crossOriginIsolated === true);
    if (!isolated) throw new Error("page is not cross-origin isolated (COOP/COEP not applied)");
    const wantMarks = args.mode !== "plain";
    // マーク番号の意味は profile ごとに違うので、マーク入りビルドの印は profile と結び付けて照合する。
    const version = meta.version ?? "";
    const markProfile = Object.keys(PROFILES).find((p) => version.endsWith(PROFILES[p].timedMark)) ?? null;
    if (markProfile !== null && markProfile !== args.profile) {
      throw new Error(`build version ${meta.version} is a ${markProfile} timed build, but --profile is ${args.profile}`);
    }
    const hasMarks = markProfile !== null;
    if (wantMarks !== hasMarks) throw new Error(`mode ${args.mode} does not match build version ${meta.version}`);

    const { rowsOk, escapeOk } = await validate(page);
    await warmup(page, 5);
    const calibration = await calibrate(page);

    const ops = {};
    for (const [op, before] of [
      ["create", "clear"],
      ["update", "create"],
      ["clear", "create"],
    ]) {
      const series = { op_ms: [], layout_ms: [], t: [], ct: [], cn: [] };
      for (let i = 0; i < args.reps; i += 1) {
        await settleOp(page, before);
        const m = await page.evaluate((o) => window.__stageMeasure(o), op);
        series.op_ms.push(m.op_ms);
        series.layout_ms.push(m.layout_ms);
        if (m.t) series.t.push(m.t);
        if (m.ct) {
          series.ct.push(m.ct);
          series.cn.push(m.cn);
        }
      }
      // ct/cn は反復ごとの配列だと大きいため、区間 × 分類の合計だけを残す（t は反復ごとに保持）。
      const sum = (rows) =>
        rows.length === 0 ? null : rows[0].map((_, j) => rows.reduce((a, r) => a + r[j], 0));
      ops[op] = {
        op_ms: series.op_ms,
        layout_ms: series.layout_ms,
        t: series.t.length ? series.t : null,
        ct_sum: sum(series.ct),
        cn_sum: sum(series.cn),
      };
    }
    const unclassified = await page.evaluate(() => window.__stageState.unclassified);
    const result = {
      mode: args.mode,
      version: meta.version,
      reps: args.reps,
      profile: args.profile,
      sections: profile.sections,
      categories: profile.categories,
      ops,
      unclassified,
      calibration,
      rows_ok: rowsOk,
      escape_ok: escapeOk,
      notes: `chrome ${browser.version()} (${basename(chromiumPath)})`,
    };
    const line = JSON.stringify(result);
    if (args.out) appendFileSync(args.out, `${line}\n`);
    else console.log(line);
    if (!rowsOk || !escapeOk) {
      console.error("[stage-timing] validation failed (rows_ok/escape_ok)");
      process.exitCode = 1;
    }
  } finally {
    if (browser) await browser.close();
    await new Promise((resolve) => server.close(resolve));
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((err) => {
    console.error(`[stage-timing] ${err.message ?? err}`);
    process.exitCode = 1;
  });
}
