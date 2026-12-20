// session.sh の自己テスト（素の node 実行）。実物の session.sh・judge.mjs・build-info.mjs・env-info.mjs を一時リポジトリへ写し、
// ビルド・ブラウザを使うラン・npm・道具の版だけを代役に替えて、止まる条件・終了コード・記録を確かめる。時間は測らない。
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { appendFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const bench = fileURLToPath(new URL("..", import.meta.url));
// macOS の一時ディレクトリは symlink なので、実体のパスにする。
const root = realpathSync(mkdtempSync(join(tmpdir(), "cr-session-")));
const repo = join(root, "repo");
const b = join(repo, "bench");
const D = join(b, ".tmp/create-reduce/adopt");
const audited = readFileSync(join(bench, "create-reduce/patches/AUDITED"), "utf8").split(" ")[0];

const VARIANTS = `set -eu
[ "$1" = build ] || exit 0
[ -z "\${BENCH_NODE_MODULES+x}" ]
for n in base base-aa all vanilla-base; do
  [ "$n" = "\${STUB_MISSING:-}" ] && continue
  for d in "${D}" "${D}-hyd"; do
    mkdir -p "$d/$n"; p=none; [ "$n" = all ] && p=${audited}
    if [ "$n" = vanilla-base ]; then [ "$d" = "${D}" ] || continue; echo v > "$d/$n/bundle.js"; echo '{}' > "$d/$n/meta.json"
    else w=x; [ "$n" = all ] && w=y; echo $w > "$d/$n/fandhe_bench_bg.wasm"; echo g > "$d/$n/fandhe_bench.js"; echo "{\\"wasm_opt\\":\\"\${STUB_OPT:-116}\\",\\"patch\\":\\"$p\\"}" > "$d/$n/meta.json"; fi
  done
done
`;
// all だけを速くする（STUB_GAIN）。STUB_BAD の構成は無効なランにする。
const RUN = (hyd) => `import { appendFileSync } from "node:fs";
import { basename } from "node:path";
const a = process.argv.slice(2), at = (k) => a[a.indexOf(k) + 1], name = basename(at("--dist")), reps = Number(at("--reps"));
const s = (x) => ({ op_ms: Array(reps).fill(x), layout_ms: Array(reps).fill(5) });
const ok = { main: true, side: true };
const op = { base: 1, "base-aa": 1, all: 1 - Number(process.env.STUB_GAIN ?? 0.1), "vanilla-base": 0.5 }[name];
appendFileSync(at("--out"), JSON.stringify({ mode: "plain", version: "0+cr-" + name, reps, rows_ok: name !== process.env.STUB_BAD, escape_ok: true, notes: "chrome " + (process.env.STUB_RUN_CHROME ?? "155.0.1.2"),
  ${hyd ? 'profile: "hydrated", adopted: ok, adopted_after: ok, ops: { update: s(1) }' : "ops: { create: s(op), update: s(1), clear: s(1) }"} }) + "\\n");
`;

try {
  // 判定の道具は他の *stage-timing を読み込むので、まとめて写す。
  for (const d of [...readdirSync(bench).filter((x) => x.endsWith("stage-timing")), "create-reduce", "create-batch", "batch-dist-effect", "payload/lib", "csr/lib"]) {
    cpSync(join(bench, d), join(b, d), { recursive: true, filter: (p) => !/\/(node_modules|target|dist)$/.test(p) });
  }
  for (const f of ["wasm-opt-pin.sh", "dist-sha.sh", "session-resume.sh", "run-data.mjs"]) cpSync(join(bench, f), join(b, f));
  writeFileSync(join(repo, ".gitignore"), "bench/.tmp/\n");
  writeFileSync(join(b, "create-reduce/variants.sh"), VARIANTS);
  writeFileSync(join(b, "create-reduce/precheck.sh"), "exit 0\n");
  writeFileSync(join(b, "stage-timing/run.mjs"), RUN(false));
  writeFileSync(join(b, "batch-dist-effect/run-hydrated.mjs"), RUN(true));
  const bin = join(root, "bin");
  mkdirSync(bin);
  const exe = (name, body) => writeFileSync(join(bin, name), `#!/bin/sh\n${body}\n`, { mode: 0o755 });
  exe("npm", "exit 0");
  for (const t of ["rustc", "wasm-bindgen", "wasm-opt"]) exe(t, `echo "${t} 1.2.3"`);
  // 呼ばれるたびに数え、STUB_CHROME_AFTER 回より後は別の版を答える（計測中の自動更新）。
  exe("chrome", `n=$(cat "${root}/calls" 2>/dev/null || echo 0); echo $((n + 1)) > "${root}/calls"; if [ "$n" -ge "\${STUB_CHROME_AFTER:-999}" ]; then echo "Google Chrome 156.0.0.1"; else echo "Google Chrome 155.0.1.2"; fi`);
  const git = (...a) => spawnSync("git", ["-C", repo, "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", ...a]);
  git("init", "-q");
  git("add", "-A");
  git("commit", "-q", "-m", "t");
  const clean = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^(CR_|STUB_|BENCH_|START_ATTEMPT|WAITED_S|LAST_END)/.test(k)));
  const out = (name) => join(root, name);
  const run = (name, over = {}) => {
    rmSync(join(root, "calls"), { force: true });
    const r = spawnSync("bash", [join(b, "create-reduce/session.sh"), out(name)], { encoding: "utf8", env: { ...clean, PATH: `${bin}:${clean.PATH}`, BENCH_CHROMIUM: join(bin, "chrome"), CR_NO_QUIET: "1", CR_ROUNDS: "1", CR_REPS: "2", CR_GAP_S: "0", ...over } });
    const f = join(out(name), "raw/events.log");
    const why = join(out(name), "agg/judge.stderr");
    return { rc: r.status, err: r.stderr + (existsSync(why) ? readFileSync(why, "utf8") : ""), ev: existsSync(f) ? readFileSync(f, "utf8") : "" };
  };
  const sessions = (ev) => ev.match(/SESSION_OK/g)?.length ?? 0;

  // 通し: 3 セッション。試走の印が残り、判定は出さない。
  let r = run("full");
  assert.equal(r.rc, 0, r.err + r.ev);
  assert.equal(sessions(r.ev), 3);
  assert.match(r.ev, /INTERIM after=2 action=continue[^]*JUDGE relaxed\n.*ALL_DONE/);
  assert.equal(readFileSync(join(out("full"), "build-sha.txt"), "utf8").trim().split("\n").length, 7);
  // 打ち切り・無効は 2 セッションで終え、終了コードは 0。
  r = run("stop", { STUB_GAIN: "-0.1" });
  assert.deepEqual([r.rc, sessions(r.ev)], [0, 2]);
  assert.match(r.ev, /action=stop/);
  assert.equal(run("invalid", { CR_INTERIM: "invalid" }).rc, 0);

  // (d) 有効なセッションが足りなければ 10。
  r = run("bad", { STUB_BAD: "all" });
  assert.equal(r.rc, 10, r.ev);
  assert.match(r.ev, /INSUFFICIENT_SESSIONS good=0/);
  r = run("full", { START_ATTEMPT: "7", CR_SESSIONS: "4" });
  assert.equal(r.rc, 10);
  assert.match(r.ev, /INSUFFICIENT_SESSIONS good=3/);

  // 前のセッションの終わりが分からない再開は、間隔を空けずに続けず止める。分かれば events.log から間隔を数える。
  const log = join(out("full"), "raw/events.log");
  const all = readFileSync(log, "utf8");
  writeFileSync(log, "");
  r = run("full", { START_ATTEMPT: "3" });
  assert.deepEqual([r.rc, /RESUME_NO_LAST_END/.test(r.ev), /SESSION_START/.test(r.ev)], [2, true, false]);
  const now = new Date(Date.now() - new Date().getTimezoneOffset() * 60e3).toISOString().slice(0, 19).replace("T", " ");
  writeFileSync(log, `${now} SESSION_OK attempt=1 session=1\n`);
  r = run("full", { START_ATTEMPT: "4", CR_SESSIONS: "2", CR_INTERIM: "stop", CR_GAP_S: "5" });
  assert.match(r.ev, /RESUME start=4 good=\[1\][^]*GAP wait[^]*SESSION_START attempt=4/);
  writeFileSync(log, all);

  // (c) 最適化を省く指定・前回の残り・別の場所の依存。
  for (const v of ["1", "0", ""]) assert.equal(run(`skip${v}`, { BENCH_SKIP_WASM_OPT: v }).rc, 6);
  assert.equal(run("opt", { STUB_OPT: "skipped" }).rc, 6);
  assert.equal(run("nm", { BENCH_NODE_MODULES: "/nonexistent", CR_INTERIM: "stop" }).rc, 0);
  assert.equal(run("full", { STUB_OPT: "116" }).rc, 0, "再開");
  // どの構成も前の試行のビルドが置いてある状態で、1 つを作らないビルドをしても、残りを計測しない。
  for (const miss of ["base", "vanilla-base"]) {
    r = run(`miss-${miss}`, { STUB_MISSING: miss });
    assert.notEqual(r.rc, 0);
    assert.doesNotMatch(r.ev, /SESSION_START|RUN /);
  }
  // 確かめたビルドが無い出力へ、前のセッションだけを引き継がせない。
  r = run("full2", { START_ATTEMPT: "3" });
  assert.equal(r.rc, 2);
  assert.match(r.ev, /RESUME_WITHOUT_BUILD/);

  // (a)(b) 再開: 中身の変化・欠け・記録の行の欠けを一致とみなさない。
  assert.equal(run("re", { CR_INTERIM: "stop" }).rc, 0);
  const resume = () => run("re", { CR_INTERIM: "stop", START_ATTEMPT: "3" });
  assert.equal(resume().rc, 0);
  const glue = join(D, "all/fandhe_bench.js");
  appendFileSync(glue, "x");
  r = resume();
  assert.deepEqual([r.rc, /SHA_MISMATCH reuse/.test(r.ev)], [7, true]);
  writeFileSync(glue, "g\n");
  const shaFile = join(out("re"), "build-sha.txt");
  const full = readFileSync(shaFile, "utf8");
  writeFileSync(shaFile, full.split("\n").slice(1).join("\n"));
  assert.equal(resume().rc, 7, "記録の行の欠け");
  writeFileSync(shaFile, full);
  assert.equal(resume().rc, 0);
  rmSync(join(D, "all"), { recursive: true });
  r = resume();
  assert.deepEqual([r.rc, /SHA_FAIL reuse/.test(r.ev)], [7, true]);

  // (e) Chrome の版: 計測中の更新と、ランの記録が環境の控えと違うとき。
  r = run("update", { STUB_CHROME_AFTER: "1" });
  assert.equal(r.rc, 9, r.ev);
  assert.match(r.ev, /ENV_MISMATCH attempt1-end/);
  assert.doesNotMatch(r.ev, /SESSION_OK/);
  r = run("chrome", { STUB_RUN_CHROME: "154.0.0.1" });
  assert.equal(r.rc, 5);
  assert.match(readFileSync(join(out("chrome"), "agg/judge.stderr"), "utf8"), /bad data: base run 1: chrome 154.0.0.1, not 155.0.1.2/);
} finally {
  rmSync(root, { recursive: true, force: true });
}
console.log("ok: session");
