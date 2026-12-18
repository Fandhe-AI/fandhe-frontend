// 計測前の静かさ判定の純関数。名前の一覧に頼らず、CPU 使用率と load で判定する。
// 依存は Node 組み込みのみ。規則は README.md を正とする。

export const DEFAULTS = Object.freeze({
  cpuPct: 10,
  sustain: 2,
  spikePct: 20,
  maxLoad1: 3,
  samples: 3,
  interval: 5,
});

/** `ps -Ao pid=,ppid=,uid=,pcpu=,comm=` の出力を読む。読めない行があれば throw する（fail-closed）。 */
export function parsePs(text) {
  const procs = [];
  for (const line of String(text).split("\n")) {
    if (line.trim() === "") continue;
    const m = /^\s*(\d+)\s+(\d+)\s+(\d+)\s+(\d+(?:\.\d+)?)\s+(.+?)\s*$/.exec(line);
    if (!m) throw new Error("unparsable ps line");
    procs.push({ pid: +m[1], ppid: +m[2], uid: +m[3], pcpu: +m[4], comm: m[5] });
  }
  if (procs.length === 0) throw new Error("empty ps output");
  return procs;
}

/** 自分・子孫・祖先の pid 集合。pid 0 と 1 は祖先に含めない（付け替えられた子を数えるため）。 */
export function excludedPids(procs, selfPid) {
  const byPid = new Map(procs.map((p) => [p.pid, p]));
  const children = new Map();
  for (const p of procs) {
    if (!children.has(p.ppid)) children.set(p.ppid, []);
    children.get(p.ppid).push(p.pid);
  }
  const out = new Set([selfPid]);
  const queue = [selfPid];
  while (queue.length > 0) {
    for (const c of children.get(queue.shift()) ?? []) {
      if (!out.has(c)) {
        out.add(c);
        queue.push(c);
      }
    }
  }
  let cur = byPid.get(selfPid);
  while (cur && cur.ppid > 1 && !out.has(cur.ppid)) {
    out.add(cur.ppid);
    cur = byPid.get(cur.ppid);
  }
  return out;
}

/** 互換のために名前で除く sshd 系（`sshd-session: user@tty` 形式を含む）。 */
export function isSshd(comm) {
  if (comm.startsWith("sshd-session:")) return true;
  const base = comm.split("/").pop();
  return base === "sshd" || base === "sshd-session";
}

const round1 = (n) => (Math.round(n * 10) / 10).toFixed(1);

/**
 * samples: [{ procs, load1, selfPid, selfUid }]。
 * 戻り値: { verdict: "quiet"|"busy"|"error", hits: [{ rule, who, cpu, at }] }。
 * hit にはプロセス名・pid・uid を持たせない。
 */
export function judge(samples, options = {}) {
  const o = { ...DEFAULTS, ...options };
  const hits = [];
  const runs = new Map(); // pid -> { len, start, max, who }
  const flagged = new Set();
  let error = false;
  samples.forEach((s, i) => {
    if (!Number.isFinite(s.load1)) {
      error = true;
    } else if (s.load1 >= o.maxLoad1) {
      hits.push({ rule: "load", who: "-", cpu: s.load1, at: `s${i + 1}` });
    }
    const skip = excludedPids(s.procs, s.selfPid);
    const seen = new Set();
    for (const p of s.procs) {
      if (skip.has(p.pid) || isSshd(p.comm)) continue;
      const who = p.uid === s.selfUid ? "same-uid" : "other-uid";
      if (p.pcpu >= o.spikePct) hits.push({ rule: "spike", who, cpu: p.pcpu, at: `s${i + 1}` });
      if (p.pcpu < o.cpuPct) continue;
      seen.add(p.pid);
      const r = runs.get(p.pid);
      const cur = r ? { ...r, len: r.len + 1, max: Math.max(r.max, p.pcpu) } : { len: 1, start: i + 1, max: p.pcpu, who };
      runs.set(p.pid, cur);
      if (cur.len >= o.sustain && !flagged.has(p.pid)) {
        flagged.add(p.pid);
        hits.push({ rule: "sustained", who, pid: p.pid, at: `s${cur.start}-${i + 1}` });
      }
    }
    for (const pid of [...runs.keys()]) if (!seen.has(pid)) runs.delete(pid);
  });
  // sustained の CPU% は区間の最大値。pid は集約のためだけに使い、出力へは出さない。
  for (const h of hits) {
    if (h.rule === "sustained") {
      h.cpu = Math.max(
        ...samples.flatMap((s) => s.procs.filter((p) => p.pid === h.pid && p.pcpu >= o.cpuPct).map((p) => p.pcpu)),
      );
      delete h.pid;
    }
  }
  const verdict = error ? "error" : hits.length > 0 ? "busy" : "quiet";
  return { verdict, hits };
}

/** ログのラベルを許可文字だけにする（パスなど `/` を含む値を残さない）。 */
export function sanitizeLabel(s) {
  return String(s).replace(/[^A-Za-z0-9._:#@+= -]/g, "_");
}

/** quiet.log の 1 行。名前・pid・利用者・ホスト・パスは含めない。 */
export function formatLine({ time, label, options = {}, samples, result }) {
  const o = { ...DEFAULTS, ...options };
  const rule = `cpu>=${o.cpuPct}%x${o.sustain},spike>=${o.spikePct}%,load1<${o.maxLoad1}`;
  const loads = samples.map((s) => (Number.isFinite(s.load1) ? round1(s.load1) : "NaN")).join(",");
  const hits = result.hits.map((h) => `${h.rule} ${h.who} ${round1(h.cpu)}@${h.at}`).join("; ");
  return `${time} ${sanitizeLabel(label)} verdict=${result.verdict} rule=${rule} samples=${samples.length} load1=[${loads}] hits=[${hits}]`;
}
