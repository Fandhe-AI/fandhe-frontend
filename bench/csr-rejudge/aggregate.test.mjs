// aggregate.mjs・order.mjs の純関数テスト（素の node 実行、合成データ）。
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { additivityViolations, checkComplete, fStats, fVerdict, litClearUndecided, loadRuns, locate, midMedian, outliers, passFail, pairs, payloadVerdict, pickX, rank, render, renderS, round1, standing, testPairs, PAYLOAD, baselineOf } from "./aggregate.mjs";
import { before, FRAMEWORKS, order, ROUNDS, scopeOf, SCOPES } from "./order.mjs";

const st = (mean_ms, p50_ms = mean_ms) => ({ iters: 100, mean_ms, p50_ms, p95_ms: mean_ms + 0.2, min_ms: 0 });
const mkRun = (total, op, p50 = total) => {
  const r = {};
  for (const s of ["create", "update", "clear"]) {
    r[`${s}_ms`] = st(total, p50);
    r[`${s}_op_ms`] = st(op);
    r[`${s}_layout_ms`] = st(total - op);
  }
  return r;
};
const mk = (session, round, fw, total, op, p50) => ({ session, round, fw, run: mkRun(total, op, p50) });

// 順序表: 各ラウンドが 7 種を 1 回ずつ含み、各位置に各 FW が 1 回ずつ現れる。
for (const s of [1, 2, 3]) {
  const perPos = FRAMEWORKS.map(() => new Set());
  for (let k = 1; k <= ROUNDS; k += 1) {
    const o = order(s, k);
    assert.deepEqual([...o].sort(), [...FRAMEWORKS].sort());
    o.forEach((fw, i) => perPos[i].add(fw));
  }
  perPos.forEach((set) => assert.ok(set.size >= ROUNDS));
}
assert.deepEqual(order(1, 2), ["vanilla", "preact", "react", "vue", "svelte", "lit", "fandhe"]);
assert.deepEqual(order(2, 1), ["lit", "svelte", "vue", "react", "preact", "vanilla", "fandhe"]);
assert.equal(before(1, 1, "fandhe", "lit"), true);
assert.equal(before(2, 1, "fandhe", "lit"), false);
assert.throws(() => order(1, 6));
assert.throws(() => order(0, 1));

// 丸めと中央値
assert.equal(round1(1.64), 1.6);
assert.equal(midMedian([1, 2, 3, 4]), 2.5);
assert.equal(midMedian([5, 1, 3]), 3);

// 異常値: 他 6 種の中央値の 10 倍を超えるものだけ外す
const base = [["fandhe", 0.5], ["vanilla", 0.5], ["preact", 0.6], ["react", 0.9], ["vue", 0.7], ["svelte", 0.8]];
const mkSt = (lit) => [...base, ["lit", lit]].map(([fw, rep]) => ({ fw, rep }));
assert.deepEqual(outliers(mkSt(816.6)), ["lit"]);
assert.deepEqual(outliers(mkSt(6.4)), []); // 他 6 種の中央 2 値の平均 0.65 の 10 倍（6.5）以下は外さない
assert.deepEqual(outliers(mkSt(6.6)), ["lit"]);

// 合成の完全データ（3 セッション × 5 ラウンド × 7 種）。value(fw, session, round) → {total, op, p50}
const full = (value) => {
  const out = [];
  for (const s of [1, 2, 3]) for (let k = 1; k <= ROUNDS; k += 1) for (const fw of FRAMEWORKS) {
    const v = value(fw, s, k);
    out.push(mk(s, k, fw, v.total, v.op ?? v.total / 2, v.p50));
  }
  return out;
};
const flat = (over = {}) => (fw, s, k) => ({ total: (over[fw] ?? 1) + 0.001 * k, p50: over[fw] ?? 1 });
checkComplete(full(flat()));
assert.throws(() => checkComplete(full(flat()).slice(1)));
assert.throws(() => checkComplete([...full(flat()), mk(1, 1, "fandhe", 1, 0.5, 1)]));

// 順位・位置づけ・X
const sole = full(flat({ fandhe: 0.5, vanilla: 0.6, lit: 0.7 }));
assert.equal(standing(rank(sole, "update").ranking), "sole");
assert.equal(pickX(rank(sole, "update").ranking), "vanilla");
const tie = full(flat({ fandhe: 0.6, vanilla: 0.6, lit: 0.7 }));
assert.equal(standing(rank(tie, "update").ranking), "tie");
const worse = full(flat({ fandhe: 0.8, vanilla: 0.6 }));
assert.equal(standing(rank(worse, "update").ranking), "worse");
// lit の clear が異常値なら順位から外れ、X に選ばれない
const litOut = full((fw, s, k) => ({ total: fw === "lit" ? 800 : 0.5 + 0.001 * k, p50: fw === "lit" ? 800 : 0.5 }));
const rk = rank(litOut, "clear");
assert.deepEqual(rk.outliers.map((o) => o.fw), ["lit"]);
assert.ok(!rk.ranking.some((r) => r.fw === "lit"));

