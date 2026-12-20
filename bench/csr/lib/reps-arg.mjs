// run_csr.mjs の `--reps <n>`・`--clear-reps <n>` の前置き解析。
// `--reps` の既定は 25（bench/PROTOCOL.md §2.2）、`--clear-reps`（最後に測る clear だけの反復数）の既定は `--reps` と同じ値。
// どちらも 1〜1000 の整数のみ受理し、欠落・非整数・重複は error を返す。
// `--framework` の直後の要素は値として rest へ残し、その検証は parseFrameworkCliArgs に任せる。
export const DEFAULT_REPS = 25;
export const MAX_REPS = 1000;

const FLAGS = { "--reps": "reps", "--clear-reps": "clearReps" };

/** @param {string[]} argv @returns {{reps:number, clearReps:number, rest:string[]}|{error:string}} */
export function extractRepsArg(argv) {
  const rest = [];
  const got = {};
  for (let i = 0; i < argv.length; i += 1) {
    const flag = argv[i];
    if (flag === "--framework") {
      rest.push(...argv.slice(i, i + 2));
      i += 1;
      continue;
    }
    if (!Object.hasOwn(FLAGS, flag)) {
      rest.push(flag);
      continue;
    }
    const name = FLAGS[flag];
    if (name in got) return { error: `${flag} may be given only once` };
    const raw = argv[i + 1];
    const n = raw !== undefined && /^[0-9]+$/.test(raw) ? Number(raw) : 0;
    if (n < 1 || n > MAX_REPS) return { error: `${flag} requires an integer in 1..${MAX_REPS}` };
    got[name] = n;
    i += 1;
  }
  const reps = got.reps ?? DEFAULT_REPS;
  return { reps, clearReps: got.clearReps ?? reps, rest };
}
