#!/usr/bin/env node
// 構成の一覧・回数・しきい値の唯一の定義（#4594）。規則は docs/reports/perf-baseline-2026-12-create-reduce.md（§70）が正。
//
//   node bench/create-reduce/config.mjs list candidates|screen|adopt|hydrated|browser-full|browser-min   名前を 1 行ずつ出す
//   node bench/create-reduce/config.mjs sessions|rounds screen|adopt            回数を出す
//   node bench/create-reduce/config.mjs check-all <kept.json> <all.list>        all の中身が段階 1 の結果と合うか（合わなければ終了コード 1）
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

/** 候補。ファイルの有無からは推測しない（パッチが無ければ variants.sh が止まる）。Holm 補正の m はこの数。 */
export const CANDIDATES = ["A-doubling", "B-handles", "C-record", "D1-direct", "D2-shrink", "E-walk", "F-keys"];
export const SCREEN = ["base", "base-aa", ...CANDIDATES];
export const ADOPT = ["base", "base-aa", "all", "vanilla-base"];
/** 引き継いだ行の update を測る構成（vanilla にはハイドレーションが無い）。 */
export const HYDRATED = ["base", "base-aa", "all"];

/** 1 ランの反復数（trace は 1 ランだけの参考値なので 100）。 */
export const REPS = { plain: 300, trace: 100 };
export const PLAN = { screen: { sessions: 3, rounds: 6 }, adopt: { sessions: 3, rounds: 5 } };
export const ALPHA = 0.05;
/** 段階 1: 残すのに要る create_op の短縮（ms）と、残さない create 合計の悪化（ms）。 */
export const SCREEN_THRESH = { op: 0.01, total: 0.05 };
/** 配布物の gzip 合計の上限（leptos の gzip 合計。§59.5・§66）。 */
export const PAYLOAD_LIMIT = 41572;
/** leptos の Brotli 合計（§52.5）。参考に並べるだけで、合否に使わない。 */
export const LEPTOS_BROTLI = 34811;

/** 非退行で不合格のときに外す順。update・clear が通るコードに触れる度合いの大きい順で、計測値では変えない。 */
export const DROP_ORDER = ["D2-shrink", "F-keys", "D1-direct", "C-record", "B-handles", "A-doubling", "E-walk"];
/** 外して測り直す回数の上限。 */
export const MAX_DROPS = 2;

/**
 * 規則 6 で走らせる wasm-full のブラウザテスト（wasm-client は全部走らせる）。XSS のテストと、行の一覧のテストを持つファイル。
 * nav_browser は、無変更の BASE でも手元では途中で時間切れになるテストがあるため、XSS の 2 件だけを別に走らせる（variants.sh）。
 */
export const BROWSER_FULL = [
  "xss_escape_wasm",
  "owned_dom_xss_browser",
  "owned_dom_headless_xss_browser",
  "owned_dom_row_batch_browser",
  "owned_dom_browser",
  "owned_dom_headless_browser",
  "hydration_browser",
  "three_mode_browser",
  "headless_wiring_browser",
  "headless_avatar_browser",
  "overlay_close_browser",
  "tooltip_delay_browser",
  "command_browser",
  "content_height_browser",
  "action_keydown_browser",
];
/** 同じく、最小の feature で走らせるもの（CI の browser-test と同じ）。 */
export const BROWSER_MIN = ["owned_dom_headless_xss_browser", "owned_dom_headless_browser", "owned_dom_row_batch_browser"];

/** run.mjs・run-hydrated.mjs が記録する版数の印。variants.sh の suffix_of と同じ。 */
export const suffixOf = (name) => `+cr-${name}`;

/** all.list を読む。`名前` は重ねた案、`-名前` は規則に従って外した案、`#` 以降は注釈。 */
export function parseAllList(text) {
  const out = { used: [], dropped: [] };
  for (const raw of text.split("\n")) {
    const line = raw.replace(/#.*/, "").trim();
    if (!line) continue;
    const dropped = line.startsWith("-");
    const name = dropped ? line.slice(1) : line;
    if (!CANDIDATES.includes(name)) throw new Error(`unknown candidate ${name} in all.list`);
    if ([...out.used, ...out.dropped].includes(name)) throw new Error(`${name} is listed twice in all.list`);
    (dropped ? out.dropped : out.used).push(name);
  }
  return out;
}

/** all の中身が段階 1 の「残す」と合わない理由。合えば null。 */
export function allMismatch(result, list) {
  if (result.status !== "selected") return `stage 1 status is ${result.status}, not selected`;
  const listed = [...list.used, ...list.dropped];
  const missing = result.kept.filter((c) => !listed.includes(c));
  const extra = listed.filter((c) => !result.kept.includes(c));
  if (missing.length > 0) return `kept in stage 1 but not in all.list: ${missing.join(", ")}`;
  if (extra.length > 0) return `in all.list but not kept in stage 1: ${extra.join(", ")}`;
  if (list.used.length === 0) return "all.list has no candidate left";
  if (list.dropped.length > MAX_DROPS) return `dropped ${list.dropped.length} candidates (max ${MAX_DROPS})`;
  return null;
}

function main([cmd, a, b]) {
  const lists = { candidates: CANDIDATES, screen: SCREEN, adopt: ADOPT, hydrated: HYDRATED, "browser-full": BROWSER_FULL, "browser-min": BROWSER_MIN };
  if (cmd === "list" && lists[a]) return console.log(lists[a].join("\n"));
  if ((cmd === "sessions" || cmd === "rounds") && PLAN[a]) return console.log(PLAN[a][cmd]);
  if (cmd === "check-all" && a && b) {
    const reason = allMismatch(JSON.parse(readFileSync(a, "utf8")), parseAllList(readFileSync(b, "utf8")));
    if (reason) throw new Error(reason);
    return undefined;
  }
  throw new Error("usage: config.mjs list <set> | sessions|rounds <stage> | check-all <kept.json> <all.list>");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    main(process.argv.slice(2));
  } catch (e) {
    console.error(`[create-reduce-config] ${e.message}`);
    process.exitCode = 1;
  }
}
