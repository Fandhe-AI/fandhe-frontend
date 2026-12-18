// judge.mjs の純関数テスト。合成データのみ（架空の名前とパス）。実行: node bench/quiet/judge.test.mjs
import assert from "node:assert/strict";
import { excludedPids, formatLine, isSshd, judge, parsePs, sanitizeLabel } from "./judge.mjs";

const SELF = 500;
const base = (extra) => [
  { pid: 1, ppid: 0, uid: 0, pcpu: 0, comm: "/sbin/launchd" },
  { pid: 400, ppid: 1, uid: 501, pcpu: 99, comm: "/bin/zsh" }, // 祖先（ドライバー）
  { pid: SELF, ppid: 400, uid: 501, pcpu: 99, comm: "node" },
  { pid: 501, ppid: SELF, uid: 501, pcpu: 99, comm: "ps" }, // 子孫
  ...extra,
];
const sample = (extra, load1 = 1) => ({ procs: base(extra), load1, selfPid: SELF, selfUid: 501 });
const other = (pcpu, pid = 900, comm = "/Users/someone/work/target/debug/deps/unlisted_bin-0123abcd") => ({
  pid, ppid: 1, uid: 777, pcpu, comm,
});

// 受け入れ 1: 名前一覧にない実行ファイルが 2 標本続けて高負荷
{
  const samples = [sample([other(87.6)]), sample([other(87.2)]), sample([])];
  const r = judge(samples);
  assert.equal(r.verdict, "busy");
  assert.ok(r.hits.some((h) => h.rule === "sustained" && h.who === "other-uid" && h.cpu >= 87 && h.at === "s1-2"));
  // 受け入れ 2: 記録に名前・パス・利用者名・ホスト名が入らない
  const line = formatLine({ time: "2026-01-01 00:00:00", label: "t1 r1 fandhe-base-plain", samples, result: r });
  for (const bad of ["unlisted_bin", "/", "someone", "example-host"]) assert.ok(!line.includes(bad), bad);
  assert.match(line, /sustained other-uid 87\.6@s1-2/);
}

// 単発 15% は当たらない、単発 25% は spike、別 pid 12% ずつは sustained でない
assert.equal(judge([sample([other(15)]), sample([]), sample([])]).verdict, "quiet");
{
  const r = judge([sample([other(25)]), sample([]), sample([])]);
  assert.deepEqual(r.hits.map((h) => h.rule), ["spike"]);
}
assert.equal(judge([sample([other(12, 901)]), sample([other(12, 902)]), sample([])]).verdict, "quiet");
// 連続が途切れたら sustained でない
assert.equal(judge([sample([other(12)]), sample([]), sample([other(12)])]).verdict, "quiet");

// 自分・子孫・祖先は数えない。pid 1 は祖先でも除外しない
assert.equal(judge([sample([]), sample([]), sample([])]).verdict, "quiet");
assert.ok(!excludedPids(base([]), SELF).has(1));
assert.ok(excludedPids(base([]), SELF).has(400));
{
  const orphan = { pid: 777, ppid: 1, uid: 501, pcpu: 50, comm: "chrome" };
  assert.equal(judge([sample([orphan]), sample([orphan]), sample([])]).verdict, "busy");
}

// sshd 系の除外
assert.ok(isSshd("sshd-session: user@ttys000") && isSshd("/usr/sbin/sshd") && !isSshd("/bin/sshdx"));
assert.equal(judge([0, 1, 2].map(() => sample([other(95, 902, "sshd-session: user@ttys000")]))).verdict, "quiet");

// load と error
assert.equal(judge([sample([], 3.2), sample([]), sample([])]).hits[0].rule, "load");
assert.equal(judge([sample([], NaN), sample([]), sample([])]).verdict, "error");
assert.throws(() => parsePs("1 0 0 abc comm"));
assert.throws(() => parsePs(""));
assert.equal(parsePs("  10  1  501  3.5 /Users/x y/bin z\n")[0].comm, "/Users/x y/bin z");

assert.ok(!sanitizeLabel("t1 r2 /abs/path").includes("/"));
console.log("judge.test.mjs: ok");
