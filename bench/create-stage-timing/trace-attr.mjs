// layout-probe の trace を、反復ごとの「op の窓・layout の窓」の style・layout・GC・その他の排他時間へ縮約する純関数（#4573）。
// 入力は Chrome の trace イベント配列。mark `lc:a:<i>`（op 開始）・`lc:b:<i>`（op 終了）・`lc:c:<i>`（flush 終了）で窓を切る。
// 時間は整数 µs。trace 本体は残さず、この縮約だけを JSONL に書く。
const REPS_MARK = /^lc:([abc]):(\d+)$/;
const GC_NAME = /^(V8\.GC|MajorGC|MinorGC|CppGC\.|BlinkGC\.)/;
const STYLE_NAME = "UpdateLayoutTree";
const LAYOUT_NAME = "Layout";
// 上から順に最初に一致した 1 種別にだけ数える（`CppGC.IncrementalSweep` は sweep）。
const GC_KINDS = [
  ["sweep", /Sweep/i],
  ["major", /MajorGC|MarkCompact|GCFinalizeMC/],
  ["minor", /MinorGC|Scavenge/i],
  ["inc", /Incremental|Marking/i],
];
const gcKind = (name) => GC_KINDS.find(([, re]) => re.test(name))?.[0];
/** 量の引数（名前・イベント名・取り出し方）。 */
const QUANTITIES = [
  ["elementCount", STYLE_NAME, (e) => e.args?.elementCount],
  ["dirtyObjects", LAYOUT_NAME, (e) => e.args?.beginData?.dirtyObjects],
  ["totalObjects", LAYOUT_NAME, (e) => e.args?.beginData?.totalObjects],
];

/** 区間 [s, e] の配列を和集合（昇順・非重複）へ。 */
export function union(iv) {
  const a = iv.filter(([s, e]) => e > s).sort((x, y) => x[0] - y[0]);
  const out = [];
  for (const [s, e] of a) {
    const last = out[out.length - 1];
    if (last && s <= last[1]) last[1] = Math.max(last[1], e);
    else out.push([s, e]);
  }
  return out;
}
export const total = (u) => u.reduce((n, [s, e]) => n + (e - s), 0);
/** 和集合 a から和集合 b の重なりを引く。 */
export function subtract(a, b) {
  const out = [];
  for (const [s0, e] of a) {
    let s = s0;
    for (const [bs, be] of b) {
      if (be <= s || bs >= e) continue;
      if (bs > s) out.push([s, bs]);
      s = Math.max(s, be);
      if (s >= e) break;
    }
    if (s < e) out.push([s, e]);
  }
  return out;
}
const clip = (ev, ws, we) => [Math.max(ev.ts, ws), Math.min(ev.ts + (ev.dur ?? 0), we)];

/** 1 つの窓の縮約。events はその窓と重なる同一スレッドの ph:"X" だけ。 */
export function attribute(events, ws, we) {
  const of = (pred) => events.filter(pred).map((e) => clip(e, ws, we));
  const gcEv = events.filter((e) => GC_NAME.test(e.name));
  const gc = union(of((e) => GC_NAME.test(e.name)));
  const styleU = union(of((e) => e.name === STYLE_NAME));
  const layoutU = union(of((e) => e.name === LAYOUT_NAME));
  const style = subtract(styleU, gc);
  const layout = subtract(subtract(layoutU, gc), style);
  const len = we - ws;
  const gcT = total(gc);
  const styleT = total(style);
  const layoutT = total(layout);
  const inWin = (e) => e.ts >= ws && e.ts < we;
  const styleEv = events.filter((e) => e.name === STYLE_NAME && inWin(e));
  const layoutEv = events.filter((e) => e.name === LAYOUT_NAME && inWin(e));
  const kinds = Object.fromEntries(GC_KINDS.map(([k]) => [`gc_${k}`, 0]));
  for (const e of gcEv.filter(inWin)) {
    const k = gcKind(e.name);
    if (k) kinds[`gc_${k}`] += 1;
  }
  // 最も外側の GC 区間の数（包含される区間は数えない）。
  let outer = 0;
  let end = -Infinity;
  for (const e of [...gcEv.filter(inWin)].sort((x, y) => x.ts - y.ts || y.dur - x.dur)) {
    if (e.ts >= end) outer += 1;
    end = Math.max(end, e.ts + (e.dur ?? 0));
  }
  // 引数の欠落は 0 に数える。layout の窓での欠落は reduceTrace が無効ランにする。
  const sum = (arr, [, , f]) => arr.reduce((n, e) => n + (Number.isFinite(f(e)) ? f(e) : 0), 0);
  const r = Math.round;
  return {
    len_us: r(len), gc_us: r(gcT), style_us: r(styleT), layout_us: r(layoutT), other_us: r(len) - r(gcT) - r(styleT) - r(layoutT),
    gc_n: outer, ...kinds, style_n: styleEv.length, layout_n: layoutEv.length,
    elements: sum(styleEv, QUANTITIES[0]),
    dirty: sum(layoutEv, QUANTITIES[1]),
    objects: sum(layoutEv, QUANTITIES[2]),
  };
}

