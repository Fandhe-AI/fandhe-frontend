// 計測の 6 本の session.sh の自己テスト（素の node 実行）。再開・ビルドの照合・終了コードを、同じ筋書きでまとめて確かめる。
// 実物の session.sh と共用の *.sh だけを一時リポジトリへ写し、ビルド・確認・node の道具（ラン・検証・集計）・npm・待ちは代役にする。時間は測らない。
// create-reduce・batch-dist-effect・create-marking/stage2 は、各フォルダの session.test.mjs が確かめる。
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

// BENCH_DIR で別の版の bench/ を確かめられる（直す前の版で失敗することの確認用）。
const bench = process.env.BENCH_DIR ?? fileURLToPath(new URL(".", import.meta.url));
const SCRIPTS = [
  { script: "clear-stage-timing/session.sh", names: "fandhe-base fandhe-timed fandhe-norefs-timed fandhe-sharedref-timed fandhe-jsset-timed vanilla-base vanilla-timed vanilla-shape-timed vanilla-clone-timed vanilla-like-timed vanilla-like vanilla-map-timed vanilla-weakref-timed vanilla-extable-timed vanilla-page-timed" },
  { script: "create-batch/rows-session.sh", stash: "create-rows", names: "main main-aa batch" },
  { script: "create-batch/rows-session.sh", stash: "create-rows-split", names: "main main-aa split inert", env: { ROWS_SET: "split" } },
  { script: "create-marking/session.sh", names: "fandhe-base vanilla-base" },
  { script: "create-revert-check/session.sh", names: "main main-aa no4564 no4565 none" },
  { script: "create-stage-timing/session.sh", names: "fandhe-base fandhe-timed fandhe-clonex8 fandhe-resolvex8 fandhe-writex8 fandhe-callx8 fandhe-callnoargx8 fandhe-allocx8 vanilla-base vanilla-timed vanilla-clone vanilla-shape vanilla-page" },
  { script: "create-stage-timing/session.sh", names: "fandhe-base fandhe-batch-timed fandhe-batch-argsx64 fandhe-batch-handlex8", env: { SESSION_SET: "batch-stage-xcheck" } },
  { script: "update-stage-timing/session.sh", names: "fandhe-base fandhe-timed fandhe-valuex8 fandhe-checkedx8 fandhe-findslotx8 fandhe-comparex8 fandhe-setprevx8 fandhe-fillx8 fandhe-movex8" },
];

// 代役の node: ランは 1 行を書き、検証は STUB_BAD のときだけ失敗する。式の評価（-e・-p）だけは実物を使う。
const NODE = `#!/bin/sh
case "$1" in
  -e | -p) exec "${process.execPath}" "$@" ;;
  *validate-run.mjs) [ -z "\${STUB_BAD:-}" ] ;;
  *rows-sizes.mjs) echo '{"split":1}' ;;
  *run.mjs | *layout-probe.mjs) while [ "$1" != --out ]; do shift; done; echo '{}' > "$2" ;;
  *) [ "$2" != --validate ] || [ -z "\${STUB_BAD:-}" ] ;;
esac
`;

