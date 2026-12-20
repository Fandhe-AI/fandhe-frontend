#!/usr/bin/env node
// create の操作時間を縮める案の選別（段階 1）と採否（段階 2）の判定（#4594）。規則は docs/reports/perf-baseline-2026-12-create-reduce.md（§70）が正。
//
//   node bench/create-reduce/judge.mjs screen --dir <agg> [--json <kept.json>] [--relaxed]
//   node bench/create-reduce/judge.mjs adopt  --dir <agg> --precheck ok|fail --record <all.safety.json> [--json <file>] [--relaxed]
//   node bench/create-reduce/judge.mjs next   --result <result.json> [--previous <同じ構成の前回の result.json>] [--stage1 <kept.json> --list <all.list>]
//
// <agg> の <構成>.jsonl は 1 行 = 1 ラン（セッション, ラウンド順）。差は同じラウンドの対で取り、両側の正確な符号検定をかける。
// h-<構成>.jsonl は引き継いだ行の update、trace-<構成>.jsonl は参考の trace ラン、build.json は build-info.mjs の出力。
// --relaxed は手元の試走用。表だけを出し、判定は出さない。
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { mean, readJsonl } from "../stage-timing/aggregate.mjs";
import { MIN_N, THRESH, fmt, opMean, pairDiffs, sessionMedians, signTest, summarize, totalMean } from "../create-batch/rows-judge.mjs";
import { recordProblem } from "./safety-record.mjs";
import { ADOPT, ALPHA, CANDIDATES, DROP_ORDER, HYDRATED, LEPTOS_BROTLI, MAX_DROPS, PAYLOAD_LIMIT, PLAN, SCREEN, SCREEN_THRESH, parseAllList } from "./config.mjs";

const layoutMean = (op) => (run) => mean(run.ops[op].layout_ms);
const diff = (a, b, pick) => summarize(pairDiffs(a, b, pick));
const material = (s, min) => s.p < ALPHA && Math.abs(s.median) >= min;

/** Holm の補正後 p。入力と同じ順で返す。 */
export function holm(ps) {
  const order = ps.map((p, i) => [p, i]).sort((x, y) => x[0] - y[0]);
  const out = new Array(ps.length);
  let max = 0;
  order.forEach(([p, i], k) => {
    max = Math.max(max, Math.min(1, p * (ps.length - k)));
    out[i] = max;
  });
  return out;
}

/** 差の中央値の信頼区間の上端（両側 5% の符号検定を反転した順序統計量。n=15 なら大きい方から 4 番目）。n が足りなければ Infinity。 */
export function upperBound(d) {
  const s = [...d].sort((x, y) => x - y);
  const n = s.length;
  // 反対側が c 個でも有意になる最大の c。
  let c = -1;
  while (2 * (c + 1) < n && signTest(s.map((_, i) => (i < c + 1 ? -1 : 1))).p < ALPHA) c += 1;
  return c < 0 ? Infinity : s[n - 1 - c];
}

// ---- 段階 1 ----

/** 選別。status: selected（残す案あり）| none（残す案なし）| invalid（A/A が動いた）| undecided（対の数が足りない）。 */
export function screen(runs, candidates = CANDIDATES) {
  const need = PLAN.screen.sessions * PLAN.screen.rounds;
  const n = Math.min(...["base", "base-aa", ...candidates].map((c) => runs[c]?.length ?? 0));
  const aa = { op: diff(runs["base-aa"], runs.base, opMean("create")), total: diff(runs["base-aa"], runs.base, totalMean("create")), layout: diff(runs["base-aa"], runs.base, layoutMean("create")) };
  const rows = candidates.map((name) => ({
    name,
    op: diff(runs.base, runs[name], opMean("create")),
    total: diff(runs.base, runs[name], totalMean("create")),
    layout: diff(runs.base, runs[name], layoutMean("create")),
  }));
  const adj = holm(rows.map((r) => r.op.p));
  rows.forEach((r, i) => {
    r.adj = adj[i];
    r.worse = material(r.total, SCREEN_THRESH.total) && r.total.median < 0;
    r.faster = r.adj < ALPHA && r.op.median >= SCREEN_THRESH.op;
    r.keep = r.faster && !r.worse;
  });
  const out = { n, aa, rows, kept: [] };
  if (n < need) return { ...out, status: "undecided", cause: "short", reason: `n=${n} < ${need}（未検証）` };
  // A/A には補正をかけない。補正すると無効にしにくくなるため。
  if (material(aa.op, SCREEN_THRESH.op) || material(aa.total, SCREEN_THRESH.total)) {
    return { ...out, status: "invalid", cause: "aa", reason: "A/A（base-aa − base）が有意かつ閾値以上。選別全体を無効にする" };
  }
  const kept = rows.filter((r) => r.keep).map((r) => r.name);
  return { ...out, kept, status: kept.length > 0 ? "selected" : "none", reason: kept.length > 0 ? `残す: ${kept.join("、")}` : "残す案が無い。段階 2 は行わない" };
}

