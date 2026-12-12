// 工程別カウンタの集計（純関数、#4229、bench/PROTOCOL.md §10.6）。

import { statsOf, summarize } from "./counter-stats.mjs";
import { classifyCounts } from "./stages.mjs";

// 受け手区分つきキーも同じ category へ引けるようにする。
export function withReceiverKeys(categoryByKey) {
  const out = { ...categoryByKey };
  for (const [k, v] of Object.entries(categoryByKey)) {
    for (const r of ["@fragment", "@connected", "@detached", "@fragment#empty", "@connected#empty", "@detached#empty"]) out[k + r] = v;
  }
  return out;
}

// 複数の {dom, alloc} を工程横断で合算する。alloc が 1 つでも null なら null。
export function sumSnapshots(snaps) {
  const dom = {};
  let alloc = snaps.every((s) => s.alloc) ? {} : null;
  for (const s of snaps) {
    for (const [k, n] of Object.entries(s.dom)) dom[k] = (dom[k] ?? 0) + n;
    if (alloc) for (const [f, n] of Object.entries(s.alloc)) alloc[f] = (alloc[f] ?? 0) + n;
  }
  return { dom, alloc };
}

// 回数 0 のキーを除いた {key: count}。
function nonZero(dom) {
  return Object.fromEntries(Object.entries(dom).filter(([, n]) => n !== 0));
}

// 一括計測と工程合計が DOM（キー別）・alloc（各項目）とも完全一致するか。
export function sumMatches(bulk, stageSnaps) {
  const sum = sumSnapshots(stageSnaps);
  const a = JSON.stringify(Object.entries(nonZero(bulk.dom)).sort());
  const b = JSON.stringify(Object.entries(nonZero(sum.dom)).sort());
  if (a !== b) return false;
  if ((bulk.alloc === null) !== (sum.alloc === null)) return false;
  if (!bulk.alloc) return true;
  return Object.keys(bulk.alloc).every((f) => bulk.alloc[f] === (sum.alloc[f] ?? 0));
}

// reps: [{bulk: {dom, alloc}, stages: {名前: {dom, alloc}}}]（反復ごと 1 件）。
// 戻り値: {stage_sum_matches, stages: {名前: summarize 結果}, bulk, bulk_classes}。
export function summarizeStages(reps, categoryByKey) {
  const cat = withReceiverKeys(categoryByKey);
  const names = Object.keys(reps[0].stages);
  const stages = {};
  for (const n of names) stages[n] = summarize(reps.map((r) => r.stages[n]), cat);
  const bulk = summarize(reps.map((r) => r.bulk), cat);
  const bulk_classes = {};
  for (const r of reps) {
    for (const [c, n] of Object.entries(classifyCounts(r.bulk.dom))) (bulk_classes[c] ??= []).push(n);
  }
  for (const c of Object.keys(bulk_classes)) {
    // 反復のうち出現しなかった分を 0 として補う。
    while (bulk_classes[c].length < reps.length) bulk_classes[c].push(0);
    bulk_classes[c] = statsOf(bulk_classes[c]);
  }
  return {
    stage_sum_matches: reps.every((r) => sumMatches(r.bulk, Object.values(r.stages))),
    stages,
    bulk,
    bulk_classes,
  };
}
