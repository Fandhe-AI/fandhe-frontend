// trace から marking の開始回数を数える純関数（§68.14 の参考値。判定には使わない）。
// 数える範囲は mark `lc:a:0` から `lc:c:<reps-1>` まで。warmup・検証・計測の前後の trace は含めない。
// 範囲の中で、窓の外（clear・待ち。反復と反復のあいだ）に入った開始は「その他」に数える。
const MARK = /^lc:([abc]):(\d+)$/;
/** V8 が incremental marking を始めたときのイベント名。 */
export const START_EVENT = "V8.GCIncrementalMarkingStart";
/** Oilpan（ブラウザ側のヒープ）が marking を始めたときのイベント名。突き合わせ用。 */
export const CPPGC_START_EVENT = "CppGC.MarkIncrementalStart";

/**
 * 戻り値: { n_total, n_op, n_lay, n_other, n_cppgc, outside, range_us }。
 * - n_op・n_lay・n_other は範囲の中の開始を、op の窓・layout の窓・それ以外に分けた数（合計は n_total）
 * - outside は範囲の外の開始の数（参考。n_total に含めない）
 * mark が欠けているときは null（呼び出し側が無効ランにする）。
 */
export function markingStarts(events, reps) {
  const marks = new Map();
  for (const e of events) {
    const m = MARK.exec(e.name ?? "");
    if (m) marks.set(`${m[1]}${m[2]}`, e.ts);
  }
  const a0 = marks.get("a0");
  const cEnd = marks.get(`c${reps - 1}`);
  if (a0 === undefined || cEnd === undefined) return null;
  const wins = [];
  for (let i = 0; i < reps; i += 1) {
    const a = marks.get(`a${i}`);
    const b = marks.get(`b${i}`);
    const c = marks.get(`c${i}`);
    if (a === undefined || b === undefined || c === undefined) return null;
    wins.push([a, b, c]);
  }
  const out = { n_total: 0, n_op: 0, n_lay: 0, n_other: 0, n_cppgc: 0, outside: 0, range_us: Math.round(cEnd - a0) };
  const inRange = (t) => t >= a0 && t < cEnd;
  for (const e of events) {
    if (e.name === CPPGC_START_EVENT && inRange(e.ts)) out.n_cppgc += 1;
    if (e.name !== START_EVENT) continue;
    if (!inRange(e.ts)) {
      out.outside += 1;
      continue;
    }
    out.n_total += 1;
    if (wins.some(([a, b]) => e.ts >= a && e.ts < b)) out.n_op += 1;
    else if (wins.some(([, b, c]) => e.ts >= b && e.ts < c)) out.n_lay += 1;
    else out.n_other += 1;
  }
  return out;
}
