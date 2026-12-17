// create の区間表。純データ（bench/stage-timing/run.mjs が `--profile create` / `--profile vanilla-create` で読む）。
// import の分類は新 CSR ランタイム用の表（bench/owned-stage-timing/profile.mjs）をそのまま使う。
export { CATEGORIES, IGNORED, RULES } from "../owned-stage-timing/profile.mjs";

/** fandhe の create の経路。マーク番号 = 配列の添字（`__fwStage.mark(n)` は区間 n の開始）。 */
export const SECTIONS = [
  "entry",
  "lookup",
  "action",
  "apply_pre",
  "keys",
  "validate",
  "reconcile_pre",
  "rows_build",
  "insert",
  "post",
  "tail",
  "exit",
];

/** vanilla の create の経路。 */
export const VANILLA_SECTIONS = ["entry", "gen", "query", "build", "text_content", "append", "exit"];

/** 版数の末尾の印（マーク入りビルドの照合用）。 */
export const TIMED_MARK = "+spike-create-timed";
export const VANILLA_TIMED_MARK = "+spike-vcreate-timed";
