// rows-safety.mjs がページへ入れる補助。DOM の直列化・書き込み件数・複製したノードの破壊を受け持つ。

/** addInitScript で実行する。外の変数は参照しない。 */
export function installPage() {
  window.__batchRows = [];
  window.__rowsShort = false;
  const containers = ["bench-body", "safety-attr"];
  const container = (region) => document.getElementById(containers[region]);

  /** 長い文字列は長さと符号単位のハッシュにする。 */
  const brief = (s) => {
    if (s.length <= 200) return s;
    let h = 2166136261;
    for (let i = 0; i < s.length; i += 1) h = Math.imul(h ^ s.charCodeAt(i), 16777619) >>> 0;
    return `#${s.length}:${h}`;
  };
  const el = (name, attrs, children) => ["e", name, attrs, children];
  const tree = (n) => {
    if (n.nodeType === 3) return ["t", brief(n.nodeValue)];
    if (n.nodeType !== 1) return ["other", n.nodeType];
    return el(n.localName, n.getAttributeNames().sort().map((a) => [a, n.getAttribute(a)]), [...n.childNodes].map(tree));
  };
  const actual = (region) => JSON.stringify([...container(region).childNodes].map(tree));

  /** 入力の値だけから作る期待する木。 */
  const expected = ({ region, keys, values, unset = [], attrs }) => {
    const value = (i) => (unset.includes(i) ? "" : brief(values[i]));
    return JSON.stringify(
      keys.map((_, r) =>
        region === 0
          ? el("tr", [], [0, 1].map((b) => el("td", [], [["t", value(r * 2 + b)]])))
          : el("tr", [], [el("td", [], [el("a", attrs[r], [["t", value(r * 3 + 2)]])])]),
      ),
    );
  };

  /** `f` の間の、`region` への書き込みの件数を種類ごとに数える。 */
  const writes = (region, f) => {
    const mo = new MutationObserver(() => {});
    mo.observe(container(region), { subtree: true, childList: true, characterData: true, attributes: true });
    f();
    const out = {};
    for (const r of mo.takeRecords()) {
      out[r.type] = (out[r.type] ?? 0) + 1;
      if (r.type === "childList") {
        out.added = (out.added ?? 0) + r.addedNodes.length;
        out.removed = (out.removed ?? 0) + r.removedNodes.length;
      }
    }
    mo.disconnect();
    return out;
  };
  const set = (s) => {
    try {
      window.__safetySet(s.region, s.keys, s.values, new Uint32Array(s.unset ?? []));
      return null;
    } catch (e) {
      return String(e);
    }
  };

  window.__step = (s) => {
    window.__batchRows = [];
    const before = actual(s.region);
    let error;
    const first = writes(s.region, () => {
      error = set(s);
    });
    const batchRows = window.__batchRows;
    const after = actual(s.region);
    const again = s.fails ? null : writes(s.region, () => set(s));
    return { error, actual: after, expected: s.fails ? before : expected(s), writes: first, again, batchRows };
  };

  const damage = {
    comment: (row) => row.firstChild.firstChild.replaceWith(document.createComment("x")),
    element: (row) => row.lastChild.firstChild.replaceWith(document.createElement("b")),
    missing: (row) => row.lastChild.firstChild.remove(),
    no_cell: (row) => row.lastChild.remove(),
  };
  const clone = Node.prototype.cloneNode;
  /** `at` 番目の行の複製を壊した状態で `steps` の最後を流し、壊すのをやめて同じ値で復旧させる。 */
  window.__fault = ({ kind, at, steps }) => {
    const last = steps[steps.length - 1];
    for (const s of steps.slice(0, -1)) set(s);
    let n = 0;
    window.__rowsShortened = false;
    if (kind === "short") window.__rowsShort = true;
    else {
      Node.prototype.cloneNode = function (deep) {
        const row = clone.call(this, deep);
        // 行をまとめた fragment の複製（#4594）は、中の行を 1 つずつ数えて同じように壊す。
        if (this.nodeType === 11) {
          for (const r of [...row.children]) {
            if (r.localName !== "tr" || n++ !== at) continue;
            if (kind === "throw") throw new Error("clone failed");
            if (kind === "root_text") r.replaceWith(document.createTextNode("x"));
            else damage[kind](r);
          }
          return row;
        }
        if (this.localName !== "tr" || n++ !== at) return row;
        if (kind === "root_text") return document.createTextNode("x");
        if (kind === "throw") throw new Error("clone failed");
        damage[kind](row);
        return row;
      };
    }
    const error = set(last);
    const left = container(last.region).childNodes.length;
    Node.prototype.cloneNode = clone;
    window.__rowsShort = false;
    const recoverError = set(last);
    const recovered = recoverError ?? actual(last.region);
    set({ region: last.region, keys: [], values: [] });
    return { error, left, recovered, expected: expected(last), shortened: window.__rowsShortened };
  };

  window.__positiveControl = () => {
    const div = document.createElement("div");
    div.innerHTML = '<img src="data:," onerror="window.__pwned=1">';
    document.body.append(div);
  };
}
