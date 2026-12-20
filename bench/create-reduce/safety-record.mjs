#!/usr/bin/env node
// ブラウザの XSS 回帰テストと契約テストの記録（#4594、§70 の規則 6）。variants.sh record が cargo test の出力から作る。
//
//   node bench/create-reduce/safety-record.mjs --name <構成> --base <sha> --patch <file|-> --chrome <版> --phase <名前>:<終了コード>:<ログ> ... --out <file>
//
// safety-baseline.json は、同じ手順を無変更の BASE で走らせた記録。合格は、すべて成功し、基準にある各ファイルの合格数が基準を下回らないこと。
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

/** cargo test の出力を、テストファイルごとの件数にする。crate が違う同じ名前のファイル（src/lib.rs）は合計になる。 */
export function parseLog(text) {
  const out = {};
  let file = null;
  for (const line of text.split("\n")) {
    const m = line.match(/^\s+Running (?:unittests )?(\S+)/);
    if (m) file = m[1];
    const r = line.match(/^test result: \S+\. (\d+) passed; (\d+) failed; (\d+) ignored/);
    if (!r || file === null) continue;
    const t = (out[file] ??= { passed: 0, failed: 0, ignored: 0 });
    t.passed += Number(r[1]);
    t.failed += Number(r[2]);
    t.ignored += Number(r[3]);
  }
  return out;
}

/** 記録が合格でない理由。合格なら null。baseline が null なら、件数の比較だけを省く（基準を作るとき）。 */
export function recordProblem(record, baseline = readBaseline()) {
  const phases = record?.phases;
  if (!phases || Object.keys(phases).length === 0) return "テストの結果が無い";
  for (const [name, p] of Object.entries(phases)) {
    if (p.rc !== 0) return `${name} の終了コードが ${p.rc}`;
    for (const [file, t] of Object.entries(p.files)) if (t.failed > 0) return `${name} ${file} が ${t.failed} 件失敗`;
    if (!Object.values(p.files).some((t) => t.passed > 0)) return `${name} で 1 件も走っていない`;
  }
  if (baseline === null) return null;
  if (record.base !== baseline.base) return "BASE が基準の記録と違う";
  for (const [name, p] of Object.entries(baseline.phases)) {
    for (const [file, b] of Object.entries(p.files)) {
      const t = phases[name]?.files[file];
      if (!t || t.passed < b.passed) return `${name} ${file} の合格が ${t?.passed ?? 0} 件で、基準の ${b.passed} 件より少ない`;
      if (t.ignored > b.ignored) return `${name} ${file} の ignored が増えた`;
    }
  }
  return null;
}

export function readBaseline() {
  return JSON.parse(readFileSync(new URL("./safety-baseline.json", import.meta.url), "utf8"));
}

/** パッチが触ったテストのファイル。契約テスト・XSS テストを弱めていないかのレビュー用。 */
export const changedTests = (patch) => [...new Set([...patch.matchAll(/^(?:---|\+\+\+) [ab]\/(\S+)/gm)].map((m) => m[1]).filter((f) => f.includes("/tests/")))].sort();

function main(argv) {
  const o = { phases: {} };
  for (let i = 0; i < argv.length; i += 2) {
    const [k, v] = [argv[i].replace(/^--/, ""), argv[i + 1]];
    if (!v) throw new Error(`incomplete option ${argv[i]}`);
    if (k === "phase") {
      const [name, rc, ...file] = v.split(":");
      o.phases[name] = { rc: Number(rc), files: parseLog(readFileSync(file.join(":"), "utf8")) };
    } else if (["name", "base", "patch", "chrome", "out"].includes(k)) o[k] = v;
    else throw new Error(`unknown option ${argv[i]}`);
  }
  for (const k of ["name", "base", "patch", "chrome", "out"]) if (!o[k]) throw new Error(`--${k} is required`);
  const patch = o.patch === "-" ? null : readFileSync(o.patch);
  const record = { name: o.name, base: o.base, patch: patch && createHash("sha256").update(patch).digest("hex"), changedTests: patch ? changedTests(patch.toString("utf8")) : [], chrome: o.chrome, phases: o.phases };
  const why = recordProblem(record, patch ? readBaseline() : null);
  record.result = why ?? "ok";
  // 落ちた記録も残す（判定は不合格になる）。基準だけは、合格したものしか書かない。
  if (patch || !why) writeFileSync(o.out, `${JSON.stringify(record, null, 2)}\n`);
  if (why) throw new Error(`${o.name}: ${why}`);
  console.log(`recorded: ${o.name} (${Object.entries(record.phases).map(([n, p]) => `${n} ${Object.values(p.files).reduce((s, t) => s + t.passed, 0)}`).join(", ")} passed)`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    main(process.argv.slice(2));
  } catch (e) {
    console.error(`[create-reduce-safety-record] ${e.message}`);
    process.exitCode = 1;
  }
}
