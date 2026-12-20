#!/usr/bin/env node
// 全案を重ねた all の採否の判定（#4594）。規則は docs/reports/perf-baseline-2026-12-create-reduce.md（§70）が正。
//
//   node bench/create-reduce/judge.mjs interim --dir <agg> [--rounds n] [--chrome <env.txt>] [--json <file>]    中間判定（action: stop | continue | invalid）
//   node bench/create-reduce/judge.mjs final   --dir <agg> --precheck ok|fail --record <all.safety.json> [--json <file>] [--relaxed] [--rounds n] [--chrome <env.txt>]
//   node bench/create-reduce/judge.mjs next    --result <result.json> --list <all.list> [--previous <同じ構成の前回の result.json>]
//
// <agg> の <構成>.jsonl は 1 行 = 1 ラン（セッション, ラウンド順）。差は同じラウンドの対で取り、両側の正確な符号検定をかける。
// h-<構成>.jsonl は引き継いだ行の update、build.json は build-info.mjs の出力。
// --relaxed・--rounds は手元の試走用。--relaxed は RELAXED の印と表だけを出し、判定は出さない。
// --relaxed が無ければ正式な判定で、§70 で固定した回数（5 ラウンド、中間は 2 セッション、最後は 3 セッションまで）と違うデータは終了コード 1 で拒否する。
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { mean, median, readJsonl } from "../stage-timing/aggregate.mjs";
import { THRESH, fmt, opMean, pairDiffs, signTest, summarize, totalMean } from "../create-batch/rows-judge.mjs";
import { recordProblem } from "./safety-record.mjs";
import { ADOPT, ALPHA, DROP_ORDER, HYDRATED, LEPTOS_BROTLI, MAX_DROPS, PAYLOAD_DROP_ORDER, PAYLOAD_LIMIT, PLAN, STOP, VANILLA_CLEAR, VANILLA_SKIP, REPS, parseAllList } from "./config.mjs";
import { invalidReason } from "./validate-run.mjs";
import { CHROME, runsProblem } from "../run-data.mjs";

const layoutMean = (op) => (run) => mean(run.ops[op].layout_ms);
const diff = (a, b, pick) => summarize(pairDiffs(a, b, pick));
const material = (s, min) => s.p < ALPHA && Math.abs(s.median) >= min;

/** 差の中央値の信頼区間の上端（両側 5% の符号検定を反転した順序統計量。n=15 なら大きい方から 4 番目）。n が足りなければ Infinity。 */
export function upperBound(d) {
  const s = [...d].sort((x, y) => x - y);
  const n = s.length;
  // 反対側が c 個でも有意になる最大の c。
  let c = -1;
  while (2 * (c + 1) < n && signTest(s.map((_, i) => (i < c + 1 ? -1 : 1))).p < ALPHA) c += 1;
  return c < 0 ? Infinity : s[n - 1 - c];
}

/** 同じく下端。 */
export const lowerBound = (d) => -upperBound(d.map((x) => -x));

/** d をセッションごとに分けた中央値。 */
export function sessionMedians(d, rounds = PLAN.rounds) {
  const out = [];
  for (let i = 0; i < d.length; i += rounds) out.push(median(d.slice(i, i + rounds)));
  return out;
}

// ---- 中間判定 ----

/** create の A/A（base-aa − base）が有意かつ閾値以上に動いたか。 */
const aaMoved = (runs) => material(diff(runs["base-aa"], runs.base, opMean("create")), THRESH.createOp) || material(diff(runs["base-aa"], runs.base, totalMean("create")), THRESH.create);
const firstRows = (runs, n) => Object.fromEntries(Object.entries(runs).map(([k, v]) => [k, v.slice(0, n)]));
const shortest = (runs, names) => Math.min(...names.map((c) => runs[c]?.length ?? 0));

/**
 * 中間判定。最初の interim セッションだけを見る。A/A の確認が先、打ち切りの判断が後。採用は決めない。
 * action: invalid（A/A が動いた）| stop（基準に届く見込みが低い）| continue | short（対の数が足りない）。
 */
