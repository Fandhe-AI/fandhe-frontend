#!/usr/bin/env node
// create の後の GC の重なりの、段階 1 の判定（#4592）。規則は docs/reports/perf-baseline-2026-12-create-marking-cause.md の §68.2・§68.3 が正。
//
//   node bench/create-marking/marking-cause.mjs --dir <agg>                              判定の markdown を出す
//   node bench/create-marking/marking-cause.mjs --validate <file> <構成名> <plain|trace>   無効ランなら終了コード 1
//
// <agg> には <構成>-<モード>.jsonl（1 行 = 1 ラン、セッション・ラウンド順）を置く。差は fandhe − vanilla（正なら fandhe が大きい）。
import { fileURLToPath } from "node:url";
import { mean, readJsonl } from "../stage-timing/aggregate.mjs";
import { fmt, layoutMean, MIN_N, pairDiffs, summarize } from "../create-stage-timing/aggregate.mjs";
import { invalidReason as layoutCauseInvalid, MIN_GAP_MS } from "../create-stage-timing/layout-cause.mjs";
import { overlap } from "../create-stage-timing/layout-overlap.mjs";

/** 重なり率の差の下限（pt。1 ラン 100 反復なので反復数と同じ値）。§68.2。 */
export const MIN_RATE_PT = 10;
/** 計測の Chrome のメジャー版。手元の動作確認だけ MARKING_CHROME_MAJOR で替える（計測では設定しない）。 */
export const chromeMajor = () => process.env.MARKING_CHROME_MAJOR ?? "155";

/** 差（列）の判定。pos・neg: 差あり、sub: 有意だがしきい値未満、none: 有意でない。 */
export function judgeWith(d, min) {
  const s = summarize(d);
  const kind = !s.sig ? "none" : Math.abs(s.median) < min ? "sub" : s.median > 0 ? "pos" : "neg";
  return { ...s, kind };
}

/** 1 ラン（100 反復）のうち、窓の中で始まった GC のイベントが key 個以上ある反復の数（整数）。 */
export const hits = (win, key) => (run) => run.rows.filter((r) => r[win][key] > 0).length;

/** 無効の理由（有効なら null）。layout-cause.mjs の検証をそのまま使う（Chrome の版の照合だけ、手元の動作確認用に差し替えられる）。 */
export function invalidReason(runs, name, mode) {
  if (mode !== "plain" && mode !== "trace") return `mode ${mode} is not used by stage 1`;
  const want = chromeMajor();
  // 指定の版と一致するランは 155 と見なして渡す。版の理由が他の理由を隠さないようにするため。
  const view = want === "155" ? runs : runs.map((x) => (String(x.chrome ?? "").split(".")[0] === want ? { ...x, chrome: "155.0.0.0" } : x));
  return layoutCauseInvalid(view, name, mode);
}

/** 段階 1 の判定。runs = { plain: { fb, vb }, trace: { fb, vb } }（ラン列。セッション・ラウンド順）。 */
export function judge(r) {
  const n = Math.min(r.plain.fb.length, r.plain.vb.length, r.trace.fb.length, r.trace.vb.length);
  const out = { n };
  if (n < MIN_N) return { ...out, status: "undecided" };
  const time = (a, b, pick) => judgeWith(pairDiffs(a, b, pick), MIN_GAP_MS);
  const rate = (win, key) => judgeWith(pairDiffs(r.trace.fb, r.trace.vb, hits(win, key)), MIN_RATE_PT);
  out.g1 = time(r.plain.fb, r.plain.vb, layoutMean);
  out.g2 = time(r.trace.fb, r.trace.vb, (run) => mean(run.rows.map((x) => x.lay.len_us)) / 1000);
  out.rate = rate("lay", "gc_n");
  out.refInc = rate("lay", "gc_inc");
  out.refOp = rate("op", "gc_n");
  out.gcCount = summarize(pairDiffs(r.trace.fb, r.trace.vb, (run) => mean(run.rows.map((x) => x.lay.gc_n))));
  out.ratio = out.g1.median !== 0 ? out.g2.median / out.g1.median : NaN;
  out.overlap = { fb: overlap(r.trace.fb), vb: overlap(r.trace.vb) };
  const pages = r.trace.fb.flatMap((x) => x.mem ?? []);
  out.memTotal = pages.reduce((s, m) => s + m, 0);
  if (out.g1.kind !== "pos") out.status = "gone";
  else if (out.g2.kind !== "pos") out.status = "unverified";
  else out.status = out.rate.kind === "pos" ? "continues" : "no-marking";
  return out;
}