// lit の clear だけ反復数を減らしたとき: 順位から外れれば通常の判定、順位に残れば clear だけ未完
const reduceLit = (runs) => runs.map((r) => (r.fw === "lit" ? { ...r, run: { ...r.run, create_ms: { ...r.run.create_ms, iters: 100 }, clear_ms: { ...r.run.clear_ms, iters: 5 } } } : r));
const ranked = (runs, s) => rank(runs, s).ranking.map((r) => r.fw);
const litOutReduced = reduceLit(litOut);
assert.equal(litClearUndecided(litOutReduced, "clear", ranked(litOutReduced, "clear")), null);
const litInReduced = reduceLit(sole);
assert.match(litClearUndecided(litInReduced, "clear", ranked(litInReduced, "clear")).label, /未完/);
assert.equal(litClearUndecided(litInReduced, "create", ranked(litInReduced, "create")), null);
assert.equal(litClearUndecided(sole, "clear", ranked(sole, "clear")), null); // 反復数が同じなら従来どおり
assert.match(renderS(litInReduced), /未完（lit の clear/);

// 符号検定のしきい値: n=15 は 12 件が同符号で p<0.05、11 件では揺れ
const diffs = (positive) => full((fw, s, k) => {
  const pos = positive.some(([ps, pk]) => ps === s && pk === k);
  return { total: fw === "fandhe" ? 1 + (pos ? 0.01 : -0.01) : 1, p50: 1 };
});
const spread3 = [[1, 1], [2, 1], [3, 1]];
const every = [1, 2, 3].flatMap((s) => [1, 2, 3, 4, 5].map((k) => [s, k]));
assert.equal(testPairs(pairs(diffs(spread3), "vanilla", "create")).verdict, "faster"); // 12 負・3 正（p=0.035）
assert.equal(testPairs(pairs(diffs([...spread3, [1, 2]]), "vanilla", "create")).verdict, "jitter"); // 11 負・4 正（p=0.118）
assert.equal(testPairs(pairs(diffs(every.filter(([, k]) => k !== 1)), "vanilla", "create")).verdict, "slower"); // 12 正
// 同符号でもセッション別の中央値の符号が揃わなければ揺れ（1 セッションだけ逆）
const mixed = full((fw, s) => ({ total: fw === "fandhe" ? 1 + (s === 1 ? 0.01 : -0.01) : 1, p50: 1 }));
assert.equal(testPairs(pairs(mixed, "vanilla", "create")).verdict, "jitter");
// 合否規則
assert.equal(passFail("sole", "slower").pass, true);
assert.equal(passFail("tie", "jitter").pass, true);
assert.equal(passFail("tie", "faster").pass, true);
assert.equal(passFail("tie", "slower").pass, false);
assert.equal(passFail("worse", "faster").pass, false);

// 加法性: op + layout ≠ total なら失敗する
assert.deepEqual(additivityViolations(sole, "vanilla", "update"), []);
const broken = sole.map((r) => (r.fw === "fandhe" && r.session === 1 && r.round === 1 ? { ...r, run: { ...r.run, update_op_ms: st(0.9) } } : r));
assert.equal(additivityViolations(broken, "vanilla", "update").length, 1);
assert.throws(() => renderS(broken), /total != op \+ layout/);

// 所在
const t = (mean, sig) => ({ mean, sig });
assert.equal(locate(t(-0.02, true), t(-0.01, true), t(-0.01, true), "update").where, "both");
assert.equal(locate(t(-0.02, true), t(-0.01, false), t(-0.01, true), "update").where, "layout");
assert.equal(locate(t(-0.02, true), t(0.01, true), t(-0.01, false), "update").where, "none");

// render は最後まで通り、3 系列の見出しを含む
const md = renderS(sole);
for (const s of ["create", "update", "clear"]) assert.ok(md.includes(`#### ${s}`));
assert.ok(md.includes("単独 1 位"));

