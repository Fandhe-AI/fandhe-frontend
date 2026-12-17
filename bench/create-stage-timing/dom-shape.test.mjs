// dom-shape.mjs の純関数テスト（素の node 実行）。
import assert from "node:assert/strict";
import { diffShape, summarizeShape } from "./dom-shape.mjs";

const row = (txt) => ({ k: "e", n: "tr", a: [], c: [{ k: "e", n: "td", a: [], c: [{ k: "t", v: txt }] }] });
const table = (...rows) => ({ k: "e", n: "table", a: ["id"], c: [{ k: "e", n: "tbody", a: [], c: rows }] });
const a = summarizeShape(table(row("x"), row("x")));
assert.equal(a.count.element, 6);
assert.equal(a.count.text, 2);
assert.equal(a.count.comment, 0);
assert.deepEqual(a.root_attrs, ["id"]);
assert.deepEqual(diffShape(a, summarizeShape(table(row("x"), row("x")))), []);
// コメントが 1 つ増えると差になる。
const withComment = table({ k: "e", n: "tr", a: [], c: [{ k: "c" }, { k: "e", n: "td", a: [], c: [{ k: "t", v: "x" }] }] }, row("x"));
assert.ok(diffShape(a, summarizeShape(withComment)).length > 0);
// 空白だけのテキストを数える。
assert.equal(summarizeShape(table({ k: "e", n: "tr", a: [], c: [{ k: "t", v: " " }] })).count.whitespace_only_text, 1);
console.log("dom-shape.test ok");