const cell = (s, d = 3) => `${fmt(s.median, d)} [${fmt(s.range[0], d)}, ${fmt(s.range[1], d)}]（${s.pos}/${s.neg}、p=${fmt(s.p, 4)}）`;
const KIND = { pos: "差あり（正）", neg: "差あり（負）", sub: "有意だがしきい値未満", none: "差なし" };
const CONCLUSION = {
  gone: "差は続いていない。段階 2 は行わない（#4587 の効果かどうかは、前後を同じ条件で測っていないので未検証）。",
  unverified: "未検証。trace の下で layout の窓の差が再現しないので、重なり率を (G1) の差と結びつけない。段階 2 は行わない。",
  continues: "続いている。layout の差と、GC が重なる反復の割合の差がそろって残っている。段階 2 へ進める（利用者の指示を待つ）。",
  "no-marking": "layout の差は残るが、GC の重なりの差では説明されない。段階 2 は行わない（原因は別にある）。",
};

export function render(j) {
  const L = [`n（対の数）= ${j.n}`, ""];
  if (j.status === "undecided") return [...L, `- 判定: n=${j.n} < ${MIN_N}。未完・未検証（値を判定に使わない）。`].join("\n");
  L.push("| 指標 | 差 fandhe-base − vanilla-base 中央値 [範囲]（正/負、p） | しきい値 | 判定 |", "|---|---|---|---|");
  L.push(`| (G1) plain の layout_ms（ms） | ${cell(j.g1)} | ${fmt(MIN_GAP_MS)} ms | ${KIND[j.g1.kind]} |`);
  L.push(`| (G2) trace の layout の窓（ms） | ${cell(j.g2)} | ${fmt(MIN_GAP_MS)} ms | ${KIND[j.g2.kind]}。trace/plain = ${fmt(j.ratio, 2)} |`);
  L.push(`| (R) GC が重なった反復の数（/100、\`gc_n > 0\`） | ${cell(j.rate, 1)} | ${MIN_RATE_PT} pt | ${KIND[j.rate.kind]} |`, "");
  L.push(`- 結論: ${CONCLUSION[j.status]}`);
  if (j.status === "continues" && j.refInc.kind !== "pos") L.push("- 注意: incremental・marking の重なり率の差は「差あり（正）」でない。結論に「marking」の語は使わず、「GC の重なり」と書く（§68.3）。");
  L.push("");
  L.push("参考値（判定に使わない）:", "", "| 指標 | 差 fandhe-base − vanilla-base | しきい値を当てた場合の見え方 |", "|---|---|---|");
  L.push(`| layout の窓で incremental・marking が重なった反復の数（/100、\`gc_inc > 0\`） | ${cell(j.refInc, 1)} | ${KIND[j.refInc.kind]} |`);
  L.push(`| op の窓で GC が重なった反復の数（/100） | ${cell(j.refOp, 1)} | ${KIND[j.refOp.kind]} |`);
  L.push(`| layout の窓の GC の区間の数（1 反復あたりの平均） | ${cell(j.gcCount, 2)} | p のみ |`, "");
  const o = (b, x) => `| ${b} | ${x.hits}/${x.n}（${(x.rate * 100).toFixed(1)}%） | ${fmt(x.missLen)} / ${fmt(x.missLayout)} | ${fmt(x.hitLen)} / ${fmt(x.hitLayout)} / ${fmt(x.hitGc)} |`;
  L.push("| 構成 | GC が重なった反復（全反復） | 重なりなし: 窓 / layout ms | 重なりあり: 窓 / layout / GC ms |", "|---|---|---|---|", o("fandhe-base", j.overlap.fb), o("vanilla-base", j.overlap.vb), "");
  L.push(j.memTotal === 0 ? "- wasm メモリの伸長: 計測した反復で 0 ページ（§64.1 の (M)）。" : `- wasm メモリの伸長: 計測した反復で合計 ${j.memTotal} ページ（参考値。間接の影響は未検証）。`);
  return L.join("\n");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    const a = process.argv.slice(2);
    if (a[0] === "--validate") {
      const reason = invalidReason(readJsonl(a[1]), a[2], a[3]);
      if (reason) {
        console.error(`[marking-cause] ${reason}`);
        process.exitCode = 1;
      }
    } else if (a[0] === "--dir") {
      const f = (name, mode) => readJsonl(`${a[1]}/${name}-${mode}.jsonl`);
      const j = judge({ plain: { fb: f("fandhe-base", "plain"), vb: f("vanilla-base", "plain") }, trace: { fb: f("fandhe-base", "trace"), vb: f("vanilla-base", "trace") } });
      const chromes = new Set([...f("fandhe-base", "trace"), ...f("vanilla-base", "trace")].map((x) => String(x.chrome ?? "")));
      console.log(render(j));
      console.log(`\n- Chrome: ${[...chromes].join("、")}${[...chromes].every((c) => c.split(".")[0] === "155") ? "" : "（155 でないランがある。§68.2 の条件を満たさない）"}`);
    } else throw new Error("usage: --dir <agg> | --validate <file> <name> <plain|trace>");
  } catch (e) {
    console.error(`[marking-cause] ${e.message}`);
    process.exitCode = 1;
  }
}
