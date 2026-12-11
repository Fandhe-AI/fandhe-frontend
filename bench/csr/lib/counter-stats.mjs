// カウンタ反復結果の集計（純関数）。percentile は run_csr.mjs と同じ floor(p*(n-1))。

export function pick(sorted, p) {
  if (sorted.length === 0) return 0;
  return sorted[Math.floor(p * (sorted.length - 1))];
}

export function statsOf(values) {
  const sorted = [...values].sort((a, b) => a - b);
  return { median: pick(sorted, 0.5), p95: pick(sorted, 0.95), min: sorted[0] ?? 0, max: sorted[sorted.length - 1] ?? 0 };
}

const CATEGORIES = ["read", "write", "create"];

// snapshots: [{dom: {key: count}, alloc: {allocs,...} | null}, ...]（反復ごと 1 件）。
// 戻り値: {dom_total, dom_by_category, dom, alloc, deterministic}。回数 0 のキーは省略する。
export function summarize(snapshots, categoryByKey) {
  const keys = new Set();
  for (const s of snapshots) for (const k of Object.keys(s.dom)) keys.add(k);
  const dom = {};
  for (const k of [...keys].sort()) dom[k] = statsOf(snapshots.map((s) => s.dom[k] ?? 0));

  const totalOf = (s, cat) =>
    Object.entries(s.dom).reduce((a, [k, n]) => (cat === null || categoryByKey[k] === cat ? a + n : a), 0);
  const dom_by_category = {};
  for (const cat of CATEGORIES) dom_by_category[cat] = statsOf(snapshots.map((s) => totalOf(s, cat)));

  let alloc = null;
  if (snapshots.every((s) => s.alloc)) {
    alloc = {};
    for (const f of Object.keys(snapshots[0].alloc)) alloc[f] = statsOf(snapshots.map((s) => s.alloc[f]));
  }

  const flat = (s) => JSON.stringify([Object.entries(s.dom).sort(), s.alloc ? Object.entries(s.alloc) : null]);
  const deterministic = snapshots.every((s) => flat(s) === flat(snapshots[0]));
  return { dom_total: statsOf(snapshots.map((s) => totalOf(s, null))), dom_by_category, dom, alloc, deterministic };
}
