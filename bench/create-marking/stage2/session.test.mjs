// session.sh の自己テスト（素の node 実行）。実物の session.sh・judge.mjs・check-opt.mjs を一時リポジトリへ写し、
// ビルド（spike.sh）・ブラウザを使うラン（probe.mjs・run.mjs）・npm・Chrome だけを代役に替えて、止まる条件と記録を確かめる。時間は測らない。
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { TRACE_CONFIGS } from "./judge.mjs";

const bench = dirname(dirname(dirname(fileURLToPath(import.meta.url))));
const FANDHE = TRACE_CONFIGS.filter((c) => c.startsWith("fandhe"));

const SPIKE = `#!/usr/bin/env bash
set -eu
d="$(git -C "$(dirname "$0")" rev-parse --show-toplevel)/bench/.tmp/create-marking"
[ "$1" = shape ] && exit "\${STUB_SHAPE_RC:-0}"
for n in ${TRACE_CONFIGS.join(" ")}; do
  [ "$n" = "\${STUB_MISSING:-}" ] && continue
  if [ -n "\${SPIKE_ONLY:-}" ]; then case " \${SPIKE_ONLY} " in *" $n "*) ;; *) continue ;; esac; fi
  mkdir -p "$d/$n"
  case "$n" in
    fandhe-*) echo "new $n" > "$d/$n/fandhe_bench_bg.wasm"; mkdir -p "$d/$n/snippets/c"; for f in fandhe_bench.js bootstrap.js index.html snippets/c/inline0.js; do echo "$f" > "$d/$n/$f"; done; echo "{\\"wasm_opt\\":\\"\${STUB_OPT:-116}\\"}" > "$d/$n/meta.json" ;;
    *) echo "new $n" > "$d/$n/bundle.js" ;;
  esac
done
`;
const PROBE = `import { appendFileSync } from "node:fs";
import { basename } from "node:path";
const a = process.argv.slice(2), name = basename(a[0]), f = name.startsWith("fandhe");
const w = (n) => ({ len_us: 5000, gc_n: n, gc_inc: n });
appendFileSync(a[a.indexOf("--out") + 1], JSON.stringify({ mode: "trace", version: "0+spike-" + name, chrome: "155.0.1.2", reps: 100, rows_ok: true, escape_ok: true, problems: [], mem: f ? Array(100).fill(0) : null,
  mstart: { n_total: 1, n_op: 0, n_lay: 1, n_other: 0, n_cppgc: 1, range_us: 1 }, rows: Array.from({ length: 100 }, () => ({ op: w(0), lay: w(f ? 1 : 0) })) }) + "\\n");
`;
const PLAIN = `import { appendFileSync } from "node:fs";
import { basename } from "node:path";
const a = process.argv.slice(2), at = (k) => a[a.indexOf(k) + 1];
appendFileSync(at("--out"), JSON.stringify({ mode: "plain", version: "0+spike-" + basename(at("--dist")), reps: 100, rows_ok: true, escape_ok: true, notes: "chrome 155.0.1.2", ops: { create: { op_ms: Array(100).fill(1), layout_ms: Array(100).fill(5) } } }) + "\\n");
`;

