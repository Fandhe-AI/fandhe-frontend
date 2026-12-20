#!/usr/bin/env node
// フレームワーク横断 CSR ベンチマークの実行ハーネス。
//
// bench/csr/dist/<name>/ を 127.0.0.1 の使い捨て HTTP サーバーで配信し、playwright-core が
// 起動するシステム chromium 上で create/update/clear の実行時間を計測する。
// --extra-ops を指定すると swap/remove/select も計測する（対応していないアプリへの指定は fail-closed）。
// それらを持つアプリには、指定の有無によらず計測前に追加の正当性検証（validateExtraOps）を走らせる。
//
// 計測境界（bench/PROTOCOL.md §2.2 参照）: 「__bench[op]() の完了（各アプリが flushSync/nextTick
// 等で DOM 反映まで保証する）+ offsetHeight 読み出しによる強制 layout flush」まで（__benchMeasure 参照）。
// ダブル rAF 境界は使わない（chromium の rAF は約 60Hz 固定で約 33ms の vsync 床が判別力を失わせる。
// この環境の snap 版 chromium は `--disable-frame-rate-limit` 等でも解除できないと実測済み）。
// paint は計測に含まない既知の限界である。
//
// op 時間（DOM 反映まで）と layout flush 時間の 2 区間に分け、op_ms/layout_ms/total_ms の 3 系列を
// 結果 JSON へ記録する。比較 KPI は total_ms（既存 create_ms/update_ms/clear_ms）。fandhe 改善
// イシュー群（#1371 配下）の追跡 KPI は op_ms（layout flush は全フレームワーク共通の床）。
//
// 計測前に「既定エスケープ経路のみで label が安全にテキスト挿入されているか」を検証し
// （XSS 回帰の代理指標）、fail-closed で不合格を検知する。
//
// `--reps <n>` で create/update/clear の反復数を変えられる（既定 25。結果 JSON の iters で確かめる）。
// `--clear-reps <n>` で、create・update の後に測る clear だけの反復数を変えられる（既定は --reps と同じ。--reps と違う値には --framework の指定が必須）。
//
// 統計（mean/p50/p95/min）は crates/xtask/src/bench_ssr.rs の percentile()（floor(p*(n-1)) 番目）と
// 同一アルゴリズムで揃える。
import { chromium } from "playwright-core";
import { existsSync } from "node:fs";
import { join } from "node:path";
import { ALL_FRAMEWORKS, EXPLICIT_FRAMEWORKS, parseFrameworkCliArgs } from "./frameworks.mjs";
import { extractRepsArg } from "./lib/reps-arg.mjs";
import {
  assertNoAllocCounter,
  callBench,
  frameworkDistDir,
  readMeta,
  resolveChromiumPath,
  settleOp,
  startStaticServer,
  statsFromDurations,
  validate,
  validateExtraOps,
  warmup,
} from "./lib/harness.mjs";

// --- ページ内計測ヘルパー ----------------------------------------------------

// 計測境界: __bench[op]() の完了（Promise を返すアプリは await で同期適用を
// 保証する）を待ってから、bench-table の offsetHeight を読み出して
// style/layout を強制 flush する（rAF を挟まないため、paint 完了までは
// 含まない）。
//
// イシュー #1377: 親トラッキング #1371 の区間プロファイル実測で、CSR total
// の最大要素は layout flush（create で約 10ms、全フレームワーク共通の床）
// であり、wasm 側の改善が効くのは op 部分（DOM 反映までの時間）のみと
// 判明したため、performance.now() を 3 点（開始前 t0 / __bench[op]() 完了
// 直後 t1 / offsetHeight 読み出し後 t2）で取り、op_ms（t1 - t0、DOM 反映
// まで）・layout_ms（t2 - t1、強制 layout flush）・total_ms（t2 - t0、
// 従来境界と同一・意味不変）の 3 区間へ分離する。この計測点はハーネス
// 共通ヘルパー（全フレームワーク一律）にのみ存在し、fandhe 専用の計測点・
// 分岐は作らない（公平性維持、bench/PROTOCOL.md §4 参照）。1 反復内では
// op_ms + layout_ms === total_ms が成り立つが、統計値（mean/p50/p95/min）は
// 系列ごとに独立集計するため percentile の加法性はない（bench/PROTOCOL.md
// §2.2 参照）。
async function installMeasureHelper(page) {
  await page.evaluate(() => {
    window.__benchMeasure = async (op) => {
      const t0 = performance.now();
      await window.__bench[op]();
      const t1 = performance.now();
      void document.getElementById("bench-table").offsetHeight;
      const t2 = performance.now();
      return { op_ms: t1 - t0, layout_ms: t2 - t1, total_ms: t2 - t0 };
    };
  });
}