// loadRuns / render（ディレクトリ）: ファイル名の解釈と組 F・payload
const dir = mkdtempSync(join(tmpdir(), "csr-rejudge-test-"));
try {
  for (const r of sole) writeFileSync(join(dir, `s${r.session}-r${r.round}-${r.fw}.jsonl`), `${JSON.stringify(r.run)}\n`);
  assert.equal(loadRuns(dir).length, 105);
  const frun = (k) => FRAMEWORKS.map((fw) => ({ framework: fw === "fandhe" ? "fandhe-frontend" : fw, ...mkRun(fw === "fandhe" ? 6.8 + 0.01 * k : 6.0, 1, fw === "fandhe" ? 6.8 : 6.0) }));
  for (let k = 1; k <= 5; k += 1) writeFileSync(join(dir, `csr-F1-run${k}.jsonl`), frun(k).map((x) => `${JSON.stringify(x)}\n`).join(""));
  writeFileSync(join(dir, "payload-F1.jsonl"), [{ framework: "fandhe", total_gzip: 35925 }, { framework: "leptos", total_gzip: 41572 }].map((x) => `${JSON.stringify(x)}\n`).join(""));
  writeFileSync(join(dir, "leptos-sha.txt"), `${PAYLOAD.leptosSha}\n`);
  const all = render(dir);
  assert.ok(all.includes("### 組 F") && all.includes("### 組 S"));
  assert.ok(all.includes("不合格（1 位 6.0"));
  assert.ok(all.includes("非退行"));
  assert.ok(!all.includes("条件付き"));
  writeFileSync(join(dir, "F-hits.txt"), "1\n");
  const hit = render(dir);
  assert.ok(hit.includes("7 種。条件付き（静かさの当たり 1 回の組を採った）"));
  assert.ok(hit.includes("（条件付き: 組 F が静かさに 1 回当たった）"));
  writeFileSync(join(dir, "F-hits.txt"), "x\n");
  assert.throws(() => render(dir), /invalid F-hits\.txt/);
} finally {
  rmSync(dir, { recursive: true, force: true });
}

// SCOPE=leaders: 3 種だけの順序・完全性・集計。組 F があれば失敗し、7 種の既定では足りないとする
assert.throws(() => scopeOf("x"), /unknown scope/);
assert.deepEqual(order(1, 2, SCOPES.leaders), ["vanilla", "lit", "fandhe"]);
assert.deepEqual(order(2, 1, SCOPES.leaders), ["lit", "vanilla", "fandhe"]);
{
  const three = reduceLit(litOut).filter((r) => SCOPES.leaders.includes(r.fw));
  assert.throws(() => checkComplete(three));
  checkComplete(three, SCOPES.leaders);
  const d3 = mkdtempSync(join(tmpdir(), "csr-rejudge-test-"));
  try {
    for (const r of three) writeFileSync(join(d3, `s${r.session}-r${r.round}-${r.fw}.jsonl`), `${JSON.stringify(r.run)}\n`);
    writeFileSync(join(d3, "payload.jsonl"), [{ framework: "fandhe", total_gzip: 36240 }, { framework: "leptos", total_gzip: 41572 }].map((x) => `${JSON.stringify(x)}\n`).join(""));
    writeFileSync(join(d3, "leptos-sha.txt"), `${PAYLOAD.leptosSha}\n`);
    const out = render(d3, baselineOf("s59"), "leaders");
    assert.ok(out.includes("### payload") && out.includes("非退行") && out.includes("ラン 45"));
    assert.ok(out.includes("| 異常値（順位外） | lit |"));
    assert.throws(() => render(d3, baselineOf("s59")));
    writeFileSync(join(d3, "csr-F1-run1.jsonl"), `${JSON.stringify({ framework: "lit" })}\n`);
    assert.throws(() => render(d3, baselineOf("s59"), "leaders"), /does not use an F set/);
  } finally {
    rmSync(d3, { recursive: true, force: true });
  }
}

// 組 F の統計
const fr = [1, 2, 3, 4, 5].map((k) => ({ k, byFw: new Map(FRAMEWORKS.map((fw) => [fw, mkRun(fw === "fandhe" ? 6.0 : 6.0 + (fw === "lit" ? 900 : 0), 1, fw === "fandhe" ? [6.1, 6.0, 8.1, 6.2, 6.1][k - 1] : fw === "lit" ? 906 : 6.0)])) }));
const fs = fStats(fr, "create_ms");
assert.equal(fs.st.find((r) => r.fw === "fandhe").rep, 6.1); // 下側中央値（8.1 の外れ値に引かれない）
assert.equal(fVerdict(fs).pass, false);
assert.deepEqual(fStats(fr, "create_ms").out, ["lit"]);