// ---- 段階 2 ----

/** 1 つの操作の非退行（§69.4 と同じ形）。d は all − base（正なら all が遅い）。verdict: ok | slower | undecided。open（悪化を否定できない）は参考で、判定に使わない。 */
export function nonreg(label, [base, aa, all], op) {
  const judge = (pick, min) => {
    const d = pairDiffs(all, base, pick(op));
    const a = diff(aa, base, pick(op));
    const s = summarize(d);
    const ub = upperBound(d);
    return { s, ub, a, aaHit: material(a, min), slower: material(s, min) && s.median > 0, open: ub >= min };
  };
  const o = judge(opMean, THRESH.nonregOp);
  const t = judge(totalMean, THRESH.nonregTotal);
  if (o.aaHit || t.aaHit) return { label, o, t, verdict: "undecided", why: "A/A が閾値以上に動いた" };
  if (o.slower || t.slower) return { label, o, t, verdict: "slower", why: "" };
  return { label, o, t, verdict: "ok", why: o.open || t.open ? "参考: 上端が閾値以上で、閾値以上の悪化を否定はできない" : "" };
}

/**
 * 安全面（規則 6）。precheck はビルド直後の確認、record はブラウザの XSS 回帰テストと契約テストの記録（safety-record.mjs）。
 * 記録が無い・計測したパッチの記録でないときは null（未確定）、どちらかに落ちていれば fail。
 */
export function safetyOf(precheck, record, patchSha) {
  if (precheck === "fail") return { safety: "fail", safetyWhy: "ビルド直後の確認に落ちた" };
  if (precheck !== "ok") return { safety: null, safetyWhy: "ビルド直後の確認の結果が無い" };
  if (!record) return { safety: null, safetyWhy: "ブラウザの XSS 回帰テストと契約テストの記録（all.safety.json）が無い" };
  if (!patchSha || record.patch !== patchSha) return { safety: null, safetyWhy: "テストの記録のパッチの sha256 が、計測したパッチと違う" };
  const why = recordProblem(record);
  return why ? { safety: "fail", safetyWhy: `ブラウザの XSS 回帰テストか契約テストに落ちた（${why}）` } : { safety: "ok", safetyWhy: "" };
}

/**
 * 採否（規則 0〜6）。ext = { sizes: {base, all} | null, safety: "ok" | "fail" | null, safetyWhy }。
 * decision: adopt | reject | undecided。fails の kind（regression | payload | effect | safety）は外す手順（nextStep）が使う。
 */