// __benchMeasure の返り値（{op_ms, layout_ms, total_ms}）をそのまま返す。
// timedRuns 側で 3 系列に分けて収集する。
async function measureOnce(page, op) {
  return page.evaluate((o) => window.__benchMeasure(o), op);
}

// reps 回、op を計測する。before が指定された場合は計測前（未計測扱い）に
// 一度呼んで状態を整える（例: create 計測前に毎回 clear してから測る）。
// measureOnce が返す {op_ms, layout_ms, total_ms} を系列ごとの配列へ分けて
// 集計する（イシュー #1377。op/layout 分離計測、bench/PROTOCOL.md §2.2）。
async function timedRuns(page, op, reps, before) {
  const durations = { op: [], layout: [], total: [] };
  for (let i = 0; i < reps; i += 1) {
    if (before) await settleOp(page, before);
    const { op_ms, layout_ms, total_ms } = await measureOnce(page, op);
    durations.op.push(op_ms);
    durations.layout.push(layout_ms);
    durations.total.push(total_ms);
  }
  return durations;
}

// --- フレームワーク 1 件分の実行 --------------------------------------------

// 追加操作（swap / remove / select。#4367 のスパイクだけが持つ）。3 つ揃ったときだけ検証・計測する。
const EXTRA_OPS = ["swap", "remove", "select"];