async function check({ script, names, stash, env = {} }) {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "sessions-")));
  try {
    const dir = dirname(script);
    const b = join(root, "repo/bench");
    const D = join(b, ".tmp", stash ?? dir);
    const list = names.split(" ");
    for (const d of [dir, "csr"]) mkdirSync(join(b, d), { recursive: true });
    for (const f of [script, "dist-sha.sh", "session-resume.sh"]) cpSync(join(bench, f), join(b, f));
    const spike = `set -e
mkdir -p "${D}-raw"; echo r > "${D}-raw/x.wasm"
for n in ${names}; do
  [ "$n" = "\${STUB_MISSING:-}" ] && continue
  mkdir -p "${D}/$n/snippets"; echo g > "${D}/$n/snippets/i.js"; echo h > "${D}/$n/index.html"
  case "$n" in vanilla*) echo "$n" > "${D}/$n/bundle.js" ;; *) echo "$n" > "${D}/$n/fandhe_bench_bg.wasm" ;; esac
done
`;
    for (const f of ["spike.sh", "rows-spike.sh"]) writeFileSync(join(b, dir, f), spike);
    writeFileSync(join(b, dir, "rows-precheck.sh"), "exit 0\n");
    spawnSync("git", ["init", "-q", join(root, "repo")]);
    const bin = join(root, "bin");
    mkdirSync(bin);
    const exe = (name, body) => writeFileSync(join(bin, name), body, { mode: 0o755 });
    exe("node", NODE);
    for (const x of ["npm", "sleep"]) exe(x, "#!/bin/sh\nexit 0\n");
    exe("chrome", "#!/bin/sh\necho 'Google Chrome 155.0.1.2'\n");
    const clean = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^(STUB_|BENCH_|SPIKE_|ROWS_|SESSION_|MARKING_|START_ATTEMPT|WAITED_S|LAST_END)/.test(k)));
    const log = (name) => join(root, name, "raw/events.log");
    const read = (f) => (existsSync(f) ? readFileSync(f, "utf8") : "");
    /** ev は今回の実行で足された行だけ。 */
    const run = async (name, over = {}) => {
      const old = read(log(name));
      const p = spawn("bash", [join(b, script), join(root, name)], { stdio: "ignore", env: { ...clean, PATH: `${bin}:${clean.PATH}`, BENCH_CHROMIUM: join(bin, "chrome"), ...env, ...over } });
      const rc = await new Promise((done) => p.on("close", done));
      return { rc, ev: read(log(name)).slice(old.length) };
    };
    const fails = [];
    const step = async (what, fn) => { try { await fn(); } catch (e) { fails.push(`${what}: ${e.message.replace(/\s+/g, " ").slice(0, 160)}`); } };
    const stamp = () => new Date(Date.now() - new Date().getTimezoneOffset() * 60e3).toISOString().slice(0, 19).replace("T", " ");
    const ok1 = () => `${stamp()} SESSION_OK attempt=1 session=1\n`;
    let r;

    await step("通し", async () => {
      r = await run("full");
      assert.equal(r.rc, 0, r.ev);
      assert.equal(r.ev.match(/SESSION_OK/g).length, 3);
      assert.match(r.ev, /ALL_DONE/);
      assert.deepEqual(readFileSync(join(root, "full/build-sha.txt"), "utf8").trim().split("\n").map((l) => l.split(" ")[0]).sort(), [...list].sort());
    });
    await step("再開は、前のセッションと間隔を events.log から引き継ぐ", async () => {
      writeFileSync(log("full"), ok1());
      r = await run("full", { START_ATTEMPT: "5" });
      assert.equal(r.rc, 0, r.ev);
      assert.match(r.ev, /BUILD_REUSE\n.*SHA_OK reuse[^]*RESUME start=5 good=\[1\]\n.*GAP wait 12\d\ds/);
    });
    await step("前のセッションの終わりが分からなければ止まる", async () => {
      for (const before of ["", `${ok1()}${stamp()} SESSION_START attempt=2\n`]) {
        writeFileSync(log("full"), before);
        r = await run("full", { START_ATTEMPT: "5" });
        assert.equal(r.rc, 2);
        assert.match(r.ev, /RESUME_NO_LAST_END/);
        assert.doesNotMatch(r.ev, /SESSION_START/);
      }
    });
    await step("確かめたビルドの無い出力では、前のセッションを引き継がない", async () => {
      for (const [name, over] of [["nobuild", { START_ATTEMPT: "5" }], ["left", {}]]) {
        mkdirSync(join(root, name, "raw"), { recursive: true });
        if (name === "left") writeFileSync(join(root, name, "raw/valid.list"), "t1-r1-x /nonexistent\n");
        r = await run(name, over);
        assert.equal(r.rc, 2);
        assert.match(r.ev, /RESUME_WITHOUT_BUILD/);
        assert.doesNotMatch(r.ev, /BUILD_START/);
      }
    });
    await step("有効なセッションが足りなければ 10", async () => {
      r = await run("bad", { STUB_BAD: "1" });
      assert.equal(r.rc, 10);
      assert.match(r.ev, /INSUFFICIENT_SESSIONS good=0/);
      assert.doesNotMatch(r.ev, /ALL_DONE/);
    });
    await step("最適化を省く指定では始めない", async () => {
      r = await run("skip", { BENCH_SKIP_WASM_OPT: "1" });
      assert.equal(r.rc, 8);
      assert.doesNotMatch(r.ev, /BUILD_START/);
    });
    await step("作られなかった構成を、前のビルドで埋めない", async () => {
      spawnSync("bash", [join(b, dir, "spike.sh")]);
      r = await run("missing", { STUB_MISSING: list.at(-1) });
      assert.equal(r.rc, 7);
      assert.match(r.ev, /SHA_FAIL build/);
      assert.ok(!existsSync(join(root, "missing/build-sha.txt")));
    });
    await step("再開のビルドの照合（glue・HTML の変化、sha を採れない）", async () => {
      spawnSync("bash", [join(b, dir, "spike.sh")]);
      writeFileSync(log("full"), ok1());
      for (const f of ["snippets/i.js", "index.html"]) {
        const p = join(D, list[0], f), old = readFileSync(p, "utf8");
        writeFileSync(p, "changed");
        r = await run("full", { START_ATTEMPT: "5" });
        assert.deepEqual([r.rc, /SHA_MISMATCH reuse/.test(r.ev), /SESSION_START/.test(r.ev)], [7, true, false], f);
        writeFileSync(p, old);
      }
      rmSync(D, { recursive: true });
      r = await run("full", { START_ATTEMPT: "5" });
      assert.deepEqual([r.rc, /SHA_FAIL reuse/.test(r.ev)], [7, true]);
    });
    return fails.map((f) => `${script} ${Object.values(env)} ${f}`);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

const fails = (await Promise.all(SCRIPTS.map(check))).flat();
for (const f of fails) console.error(`FAIL ${f}`);
if (fails.length > 0) process.exit(1);
console.log(`ok: sessions (${SCRIPTS.length} variants)`);