export function adopt(runs, ext = {}) {
  const n = Math.min(...ADOPT.map((c) => runs[c]?.length ?? 0), ...HYDRATED.map((c) => runs[`h-${c}`]?.length ?? 0));
  const op = diff(runs.base, runs.all, opMean("create"));
  const total = diff(runs.base, runs.all, totalMean("create"));
  const perSession = sessionMedians(pairDiffs(runs.base, runs.all, totalMean("create")));
  const aaOp = diff(runs["base-aa"], runs.base, opMean("create"));
  const aaTotal = diff(runs["base-aa"], runs.base, totalMean("create"));
  const trio = ["base", "base-aa", "all"];
  const mount = trio.map((c) => runs[c]);
  const nonregs = [
    nonreg("update", mount, "update"),
    nonreg("clear", mount, "clear"),
    nonreg("update（引き継いだ行）", trio.map((c) => runs[`h-${c}`]), "update"),
  ];
  const vanilla = ["create", "update", "clear"].map((name) => ({
    name,
    all: { op: diff(runs.all, runs["vanilla-base"], opMean(name)), total: diff(runs.all, runs["vanilla-base"], totalMean(name)) },
    base: { op: diff(runs.base, runs["vanilla-base"], opMean(name)), total: diff(runs.base, runs["vanilla-base"], totalMean(name)) },
  }));
  const layout = diff(runs.base, runs.all, layoutMean("create"));
  const sizes = ext.sizes ?? null;
  const out = { n, op, total, perSession, aaOp, aaTotal, nonregs, vanilla, layout, sizes, safety: ext.safety ?? null, safetyWhy: ext.safetyWhy ?? "", fails: [] };
  const undecided = (cause, reason) => ({ ...out, decision: "undecided", cause, reason: `${reason}（未確定。採用しない）` });
  if (ext.safety === "fail") return { ...out, fails: [{ kind: "safety", label: "安全面" }], decision: "reject", reason: `安全面: ${ext.safetyWhy || "検査に落ちた"}。数値より優先する` };
  if (n < MIN_N) return undecided("short", `n=${n} < ${MIN_N}`);
  if (!sizes || !ext.safety) return undecided("input", sizes ? `安全面: ${ext.safetyWhy || "入力が無い"}` : "配布物の大きさの入力が無い");
  if (material(aaOp, THRESH.createOp) || material(aaTotal, THRESH.create)) return undecided("aa", "create の A/A（base-aa − base）が有意かつ閾値以上");
  for (const r of nonregs) if (r.verdict === "slower") out.fails.push({ kind: "regression", label: `${r.label} の悪化` });
  if (!(sizes.all.gzip < PAYLOAD_LIMIT)) out.fails.push({ kind: "payload", label: "配布物の大きさ" });
  if (!(op.sig && op.median >= THRESH.createOp)) out.fails.push({ kind: "effect", label: "create_op の短縮" });
  if (!(total.sig && total.median >= THRESH.create && perSession.every((m) => m > 0))) out.fails.push({ kind: "effect", label: "create の合計の短縮" });
  if (out.fails.length > 0) return { ...out, decision: "reject", reason: `${out.fails.map((f) => f.label).join("、")} で不合格` };
  const open = nonregs.filter((r) => r.verdict === "undecided");
  if (open.length > 0) return undecided("aa", open.map((r) => `${r.label}: ${r.why}`).join("、"));
  return { ...out, decision: "adopt", reason: "規則 1〜6 をすべて満たす" };
}

/**
 * 段階 2 の後にすること。計測値を見てから選ばないよう、外す案を規則だけで決める。
 * stage1 = kept.json、kinds = 不合格の種類、list = { used, dropped }。action: drop | stop | remeasure | rejudge。
 */
export function nextStep(stage1, decision, kinds, list) {
  if (decision === "adopt") return { action: "stop", reason: "採用" };
  if (kinds.includes("safety")) return { action: "stop", reason: "安全面は案を外して通さない。原因を直し、直した案は段階 1 からやり直す" };
  if (kinds.includes("effect")) return { action: "stop", reason: "短縮が足りない。外しても良くなる根拠が無いので採用しない" };
  if (list.dropped.length >= MAX_DROPS) return { action: "stop", reason: `外せる上限（${MAX_DROPS}）に達した` };
  if (list.used.length <= 1) return { action: "stop", reason: "外すと案が残らない" };
  if (kinds.includes("regression")) return { action: "drop", name: DROP_ORDER.find((c) => list.used.includes(c)), reason: "非退行で不合格。決めた順の先頭を外す" };
  // 配布物の大きさ: 段階 1 の「増えた gzip ÷ 縮んだ create_op」が最も大きい案を外す。
  const cost = (c) => (stage1.gzipDelta?.[c] ?? Number.NaN) / stage1.opGain[c];
  if (!list.used.every((c) => Number.isFinite(cost(c)))) throw new Error("stage 1 sizes are missing");
  const name = [...list.used].sort((x, y) => cost(y) - cost(x) || x.localeCompare(y))[0];
  return { action: "drop", name, reason: "配布物の大きさで不合格。1 ms あたりの増分が最も大きい案を外す" };
}

