// session.sh の自己テスト（素の node 実行）。実物の session.sh・judge.mjs・check-opt.mjs を一時リポジトリへ写し、
// ビルド・確認・ブラウザを使うラン・npm・待ちだけを代役に替えて、止まる条件・終了コード・記録を確かめる。時間は測らない。
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const bench = fileURLToPath(new URL("..", import.meta.url));
const root = realpathSync(mkdtempSync(join(tmpdir(), "bde-session-")));
const repo = join(root, "repo");
const b = join(repo, "bench");
const D = join(b, ".tmp/batch-dist-effect");
const VARIANTS = `set -e
mkdir -p "${D}-raw"; echo r > "${D}-raw/x.wasm"
for n in batch batch-aa rowwise; do
  [ "$n" = "\${STUB_MISSING:-}" ] && continue
  mkdir -p "${D}/$n"; echo "$n" > "${D}/$n/fandhe_bench_bg.wasm"; echo g > "${D}/$n/fandhe_bench.js"; echo '{"wasm_opt":"116"}' > "${D}/$n/meta.json"
done
`;
// STUB_BAD の構成は無効なラン、STUB_OTHER_CHROME の構成は別の版の Chrome の記録にする。
const RUN = (hyd) => `import { appendFileSync } from "node:fs";
import { basename } from "node:path";
const a = process.argv.slice(2), at = (k) => a[a.indexOf(k) + 1], name = basename(at("--dist"));
const s = (x) => ({ op_ms: Array(300).fill(x), layout_ms: Array(300).fill(5) });
const ok = { main: true, side: true };
appendFileSync(at("--out"), JSON.stringify({ mode: "plain", version: "0+bde-" + name, reps: 300, rows_ok: name !== process.env.STUB_BAD, escape_ok: true,
  notes: "chrome " + (name === process.env.STUB_OTHER_CHROME ? "156.0.0.1" : "155.0.1.2"),
  ${hyd ? 'profile: "hydrated", adopted: ok, adopted_after: ok, ops: { update: s(1) }' : "ops: { create: s(1), update: s(1), clear: s(1) }"} }) + "\\n");
`;

