// 静かさ確認 CLI。標本を取って判定し、quiet.log へ 1 行追記する。
// 終了コード: 0 = 静か、1 = 当たり、2 = エラー（引数不正・ps 失敗・解析不能。静かと見なさない）。
// プロセスへのシグナル送信は行わない。
import { execFileSync } from "node:child_process";
import { appendFileSync } from "node:fs";
import os from "node:os";
import { DEFAULTS, formatLine, judge, parsePs, sanitizeLabel } from "./judge.mjs";

// 標本数と連続数は正の整数だけを受け付ける。
const INTEGER_FLAGS = new Set(["--samples", "--sustain"]);

const FLAGS = {
  "--cpu-pct": "cpuPct",
  "--sustain": "sustain",
  "--spike-pct": "spikePct",
  "--max-load1": "maxLoad1",
  "--samples": "samples",
  "--interval": "interval",
};

function parseArgs(argv) {
  const options = { ...DEFAULTS };
  let label;
  let log;
  for (let i = 0; i < argv.length; i += 2) {
    const k = argv[i];
    const v = argv[i + 1];
    if (v === undefined) throw new Error(`missing value for ${k}`);
    if (k === "--label") label = v;
    else if (k === "--log") log = v;
    else if (FLAGS[k]) {
      const n = Number(v);
      const pattern = INTEGER_FLAGS.has(k) ? /^\d+$/ : /^\d+(\.\d+)?$/;
      if (!pattern.test(v) || !Number.isFinite(n) || n <= 0) throw new Error(`invalid ${k}`);
      options[FLAGS[k]] = n;
    } else throw new Error(`unknown option ${k}`);
  }
  if (!label || !log) throw new Error("--label and --log are required");
  // 連続数が標本数を超えると sustained 規則が決して当たらない。
  if (options.sustain > options.samples) throw new Error("--sustain must not exceed --samples");
  return { options, label, log };
}

const sleep = (s) => new Promise((r) => setTimeout(r, s * 1000));

function takeSample() {
  // 小数点をピリオドに固定する（カンマ小数のロケールでは parsePs が解析できない）。
  const text = execFileSync("ps", ["-Ao", "pid=,ppid=,uid=,pcpu=,comm="], {
    encoding: "utf8",
    env: { ...process.env, LC_ALL: "C" },
  });
  return { procs: parsePs(text), load1: os.loadavg()[0], selfPid: process.pid, selfUid: process.getuid() };
}

let parsed;
try {
  parsed = parseArgs(process.argv.slice(2));
} catch (e) {
  console.error(`check.mjs: ${e.message}`);
  process.exit(2);
}
const { options, label, log } = parsed;
// events.log（`date '+%F %T'`）と揃えてローカル時刻で書く。
const pad = (n) => String(n).padStart(2, "0");
const time = () => {
  const d = new Date();
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
};

try {
  const samples = [];
  for (let i = 0; i < options.samples; i++) {
    if (i > 0) await sleep(options.interval);
    samples.push(takeSample());
  }
  const result = judge(samples, options);
  appendFileSync(log, `${formatLine({ time: time(), label, options, samples, result })}\n`);
  console.log(result.verdict);
  process.exit(result.verdict === "quiet" ? 0 : result.verdict === "busy" ? 1 : 2);
} catch {
  // 詳細（コマンド名など）は出さない。
  try {
    appendFileSync(log, `${time()} ${sanitizeLabel(label)} verdict=error hits=[]\n`);
  } catch {}
  console.log("error");
  process.exit(2);
}
