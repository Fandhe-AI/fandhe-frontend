// aggregate.mjs の純関数テスト（素の node 実行）。
import assert from "node:assert/strict";
import { CATEGORIES, SECTIONS, VANILLA_SECTIONS } from "./profile.mjs";
import { boundary, innerSetMean, render, cause, causeConclusion, explainedFractions, holm2, textVerdict, attribution, conclusionText, gap, identityOk, opMean, pairDiffs, signTest, staircase, summarize } from "./aggregate.mjs";

const run = (sections, opMs, t) => ({ sections, ops: { clear: { op_ms: [opMs, opMs], t: [t, t] } } });
const fRun = (opMs, text) => {
  const t = new Array(SECTIONS.length).fill(0);
  t[SECTIONS.indexOf("text_content")] = text;
  t[SECTIONS.indexOf("row_drop")] = opMs - text;
  return run(SECTIONS, opMs, t);
};
const vRun = (opMs, text) => {
  const t = new Array(VANILLA_SECTIONS.length).fill(0);
  t[VANILLA_SECTIONS.indexOf("text_content")] = text;
  t[VANILLA_SECTIONS.indexOf("query")] = opMs - text;
  return run(VANILLA_SECTIONS, opMs, t);
};

// 符号検定: n=15 は正 12 で有意、11 で有意でない。n=10 は正 9 で有意、8 で有意でない。
const mk = (pos, neg) => [...Array(pos).fill(1), ...Array(neg).fill(-1)];
assert.ok(signTest(mk(12, 3)).p < 0.05);
assert.ok(signTest(mk(11, 4)).p >= 0.05);
assert.ok(signTest(mk(9, 1)).p < 0.05);
assert.ok(signTest(mk(8, 2)).p >= 0.05);
assert.equal(signTest([0, 0]).p, 1);
assert.equal(signTest(mk(15, 0)).p, 2 / 2 ** 15);

// 恒等式
assert.ok(identityOk(fRun(0.5, 0.4)));
const bad = fRun(0.5, 0.4);
bad.ops.clear.op_ms = [0.6, 0.6];
assert.ok(!identityOk(bad));

// 差の再現
const fb = Array.from({ length: 15 }, (_, k) => fRun(0.55 + k * 1e-4, 0.4));
const vb = Array.from({ length: 15 }, () => fRun(0.48, 0.4));
assert.equal(gap(fb, vb).reproduced, true);
assert.equal(gap(vb, vb).reproduced, false);
// 差が小さすぎる（0.02 ms）なら有意でも再現とみなさない。
const small = Array.from({ length: 15 }, () => fRun(0.5, 0.4));
assert.equal(gap(small, vb).reproduced, false);

// 帰属: text の差と、他の段の差
const at = attribution([fRun(0.55, 0.40)], [vRun(0.48, 0.38)]);
assert.ok(Math.abs(at[0].text - 0.02) < 1e-9);
assert.ok(Math.abs(at[0].other - 0.05) < 1e-9);

assert.deepEqual(pairDiffs([fRun(1, 0.5)], [fRun(0.4, 0.2)], opMean).map((x) => Math.round(x * 10)), [6]);

// 対が MIN_N 未満なら有意でも判定しない（undecided）。
assert.equal(summarize(mk(9, 0)).sig, false);
assert.equal(summarize(mk(9, 0)).decided, false);
assert.equal(summarize(mk(10, 0)).sig, true);
// 0 の対は n に数えない（10 対のうち 1 対が 0 なら n = 9 で undecided）。
assert.equal(summarize([...mk(9, 0), 0]).decided, false);

