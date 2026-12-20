#!/usr/bin/env node
// 構成の一覧・回数・しきい値の唯一の定義（#4594）。規則は docs/reports/perf-baseline-2026-12-create-reduce.md（§70）が正。
//
//   node bench/create-reduce/config.mjs list candidates|parts|adopt|hydrated|browser-full|browser-min   名前を 1 行ずつ出す
//   node bench/create-reduce/config.mjs plan sessions|rounds|interim            回数を出す
//   node bench/create-reduce/config.mjs check-all <all.list>                    all の中身が規則に合うか（合わなければ終了コード 1）
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

/** 案。ファイルの有無からは推測しない（パッチが無ければ variants.sh が止まる）。 */
export const CANDIDATES = ["A-doubling", "B-handles", "C-record", "D1-direct", "D2-shrink", "E-walk", "F-keys"];
/** 案ごとの確認（適用・テスト・DOM の形・安全面・大きさ）に使う構成。時間は測らない。 */
export const PARTS = ["base", ...CANDIDATES];
export const ADOPT = ["base", "base-aa", "all", "vanilla-base"];
/** 引き継いだ行の update を測る構成（vanilla にはハイドレーションが無い）。 */
export const HYDRATED = ["base", "base-aa", "all"];

/** 1 ランの反復数。 */
export const REPS = 300;
/** interim セッションを終えたところで中間判定をし、続けるなら sessions まで測る。 */
export const PLAN = { sessions: 3, rounds: 5, interim: 2 };
export const ALPHA = 0.05;
/** 中間判定で打ち切る境（ms）。差 base − all の中央値がどちらかを下回れば打ち切る。決め方は power.mjs と §70.5。 */
export const STOP = { op: 0.002, total: -0.01 };
/** 中間の時点で「vanilla より明らかに遅い」と書くのに要る、差の下端（ms）。§66 の計測の時計の刻み。 */
export const VANILLA_CLEAR = 0.1;
/** 最後の時点で #4595 を省くのに要る、差の下端（ms）。ちょうどは省かない。決め方は §70.3。 */
export const VANILLA_SKIP = 0.02;
/** 配布物の gzip 合計の上限（leptos の gzip 合計。§59.5・§66）。 */
export const PAYLOAD_LIMIT = 41572;
/** leptos の Brotli 合計（§52.5）。参考に並べるだけで、合否に使わない。 */
export const LEPTOS_BROTLI = 34811;

/** 非退行で不合格のときに外す順。update・clear が通るコードに触れる度合いの大きい順で、計測値では変えない。 */
export const DROP_ORDER = ["D2-shrink", "F-keys", "D1-direct", "C-record", "B-handles", "A-doubling", "E-walk"];
/** 配布物の大きさだけで不合格のときに外す順。§70.2 の表の、単独で増える gzip の大きい順。 */
export const PAYLOAD_DROP_ORDER = ["C-record", "D1-direct", "A-doubling", "F-keys", "E-walk", "B-handles", "D2-shrink"];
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

/** all.list が規則に合わない理由。合えば null。全案を、重ねた案か外した案のどちらかに 1 回ずつ書く。 */
export function allProblem(list) {
  const missing = CANDIDATES.filter((c) => ![...list.used, ...list.dropped].includes(c));
  if (missing.length > 0) return `not in all.list: ${missing.join(", ")}`;
  if (list.dropped.length > MAX_DROPS) return `dropped ${list.dropped.length} candidates (max ${MAX_DROPS})`;
  return null;
}

function main([cmd, a]) {
  const lists = { candidates: CANDIDATES, parts: PARTS, adopt: ADOPT, hydrated: HYDRATED, "browser-full": BROWSER_FULL, "browser-min": BROWSER_MIN };
  if (cmd === "list" && lists[a]) return console.log(lists[a].join("\n"));
  if (cmd === "plan" && PLAN[a]) return console.log(PLAN[a]);
  if (cmd === "check-all" && a) {
    const reason = allProblem(parseAllList(readFileSync(a, "utf8")));
    if (reason) throw new Error(reason);
    return undefined;
  }
  throw new Error("usage: config.mjs list <set> | plan sessions|rounds|interim | check-all <all.list>");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    main(process.argv.slice(2));
  } catch (e) {
    console.error(`[create-reduce-config] ${e.message}`);
    process.exitCode = 1;
  }
}