/**
 * 無効・未確定の後にすること（両段階で共通）。同じ構成・同じ規則で 1 回だけ測り直し、2 回続いたら「未確定」で止める。
 * 当たらなければ null。前の値は混ぜず、両方の判定を報告に残す。
 */
export function afterUnsettled(result, previous = null) {
  if (result.outcome !== "invalid" && result.outcome !== "undecided") return null;
  if (result.cause === "input") return { action: "rejudge", reason: "足りない記録を揃えて、同じ計測値で判定をやり直す（測り直さない）" };
  if (previous === null) return { action: "remeasure", reason: "同じ構成・同じ規則で 1 回だけ測り直す。前の値は混ぜず、報告に残す" };
  if (JSON.stringify(previous.patches) !== JSON.stringify(result.patches)) throw new Error("--previous was measured with different patches");
  if (afterUnsettled(previous)?.action !== "remeasure") throw new Error("--previous was not invalid or undecided; it does not count as a retry");
  return { action: "stop", reason: "2 回続けて無効か未確定。「未確定」として止める" };
}

// ---- 表示 ----

const cell = (s) => `${fmt(s.median)} [${fmt(s.range[0])}, ${fmt(s.range[1])}]（${s.pos}/${s.neg}、p=${fmt(s.p, 4)}）`;
const VERDICT = { ok: "悪化なし", slower: "悪化", undecided: "判定なし" };
const RELAXED = "- 判定: 出さない（試走。回数・静かさ・構成のどれかを緩めているので、値を結論に使わない）";

/** trace ランの参考値。窓ごとの、GC の区間の数の平均と、GC が重なった反復の割合。 */
export function gcReference(traces) {
  return Object.entries(traces).map(([name, runs]) => {
    const rows = runs.flatMap((r) => r.rows);
    const win = (k) => ({ count: mean(rows.map((r) => r[k].gc_n)), rate: mean(rows.map((r) => (r[k].gc_n > 0 ? 1 : 0))) });
    return { name, runs: runs.length, op: win("op"), lay: win("lay") };
  });
}

function renderGc(traces) {
  if (!traces || Object.keys(traces).length === 0) return [];
  const L = ["", "参考: GC の回数（trace ラン。判定に使わない）", "", "| 構成 | ラン数 | op の窓: 1 反復の回数 / 重なる反復の割合 | layout の窓: 同 |", "|---|---|---|---|"];
  const f = (w) => `${fmt(w.count, 2)} / ${(w.rate * 100).toFixed(1)}%`;
  for (const r of gcReference(traces)) L.push(`| ${r.name} | ${r.runs} | ${f(r.op)} | ${f(r.lay)} |`);
  return L;
}

const aaNote = (identical) =>
  identical === null ? [] : ["", identical ? "- base-aa は base と同一バイト。A/A は、測り方と順番のばらつきの確認になる" : "- base-aa は base とバイト列が違う。A/A には、ビルドの違いによる差も含まれる"];

export function renderScreen(r, { relaxed = false, traces = null, sizes = null, aaIdentical = null } = {}) {
  const L = [`n（ラウンドの対）= ${r.n}`, "", "| 案（差 base − 案、正なら案が速い） | create_op 中央値 [範囲] ms（正/負、p） | 補正後 p | create 合計 ms | 参考: layout_ms | 結果 |", "|---|---|---|---|---|---|"];
  for (const x of r.rows) {
    const why = x.keep ? "条件を満たす" : x.worse ? "合計が悪化" : `この回数では確かめられなかった${x.op.median < 0 ? "（中央値は遅い向き）" : ""}`;
    L.push(`| ${x.name} | ${cell(x.op)} | ${fmt(x.adj, 4)} | ${cell(x.total)} | ${cell(x.layout)} | ${relaxed ? "-" : why} |`);
  }
  L.push("", "| A/A（base-aa − base） | 中央値 [範囲] ms（正/負、p） | 無効にする閾値 |", "|---|---|---|");
  L.push(`| create_op | ${cell(r.aa.op)} | ${SCREEN_THRESH.op} |`, `| create 合計 | ${cell(r.aa.total)} | ${SCREEN_THRESH.total} |`, `| 参考: layout_ms | ${cell(r.aa.layout)} | - |`, ...aaNote(aaIdentical));
  if (sizes) {
    L.push("", "| 構成 | gzip B（base との差） | Brotli B（base との差） |", "|---|---|---|");
    for (const [c, s] of Object.entries(sizes)) L.push(`| ${c} | ${s.gzip}（${s.gzip - sizes.base.gzip}） | ${s.brotli}（${s.brotli - sizes.base.brotli}） |`);
  }
  L.push(...renderGc(traces), "", relaxed ? RELAXED : `- 判定: ${r.status}（${r.reason}）`);
  return L.join("\n");
}

