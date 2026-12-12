// run_nav.mjs の JSONL（複数ラン）を PROTOCOL §7 の規則で集計する。使い方: node bench/nav/aggregate.mjs <jsonl>...
import { readFileSync } from "node:fs";
const q = (a, p) => { const s = [...a].sort((x, y) => x - y); return s[Math.floor(p * (s.length - 1))]; };
const rows = process.argv.slice(2).flatMap((f) => readFileSync(f, "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l)));
const groups = new Map();
for (const r of rows) {
  const k = `${r.scenario}\t${r.mode}`;
  if (!groups.has(k)) groups.set(k, new Map());
  const runs = groups.get(k);
  if (!runs.has(r.run)) runs.set(r.run, []);
  runs.get(r.run).push(r);
}
console.log("scenario\tmode\truns\tp50_med\tp50_min-max\tp95_med\thit_rate\tbytes_med\tbfcache_rate");
for (const [k, runs] of groups) {
  const per = [...runs.values()];
  const p50 = per.map((r) => q(r.map((x) => x.transition_ms), 0.5));
  const p95 = per.map((r) => q(r.map((x) => x.transition_ms), 0.95));
  const all = per.flat();
  const rate = (f) => (all.filter(f).length / all.length).toFixed(2);
  const bytes = per.map((r) => q(r.map((x) => x.bytes_total), 0.5));
  console.log([k, per.length, q(p50, 0.5).toFixed(1), `${Math.min(...p50).toFixed(1)}-${Math.max(...p50).toFixed(1)}`, q(p95, 0.5).toFixed(1), rate((x) => x.hit), q(bytes, 0.5), rate((x) => x.bfcache_restored)].join("\t"));
}
