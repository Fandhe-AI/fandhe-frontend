// DOM API 呼び出し数カウンタ（bench/PROTOCOL.md §10、#4191）。
//
// ページの prototype の主要メソッド・accessor を計測用に包み、計測窓（enable〜disable）中の
// 呼び出し回数を "<iface>.<name>[:get|:set]" 単位で数える。全フレームワーク共通に注入し、
// fandhe 専用の分岐は持たない（公平性）。対象一覧の正は DOM_COUNTER_TARGETS。
// ラッパー自身は DOM API を呼ばない（再帰防止）。

// kind: "method" | "get" | "set"。category: "read" | "write" | "create"。
const t = (iface, kind, category, names) => names.map((name) => ({ iface, name, kind, category }));

export const DOM_COUNTER_TARGETS = [
  ...t("Node", "method", "write", ["appendChild", "insertBefore", "removeChild", "replaceChild"]),
  ...t("Node", "method", "create", ["cloneNode"]),
  ...t("Node", "get", "read", [
    "firstChild", "lastChild", "nextSibling", "previousSibling", "parentNode", "childNodes", "nodeType",
    "textContent", "nodeValue",
  ]),
  ...t("Node", "set", "write", ["textContent", "nodeValue"]),
  ...t("Element", "method", "write", [
    "setAttribute", "removeAttribute", "remove", "replaceWith", "before", "after", "append", "prepend",
    "replaceChildren",
  ]),
  ...t("Element", "method", "read", ["getAttribute", "hasAttribute"]),
  ...t("Element", "get", "read", [
    "tagName", "attributes", "children", "firstElementChild", "nextElementSibling", "innerHTML",
  ]),
  ...t("Element", "set", "write", ["innerHTML"]),
  ...t("CharacterData", "get", "read", ["data"]),
  ...t("CharacterData", "set", "write", ["data"]),
  ...t("CharacterData", "method", "write", ["remove", "replaceWith", "before", "after"]),
  ...t("Document", "method", "create", [
    "createElement", "createElementNS", "createTextNode", "createComment", "createDocumentFragment",
    "importNode",
  ]),
  ...t("Document", "method", "read", ["getElementById"]),
  ...t("DocumentFragment", "method", "write", ["append", "prepend"]),
  ...t("NodeList", "method", "read", ["item"]),
  ...t("NodeList", "get", "read", ["length"]),
  ...t("HTMLCollection", "method", "read", ["item"]),
  ...t("HTMLCollection", "get", "read", ["length"]),
  ...t("NamedNodeMap", "method", "read", ["item"]),
  ...t("NamedNodeMap", "get", "read", ["length"]),
  ...t("Attr", "get", "read", ["name", "value"]),
  ...t("HTMLTemplateElement", "get", "read", ["content"]),
];

export function counterKey(target) {
  const suffix = target.kind === "get" ? ":get" : target.kind === "set" ? ":set" : "";
  return `${target.iface}.${target.name}${suffix}`;
}

// キー → category の対応表。
export const CATEGORY_BY_KEY = Object.fromEntries(
  DOM_COUNTER_TARGETS.map((target) => [counterKey(target), target.category]),
);

// ページ内で実行される（toString で注入する）ため、外側のスコープを参照しない自己完結の関数。
export function installDomCounters(targets) {
  const counts = Object.create(null);
  let counting = false;
  const unwrapped = [];
  const key = (tg) => `${tg.iface}.${tg.name}${tg.kind === "get" ? ":get" : tg.kind === "set" ? ":set" : ""}`;
  for (const tg of targets) {
    const ctor = globalThis[tg.iface];
    const proto = ctor && ctor.prototype;
    const desc = proto && Object.getOwnPropertyDescriptor(proto, tg.name);
    const k = key(tg);
    const slot = tg.kind === "method" ? "value" : tg.kind;
    if (!desc || typeof desc[slot] !== "function") {
      unwrapped.push(k);
      continue;
    }
    const orig = desc[slot];
    const wrapped = function (...args) {
      if (counting) counts[k] = (counts[k] || 0) + 1;
      return Reflect.apply(orig, this, args);
    };
    Object.defineProperty(proto, tg.name, { ...desc, [slot]: wrapped });
  }
  window.__benchCounters = {
    enable() { counting = true; },
    disable() { counting = false; },
    reset() { for (const k of Object.keys(counts)) delete counts[k]; },
    snapshot() { return { dom: { ...counts }, unwrapped }; },
  };
}

// addInitScript へ渡す文字列（アプリのスクリプトより前に実行させる）。
export function domCountersInitScript() {
  return `(${installDomCounters.toString()})(${JSON.stringify(DOM_COUNTER_TARGETS)});`;
}
