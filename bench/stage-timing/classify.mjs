// wasm import 名 → 分類（#4366）。純関数。ランナーはこの表を JSON でページへ渡す。
//
// 名前は wasm-bindgen の `__wbg_<名前>_<16 桁 hash>` から hash を除いた形で照合する。
// `length`・`get`・`item` は配列・NodeList・NamedNodeMap で同名のため区別できず、`dom_read` に入れる。
// このため `attr_enum`（属性列挙）は下限である。

export const CATEGORIES = [
  "dom_write",
  "dom_read",
  "attr_enum",
  "boundary_internal",
  "observer",
  "unclassified",
];

export const RULES = {
  dom_write: [
    "appendChild",
    "cloneNode",
    "createDocumentFragment",
    "createElement",
    "createElementNS",
    "createTextNode",
    "insertBefore",
    "removeAttribute",
    "removeChild",
    "replaceChild",
    "setAttribute",
    "set_data",
    "set_textContent",
    "set_value",
  ],
  dom_read: [
    "childElementCount",
    "childNodes",
    "data",
    "firstChild",
    "firstElementChild",
    "getAttribute",
    "getElementById",
    "item",
    "length",
    "get",
    "namespaceURI",
    "nextElementSibling",
    "nextSibling",
    "nodeType",
    "parentNode",
    "tagName",
    "static_accessor_DOCUMENT",
  ],
  attr_enum: ["attributes", "getAttributeNode", "hasAttributes", "name"],
  boundary_internal: [
    "__wbindgen_is_null",
    "__wbindgen_throw",
    "__wbindgen_cast",
    "bind",
    "fill",
    "is",
    "of",
    "parse",
    "static_accessor_ARRAY_FILL",
  ],
  observer: ["new", "observe", "disconnect", "takeRecords"],
};

/** 区間マークは計時の対象外（`ignore`）。 */
export const IGNORED = new Set(["mark"]);

/** import 名の hash 接尾辞と `__wbg_` 接頭辞を除いた基本名。 */
export function baseName(importName) {
  const noHash = importName.replace(/_[0-9a-f]{16}$/, "");
  return noHash.startsWith("__wbg_") ? noHash.slice("__wbg_".length) : noHash;
}

/** 分類を返す。表に無い名前は `unclassified`、区間マークは `ignore`。 */
export function classifyImport(importName) {
  const base = baseName(importName);
  if (IGNORED.has(base)) return "ignore";
  for (const [cat, names] of Object.entries(RULES)) {
    if (names.includes(base)) return cat;
  }
  if (base.startsWith("__wbindgen_")) return "boundary_internal";
  return "unclassified";
}
