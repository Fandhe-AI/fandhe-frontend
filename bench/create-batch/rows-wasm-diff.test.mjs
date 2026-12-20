// rows-wasm-diff.mjs の純関数テスト（素の node 実行）。
import assert from "node:assert/strict";
import { compare, parseDisassembly } from "./rows-wasm-diff.mjs";

const dis = (hash, callee, addr, extra = "") => `
000010 func[3] <foo[${hash}]::write>:
 000011: 20 00                      | local.get 0
 000013: 10 05                      | call ${callee} <bar[${hash}]::check>
 000015: 41 80                      | i32.const ${addr}
${extra} 000018: 0b                         | end
000020 func[4] <foo[${hash}]::same>:
 000021: 0b                         | end
000022 func[5] <foo[${hash}]::same>:
 000023: 0b                         | end
`;
const a = parseDisassembly(dis("0123456789abcdef", 5, 1050000));
assert.deepEqual([...a.keys()], ["foo::write", "foo::same", "foo::same#2"]);
assert.deepEqual(compare(a, parseDisassembly(dis("fedcba9876543210", 9, 1060000))).differ, [], "hash・番号・番地の違いは差にしない");
const d = compare(a, parseDisassembly(dis("0123456789abcdef", 5, 1050000, " 000016: 10 06 | call 6 <baz::extra>\n")));
assert.equal(d.differ.length, 1);
assert.deepEqual([d.differ[0].a, d.differ[0].b], [4, 5]);
assert.deepEqual(d.differ[0].calls, [["call <baz::extra>", 1]]);
assert.equal(compare(a, parseDisassembly(dis("0123456789abcdef", 5, 8))).differ.length, 1, "小さい定数の違いは差にする");
console.log("rows-wasm-diff.test: ok");