// (T) の階段: text_content の差が 0.005 ms 以上で有意な最初の段が結論。
const vt = (n, text) => Array.from({ length: n }, () => vRun(0.48, text));
const base = { vm: vt(10, 0.38), vs: vt(10, 0.38), vc: vt(10, 0.38), vl: vt(10, 0.38), fm: Array.from({ length: 10 }, () => fRun(0.55, 0.38)) };
assert.equal(staircase(base).conclusion, null);
assert.equal(staircase({ ...base, vc: vt(10, 0.39), vl: vt(10, 0.39), fm: Array.from({ length: 10 }, () => fRun(0.55, 0.39)) }).conclusion, "clone");
// 差が 0.005 ms 未満なら有意でも差なし。
assert.equal(staircase({ ...base, vs: vt(10, 0.383) }).conclusion, null);
// 対が 9 では undecided なので結論を出さない。
assert.equal(staircase({ ...base, vs: vt(10, 0.39), vm: vt(9, 0.38) }).conclusion, null);
// 構成が足りない段は未実施（結論は出さない）。
const part = staircase({ vm: base.vm, vs: base.vs, fm: base.fm });
assert.deepEqual(part.steps.map((s) => Boolean(s.skipped)), [false, true, true, true]);
assert.equal(part.conclusion, null);
// G が再現しなければ (T) の段に差があっても帰属の結論は書かない。
const hitSt = staircase({ ...base, vc: vt(10, 0.39), vl: vt(10, 0.39), fm: Array.from({ length: 10 }, () => fRun(0.55, 0.39)) });
assert.equal(conclusionText(gap(fb, vb), hitSt), "clone");
assert.match(conclusionText(gap(vb, vb), hitSt), /^原因未検証/);
assert.match(conclusionText(gap(fb.slice(0, 9), vb.slice(0, 9)), hitSt), /^原因未検証/);
// 原因の判定（P1・P2・Holm・結論の表・説明できた割合）
const fT = (n, text) => Array.from({ length: n }, () => fRun(0.55, text));
const fB = Array.from({ length: 10 }, () => fRun(0.55, 0.4));
const vB = Array.from({ length: 10 }, () => fRun(0.48, 0.4));
const mkCause = (fm, fn, vx, vc, extra = {}) => cause({ fb: fB, vb: vB, fm, vm: vt(10, 0.38), fn, vc, vx, ...extra });
// 両方「差あり」、残りが差なし → 全部
let c = mkCause(fT(10, 0.4), fT(10, 0.38), vt(10, 0.4), vt(10, 0.38));
assert.equal(c.premise, true);
assert.equal(c.p1.label, "差あり");
assert.equal(c.p2.label, "差あり");
assert.match(c.conclusion, /全部/);
assert.ok(Math.abs(c.frac.refs[0] - 1) < 1e-9, "fm−fn = fm−vm のとき割合は 1");
// 残りが差あり → 一部
c = mkCause(fT(10, 0.4), fT(10, 0.39), vt(10, 0.4), vt(10, 0.37));
assert.match(c.conclusion, /一部/);
// P1 だけ / P2 だけ / どちらも差なし
assert.match(mkCause(fT(10, 0.4), fT(10, 0.38), vt(10, 0.382), vt(10, 0.38)).conclusion, /vanilla の模擬では再現しない/);
assert.match(mkCause(fT(10, 0.4), fT(10, 0.402), vt(10, 0.4), vt(10, 0.38)).conclusion, /原因とは言えない/);
assert.match(mkCause(fT(10, 0.4), fT(10, 0.402), vt(10, 0.382), vt(10, 0.38)).conclusion, /支持されない/);
// undecided（対が 9）なら未検証
assert.equal(mkCause(fT(10, 0.4), fT(9, 0.38), vt(10, 0.4), vt(10, 0.38)).conclusion, "未検証");
assert.equal(causeConclusion("undecided", "差あり", "差なし"), "未検証");
// 前提不成立（G が再現しない）なら原因の結論は書かない
c = cause({ fb: vB, vb: vB, fm: fT(10, 0.4), vm: vt(10, 0.38), fn: fT(10, 0.38), vc: vt(10, 0.38), vx: vt(10, 0.4) });
assert.equal(c.premise, false);
assert.match(c.conclusion, /^原因未検証/);
// 構成が揃っていなければ未検証
assert.match(cause({ fb: fB, vb: vB, fm: fT(10, 0.4), vm: vt(10, 0.38) }).conclusion, /^未検証/);
// Holm: 小さい方を 2 倍、大きい方は補正後の小さい方以上
assert.deepEqual(holm2(0.01, 0.04), [0.02, 0.04]);
assert.deepEqual(holm2(0.04, 0.01), [0.04, 0.02]);
assert.deepEqual(holm2(0.03, 0.04), [0.06, 0.06]);
// 補正で有意でなくなる（p=0.03 → 0.06）
assert.equal(textVerdict(fT(10, 0.4), fT(10, 0.38), () => 0.06).label, "差なし");
// 割合は分母が 0 以下のラウンドを除く
const ef = explainedFractions([0.01, 0.01], [fRun(0.5, 0.38), fRun(0.5, 0.4)], [vRun(0.5, 0.38), vRun(0.5, 0.38)]);
assert.equal(ef.length, 1);
assert.ok(Math.abs(ef[0] - 0.5) < 1e-9);
// 負の有意な差は「逆向き」で、原因の結論にも前提にも入れない。
assert.equal(textVerdict(fT(10, 0.38), fT(10, 0.4)).label, "逆向き");
assert.equal(textVerdict(fT(10, 0.38), fT(10, 0.383)).label, "差なし");
c = mkCause(fT(10, 0.4), fT(10, 0.42), vt(10, 0.38), vt(10, 0.4));
assert.deepEqual([c.p1.label, c.p2.label], ["逆向き", "逆向き"]);
assert.match(c.conclusion, /^仮説と逆向きの差がある（P1・P2）/);
assert.match(mkCause(fT(10, 0.4), fT(10, 0.38), vt(10, 0.38), vt(10, 0.4)).conclusion, /逆向きの差がある（P2）/);
assert.match(mkCause(fT(10, 0.4), fT(10, 0.42), vt(10, 0.4), vt(10, 0.38)).conclusion, /逆向きの差がある（P1）/);
c = mkCause(fT(10, 0.36), fT(10, 0.34), vt(10, 0.4), vt(10, 0.38));
assert.equal(c.prem.label, "逆向き");
assert.equal(c.premise, false);
assert.match(c.conclusion, /^原因未検証/);
// 残りが負・undecided なら全部とも一部とも書かない。
c = mkCause(fT(10, 0.4), fT(10, 0.36), vt(10, 0.4), vt(10, 0.38));
assert.equal(c.rest.label, "逆向き");
assert.match(c.conclusion, /全部か一部かは未検証/);
assert.match(causeConclusion("差あり", "差あり", "undecided"), /全部か一部かは未検証/);
assert.equal(causeConclusion("undecided", "逆向き", "差なし"), "未検証");

