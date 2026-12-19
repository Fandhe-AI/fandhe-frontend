// layout の窓に GC が重なった反復と重ならなかった反復に分けて、窓の時間を並べる（§64.6）。
// 計測後に足した探索用の集計で、(A) の帰属の判定には使わない。
// 使い方: node layout-overlap.mjs <agg ディレクトリ>
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const BUILDS = ["fandhe-base", "vanilla-base", "vanilla-page", "vanilla-clone"];
const mean = (a) => (a.length ? a.reduce((x, y) => x + y, 0) / a.length : NaN);

/** ラン列（trace の縮約）から、GC が重なった反復の割合と、重なりの有無で分けた窓の平均（ms）を出す。 */
export function overlap(runs) {
  const rows = runs.flatMap((r) => r.rows.map((x) => x.lay));
  const hit = rows.filter((x) => x.gc_n > 0);
  const miss = rows.filter((x) => x.gc_n === 0);
  const ms = (list, key) => mean(list.map((x) => x[key] / 1000));
  return {
    n: rows.length,
    hits: hit.length,
    rate: hit.length / rows.length,
    len: ms(rows, "len_us"),
    missLen: ms(miss, "len_us"),
    hitLen: ms(hit, "len_us"),
    missLayout: ms(miss, "layout_us"),
    hitLayout: ms(hit, "layout_us"),
    hitGc: ms(hit, "gc_us"),
  };
}

/** 窓の差のうち、重なりの割合の差だけで出る分（相手の「重なりあり − なし」× 割合の差）。 */
export const rateShare = (f, v) => (f.rate - v.rate) * (v.hitLen - v.missLen);

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const dir = process.argv[2];
  const load = (b) => readFileSync(join(dir, `${b}-trace.jsonl`), "utf8").trim().split("\n").map((l) => JSON.parse(l));
  const o = Object.fromEntries(BUILDS.map((b) => [b, overlap(load(b))]));
  console.log("探索（計測後に足した集計。判定には使わない）。時間は全反復をまとめた平均 ms\n");
  console.log("| 構成 | GC が重なった反復 | 重なりなし: 窓 / layout | 重なりあり: 窓 / layout / GC |\n|---|---|---|---|");
  for (const b of BUILDS) {
    const x = o[b];
    console.log(`| ${b} | ${x.hits}/${x.n}（${(x.rate * 100).toFixed(1)}%） | ${x.missLen.toFixed(3)} / ${x.missLayout.toFixed(3)} | ${x.hitLen.toFixed(3)} / ${x.hitLayout.toFixed(3)} / ${x.hitGc.toFixed(3)} |`);
  }
  console.log("\n| 相手 | 窓の差 | 重なりの割合の差だけで出る分 | 重なりなしの反復どうしの差 |\n|---|---|---|---|");
  for (const b of BUILDS.slice(1)) {
    const f = o["fandhe-base"];
    const v = o[b];
    console.log(`| ${b} | ${(f.len - v.len).toFixed(3)} | ${rateShare(f, v).toFixed(3)} | ${(f.missLen - v.missLen).toFixed(3)} |`);
  }
}
