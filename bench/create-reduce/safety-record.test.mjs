// safety-record.mjs の自己テスト（素の node 実行）。
import assert from "node:assert/strict";
import { BROWSER_FULL, BROWSER_MIN } from "./config.mjs";
import { changedTests, parseLog, readBaseline, recordProblem } from "./safety-record.mjs";

const log = `     Running unittests src/lib.rs (target/a)
test result: ok. 2 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/b)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 filtered out; finished in 0.00s
     Running tests/x.rs (target/x)
test result: FAILED. 4 passed; 1 failed; 0 ignored; 0 filtered out; finished in 0.00s
`;
assert.deepEqual(parseLog(log), { "src/lib.rs": { passed: 5, failed: 0, ignored: 1 }, "tests/x.rs": { passed: 4, failed: 1, ignored: 0 } });

const t = (passed, failed = 0, ignored = 0) => ({ passed, failed, ignored });
const rec = (x, y = t(8), rc = 0) => ({ base: "B", phases: { host: { rc, files: { "tests/x.rs": x } }, browser: { rc: 0, files: { "tests/y.rs": y } } } });
const base = rec(t(5));
assert.equal(recordProblem(rec(t(5)), base), null);
assert.equal(recordProblem(rec(t(6)), base), null, "テストが増えるのはよい");
assert.match(recordProblem(rec(t(4)), base), /基準の 5 件より少ない/);
assert.match(recordProblem(rec(t(5, 0, 1)), base), /ignored が増えた/);
assert.match(recordProblem(rec(t(5, 1)), base), /1 件失敗/);
assert.match(recordProblem(rec(t(5), t(8), 101), base), /終了コードが 101/);
assert.match(recordProblem(rec(t(5), t(0)), base), /1 件も走っていない/);
assert.match(recordProblem({ base: "B", phases: { host: base.phases.host } }, base), /browser tests\/y.rs の合格が 0 件/);
assert.match(recordProblem({ ...rec(t(5)), base: "C" }, base), /BASE が基準の記録と違う/);
assert.match(recordProblem({}, base), /結果が無い/);

assert.deepEqual(changedTests("--- a/crates/a/tests/x.rs\n+++ b/crates/a/tests/x.rs\n--- /dev/null\n+++ b/crates/a/tests/new.rs\n--- a/crates/a/src/l.rs\n"), ["crates/a/tests/new.rs", "crates/a/tests/x.rs"]);

// 基準の記録に、XSS 回帰テストと契約テストが 1 件以上の合格で入っていること。
const b = readBaseline();
assert.equal(recordProblem(b), null);
for (const f of ["template_runtime_boundary", "owned_dom_row_batch_contract", "owned_list_hooks_contract", "feature_gating_contract", "xss_escape", "template_ssr_xss"]) assert.ok(b.phases.host.files[`tests/${f}.rs`].passed > 0, f);
assert.ok(b.phases["browser-client"].files["tests/template_runtime_xss_browser.rs"].passed > 0);
for (const f of BROWSER_FULL) assert.ok(b.phases["browser-full"].files[`tests/${f}.rs`].passed > 0, f);
for (const f of BROWSER_MIN) assert.ok(b.phases["browser-min"].files[`tests/${f}.rs`].passed > 0, f);
assert.equal(b.phases["browser-nav-xss"].files["tests/nav_browser.rs"].passed, 2);
console.log("ok: safety-record");
