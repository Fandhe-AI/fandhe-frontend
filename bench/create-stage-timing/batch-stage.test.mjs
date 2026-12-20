// batch-profile.mjs と batch-stage.mjs の純関数テスト（素の node 実行）。
import assert from "node:assert/strict";
import { BATCH_SECTIONS, BATCH_TIMED_MARK, GROUPS } from "./batch-profile.mjs";
import { TIMED_MARK, VANILLA_TIMED_MARK, VANILLA_SECTIONS } from "./profile.mjs";
import { suffixOf } from "./validate-run.mjs";
import { CONTRIBS, CROSS_AMPS, JS_AMPS, MARK_GAP_TOL_MS, VERDICT_GROUPS, analyze, contributions, groupMeans, load, readiness, render, shareVerdict, vanillaMeans } from "./batch-stage.mjs";

// 区間表: マーク番号と区間名の対応（batch-marks.patch が使う 1〜18）、群は全区間をちょうど 1 回ずつ使う。
assert.equal(new Set(BATCH_SECTIONS).size, BATCH_SECTIONS.length);
assert.equal(BATCH_SECTIONS.length, 19);
assert.equal(BATCH_SECTIONS[1], "lookup");
assert.equal(BATCH_SECTIONS[11], "js_body");
assert.equal(BATCH_SECTIONS[12], "call_ret");
assert.equal(BATCH_SECTIONS[15], "insert");
assert.equal(BATCH_SECTIONS[18], "exit");
assert.deepEqual(Object.values(GROUPS).flat().sort(), [...BATCH_SECTIONS].sort());
// 寄与は fandhe の群を 1 回ずつ使う（vanilla 側の 4 段は 1 つずつの寄与から引く）。
const used = new Set(VERDICT_GROUPS.flatMap((g) => g[2]));
assert.deepEqual([...used].sort(), CONTRIBS.map((c) => c[0]).sort());
// 版数の印は spike.sh の既定（+spike-<構成名>）と一致し、他の印と末尾一致しない。
assert.equal(suffixOf("fandhe-batch-timed"), BATCH_TIMED_MARK);
for (const other of [TIMED_MARK, VANILLA_TIMED_MARK, "+spike-timed", "+spike-owned-timed", "+spike-clear-timed", "+spike-vclear-timed", "+spike-fandhe-batch-clonex8"]) {
  assert.ok(!`0.15.0${BATCH_TIMED_MARK}`.endsWith(other), other);
  assert.ok(!`0.15.0${other}`.endsWith(BATCH_TIMED_MARK), other);
}

const mk = (sections, set, extra = 0) => {
  const t = new Array(sections.length).fill(0);
  for (const [k, v] of Object.entries(set)) t[sections.indexOf(k)] = v;
  const op = t.reduce((a, b) => a + b, 0) + extra;
  return { sections, ops: { create: { op_ms: [op, op], layout_ms: [5, 5], t: [t, t] } } };
};
// fandhe: js_body 0.45（vanilla の build 0.40 より 0.05 大きい）、境界・記録などは fandhe だけ。
const F = { action: 0.02, prep: 0.02, frag_plan: 0.005, record: 0.06, encode: 0.03, call_args: 0.02, js_body: 0.45, call_ret: 0.09, instances: 0.03, store: 0.02, insert: 0.13, post: 0.03 };
const fandhe = (over = {}) => {
  const s = { ...F, ...over };
  return mk(BATCH_SECTIONS, { action: s.action, entry: s.prep, frag_plan: s.frag_plan, record: s.record, encode: s.encode, call_args: s.call_args, js_body: s.js_body, call_ret: s.call_ret, instances: s.instances, store: s.store, insert: s.insert, post: s.post });
};
const V = { gen: 0.02, build: 0.40, append: 0.13, entry: 0.004 };
const vanilla = () => mk(VANILLA_SECTIONS, V);
const rep = (x, n = 15) => Array.from({ length: n }, () => x);

// 群・寄与の合計
assert.ok(Math.abs(groupMeans(fandhe()).js_body - 0.45) < 1e-12);
assert.ok(Math.abs(vanillaMeans(vanilla()).fixed - 0.004) < 1e-12);
const c0 = contributions(fandhe(), vanilla());
assert.ok(Math.abs(c0.resid) < 1e-9, "寄与の合計は op 差と一致する");
assert.ok(Math.abs(c0.c.js_body - 0.05) < 1e-12);
assert.ok(Math.abs(c0.c.fixed - (0.02 + 0.03 - 0.004)) < 1e-12);

// 割合の判定
assert.equal(shareVerdict([0.5, 0.6]), "majority");
assert.equal(shareVerdict([0.1, 0.49]), "minority");
assert.equal(shareVerdict([0.3, 0.6]), "range");

// 前提: n 不足・差が再現しない・マークが op 差を変える
const plain = (op) => ({ ops: { create: { op_ms: [op, op], layout_ms: [5, 5] } } });
const good = () => ({ fb: rep(plain(0.91)), fm: rep(fandhe()), vb: rep(plain(0.56)), vm: rep(vanilla()) });
assert.ok(readiness(good()).ok);
assert.ok(!readiness({ ...good(), fb: rep(plain(0.91), 9), fm: rep(fandhe(), 9), vb: rep(plain(0.56), 9), vm: rep(vanilla(), 9) }).ok);
assert.ok(!readiness({ ...good(), fb: rep(plain(0.56)) }).ok, "差が再現しない");
for (const key of ["fb", "fm", "vb", "vm"]) {
  const uneven = good();
  uneven[key] = uneven[key].slice(0, -1);
  const r = readiness(uneven);
  assert.equal(r.n, good()[key].length - 1, `${key} だけ短い入力は最小長で判定する`);
  assert.ok(Number.isFinite(r.marks.effect.median));
}
const shifted = readiness({ ...good(), fb: rep(plain(0.91 + 2 * MARK_GAP_TOL_MS)) });
assert.ok(shifted.reasons.some((x) => x.includes("マーク")), "マークが op 差を許容より変える");