export function interim(allRuns, rounds = PLAN.rounds) {
  const need = PLAN.interim * rounds;
  const n = shortest(allRuns, ADOPT);
  if (n < need) return { action: "short", n, reason: `n=${n} < ${need}` };
  const runs = firstRows(allRuns, need);
  const op = diff(runs.base, runs.all, opMean("create"));
  const total = diff(runs.base, runs.all, totalMean("create"));
  const out = { n: need, op: op.median, total: total.median };
  if (aaMoved(runs)) return { ...out, action: "invalid", reason: "create の A/A（base-aa − base）が有意かつ閾値以上" };
  const low = [op.median < STOP.op && `create_op の短縮が ${STOP.op} ms 未満`, total.median < STOP.total && `create の合計の短縮が ${STOP.total} ms 未満`].filter(Boolean);
  if (low.length > 0) return { ...out, action: "stop", reason: `この回数では基準に届く見込みが低く、打ち切った（${low.join("、")}）` };
  return { ...out, action: "continue", reason: `${PLAN.sessions} セッションまで測る` };
}

/**
 * #4595（公式の条件での再判定）を省けるか。all の create の合計を vanilla と比べる。採否とは独立で、「最速になった」とは決して書かない。
 * - slower: §66.1 の (C) と同じ「実差（遅い）」。§66 は遅い側の許容差を持たないので、p50 の合算で単独 1 位でない限り create は不合格になる
 * - 中間では、さらに差の 95% 信頼区間の下端が VANILLA_CLEAR を超えるときだけ決める。決まったら最後まで変えない
 * - 最後では、さらに下端が VANILLA_SKIP を超えるときだけ省く
 * verdict: skip（省ける）| rejudge（#4595 で測る）| open（この計測では決めない）。
 */
export function vanillaGate(allRuns, action, rounds = PLAN.rounds) {
  const look = (runs) => {
    const d = pairDiffs(runs.all, runs["vanilla-base"], totalMean("create"));
    const s = summarize(d);
    return { s, low: lowerBound(d), slower: s.p < ALPHA && sessionMedians(d, rounds).every((m) => m > 0) };
  };
  if (action === "invalid" || action === "short") return { verdict: "open", at: "-", reason: "A/A が動いたか対の数が足りないので、決めない" };
  const first = look(firstRows(allRuns, PLAN.interim * rounds));
  if (first.slower && first.low > VANILLA_CLEAR) return { verdict: "skip", at: "中間", reason: "create はまだ最速ではない。#4595 の再判定は省ける" };
  if (action === "stop") return { verdict: "open", at: "中間", reason: "境目のまま打ち切ったので、決めない" };
  if (shortest(allRuns, ADOPT) < PLAN.sessions * rounds) return { verdict: "open", at: "-", reason: "最大のセッション数まで測れていないので、決めない" };
  if (aaMoved(allRuns)) return { verdict: "open", at: "最後", reason: "A/A が動いたので、決めない" };
  const last = look(allRuns);
  return last.slower && last.low > VANILLA_SKIP
    ? { verdict: "skip", at: "最後", reason: "create はまだ最速ではない。#4595 の再判定は省ける" }
    : { verdict: "rejudge", at: "最後", reason: "vanilla より遅いとは言えない。#4595 で公式の条件により測る（最速になったとは書かない）" };
}

// ---- 採否 ----

/**
 * 正式な判定に使ってよい回数か。理由を返し、問題が無ければ null。
 * 中間は 2 セッションちょうど、最後は 3 セッションまで。最後で 3 に満たないときは、打ち切り・無効・未確定のどれかにしかならない（adopt）。
 */
export function planProblem(allRuns, rounds, { interimOnly = false } = {}) {
  if (rounds !== PLAN.rounds) return `rounds is ${rounds}, not ${PLAN.rounds}`;
  const n = Math.max(...Object.values(allRuns).map((r) => r.length));
  if (interimOnly) return n === PLAN.interim * rounds ? null : `interim needs exactly ${PLAN.interim} sessions (${PLAN.interim * rounds} runs), got ${n}`;
  return n <= PLAN.sessions * rounds ? null : `more than ${PLAN.sessions} sessions (${n} runs)`;
}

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
 * 採否（規則 0〜6）。ext = { sizes: {base, all} | null, safety: "ok" | "fail" | null, safetyWhy, rounds, relaxed }。
 * 正式な判定は、§70 で固定した回数と違えば例外にする。relaxed（試走）は回数を問わず、decision は必ず "relaxed" になる。
 * 中間判定も同じデータから計算し直すので、途中の判断と食い違わない。
 * decision: adopt | reject | stopped | undecided。fails の kind（regression | payload | effect | safety）は外す手順（nextStep）が使う。
 */
