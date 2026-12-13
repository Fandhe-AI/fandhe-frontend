// DOM 呼び出しキー（受け手区分つき）→ 工程名の分類表（#4229、bench/PROTOCOL.md §10.6）。純関数。
//
// 全フレームワーク共通の分類で、表に無いキーは UNCLASSIFIED へ入れる（捨てない）。
// 受け手区分（`@fragment` / `@connected` / `@detached`、空文字設定の `#empty`）は dom-counters.mjs の
// receiver オプトインが付ける。

export const UNCLASSIFIED = "未分類";
export const STAGE_NAMES = [
  "要素の解決",
  "要素・テキストの新規生成",
  "複製",
  "属性書き込み",
  "束縛点の走査",
  "テキスト書き込み",
  "子の組み立て",
  "挿入",
  "一括削除",
  "個別削除",
  "差分のための読み出し",
  UNCLASSIFIED,
];

export function splitKey(key) {
  const at = key.indexOf("@");
  if (at < 0) return { base: key, recv: "", empty: false };
  const rest = key.slice(at + 1);
  const empty = rest.endsWith("#empty");
  return { base: key.slice(0, at), recv: empty ? rest.slice(0, -"#empty".length) : rest, empty };
}

const CREATE_API = new Set([
  "Document.createElement", "Document.createElementNS", "Document.createTextNode", "Document.createComment",
  "Document.importNode",
]);
const ADD_API = new Set([
  "Node.appendChild", "Node.insertBefore", "DocumentFragment.append", "DocumentFragment.prepend",
  "Element.append", "Element.prepend", "Element.before", "Element.after", "CharacterData.before",
  "CharacterData.after",
]);
const TEXT_SET = new Set(["CharacterData.data:set", "Node.nodeValue:set"]);
const REMOVE_ONE = new Set([
  "Node.removeChild", "Node.replaceChild", "Element.remove", "Element.replaceWith", "CharacterData.remove",
  "CharacterData.replaceWith",
]);

// 読み出し系（getter・属性読み出し・コレクション添字）。
function isRead(base) {
  return (
    base.endsWith(":get") ||
    /^(Element\.(getAttribute|hasAttributes?)|NodeList\.item|HTMLCollection\.item|NamedNodeMap\.item)$/.test(base)
  );
}

export function classifyKey(key) {
  const { base, recv, empty } = splitKey(key);
  if (base === "Document.getElementById") return "要素の解決";
  if (CREATE_API.has(base)) return "要素・テキストの新規生成";
  if (base === "Document.createDocumentFragment") return "子の組み立て";
  if (base === "Node.cloneNode") return "複製";
  if (base === "Element.setAttribute" || base === "Element.removeAttribute") return "属性書き込み";
  if (TEXT_SET.has(base)) return "テキスト書き込み";
  if (base === "Node.textContent:set") return recv === "connected" && empty ? "一括削除" : "テキスト書き込み";
  if (base === "Element.innerHTML:set") return recv === "connected" && empty ? "一括削除" : "子の組み立て";
  if (base === "Element.replaceChildren") return "一括削除";
  if (REMOVE_ONE.has(base)) return "個別削除";
  if (ADD_API.has(base)) {
    if (recv === "connected") return "挿入";
    return recv === "" ? UNCLASSIFIED : "子の組み立て";
  }
  if (isRead(base)) {
    if (recv === "detached" || recv === "fragment") return "束縛点の走査";
    return "差分のための読み出し";
  }
  return UNCLASSIFIED;
}

// {key: count} → {工程名: 合計}。回数 0 の工程は省略する。
export function classifyCounts(domCounts) {
  const out = {};
  for (const [key, n] of Object.entries(domCounts)) {
    const stage = classifyKey(key);
    out[stage] = (out[stage] ?? 0) + n;
  }
  return out;
}
