// DOM API 呼び出し数カウンタ（bench/PROTOCOL.md §10、#4191）。
//
// ページの prototype の主要メソッド・accessor を計測用に包み、計測窓（enable〜disable）中の
// 呼び出し回数を "<iface>.<name>[:get|:set]" 単位で数える。全フレームワーク共通に注入し、
// fandhe 専用の分岐は持たない（公平性）。対象一覧の正は DOM_COUNTER_TARGETS。
// ラッパー自身は DOM API を呼ばない（再帰防止）。
//
// オプトイン `receiver`（#4229、PROTOCOL §10.6）: キーへ受け手の区分 `@fragment` / `@connected` /
// `@detached` を付ける。区分の判定のため、包まない `Node.prototype.isConnected` の元の getter
// だけを読む（包んだ対象ではないので再帰せず、計数にも入らない）。Attr は自身が常に非接続のため、
// `ownerElement`（未包装の accessor）の接続状態で区分する（持ち主なしは `@detached`）。
// `textContent` / `innerHTML` の setter は、空文字・null の設定に限りキーへ `#empty` を足す
// （全消去と通常のテキスト更新を分けるため）。既定ではキーも出力も変えない。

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
  ...t("Element", "method", "read", ["getAttribute", "hasAttribute", "hasAttributes"]),
  ...t("Element", "get", "read", [
    "tagName", "attributes", "children", "firstElementChild", "nextElementSibling", "childElementCount",
    "innerHTML",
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
  ...t("MutationObserver", "method", "read", ["takeRecords"]),
  ...t("MutationObserver", "method", "write", ["observe", "disconnect"]),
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
export function installDomCounters(targets, opts) {
  const receiver = !!(opts && opts.receiver);
  const isConnected = Object.getOwnPropertyDescriptor(Node.prototype, "isConnected").get;
  const ownerElement = Object.getOwnPropertyDescriptor(Attr.prototype, "ownerElement").get;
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
      if (counting) {
        let ck = k;
        if (receiver && this instanceof Node && !(this instanceof Document)) {
          const node = this instanceof Attr ? ownerElement.call(this) : this;
          ck += this instanceof DocumentFragment
            ? "@fragment"
            : node && isConnected.call(node) ? "@connected" : "@detached";
          if (tg.kind === "set" && (tg.name === "textContent" || tg.name === "innerHTML") && (args[0] === "" || args[0] == null)) {
            ck += "#empty";
          }
        }
        counts[ck] = (counts[ck] || 0) + 1;
      }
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
export function domCountersInitScript({ receiver = false } = {}) {
  return `(${installDomCounters.toString()})(${JSON.stringify(DOM_COUNTER_TARGETS)}, ${JSON.stringify({ receiver })});`;
}
