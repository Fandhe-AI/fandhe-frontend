// セッション・ラウンドごとの FW の実行順（判定規則 §59.1・§66.1 の 3）。session.sh と aggregate.mjs が同じ表を使う。
//
//   node bench/csr-rejudge/order.mjs <試行番号> <ラウンド番号>   → 空白区切りの FW 名
import { fileURLToPath } from "node:url";

export const FRAMEWORKS = ["fandhe", "vanilla", "preact", "react", "vue", "svelte", "lit"];
export const ROUNDS = 5;

/**
 * 奇数番目の試行は基本列をラウンド k で (k−1) だけ左へ回し、偶数番目の試行はその逆順にする。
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
    console.error(`[csr-rejudge-order] ${e.message}`);
    process.exitCode = 1;
  }
}