/** 窓の中で始まった UpdateLayoutTree・Layout のうち、量の引数が有限数でないものの名前。 */
function missingQuantities(events, ws, we) {
  const inWin = events.filter((e) => e.ts >= ws && e.ts < we);
  return QUANTITIES.filter(([, name, f]) => inWin.some((e) => e.name === name && !Number.isFinite(f(e)))).map(([q]) => q);
}

/** 別スレッドの GC 時間。スレッドごとに和集合を取ってから足す（入れ子を二重に数えない）。 */
function otherThreadGc(events, ws, we) {
  const byThread = new Map();
  for (const e of events) {
    const k = `${e.pid}:${e.tid}`;
    if (!byThread.has(k)) byThread.set(k, []);
    byThread.get(k).push(clip(e, ws, we));
  }
  return [...byThread.values()].reduce((n, iv) => n + total(union(iv)), 0);
}

/**
 * trace 全体を反復ごとの行へ。戻り値の problems が空でなければ呼び出し側が無効ランにする（fail-closed）。
 * reps 反復分の mark（a・b・c）が各 1 個ずつそろい、同じ pid・tid にあることを求める。
 */
export function reduceTrace(events, reps) {
  const problems = [];
  const marks = new Map();
  let thread = null;
  for (const e of events) {
    const m = REPS_MARK.exec(e.name ?? "");
    if (!m) continue;
    const key = `${m[1]}${m[2]}`;
    if (marks.has(key)) problems.push(`duplicate mark ${key}`);
    marks.set(key, e.ts);
    const t = `${e.pid}:${e.tid}`;
    if (thread === null) thread = t;
    else if (thread !== t) problems.push("marks span threads");
  }
  if (marks.size !== 3 * reps) problems.push(`marks ${marks.size} != ${3 * reps}`);
  const main = events.filter((e) => e.ph === "X" && `${e.pid}:${e.tid}` === thread);
  const other = events.filter((e) => e.ph === "X" && `${e.pid}:${e.tid}` !== thread && GC_NAME.test(e.name));
  const rows = [];
  for (let i = 0; i < reps; i += 1) {
    const a = marks.get(`a${i}`);
    const b = marks.get(`b${i}`);
    const c = marks.get(`c${i}`);
    if ([a, b, c].some((x) => x === undefined) || !(a <= b && b <= c)) {
      problems.push(`marks missing or unordered at ${i}`);
      continue;
    }
    const near = (ws, we) => main.filter((e) => e.ts < we && e.ts + (e.dur ?? 0) > ws);
    const op = attribute(near(a, b), a, b);
    const lay = attribute(near(b, c), b, c);
    if (lay.style_n < 1 || lay.layout_n < 1) problems.push(`no UpdateLayoutTree/Layout in layout window at ${i}`);
    if (op.other_us < -1 || lay.other_us < -1) problems.push(`class sum exceeds window at ${i}`);
    const missing = missingQuantities(main, b, c);
    if (missing.length > 0) problems.push(`quantity args missing (${missing.join(", ")}) in layout window at ${i}`);
    rows.push({ op, lay, other_thread_gc_us: Math.round(otherThreadGc(other, b, c)) });
  }
  return { rows, problems };
}

/** --names 用: イベント名・カテゴリ・件数だけ（時間は出さない）。 */
export function eventNames(events) {
  const m = new Map();
  for (const e of events) {
    const k = `${e.cat ?? ""}\t${e.name}`;
    m.set(k, (m.get(k) ?? 0) + 1);
  }
  return [...m].sort((x, y) => x[0].localeCompare(y[0])).map(([k, n]) => `${k}\t${n}`);
}
