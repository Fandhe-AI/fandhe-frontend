// classify.mjs の自己テスト（素の node 実行）。
import assert from "node:assert/strict";
import { baseName, classifyImport } from "./classify.mjs";

assert.equal(baseName("__wbg_appendChild_d5cbce3d5fa81471"), "appendChild");
assert.equal(baseName("__wbg___wbindgen_is_null_7d13f41e1a2d5140"), "__wbindgen_is_null");
assert.equal(baseName("__wbindgen_cast_0000000000000001"), "__wbindgen_cast");
assert.equal(baseName("__wbg_set_data_7c3033053206ffbd"), "set_data");

const cases = {
  __wbg_appendChild_d5cbce3d5fa81471: "dom_write",
  __wbg_set_textContent_e027901c7bc836b5: "dom_write",
  __wbg_cloneNode_dac33f79a25a9355: "dom_write",
  __wbg_getAttribute_4c6e1df05f9ee034: "dom_read",
  __wbg_length_19ed3d1851f7cc4f: "dom_read",
  __wbg_attributes_433dbbc7e5563ef9: "attr_enum",
  __wbg_name_a1ce3c7de3c027e4: "attr_enum",
  __wbg_parse_1cc93481b0865939: "boundary_internal",
  __wbindgen_cast_0000000000000001: "boundary_internal",
  __wbindgen_init_externref_table: "boundary_internal",
  __wbg_observe_fc289c52ea6f7525: "observer",
  __wbg_mark_00965e67c3d3ebd5: "ignore",
  __wbg_somethingNew_0123456789abcdef: "unclassified",
};
for (const [name, cat] of Object.entries(cases)) {
  assert.equal(classifyImport(name), cat, name);
}
console.log("classify.test.mjs: ok");
