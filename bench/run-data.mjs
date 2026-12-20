// 集計の前に、ランの記録をまとめて検査する（create-reduce/ と batch-dist-effect/ の judge.mjs が共用する）。
export const CHROME = /(\d+\.\d+\.\d+\.\d+)/;

/**
 * 集計に入れてよいデータか。理由を返し、問題が無ければ null。
 * - invalid(run, 構成名, "mount" | "hydrated") が、どのランでも理由を返さない（構成・種類・反復数・無効の条件）
 * - 構成の間でランの数が同じで、ラウンド数の倍数（途中で切れたセッションを混ぜない）
 * - Chrome の版が全ランで 1 つで、chrome を渡したときはそれと同じ
 *
 * runs のキーは構成名。引き継いだ行の記録は h- を付ける。
 */
export function runsProblem(runs, { rounds, invalid, chrome = null }) {
  const names = Object.keys(runs);
  const n = runs[names[0]].length;
  const want = chrome ?? CHROME.exec(runs[names[0]][0]?.notes ?? "")?.[1];
  for (const key of names) {
    if (runs[key].length !== n) return `${key} has ${runs[key].length} runs, not ${n}`;
    const [name, kind] = key.startsWith("h-") ? [key.slice(2), "hydrated"] : [key, "mount"];
    for (const [i, run] of runs[key].entries()) {
      const why = invalid(run, name, kind);
      if (why) return `${key} run ${i + 1}: ${why}`;
      const got = CHROME.exec(run.notes ?? "")?.[1];
      if (!got || got !== want) return `${key} run ${i + 1}: chrome ${got ?? "unknown"}, not ${want ?? "unknown"}`;
    }
  }
  return n > 0 && n % rounds === 0 ? null : `${n} runs is not a multiple of ${rounds} rounds`;
}
