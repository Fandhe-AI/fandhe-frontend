// rows-safety.mjs の手順。`batch` は split で 1 回ごとにまとめて作る行数（それ以外の構成は常に 0 回）。
const TEXT = 0;
const ATTR = 1;

const FAMILY = "\u{1F468}\u200D\u{1F469}\u200D\u{1F467}";
/** 非 ASCII・空・長い文字列・制御文字・XSS ペイロード。 */
export const VALUES = [
  "日本語のテキスト",
  "\u{1F600}",
  "\u{20BB7}野家",
  FAMILY,
  "e\u0301",
  "\uFEFFBOM",
  "\u0000nul",
  "a\r\nb\tc",
  "\u2028\u2029",
  "",
  " ",
  "&lt;b&gt;&amp;&quot;",
  "<script>window.__pwned=1</script>",
  '<img src="data:," onerror="window.__pwned=1">',
  '"><svg onload="window.__pwned=1">',
  "</td></tr></tbody></table><script>window.__pwned=1</script>",
  "javascript:window.__pwned=1",
  "<!-- --><style>*{display:none}</style>",
  "x".repeat(5000),
  "\u{20BB7}".repeat(5000),
];
const at = (i) => VALUES[((i % VALUES.length) + VALUES.length) % VALUES.length];
const range = (a, b) => Array.from({ length: b - a }, (_, i) => a + i);

/** キーの番号から行を作る。`shift` を変えると既存行の値が変わる。 */
const text = (name, ids, shift = 0, extra = {}) => ({
  name,
  region: TEXT,
  keys: ids.map((i) => `k${i}`),
  values: ids.flatMap((i) => [at(i + shift), at(VALUES.length - 1 - i + shift)]),
  ...extra,
});
const raw = (name, rows, extra = {}) => ({ name, region: TEXT, keys: rows.map((_, i) => `r${i}`), values: rows.flat(), ...extra });

const n = VALUES.length;
const big = "a\u{1F600}日".repeat(50_000); // 1 個 400,000 バイト
const huge = "\u{20BB7}".repeat(400_000); // 1 個 1,600,000 バイト

export const SCENARIO = [
  text("create", range(0, n), 0, { batch: [n] }),
  text("update existing rows", range(0, n), 3),
  text("append", range(0, n + 4), 3, { batch: [4] }),
  text("append one row", range(0, n + 5), 3),
  text("insert, reorder, remove and update", [5, 4, 100, 101, 102, 0, 1, 2, 103, 9, 8], 7, { batch: [3] }),
  text("two new runs", [200, 201, 5, 4, 0, 300, 301, 302], 7, { batch: [3, 2] }),
  text("unset values", [200, 201, 5, 400, 401], 7, { unset: [0, 5, 6, 9], batch: [2] }),
  text("values after unset", [200, 201, 5, 400, 401], 1),
  text("replace all", range(500, 510), 2, { batch: [10] }),
  text("clear", []),
  text("create one row", [1]),
  text("clear again", []),
  raw("values over the chunk limit", range(0, 5).map(() => [big, "\u{1F600}"]), { batch: [2, 2, 1] }),
  raw("value longer than the chunk limit", [["\u{1F600}", ""], [huge, "after"], ["", big], ["z", "\u{1F600}"]], { keys: ["a", "b", "c", "d"], batch: [1, 1, 2] }),
  text("clear big rows", []),
  raw("1,000 rows", range(0, 1000).map((i) => [at(i % 18), `${i}`]), { batch: [1000] }),
  text("duplicate keys", [1, 1], 0, { fails: true }),
  text("clear 1,000 rows", []),
  {
    name: "attributes are not batched",
    region: ATTR,
    keys: ["a", "b", "c"],
    values: [
      "/ok?q=日本", '" onmouseover="window.__pwned=1', VALUES[13],
      "javascript:window.__pwned=1", "\u{1F600}", VALUES[12],
      " JaVaScRiPt:window.__pwned=1", "", "",
    ],
    attrs: [
      [["href", "/ok?q=日本"], ["title", '" onmouseover="window.__pwned=1']],
      [["title", "\u{1F600}"]],
      [["title", ""]],
    ],
  },
];

const created = text("", range(0, 5));
const appended = [text("", range(0, 3)), text("", range(0, 8), 5)];
/** `batchOnly` は一括の経路だけに効く壊し方。 */
export const FAULTS = [
  ...["comment", "element", "missing", "no_cell", "root_text", "throw"].flatMap((kind) => [
    { name: `${kind} on create`, kind, at: 0, steps: [created] },
    { name: `${kind} on append`, kind, at: 2, steps: appended },
  ]),
  { name: "short result on create", kind: "short", steps: [created], batchOnly: true },
  { name: "short result on append", kind: "short", steps: appended, batchOnly: true },
];