export function adopt(allRuns, ext = {}) {
  const rounds = ext.rounds ?? PLAN.rounds;
  const wrong = ext.relaxed ? null : planProblem(allRuns, rounds);
  if (wrong) throw new Error(`not the fixed plan (§70): ${wrong}`);
  const look = interim(allRuns, rounds);
  // 打ち切り・無効のときは、中間までのデータだけで表を作る。
  const runs = look.action === "stop" || look.action === "invalid" ? firstRows(allRuns, look.n) : allRuns;
  const n = shortest(runs, [...ADOPT, ...HYDRATED.map((c) => `h-${c}`)]);
  const op = diff(runs.base, runs.all, opMean("create"));
  const total = diff(runs.base, runs.all, totalMean("create"));
  const perSession = sessionMedians(pairDiffs(runs.base, runs.all, totalMean("create")), rounds);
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
  const out = { n, interim: look, gate: vanillaGate(allRuns, look.action, rounds), op, total, perSession, aaOp, aaTotal, nonregs, vanilla, layout, sizes, safety: ext.safety ?? null, safetyWhy: ext.safetyWhy ?? "", fails: [] };
  if (ext.relaxed) return { ...out, decision: "relaxed", reason: "試走なので判定しない" };
  const undecided = (cause, reason) => ({ ...out, decision: "undecided", cause, reason: `${reason}（未確定。採用しない）` });
  if (ext.safety === "fail") return { ...out, fails: [{ kind: "safety", label: "安全面" }], decision: "reject", reason: `安全面: ${ext.safetyWhy || "検査に落ちた"}。数値より優先する` };
  if (look.action === "invalid") return undecided("aa", `中間の時点で、${look.reason}`);
  if (look.action === "stop") return { ...out, decision: "stopped", reason: `${look.reason}。採用しない` };
  const need = PLAN.sessions * rounds;
  if (n < need) return undecided("short", `n=${n} < ${need}`);
  if (!sizes || !ext.safety) return undecided("input", sizes ? `安全面: ${ext.safetyWhy || "入力が無い"}` : "配布物の大きさの入力が無い");
  if (aaMoved(runs)) return undecided("aa", "create の A/A（base-aa − base）が有意かつ閾値以上");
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
 * 採否の後にすること。計測値を見てから選ばないよう、外す案を規則だけで決める。
 * kinds = 不合格の種類、list = { used, dropped }。action: drop | stop | remeasure | rejudge。
 */
export function nextStep(decision, kinds, list) {
  if (decision === "adopt") return { action: "stop", reason: "採用" };
  if (decision === "stopped") return { action: "stop", reason: "打ち切り。採用しない" };
  if (kinds.includes("safety")) return { action: "stop", reason: "安全面は案を外して通さない。原因を直し、all を作り直してテストと確認からやり直す" };
  if (kinds.includes("effect")) return { action: "stop", reason: "短縮が足りない。外しても良くなる根拠が無いので採用しない" };
  if (list.dropped.length >= MAX_DROPS) return { action: "stop", reason: `外せる上限（${MAX_DROPS}）に達した` };
  const slow = kinds.includes("regression");
  const name = (slow ? DROP_ORDER : PAYLOAD_DROP_ORDER).find((c) => list.used.includes(c));
  return { action: "drop", name, reason: slow ? "非退行で不合格。決めた順の先頭を外す" : "配布物の大きさだけで不合格。単独で増える gzip が最も大きい案を外す" };
}

/**
 * 未確定の後にすること。同じ構成・同じ規則で 1 回だけ測り直し、2 回続いたら「未確定」で止める（中間・最後のどちらで動いても、合わせて 1 回）。
 * 当たらなければ null。前の値は混ぜず、両方の判定を報告に残す。
 */
export function afterUnsettled(result, previous = null) {
  if (result.decision !== "undecided") return null;
  if (result.cause === "input") return { action: "rejudge", reason: "足りない記録を揃えて、同じ計測値で判定をやり直す（測り直さない）" };
  if (previous === null) return { action: "remeasure", reason: "同じ構成・同じ規則で 1 回だけ、最初のセッションから測り直す。前の値は混ぜず、報告に残す" };
  if (JSON.stringify(previous.patches) !== JSON.stringify(result.patches)) throw new Error("--previous was measured with different patches");
  if (afterUnsettled(previous)?.action !== "remeasure") throw new Error("--previous was not undecided; it does not count as a retry");
  return { action: "stop", reason: "2 回続けて未確定。「未確定」として止める" };
}

// ---- 表示 ----

const cell = (s) => `${fmt(s.median)} [${fmt(s.range[0])}, ${fmt(s.range[1])}]（${s.pos}/${s.neg}、p=${fmt(s.p, 4)}）`;
const VERDICT = { ok: "悪化なし", slower: "悪化", undecided: "判定なし" };
const RELAXED_HEAD = "**RELAXED: 規則を緩めた試走で、計測ではない。以下の値を判定に使わない。**";
const RELAXED = "- 判定: 出さない（試走。回数・静かさ・構成のどれかを緩めているので、値を結論に使わない）";

const aaNote = (identical) =>
  identical === null ? [] : ["", identical ? "- base-aa は base と同一バイト。A/A は、測り方と順番のばらつきの確認になる" : "- base-aa は base とバイト列が違う。A/A には、ビルドの違いによる差も含まれる"];

export function renderAdopt(r, { aaIdentical = null } = {}) {
  const relaxed = r.decision === "relaxed";
  // 非退行の読みは採否の一部なので、最大まで測ったときだけ出す。
  const judged = !relaxed && r.interim.action === "continue";
  const L = [...(relaxed ? [RELAXED_HEAD, ""] : []), `n（ラウンドの対）= ${r.n}`, "", "| 比較（差 base − all、正なら all が速い） | 中央値 [範囲] ms（正/負、p） | 閾値 |", "|---|---|---|"];
  L.push(`| create_op | ${cell(r.op)} | ${THRESH.createOp} |`, `| create 合計 | ${cell(r.total)} | ${THRESH.create} |`);
  L.push(`| A/A create_op（base-aa − base） | ${cell(r.aaOp)} | ${THRESH.createOp} |`, `| A/A create 合計（base-aa − base） | ${cell(r.aaTotal)} | ${THRESH.create} |`, `| 参考: layout_ms | ${cell(r.layout)} | - |`, ...aaNote(aaIdentical));
  L.push("", `- create 合計のセッションごとの中央値: ${r.perSession.map((m) => fmt(m)).join(", ")}`);
  L.push("", "| 非退行（all − base、正なら all が遅い） | op ms / 参考: 上端（閾値 0.005） | 合計 ms / 参考: 上端（閾値 0.05） | A/A の op / 合計 | 結果 |", "|---|---|---|---|---|");
  for (const x of r.nonregs) L.push(`| ${x.label} | ${cell(x.o.s)} / ${fmt(x.o.ub)} | ${cell(x.t.s)} / ${fmt(x.t.ub)} | ${cell(x.o.a)} / ${cell(x.t.a)} | ${judged ? VERDICT[x.verdict] : "-"}${judged && x.why ? `（${x.why}）` : ""} |`);
  L.push("", `- 中間判定（最初の ${PLAN.interim} セッション）: ${relaxed ? "出さない（試走）" : `${r.interim.action}（${r.interim.reason}）`}`);
  L.push("", "| vanilla との残りの差（正なら vanilla が速い。採否に使わない） | op ms | 合計 ms | 参考: base の op / 合計 |", "|---|---|---|---|");
  for (const x of r.vanilla) L.push(`| ${x.name} | ${cell(x.all.op)} | ${cell(x.all.total)} | ${cell(x.base.op)} / ${cell(x.base.total)} |`);
  L.push("", `- #4595 に進むか: ${relaxed ? "出さない（試走）" : `${r.gate.verdict}（${r.gate.at}。${r.gate.reason}）`}`);
  const s = r.sizes;
  L.push("", `- 配布物の gzip 合計（all / base）: ${s ? `${s.all.gzip} / ${s.base.gzip} B` : "未入力"}（上限 ${PAYLOAD_LIMIT} B = leptos の gzip 合計）`);
  L.push(`- 参考: Brotli 合計（all / base / leptos）: ${s ? `${s.all.brotli} / ${s.base.brotli} / ${LEPTOS_BROTLI} B` : "未入力"}。合否に使わない`);
  L.push(`- 安全面: ${r.safety ?? "記録なし"}${r.safetyWhy ? `（${r.safetyWhy}）` : ""}`, "", relaxed ? RELAXED : `- 判定: ${r.decision}（${r.reason}）`);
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
/** 集計に入れてよいデータか（bench/run-data.mjs）。試走（relaxed）だけは、反復数を先頭のランに合わせる。 */
export function dataProblem(runs, { rounds = PLAN.rounds, relaxed = false, chrome = null } = {}) {
  const reps = relaxed ? Object.values(runs)[0][0]?.reps : REPS;
  return runsProblem(runs, { rounds, chrome, invalid: (run, name, kind) => invalidReason([run], name, kind, reps) });
}

const readJson = (f) => JSON.parse(readFileSync(f, "utf8"));

export function parse(argv) {
  const [cmd, ...rest] = argv;
  const o = { cmd, relaxed: false, rounds: PLAN.rounds };
  for (let i = 0; i < rest.length; i += 1) {
    const k = rest[i].replace(/^--/, "");
    if (k === "relaxed") o.relaxed = true;
    else if (["dir", "json", "precheck", "record", "result", "previous", "list", "rounds", "chrome"].includes(k) && rest[i + 1]) o[k] = rest[(i += 1)];
    else throw new Error(`unknown or incomplete option ${rest[i]}`);
  }
  const need = { interim: ["dir"], final: ["dir", "precheck", "record"], next: ["result", "list"] }[cmd];
  if (!need) throw new Error("usage: judge.mjs interim|final|next ...");
  for (const k of need) if (!o[k]) throw new Error(`--${k} is required`);
  if (o.precheck && !["ok", "fail"].includes(o.precheck)) throw new Error("--precheck needs ok|fail");
  o.rounds = Number(o.rounds);
  if (!Number.isInteger(o.rounds) || o.rounds < 1) throw new Error("--rounds must be a positive integer");
  return o;
}

function main(argv) {
  const o = parse(argv);
  const load = (names) => {
    const runs = readDir(o.dir, names);
    const chrome = o.chrome ? (/^chrome: .*$/m.exec(readFileSync(o.chrome, "utf8"))?.[0].match(CHROME)?.[1] ?? "(not in env.txt)") : null;
    const why = dataProblem(runs, { rounds: o.rounds, relaxed: o.relaxed, chrome });
    if (why) throw new Error(`bad data: ${why}`);
    return runs;
  };
  if (o.cmd === "next") {
    const r = readJson(o.result);
    console.log(JSON.stringify(afterUnsettled(r, o.previous ? readJson(o.previous) : null) ?? nextStep(r.decision, r.fails, parseAllList(readFileSync(o.list, "utf8")))));
    return;
  }
  if (o.cmd === "interim") {
    const runs = load(ADOPT);
    const wrong = o.relaxed ? null : planProblem(runs, o.rounds, { interimOnly: true });
    if (wrong) throw new Error(`not the fixed plan (§70): ${wrong}`);
    const r = interim(runs, o.rounds);
    if (r.action === "short") throw new Error(`interim needs ${PLAN.interim} sessions: ${r.reason}`);
    const out = { ...(o.relaxed ? { relaxed: true } : {}), ...r, vanilla: vanillaGate(runs, r.action, o.rounds) };
    if (o.json) writeFileSync(o.json, `${JSON.stringify(out, null, 2)}\n`);
    console.log(o.relaxed ? `RELAXED ${r.action}` : r.action);
    return;
  }
  const buildFile = join(o.dir, "build.json");
  const { sizes = null, patches = {}, aaIdentical = null } = existsSync(buildFile) ? readJson(buildFile) : {};
  const runs = load([...ADOPT, ...HYDRATED.map((c) => `h-${c}`)]);
  const r = adopt(runs, { sizes, rounds: o.rounds, relaxed: o.relaxed, ...safetyOf(o.precheck, existsSync(o.record) ? readJson(o.record) : null, patches.all) });
  console.log(renderAdopt(r, { aaIdentical }));
  if (o.json && !o.relaxed) writeFileSync(o.json, `${JSON.stringify({ decision: r.decision, cause: r.cause ?? null, reason: r.reason, interim: r.interim.action, vanilla: r.gate.verdict, patches, n: r.n, fails: [...new Set(r.fails.map((f) => f.kind))] }, null, 2)}\n`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    main(process.argv.slice(2));
  } catch (e) {
    console.error(`[create-reduce-judge] ${e.message}`);
    process.exitCode = 1;
  }
}