// 境界: set の内側の時間で区間の差の 8 割以上を説明できれば外す。
const full = (inner, calls = 2) => {
  const r = { ...fRun(0.55, 0.41), categories: CATEGORIES };
  const i = SECTIONS.indexOf("text_content") * CATEGORIES.length + CATEGORIES.indexOf("clear");
  const z = new Array(SECTIONS.length * CATEGORIES.length).fill(0);
  r.ops.clear.ct_sum = z.with(i, inner * 2);
  r.ops.clear.cn_sum = z.with(i, calls);
  return r;
};
const ffs = (n, inner) => Array.from({ length: n }, () => full(inner));
assert.ok(Math.abs(innerSetMean(full(0.4)) - 0.4) < 1e-9);
assert.throws(() => innerSetMean(full(0.4, 1)), /exactly one set_textContent/);
assert.throws(() => innerSetMean(fRun(0.55, 0.4)));
const bd = (ff, n = 10, prem = true) => boundary(ff, fT(n, 0.4), vt(n, 0.38), prem);
assert.equal(bd(ffs(10, 0.398)).label, "境界・glue は原因から外す");
assert.ok(Math.abs(bd(ffs(10, 0.398)).fractions[0] - 0.9) < 1e-9);
assert.match(bd(ffs(10, 0.39)).label, /外せない/);
assert.equal(bd(ffs(9, 0.398)).label, "undecided");
assert.match(bd(ffs(10, 0.398), 10, false).label, /^判定しない/);
assert.equal(bd(undefined).label, "未実施");
// 分母が 0 以下のラウンドは n に数えない。
assert.equal(boundary(ffs(10, 0.398), [...fT(9, 0.4), fRun(0.55, 0.38)], vt(10, 0.38), true).label, "undecided");
// render が境界の行を出す。
assert.match(render({ fb: fB, vb: vB, fm: fT(10, 0.4), vm: vt(10, 0.38), ff: ffs(10, 0.398) }), /0\.90 \[0\.90, 0\.90\]、n 10。境界・glue は原因から外す/);
console.log("aggregate.test ok");