// 判定: 合成データ。op 差（マーク構成）= fandhe 合計 − vanilla 合計
const a = analyze(good());
assert.equal(a.conclusion.kind === "unverified", false, a.conclusion.detail);
const byKey = Object.fromEntries(a.groups.map((g) => [g.key, g]));
assert.equal(typeof byKey.rust.share.median, "number");
// Rust 側 = 0.005+0.06+0.03+0.03+0.02 = 0.145、op 差 = 0.505 − 0.404 ... 割合は合計 1
const total = a.groups.reduce((s, g) => s + g.share.median, 0);
assert.ok(Math.abs(total - 1) < 1e-9);
// 過半: Rust 側を大きくすると majority になり、結論がその群を指す
const heavy = analyze({ ...good(), fm: rep(fandhe({ record: 0.4 })), fb: rep(plain(0.91 + 0.34)) });
assert.equal(heavy.conclusion.kind, "majority", heavy.conclusion.detail);
assert.equal(heavy.conclusion.group, "rust");
// 分散: 差が複数の群へ散れば spread か range（majority にはならない）
assert.equal(a.conclusion.kind, "spread", "どの群も 50% に満たない");
// 範囲: ラウンドによって Rust 側の割合が 50% をまたぐと、過半かどうかは未検証
const swing = (k) => (k % 2 === 0 ? 0.3 : 0.05);
const fmSwing = Array.from({ length: 15 }, (_, k) => fandhe({ record: swing(k) }));
const fbSwing = fmSwing.map((x) => plain(x.ops.create.op_ms[0]));
const rg = analyze({ fb: fbSwing, fm: fmSwing, vb: rep(plain(0.554)), vm: rep(vanilla()) });
assert.equal(rg.conclusion.kind, "range", rg.conclusion.detail);
assert.deepEqual(rg.conclusion.undecided, ["rust"]);
// 未検証: n 不足
const few = analyze({ fb: rep(plain(0.91), 5), fm: rep(fandhe(), 5), vb: rep(plain(0.56), 5), vm: rep(vanilla(), 5) });
assert.equal(few.conclusion.kind, "unverified");

// 増幅: 傾き (x8 − base) / 7。4 つの和が js_body を超えれば注意。
const withAmps = (slope) => ({ ...good(), ...Object.fromEntries(JS_AMPS.map(([k]) => [k, rep(plain(0.91 + 7 * slope))])) });
const w = analyze(withAmps(0.1));
assert.ok(Math.abs(w.slopeSum.median - 0.4) < 1e-9);
assert.ok(!w.slopeExceeds);
assert.ok(analyze(withAmps(0.2)).slopeExceeds, "和 0.8 は js_body 0.45 + 0.03 を超える");
// 突き合わせ（3 値）: 余分に行う回数は args が 63、handle が 7。
const crossRun = (args, handle) => ({ ...good(), "fandhe-batch-argsx64": rep(plain(0.91 + 63 * args)), "fandhe-batch-handlex8": rep(plain(0.91 + 7 * handle)) });
const okCross = analyze(crossRun(0.02, 0.09));
assert.deepEqual(okCross.cross.map((x) => x.status), ["agree", "agree"]);
assert.ok(!okCross.crossDisagree);
// 傾きが有意で中央値が離れていれば食い違い。境界の群は未検証になり、過半の結論にならない。
const badCross = analyze(crossRun(0.2, 0.09));
assert.equal(badCross.cross[0].status, "disagree");
assert.ok(badCross.crossDisagree);
assert.notEqual(badCross.conclusion.kind, "majority");
// 傾きが雑音で有意に正でなければ、一致とは書かず突き合わせ不能。群は未検証にしない。
const noisy = Array.from({ length: 15 }, (_, k) => plain(0.91 + 63 * (k % 2 === 0 ? -0.05 : 0.03)));
const nc = analyze({ ...good(), "fandhe-batch-argsx64": noisy });
assert.equal(nc.cross[0].status, "unresolvable");
assert.ok(!nc.crossDisagree);
// 傾きが負なら（有意でも）突き合わせ不能。
const neg = analyze({ ...good(), "fandhe-batch-argsx64": rep(plain(0.91 - 63 * 0.01)) });
assert.equal(neg.cross[0].status, "unresolvable");

// render は例外なく、結論と各表の見出しを含む
const md = render({ ...withAmps(0.1), ...crossRun(0.02, 0.09) });
for (const h of ["差の再現（G）", "マークの費用（M）", "段の寄与（S", "群ごとの割合", "JS 本体の内訳（C", "突き合わせ（X）", "結論（"]) assert.ok(md.includes(h), h);
assert.ok(CROSS_AMPS.length === 2);
assert.throws(() => load("/nonexistent-dir-for-test"), /required/);
assert.ok(render({ fb: rep(plain(0.91)), fm: rep(fandhe()), "fandhe-batch-argsx64": rep(plain(0.91 + 63 * 0.02)) }).includes("突き合わせ"), "vanilla が無くても突き合わせは出る");
console.log("batch-stage.test ok");
