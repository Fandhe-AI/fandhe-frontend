// run_csr.mjs の `--reps <n>` の前置き解析。
// 既定は 25（bench/PROTOCOL.md §2.2）。1〜1000 の整数のみ受理し、欠落・非整数・重複は error を返す。
// `--framework` の直後の要素は値として rest へ残し、その検証は parseFrameworkCliArgs に任せる。
export const DEFAULT_REPS = 25;
export const MAX_REPS = 1000;

/** @param {string[]} argv @returns {{reps:number, rest:string[]}|{error:string}} */
export function extractRepsArg(argv) {
  const rest = [];
  let reps = DEFAULT_REPS;
  let seen = false;
  for (let i = 0; i < argv.length; i += 1) {
    if (argv[i] === "--framework") {
      rest.push(...argv.slice(i, i + 2));
      i += 1;
      continue;
    }
    if (argv[i] !== "--reps") {
      rest.push(argv[i]);
      continue;
    }
    if (seen) return { error: "--reps may be given only once" };
    seen = true;
    const raw = argv[i + 1];
    if (raw === undefined || !/^[0-9]+$/.test(raw)) {
      return { error: `--reps requires an integer in 1..${MAX_REPS}` };
    }
    const n = Number(raw);
    if (n < 1 || n > MAX_REPS) return { error: `--reps requires an integer in 1..${MAX_REPS}` };
    reps = n;
    i += 1;
  }
  return { reps, rest };
}