// payload: 境界値
const pl = (f, l) => [{ framework: "fandhe", total_gzip: f }, { framework: "leptos", total_gzip: l }];
assert.equal(PAYLOAD.baseGzip + Math.floor(0.02 * PAYLOAD.baseGzip), 36643);
assert.equal(payloadVerdict(pl(36643, 41572), PAYLOAD.leptosSha).regression, "非退行");
assert.equal(payloadVerdict(pl(36644, 41572), PAYLOAD.leptosSha).regression, "合格だが増加あり");
assert.equal(payloadVerdict(pl(41572, 41572), PAYLOAD.leptosSha).pass, true);
assert.equal(payloadVerdict(pl(41573, 41572), PAYLOAD.leptosSha).regression, "退行");
assert.deepEqual(payloadVerdict(pl(35925, 41572), PAYLOAD.leptosSha).conditions, []);
assert.equal(payloadVerdict(pl(35925, 41600), PAYLOAD.leptosSha).conditions.length, 1);
assert.equal(payloadVerdict(pl(35925, 41572), "0".repeat(64)).conditions.length, 1);
assert.equal(payloadVerdict(pl(35925, 41572), undefined).conditions.length, 1);
assert.equal(payloadVerdict(pl(35925, 41572), "").conditions.length, 1);

// payload の基準 s59（§66.1）: §59.5 の 36,240 B から 2% = 36,240 + floor(724.8) = 36,964 B
const S59 = baselineOf("s59");
assert.equal(S59.baseGzip, 36240);
assert.equal(S59.baseGzip + Math.floor(0.02 * S59.baseGzip), 36964);
assert.equal(payloadVerdict(pl(36240, 41572), S59.leptosSha, S59).regression, "非退行");
assert.equal(payloadVerdict(pl(36964, 41572), S59.leptosSha, S59).regression, "非退行");
assert.equal(payloadVerdict(pl(36965, 41572), S59.leptosSha, S59).regression, "合格だが増加あり");
assert.equal(payloadVerdict(pl(41572, 41572), S59.leptosSha, S59).pass, true);
assert.equal(payloadVerdict(pl(41573, 41572), S59.leptosSha, S59).regression, "退行");
assert.deepEqual(payloadVerdict(pl(36240, 41572), S59.leptosSha, S59).conditions, []);
assert.equal(payloadVerdict(pl(36240, 41600), S59.leptosSha, S59).conditions.length, 1);
assert.match(payloadVerdict(pl(36240, 41572), "0".repeat(64), S59).conditions[0], /§59 と違う/);
assert.equal(payloadVerdict(pl(36240, 41572), undefined, S59).conditions.length, 1);
// s59 の leptos の sha・gzip は §59 の値（§52 と同じ）
assert.equal(S59.leptosSha, PAYLOAD.leptosSha);
assert.equal(S59.leptosGzip, 41572);
// 既定（引数なし）は s52 のまま: 35,925 B は s59 では基準未満（差は負）
assert.equal(payloadVerdict(pl(35925, 41572), PAYLOAD.leptosSha).diffBase, 0);
assert.equal(payloadVerdict(pl(35925, 41572), S59.leptosSha, S59).diffBase, -315);
assert.deepEqual(payloadVerdict(pl(36240, 41572), S59.leptosSha, S59).diffRefs.map((r) => [r.label, r.diff]), [["§52", 315], ["§47", 1887]]);
// 未知の基準は失敗する（既定の黙った切り替えを作らない）
assert.throws(() => baselineOf("s60"), /unknown payload baseline/);
assert.throws(() => baselineOf("toString"), /unknown payload baseline/);

// render（ディレクトリ）の基準の切り替え: 既定は §52 の文言、s59 は §59 の文言
const dir2 = mkdtempSync(join(tmpdir(), "csr-rejudge-test-"));
try {
  const frun2 = (k) => FRAMEWORKS.map((fw) => ({ framework: fw === "fandhe" ? "fandhe-frontend" : fw, ...mkRun(6.0, 1, 6.0) }));
  for (let k = 1; k <= 5; k += 1) writeFileSync(join(dir2, `csr-F1-run${k}.jsonl`), frun2(k).map((x) => `${JSON.stringify(x)}\n`).join(""));
  writeFileSync(join(dir2, "payload-F1.jsonl"), pl(36240, 41572).map((x) => `${JSON.stringify(x)}\n`).join(""));
  writeFileSync(join(dir2, "leptos-sha.txt"), `${PAYLOAD.leptosSha}\n`);
  const d = render(dir2);
  assert.ok(d.includes("§52 からの差 +315 B（上限 36643 B）で「非退行」"));
  assert.ok(d.includes("§47 の 34,353 B との差 +1887 B（参考）。"));
  const s = render(dir2, S59);
  assert.ok(s.includes("§59 からの差 +0 B（上限 36964 B）で「非退行」"));
  assert.ok(s.includes("§52 の 35,925 B との差 +315 B（参考）。§47 の 34,353 B との差 +1887 B（参考）。"));
} finally {
  rmSync(dir2, { recursive: true, force: true });
}

console.log("aggregate.test.mjs: ok");
