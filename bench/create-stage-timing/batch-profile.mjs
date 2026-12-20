// 一括生成の経路の区間表（#4591、§67）。純データ（bench/stage-timing/run.mjs が `--profile create-batch` で読む）。
// vanilla 側は `profile.mjs` の `VANILLA_SECTIONS`（`--profile vanilla-create`）をそのまま使う。
export { CATEGORIES, IGNORED, RULES } from "../owned-stage-timing/profile.mjs";

/**
 * 区間 n はマーク n の開始から次のマークまで（マーク番号 = 配列の添字）。行ループの内側にはマークを置かない。
 * 11・12 は `fw_build_rows`（JS）の先頭と `return` の直前、他は Rust 側。
 */
export const BATCH_SECTIONS = [
  "entry", // 0: 計測の開始 → run の先頭
  "lookup", // 1: 実行時の取得・mount・dispatch の入口
  "action", // 2: 状態の生成（vanilla の gen）
  "apply_pre", // 3: 反映の前処理
  "keys", // 4: 行数・キー列の収集
  "validate", // 5: キー列の一致確認と検証
  "reconcile", // 6: 差分の計算 → 連続する新規行の挿入の入口
  "frag_plan", // 7: アンカー・fragment の作成・走査手順の平坦化
  "record", // 8: 行ごとの値の記録（Rust）
  "encode", // 9: 連結文字列と終端の作成
  "call_args", // 10: 呼び出しの境界（引数の変換）→ JS の先頭
  "js_body", // 11: JS 本体
  "call_ret", // 12: 戻り値の変換（配列 → Vec<Node>）
  "instances", // 13: 行の実体の組み立て（batch_instances）
  "store", // 14: 個数の確認と一覧への格納
  "insert", // 15: コンテナへの挿入
  "post", // 16: 挿入の後の一覧の組み直し
  "tail", // 17: 反映の後処理
  "exit", // 18: run の末尾 → 計測の終了
];

/** 版数の末尾の印（マーク入りビルドの照合用）。spike.sh の `suffix_of` の既定（`+spike-<構成名>`）と一致させる。 */
export const BATCH_TIMED_MARK = "+spike-fandhe-batch-timed";

/**
 * 区間の分け方（§67.1）。(a)〜(f) は依頼の段、`action`・`insert` は vanilla と対にする段。
 * 各区間はちょうど 1 つの群に入る。
 */
export const GROUPS = {
  action: ["action"],
  prep: ["entry", "lookup", "apply_pre", "keys", "validate", "reconcile"],
  frag_plan: ["frag_plan"],
  record: ["record"],
  encode: ["encode"],
  call_args: ["call_args"],
  js_body: ["js_body"],
  call_ret: ["call_ret"],
  instances: ["instances"],
  store: ["store"],
  insert: ["insert"],
  rest: ["post", "tail", "exit"],
};
