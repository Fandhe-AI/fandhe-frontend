// clear の区間表。純データ（bench/stage-timing/run.mjs が `--profile clear` / `--profile vanilla-clear` で読む）。
// 分類は新 CSR ランタイム用の表（bench/owned-stage-timing/profile.mjs）をそのまま使う。
export { CATEGORIES, IGNORED, RULES } from "../owned-stage-timing/profile.mjs";

/** fandhe の clear の経路。マーク番号 = 配列の添字（`__fwStage.mark(n)` は区間 n の開始）。 */
export const SECTIONS = [
  "entry",
  "lookup",
  "state_drop",
  "apply_entry",
  "keys",
  "validate",
  "take",
  "reconcile_pre",
  "text_content",
  "reconcile_post",
  "slots_prep",
  "row_drop",
  "commit_keys",
  "keys_drop",
  "tail",
  "exit",
];

/** vanilla の clear の経路。 */
export const VANILLA_SECTIONS = ["entry", "state", "query", "frag", "text_content", "append", "exit"];

/** 版数の末尾の印（マーク入りビルドの照合用）。 */
export const TIMED_MARK = "+spike-clear-timed";
export const VANILLA_TIMED_MARK = "+spike-vclear-timed";
