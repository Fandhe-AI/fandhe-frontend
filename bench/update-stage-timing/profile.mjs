// update の区間表。純データ（bench/stage-timing/run.mjs が `--profile update` で読む）。
// import の分類は bench/owned-stage-timing/profile.mjs をそのまま使う。
export { CATEGORIES, IGNORED, RULES } from "../owned-stage-timing/profile.mjs";

/** マーク番号 = 配列の添字（`__fwStage.mark(n)` は区間 n の開始）。 */
export const SECTIONS = [
  "entry",
  "lookup",
  "action",
  "apply_pre",
  "keys",
  "validate",
  "fresh_alloc",
  "reconcile",
  "rows_build",
  "insert",
  "assemble_prep",
  "assemble",
  "commit_keys",
  "tail",
  "exit",
];

/** 版数の末尾の印（マーク入りビルドの照合用）。 */
export const TIMED_MARK = "+spike-update-timed";
