// セッション・ラウンドごとの FW の実行順（判定規則 §59.1・§66.1 の 3）。session.sh と aggregate.mjs が同じ表を使う。
//
//   node bench/csr-rejudge/order.mjs <試行番号> <ラウンド番号>   → 空白区切りの FW 名
//   第 3 引数に範囲（SCOPES の名前。既定 all）を渡せる
import { fileURLToPath } from "node:url";

export const FRAMEWORKS = ["fandhe", "vanilla", "preact", "react", "vue", "svelte", "lit"];
export const ROUNDS = 5;
/** 組 S の対象。leaders は fandhe と、§59 の create・clear の 1 位 vanilla、update の比較相手 lit だけ（§66.1 の 3）。 */
export const SCOPES = { all: FRAMEWORKS, leaders: ["fandhe", "vanilla", "lit"] };
export function scopeOf(name) {
  if (!Object.hasOwn(SCOPES, name)) throw new Error(`unknown scope: ${name} (known: ${Object.keys(SCOPES).join(", ")})`);
  return SCOPES[name];
}

/**
 * 奇数番目の試行は基本列をラウンド k で (k−1) だけ左へ回し、偶数番目の試行はその逆順にする。
 * @param {number} session 1 始まりの試行番号
 * @param {number} round 1〜ROUNDS
 * @param {string[]} fws 対象の基本列（既定は全 7 種）
 */
export function order(session, round, fws = FRAMEWORKS) {
  if (!Number.isInteger(session) || session < 1) throw new Error(`bad session ${session}`);
  if (!Number.isInteger(round) || round < 1 || round > ROUNDS) throw new Error(`bad round ${round}`);
  const n = fws.length;
  const rotated = fws.map((_, i) => fws[(i + round - 1) % n]);
  return session % 2 === 1 ? rotated : rotated.reverse();
}

/** a が b より先に走るか。 */
export const before = (session, round, a, b, fws = FRAMEWORKS) => {
  const o = order(session, round, fws);
  return o.indexOf(a) < o.indexOf(b);
};

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    console.log(order(Number(process.argv[2]), Number(process.argv[3]), scopeOf(process.argv[4] ?? "all")).join(" "));
  } catch (e) {
    console.error(`[csr-rejudge-order] ${e.message}`);
    process.exitCode = 1;
  }
}