async function runFramework(browser, name, chromiumNote, extraOps, reps, clearReps) {
  const distDir = frameworkDistDir(name);
  if (!existsSync(join(distDir, "index.html"))) {
    console.error(`[run] ${name}: skip (not built)`);
    return null;
  }

  const meta = readMeta(distDir);
  assertNoAllocCounter(meta, distDir);
  const version = meta.version;

  const server = await startStaticServer(distDir);
  const { port } = server.address();

  const context = await browser.newContext();
  const page = await context.newPage();

  try {
    await page.goto(`http://127.0.0.1:${port}/index.html`, { waitUntil: "load" });
    // window.__bench は同期的な <script> 実行で即座に用意できるアプリ
    // （vanilla/lit 等）もあれば、fandhe のように module スクリプト
    // （bootstrap.js）内で `await init()`（wasm 初期化）を経てから代入する
    // アプリもある。
    // load イベント完了だけでは後者が未定義のままになり得るため、
    // window.__bench.{create,update,clear} が揃うまで明示的に待つ。
    await page.waitForFunction(
      () =>
        typeof window.__bench === "object" &&
        typeof window.__bench.create === "function" &&
        typeof window.__bench.update === "function" &&
        typeof window.__bench.clear === "function",
    );
    await installMeasureHelper(page);

    const present = await page.evaluate(
      (ops) => ops.filter((o) => typeof window.__bench[o] === "function"),
      EXTRA_OPS,
    );
    if (present.length !== 0 && present.length !== EXTRA_OPS.length) {
      throw new Error(`window.__bench must define all of ${EXTRA_OPS.join("/")} or none (found: ${present.join(", ")})`);
    }
    const hasExtra = present.length === EXTRA_OPS.length;
    if (extraOps && !hasExtra) {
      throw new Error(`--extra-ops requires window.__bench.{${EXTRA_OPS.join(",")}} (${name} does not define them)`);
    }

    const base = await validate(page);
    let { rowsOk, escapeOk } = base;
    if (hasExtra) {
      const extra = await validateExtraOps(page);
      rowsOk = rowsOk && extra.rowsOk;
      escapeOk = escapeOk && extra.escapeOk;
    }

    await warmup(page, 5);

    const REPS = reps;
    const createDurations = await timedRuns(page, "create", REPS, "clear");
    // update は毎回、未計測の create（settleOp 経由。layout flush 込みの
    // リセット）で未更新の 1,000 行へ戻してから計測する。before を
    // 付けずに 25 回連続で update を適用すると、対象行の label へ
    // ` !!!` が累積し（1 回目 +4 文字 → 25 回目で +100 文字）、
    // PROTOCOL §2.2 が定義する「100 行へ ` !!!` を追記」という同一
    // ワークロードを毎回計測できなくなる。fandhe の bench_update も同様に累積する実装だが、
    // create がフル初期状態を再構築するためこのハーネス側の変更のみで
    // 全フレームワークに一律で効く。
    const updateDurations = await timedRuns(page, "update", REPS, "create");
    const clearDurations = await timedRuns(page, "clear", clearReps, "create");
    // --extra-ops 指定時のみ。各操作は 1,000 行の create 直後から測る。
    const extraStats = {};
    if (extraOps) {
      for (const op of EXTRA_OPS) {
        const d = await timedRuns(page, op, REPS, "create");
        extraStats[`${op}_ms`] = statsFromDurations(d.total);
        extraStats[`${op}_op_ms`] = statsFromDurations(d.op);
        extraStats[`${op}_layout_ms`] = statsFromDurations(d.layout);
      }
    }

    // 既存キー（create_ms/update_ms/clear_ms）は total 系列＝従来境界と
    // 同一定義のまま名前・形とも不変で、比較 KPI として維持する
    // （bench/PROTOCOL.md §2.2）。*_op_ms/*_layout_ms は改善追跡用の分離計測キー
    // （イシュー #1377。既存キーへ追加するだけの後方互換）。
    return {
      framework: name,
      version,
      mode: "csr",
      workload_schema_version: 1,
      create_ms: statsFromDurations(createDurations.total),
      update_ms: statsFromDurations(updateDurations.total),
      clear_ms: statsFromDurations(clearDurations.total),
      create_op_ms: statsFromDurations(createDurations.op),
      create_layout_ms: statsFromDurations(createDurations.layout),
      update_op_ms: statsFromDurations(updateDurations.op),
      update_layout_ms: statsFromDurations(updateDurations.layout),
      clear_op_ms: statsFromDurations(clearDurations.op),
      clear_layout_ms: statsFromDurations(clearDurations.layout),
      ...extraStats,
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
  // 引数検証は共通パーサへ委譲する（値必須・ALL_FRAMEWORKS との完全一致・
  // 重複/未知引数の拒否、bench/PROTOCOL.md §3）。配信 root のパス構築・
  // ブラウザ起動より前に不正値を拒否することがパストラバーサル遮断の
  // 主防御になる。
  // payload 専用の leptos・fandhe-thin と、スパイクの owned-dom は --framework での明示指定（同一 UI の検証用）に限り受理し、
  // 既定実行の対象・欠落判定（ALL_FRAMEWORKS）には含めない。
  // `--extra-ops`: swap / remove / select も計測する（これらを持つスパイク構成のみ。持たない対象は fail-closed）。
  // extraFlags は frameworks.mjs の parseFrameworkCliArgs が既に受理し、指定分を parsed.flags で返す。
  // `--reps <1..1000>`（既定 25）は先に取り除く（PROTOCOL §2.2）。
  const repsArg = extractRepsArg(process.argv.slice(2));
  if (repsArg.error) {
    console.error(`[run] ${repsArg.error}`);
    process.exitCode = 1;
    return;
  }
  const parsed = parseFrameworkCliArgs(repsArg.rest, EXPLICIT_FRAMEWORKS, {
    extraFlags: ["--extra-ops"],
  });
  if (parsed.error) {
    console.error(`[run] ${parsed.error}`);
    process.exitCode = 1;
    return;
  }
  const only = parsed.only;
  // 既定実行（7 種の比較）で clear の条件がそろわなくなるのを防ぐため、対象を 1 つに絞ったときだけ受理する。
  if (!only && repsArg.clearReps !== repsArg.reps) {
    console.error("[run] --clear-reps requires --framework <name>");
    process.exitCode = 1;
    return;
  }
  const targets = only ? [only] : ALL_FRAMEWORKS;

  const chromiumPath = resolveChromiumPath();
  // 計測経路は rAF を経由しないため vsync 量子化の影響を受けない
  // （上記モジュールコメント参照）。`--disable-frame-rate-limit` /
  // `--disable-gpu-vsync` はこの環境の chromium（snap 版）では rAF の
  // 固定 60Hz を解除できないことを実測で確認済みのため付与しない
  // （validate() のダブル rAF 待ちは検証用途のみで計測境界には現れない）。
  const browser = await chromium.launch({
    executablePath: chromiumPath,
    headless: true,
    // --no-sandbox: snap 版 chromium はサンドボックス起動に失敗するため
    // 無効化する。本ハーネスは 127.0.0.1 配信の自前ページのみを開く
    // ローカル専用ツールで、外部入力・外部サイトを扱わないため許容する。
    args: ["--no-sandbox", "--disable-dev-shm-usage"],
  });
  // 計測に使った chromium の実バージョンを結果 JSON の notes へ記録する
  // （数値はブラウザバージョンに依存するため〔bench/PROTOCOL.md §4〕、
  // パスだけでは結果の再現条件を復元できない）。
  const chromiumNote = `chromium ${chromiumPath} version ${browser.version()}`;

  let anyFailed = false;
  const measuredNames = [];
  const skippedNames = [];
  try {
    for (const name of targets) {
      let result;
      try {
        result = await runFramework(browser, name, chromiumNote, parsed.flags.has("--extra-ops"), repsArg.reps, repsArg.clearReps);
      } catch (err) {
        // 1 フレームワークの実行時エラー（壊れた dist・meta.json 契約違反・
        // ページ内例外等）で残りの計測結果まで失わないよう、該当
        // フレームワークのみ失敗として stderr へ報告し、残りは続行する。
        // 終了コードは anyFailed 経由で必ず 1 になる（fail-closed は不変）。
        console.error(`[run] ${name}: FAILED (${err.message ?? err})`);
        anyFailed = true;
        continue;
      }
      if (result === null) {
        skippedNames.push(name);
        continue;
      }
      measuredNames.push(name);
      console.log(JSON.stringify(result));
      if (!result.rows_ok || !result.escape_ok) anyFailed = true;
    }
  } finally {
    await browser.close();
  }

  // 既定実行（--framework 未指定）では ALL_FRAMEWORKS 全 7 種の dist が
  // 揃い測定完了することを必須とする。runFramework() は未ビルド対象を
  // null で返すだけであり、これをループ側が黙って除外すると 7 種中
  // 1 件でも測定できれば終了コード 0 になってしまう（fail-open）。--framework <name> による
  // 明示的な部分実行のときだけ、その 1 件のみの成功を許可する
  // （payload/measure.mjs と同じ「既定は全種必須・--framework は例外」
  // という契約、bench/PROTOCOL.md §2.2 参照）。
  if (!only && skippedNames.length > 0) {
    console.error(
      `[run] missing framework(s) under default full run (${measuredNames.length}/${ALL_FRAMEWORKS.length} built): ` +
        `${skippedNames.join(", ")} — build them first (bench/csr/build.mjs, ` +
        `bench/csr/fandhe/build.sh), or pass --framework <name> for an explicit partial run`,
    );
    process.exitCode = 1;
    return;
  }
  // --framework <name> 指定時に対象自体が未ビルドの場合（skippedNames に
  // 1 件のみ入り measuredNames が空になる）も、同様に fail-closed とする。
  if (measuredNames.length === 0) {
    console.error(`[run] no framework was measured (target: ${targets.join(", ")})`);
    process.exitCode = 1;
    return;
  }

  if (anyFailed) {
    console.error("[run] one or more frameworks failed validation (rows_ok/escape_ok)");
    process.exitCode = 1;
  }
}

main().catch((err) => {
  console.error(err);
  process.exitCode = 1;
});