try {
  for (const d of [...readdirSync(bench).filter((x) => x.endsWith("stage-timing")), "create-batch", "batch-dist-effect", "payload/lib"]) {
    cpSync(join(bench, d), join(b, d), { recursive: true, filter: (p) => !/\/(node_modules|target|dist)$/.test(p) });
  }
  for (const f of ["wasm-opt-pin.sh", "dist-sha.sh", "session-resume.sh", "run-data.mjs"]) cpSync(join(bench, f), join(b, f));
  for (const x of ["csr", "quiet"]) mkdirSync(join(b, x));
  writeFileSync(join(b, "quiet/check.mjs"), "");
  writeFileSync(join(b, "batch-dist-effect/variants.sh"), VARIANTS);
  writeFileSync(join(b, "batch-dist-effect/precheck.sh"), "exit 0\n");
  writeFileSync(join(b, "stage-timing/run.mjs"), RUN(false));
  writeFileSync(join(b, "batch-dist-effect/run-hydrated.mjs"), RUN(true));
  spawnSync("git", ["init", "-q", repo]);
  const bin = join(root, "bin");
  mkdirSync(bin);
  for (const x of ["npm", "sleep"]) writeFileSync(join(bin, x), "#!/bin/sh\nexit 0\n", { mode: 0o755 });
  const clean = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^(BDE_|STUB_|START_ATTEMPT|WAITED_S|LAST_END)/.test(k)));
  const log = (name) => join(root, name, "raw/events.log");
  /** ev は今回の実行で足された行だけ。 */
  const run = (name, over = {}) => {
    const old = existsSync(log(name)) ? readFileSync(log(name), "utf8") : "";
    const r = spawnSync("bash", [join(b, "batch-dist-effect/session.sh"), join(root, name)], { encoding: "utf8", env: { ...clean, PATH: `${bin}:${clean.PATH}`, ...over } });
    return { rc: r.status, err: r.stderr, ev: readFileSync(log(name), "utf8").slice(old.length) };
  };
  const text = (f) => readFileSync(join(root, f), "utf8");

  // 通し: 3 セッションで判定まで進む。
  let r = run("full");
  assert.equal(r.rc, 0, r.err + r.ev);
  assert.equal(r.ev.match(/SESSION_OK/g).length, 3);
  assert.match(r.ev, /AGGREGATE rc=0\n.*ALL_DONE/);
  assert.equal(text("full/build-sha.txt").trim().split("\n").length, 3);
  assert.match(text("full/agg/judge.md"), /判定: /);

  // 再開: 間隔の起点は events.log の最後のセッション。分からなければ、間隔を空けずに続けず止める。
  const stamp = (t) => new Date(t - new Date(t).getTimezoneOffset() * 60e3).toISOString().slice(0, 19).replace("T", " ");
  writeFileSync(log("full"), `${stamp(Date.now())} SESSION_OK attempt=1 session=1\n`);
  r = run("full", { START_ATTEMPT: "5" });
  assert.equal(r.rc, 0, r.err + r.ev);
  assert.match(r.ev, /BUILD_REUSE\n.*SHA_OK reuse[^]*RESUME start=5 good=\[1\]\n.*GAP wait 7\d\ds/);
  for (const before of ["", `${stamp(Date.now())} SESSION_OK attempt=1 session=1\n${stamp(Date.now())} SESSION_START attempt=2\n`]) {
    writeFileSync(log("full"), before);
    r = run("full", { START_ATTEMPT: "3" });
    assert.equal(r.rc, 2);
    assert.match(r.ev, /RESUME_NO_LAST_END/);
    assert.doesNotMatch(r.ev, /SESSION_START/);
  }

  // 有効なセッションが足りなければ 10（1 つだけのときも）。判定は未検証と書く。
  r = run("bad", { STUB_BAD: "rowwise" });
  assert.equal(r.rc, 10);
  assert.match(r.ev, /INSUFFICIENT_SESSIONS good=0/);
  assert.doesNotMatch(r.ev, /ALL_DONE/);
  assert.match(text("bad/agg/judge.md"), /undecided/);
  r = run("bad", { START_ATTEMPT: "5" });
  assert.deepEqual([r.rc, /INSUFFICIENT_SESSIONS good=1/.test(r.ev)], [10, true]);

  // 集計の前の検査: Chrome の版がラン間で違えば、判定を出さない。
  r = run("chrome", { STUB_OTHER_CHROME: "rowwise" });
  assert.equal(r.rc, 5);
  assert.match(text("chrome/agg/judge.stderr"), /bad data: rowwise run 1: chrome 156\.0\.0\.1, not 155\.0\.1\.2/);

  // 確かめたビルドが無い出力へ、前のセッションだけを引き継がせない。
  r = run("nobuild", { START_ATTEMPT: "2" });
  assert.equal(r.rc, 2);
  assert.match(r.ev, /RESUME_WITHOUT_BUILD/);
  rmSync(join(root, "bad/build-sha.txt"));
  r = run("bad");
  assert.deepEqual([r.rc, /BUILD_START/.test(r.ev)], [2, false]);

  // ビルドの照合: 作られない構成・中身の変化・欠け。
  rmSync(D, { recursive: true });
  r = run("missing", { STUB_MISSING: "rowwise" });
  assert.deepEqual([r.rc, /SHA_FAIL build/.test(r.ev)], [7, true]);
  assert.ok(!existsSync(join(root, "missing/build-sha.txt")));
  spawnSync("bash", [join(b, "batch-dist-effect/variants.sh")]);
  const glue = join(D, "batch/fandhe_bench.js");
  writeFileSync(glue, "other");
  r = run("full");
  assert.deepEqual([r.rc, /SHA_MISMATCH reuse/.test(r.ev)], [7, true]);
  for (const c of ["batch", "batch-aa", "rowwise"]) rmSync(join(D, c), { recursive: true });
  r = run("full");
  assert.deepEqual([r.rc, /SHA_FAIL reuse/.test(r.ev)], [7, true]);
} finally {
  rmSync(root, { recursive: true, force: true });
}
console.log("ok: batch-dist-effect session");