export function renderAdopt(r, { relaxed = false, traces = null, aaIdentical = null } = {}) {
  const L = [`n（ラウンドの対）= ${r.n}`, "", "| 比較（差 base − all、正なら all が速い） | 中央値 [範囲] ms（正/負、p） | 閾値 |", "|---|---|---|"];
  L.push(`| create_op | ${cell(r.op)} | ${THRESH.createOp} |`, `| create 合計 | ${cell(r.total)} | ${THRESH.create} |`);
  L.push(`| A/A create_op（base-aa − base） | ${cell(r.aaOp)} | ${THRESH.createOp} |`, `| A/A create 合計（base-aa − base） | ${cell(r.aaTotal)} | ${THRESH.create} |`, `| 参考: layout_ms | ${cell(r.layout)} | - |`, ...aaNote(aaIdentical));
  L.push("", `- create 合計のセッションごとの中央値: ${r.perSession.map((m) => fmt(m)).join(", ")}`);
  L.push("", "| 非退行（all − base、正なら all が遅い） | op ms / 参考: 上端（閾値 0.005） | 合計 ms / 参考: 上端（閾値 0.05） | A/A の op / 合計 | 結果 |", "|---|---|---|---|---|");
  for (const x of r.nonregs) L.push(`| ${x.label} | ${cell(x.o.s)} / ${fmt(x.o.ub)} | ${cell(x.t.s)} / ${fmt(x.t.ub)} | ${cell(x.o.a)} / ${cell(x.t.a)} | ${relaxed ? "-" : VERDICT[x.verdict]}${!relaxed && x.why ? `（${x.why}）` : ""} |`);
  L.push("", "| vanilla との残りの差（正なら vanilla が速い。判定に使わない） | op ms | 合計 ms | 参考: base の op / 合計 |", "|---|---|---|---|");
  for (const x of r.vanilla) L.push(`| ${x.name} | ${cell(x.all.op)} | ${cell(x.all.total)} | ${cell(x.base.op)} / ${cell(x.base.total)} |`);
  const s = r.sizes;
  L.push("", `- 配布物の gzip 合計（all / base）: ${s ? `${s.all.gzip} / ${s.base.gzip} B` : "未入力"}（上限 ${PAYLOAD_LIMIT} B = leptos の gzip 合計）`);
  L.push(`- 参考: Brotli 合計（all / base / leptos）: ${s ? `${s.all.brotli} / ${s.base.brotli} / ${LEPTOS_BROTLI} B` : "未入力"}。合否に使わない`);
  L.push(`- 安全面: ${r.safety ?? "記録なし"}${r.safetyWhy ? `（${r.safetyWhy}）` : ""}`, ...renderGc(traces), "", relaxed ? RELAXED : `- 判定: ${r.decision}（${r.reason}）`);
  return L.join("\n");
}

// ---- 入口 ----

function readDir(dir, names) {
  const runs = {};
  for (const c of names) {
    const f = join(dir, `${c}.jsonl`);
    if (!existsSync(f)) throw new Error(`${c}.jsonl is missing in the aggregate directory`);
    runs[c] = readJsonl(f);
  }
  return runs;
}
const readTraces = (dir, names) => Object.fromEntries(names.filter((c) => existsSync(join(dir, `trace-${c}.jsonl`))).map((c) => [c, readJsonl(join(dir, `trace-${c}.jsonl`))]).filter(([, r]) => r.length > 0));
const readJson = (f) => JSON.parse(readFileSync(f, "utf8"));

