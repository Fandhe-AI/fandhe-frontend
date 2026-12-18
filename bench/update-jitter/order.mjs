// セッション・ラウンドごとの FW の実行順（判定規則 §53.1 の表）。session.sh と aggregate.mjs が同じ表を使う。
//
//   node bench/update-jitter/order.mjs <セッション番号> <ラウンド番号>   → 空白区切りの FW 名
import { fileURLToPath } from "node:url";

export const FRAMEWORKS = ["fandhe", "preact", "lit", "react", "vanilla"];
export const ROUNDS = 5;

/**
 * 順序。奇数番目のセッションは基本列をラウンド k で (k−1) だけ左へ回転させ、偶数番目のセッションはその逆順にする。
 * @param {number} session 1 始まりの試行番号
 * @param {number} round 1〜ROUNDS
 */
export function order(session, round) {
  if (!Number.isInteger(session) || session < 1) throw new Error(`bad session ${session}`);
  if (!Number.isInteger(round) || round < 1 || round > ROUNDS) throw new Error(`bad round ${round}`);
  const n = FRAMEWORKS.length;
  const rotated = FRAMEWORKS.map((_, i) => FRAMEWORKS[(i + round - 1) % n]);
  return session % 2 === 1 ? rotated : rotated.reverse();
}

/** a が b より先に走るか。 */
export const before = (session, round, a, b) => {
  const o = order(session, round);
  return o.indexOf(a) < o.indexOf(b);
};

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    console.log(order(Number(process.argv[2]), Number(process.argv[3])).join(" "));
  } catch (e) {
    console.error(`[update-jitter-order] ${e.message}`);
    process.exitCode = 1;
  }
}
