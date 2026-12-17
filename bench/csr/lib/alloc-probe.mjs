// 確保カウンタの読み出し元がアプリの wasm インスタンスか（取り違えの有無）を判定する。
// 取り違えはページ単位の性質で、全操作が同じ glue モジュールを読む。
// create は必ず確保するため、create の確保で読み出し元を確かめる。
// clear・update の確保 0 件は正当な結果なので判定しない。

export const ALLOC_PROBE_OP = "create";

/**
 * 取り違えが疑われるとき英語のエラー文字列、問題なければ null を返す。
 * probe 操作の値が無い・空・alloc が null・全反復で確保 0 件のいずれも失敗（fail-closed）。
 * @param {string} name フレームワーク名
 * @param {Record<string, {dom: object, alloc: {allocs: number} | null}[]>} snapsByOp
 */
export function allocProbeError(name, snapsByOp) {
  const snaps = snapsByOp?.[ALLOC_PROBE_OP];
  if (!Array.isArray(snaps) || snaps.length === 0 || snaps.every((s) => !s.alloc || s.alloc.allocs === 0)) {
    return `${name}: ${ALLOC_PROBE_OP} allocs is 0 — ${ALLOC_PROBE_OP} always allocates, so the alloc counter instance likely differs from the app's`;
  }
  return null;
}