/** 一時リポジトリを作って fn へ渡し、終わったら消す。 */
function sandbox(fn) {
  const root = mkdtempSync(join(tmpdir(), "session-test-"));
  try {
    const b = join(root, "bench");
    // 判定の道具は他の *-stage-timing を読み込むので、まとめて写す。
    for (const d of readdirSync(bench).filter((x) => x.endsWith("stage-timing") || x === "create-marking" || x === "batch-dist-effect")) {
      cpSync(join(bench, d), join(b, d), { recursive: true, filter: (p) => !["node_modules", "target", "dist"].includes(basename(p)) });
    }
    for (const f of ["wasm-opt-pin.sh", "session-resume.sh", "run-data.mjs"]) cpSync(join(bench, f), join(b, f));
    mkdirSync(join(b, "csr"));
    execFileSync("git", ["init", "-q", root]);
    writeFileSync(join(b, "create-marking/stage2/spike.sh"), SPIKE);
    writeFileSync(join(b, "create-marking/stage2/probe.mjs"), PROBE);
    writeFileSync(join(b, "stage-timing/run.mjs"), PLAIN);
    const bin = join(root, "bin");
    mkdirSync(bin);
    const exe = (name, body) => writeFileSync(join(bin, name), `#!/bin/sh\n${body}\n`, { mode: 0o755 });
    exe("npm", "exit 0");
    exe("chrome", "echo 'Google Chrome 155.0.1.2'");
    const out = join(root, "out");
    const stash = join(b, ".tmp/create-marking");
    fn({
      out, stash, exe,
      // 既定は試行 0 回（ビルドと確認だけで終える）。
      run(extra = {}) {
        const env = { ...process.env, PATH: `${bin}:${process.env.PATH}`, BENCH_CHROMIUM: join(bin, "chrome"), MARKING_NO_QUIET: "1", MARKING_SKIP_GAP: "1", MARKING_GAP_S: "0", MARKING_ROUNDS: "1", MARKING_ATTEMPTS: "0", ...extra };
        for (const k of ["SPIKE_ONLY", "BENCH_SKIP_WASM_OPT", "MARKING_CHROME_MAJOR", "MARKING_SESSIONS", "START_ATTEMPT", "LAST_END", "WAITED_S"]) if (!(k in extra)) delete env[k];
        const r = spawnSync("bash", [join(b, "create-marking/stage2/session.sh"), out], { encoding: "utf8", env });
        return { rc: r.status, stderr: r.stderr, ev: readFileSync(join(out, "raw/events.log"), "utf8") };
      },
      stale() {
        for (const c of TRACE_CONFIGS) {
          mkdirSync(join(stash, c), { recursive: true });
          writeFileSync(join(stash, c, c.startsWith("fandhe") ? "fandhe_bench_bg.wasm" : "bundle.js"), "stale");
          writeFileSync(join(stash, c, "meta.json"), '{"wasm_opt":"116"}');
        }
      },
      sha: join(out, "build-sha.txt"),
    });
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

const cases = {
  "BENCH_SKIP_WASM_OPT が設定されていたら始めない": (s) => {
    for (const v of ["1", "0"]) {
      const r = s.run({ BENCH_SKIP_WASM_OPT: v });
      assert.equal(r.rc, 8);
      assert.doesNotMatch(r.ev, /BUILD_START/);
    }
  },
  "新規ビルドの wasm-opt が pin と違えば止まる": (s) => {
    const r = s.run({ STUB_OPT: "skipped" });
    assert.equal(r.rc, 8);
    assert.match(r.ev, /WASM_OPT_ABORT/);
    assert.ok(!existsSync(s.sha));
  },
  "再利用でも wasm-opt の版を確かめる": (s) => {
    s.run();
    writeFileSync(join(s.stash, FANDHE.at(-1), "meta.json"), '{"wasm_opt":"117"}');
    const r = s.run();
    assert.match(r.ev, /BUILD_REUSE/);
    assert.equal(r.rc, 8);
  },
  "wasm-opt の版を env.txt に残す": (s) => {
    const r = s.run();
    assert.match(r.ev, /WASM_OPT_OK version=116 configs=7/);
    const env = readFileSync(join(s.out, "env.txt"), "utf8");
    assert.match(env, /^wasm-opt: 116/m);
    assert.match(env, /^chrome: 155\.0\.1\.2$/m);
  },
  "SPIKE_ONLY を無視して全構成を作り直す": (s) => {
    s.stale();
    s.run({ SPIKE_ONLY: "fandhe-base" });
    assert.equal(readFileSync(join(s.stash, "vanilla-addstr/bundle.js"), "utf8"), "new vanilla-addstr\n");
  },
  "作られなかった構成を前回のビルドで埋めない": (s) => {
    s.stale();
    mkdirSync(join(s.stash, "other-tool"));
    const r = s.run({ STUB_MISSING: "vanilla-addstr" });
    assert.equal(r.rc, 9);
    assert.ok(!existsSync(s.sha));
    assert.ok(existsSync(join(s.stash, "other-tool")));
  },
  "sha の計算に失敗したら止まる": (s) => {
    s.exe("shasum", "exit 1");
    const r = s.run();
    assert.equal(r.rc, 9);
    assert.ok(!existsSync(s.sha));
  },
  "sha が 64 桁の hex でなければ止まる": (s) => {
    s.exe("shasum", "echo 'abc  f'");
    assert.equal(s.run().rc, 9);
  },
  "再利用の build-sha.txt の行が欠けていれば止まる": (s) => {
    s.run();
    const lines = readFileSync(s.sha, "utf8").trim().split("\n");
    assert.equal(lines.length, 14);
    writeFileSync(s.sha, `${lines.slice(0, -1).join("\n")}\n`);
    assert.equal(s.run().rc, 9);
  },
  "再利用のビルドが記録と違えば止まる": (s) => {
    s.run();
    writeFileSync(join(s.stash, "vanilla-base/bundle.js"), "changed");
    assert.equal(s.run().rc, 9);
  },
  "再利用の glue・snippets・bootstrap・HTML の変更、ファイルの追加・改名でも止まる": (s) => {
    s.run();
    const dir = join(s.stash, "fandhe-noret");
    for (const f of ["fandhe_bench.js", "bootstrap.js", "index.html", "snippets/c/inline0.js"]) {
      const p = join(dir, f), old = readFileSync(p, "utf8");
      writeFileSync(p, "changed");
      assert.equal(s.run().rc, 9, f);
      writeFileSync(p, old);
    }
    writeFileSync(join(dir, "extra.js"), "x");
    assert.equal(s.run().rc, 9, "extra");
    rmSync(join(dir, "extra.js"));
    renameSync(join(dir, "bootstrap.js"), join(dir, "boot.js"));
    assert.equal(s.run().rc, 9, "rename");
    renameSync(join(dir, "boot.js"), join(dir, "bootstrap.js"));
    symlinkSync("bootstrap.js", join(dir, "link.js"));
    assert.equal(s.run().rc, 9, "symlink");
    rmSync(join(dir, "link.js"));
    assert.match(s.run().ev, /SHA_OK reuse/);
  },
  "DOM が違うビルドは build-sha.txt を残さず、次も再利用しない": (s) => {
    assert.equal(s.run({ STUB_SHAPE_RC: "1" }).rc, 7);
    assert.ok(!existsSync(s.sha));
    const r = s.run({ STUB_SHAPE_RC: "1" });
    assert.equal(r.rc, 7);
    assert.doesNotMatch(r.ev, /BUILD_REUSE/);
  },
  "有効なセッションが 2 未満なら専用の終了コードで終える": (s) => {
    const r = s.run({ MARKING_ATTEMPTS: "1" });
    assert.match(r.ev, /SESSION_OK attempt=1/);
    assert.equal(r.rc, 10);
    assert.match(r.ev, /INSUFFICIENT_SESSIONS good=1/);
    assert.doesNotMatch(r.ev, /ALL_DONE/);
  },
  "再開の間隔は events.log の最後のセッションから数え、分からなければ止まる": (s) => {
    s.run({ MARKING_ATTEMPTS: "1" });
    const log = join(s.out, "raw/events.log");
    const all = readFileSync(log, "utf8");
    let r = s.run({ START_ATTEMPT: "2", MARKING_ATTEMPTS: "2", MARKING_GAP_S: "20" });
    assert.equal(r.rc, 0, r.ev + r.stderr);
    assert.match(r.ev, /RESUME start=2 good=\[1\]\n.*GAP wait/);
    writeFileSync(log, all.replace(/.*SESSION_OK.*\n/, ""));
    r = s.run({ START_ATTEMPT: "2", MARKING_ATTEMPTS: "2" });
    assert.equal(r.rc, 2);
    assert.match(r.ev, /RESUME_NO_LAST_END/);
    assert.doesNotMatch(r.ev, /SESSION_START attempt=2/);
  },
  "確かめたビルドの無い出力では、前のセッションを引き継がない": (s) => {
    let r = s.run({ START_ATTEMPT: "2", LAST_END: "1", MARKING_ATTEMPTS: "2" });
    assert.equal(r.rc, 2);
    assert.match(r.ev, /RESUME_WITHOUT_BUILD/);
    assert.doesNotMatch(r.ev, /BUILD_START/);
    writeFileSync(join(s.out, "raw/valid.list"), "t1-r1-x /nonexistent\n");
    r = s.run();
    assert.deepEqual([r.rc, /BUILD_START/.test(r.ev)], [2, false]);
  },
  "判定の状態を events.log に、緩めた実行の印を結果に残す": (s) => {
    const r = s.run({ MARKING_ATTEMPTS: "2" });
    assert.equal(r.rc, 0, r.ev + r.stderr);
    assert.match(r.ev, /JUDGE status=undecided n=2\n/);
    assert.match(r.ev, /ALL_DONE/);
    assert.match(readFileSync(join(s.out, "agg/marking-stage2.md"), "utf8"), /^\*\*RELAXED/);
  },
};
let failed = 0;
for (const [name, fn] of Object.entries(cases)) {
  try {
    sandbox(fn);
  } catch (e) {
    failed++;
    console.error(`FAIL ${name}: ${e.message.split("\n")[0]}`);
  }
}
if (failed > 0) process.exit(1);
console.log(`stage2 session: ok (${Object.keys(cases).length} cases)`);