export function parse(argv) {
  const [cmd, ...rest] = argv;
  const o = { cmd, relaxed: false };
  for (let i = 0; i < rest.length; i += 1) {
    const k = rest[i].replace(/^--/, "");
    if (k === "relaxed") o.relaxed = true;
    else if (["dir", "json", "precheck", "record", "stage1", "result", "previous", "list"].includes(k) && rest[i + 1]) o[k] = rest[(i += 1)];
    else throw new Error(`unknown or incomplete option ${rest[i]}`);
  }
  const need = { screen: ["dir"], adopt: ["dir", "precheck", "record"], next: ["result"] }[cmd];
  if (!need) throw new Error("usage: judge.mjs screen|adopt|next ...");
  for (const k of need) if (!o[k]) throw new Error(`--${k} is required`);
  if (o.precheck && !["ok", "fail"].includes(o.precheck)) throw new Error("--precheck needs ok|fail");
  return o;
}

function main(argv) {
  const o = parse(argv);
  if (o.cmd === "next") {
    const r = readJson(o.result);
    let step = afterUnsettled(r, o.previous ? readJson(o.previous) : null);
    if (step === null && r.stage === "screen") step = r.status === "selected" ? { action: "adopt", reason: "残した案で all を作り、段階 2 へ進む" } : { action: "stop", reason: "残す案が無い（採用なし）" };
    if (step === null) {
      if (!o.stage1 || !o.list) throw new Error("--stage1 and --list are required for a stage 2 result");
      step = nextStep(readJson(o.stage1), r.decision, r.fails, parseAllList(readFileSync(o.list, "utf8")));
    }
    console.log(JSON.stringify(step));
    return;
  }
  const buildFile = join(o.dir, "build.json");
  const { sizes = null, patches = {}, aaIdentical = null } = existsSync(buildFile) ? readJson(buildFile) : {};
  if (o.cmd === "screen") {
    // 試走だけ、無い案を飛ばせる。計測では 1 つでも欠ければ readDir が止める。
    const cands = o.relaxed ? CANDIDATES.filter((c) => existsSync(join(o.dir, `${c}.jsonl`))) : CANDIDATES;
    const r = screen(readDir(o.dir, ["base", "base-aa", ...cands]), cands);
    console.log(renderScreen(r, { relaxed: o.relaxed, traces: readTraces(o.dir, SCREEN), sizes, aaIdentical }));
    if (o.json && !o.relaxed) {
      if (!sizes) throw new Error("build.json is required for --json");
      const pick = (f) => Object.fromEntries(r.rows.map((x) => [x.name, f(x)]));
      writeFileSync(o.json, `${JSON.stringify({ stage: "screen", status: r.status, outcome: r.status, cause: r.cause ?? null, patches, n: r.n, kept: r.kept, opGain: pick((x) => x.op.median), gzipDelta: pick((x) => sizes[x.name].gzip - sizes.base.gzip) }, null, 2)}\n`);
    }
    return;
  }
  const names = [...ADOPT, ...HYDRATED.map((c) => `h-${c}`)].filter((c) => !o.relaxed || existsSync(join(o.dir, `${c}.jsonl`)));
  const runs = readDir(o.dir, names);
  if (o.relaxed) {
    // all が無い試走では base-aa を代わりに置き、集計が最後まで動くことだけを見る。
    runs.all ??= runs["base-aa"];
    runs["h-all"] ??= runs["h-base-aa"];
  }
  const safety = safetyOf(o.precheck, existsSync(o.record) ? readJson(o.record) : null, patches.all);
  const r = adopt(runs, { sizes: sizes && o.relaxed ? { all: sizes["base-aa"], ...sizes } : sizes, ...safety });
  console.log(renderAdopt(r, { relaxed: o.relaxed, traces: readTraces(o.dir, ADOPT), aaIdentical }));
  if (o.json && !o.relaxed) writeFileSync(o.json, `${JSON.stringify({ stage: "adopt", decision: r.decision, outcome: r.decision, cause: r.cause ?? null, patches, n: r.n, fails: [...new Set(r.fails.map((f) => f.kind))] }, null, 2)}\n`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    main(process.argv.slice(2));
  } catch (e) {
    console.error(`[create-reduce-judge] ${e.message}`);
    process.exitCode = 1;
  }
}
