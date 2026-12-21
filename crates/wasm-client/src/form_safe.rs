//! `form` の部品の `name`・`id` が `firstChild`・`nextSibling`・`tagName` などを隠しても、
//! 誤った node へ進まないようにする。
//!
//! `HTMLFormElement` は、部品の名前と同じ名前のプロパティで部品を返す（`form.nextSibling` が
//! `<button name="nextSibling">` になる）。`form` を含む雛形の走査では、`Node.prototype`・
//! `Element.prototype` の getter を対象を receiver にして呼ぶ（wasm-bindgen の `final`）ので、
//! ページの DOM が対象に付けた名前は読まれず、走査は失敗もしない。
//! 一覧の置き場（container）や雛形の `rows` の置き場が `form` のときのために、置き場へ呼ぶ
//! `insertBefore`・`replaceChild` も同じ方法で呼ぶ。置き場が `form` かは判定せず、常に
//! `prototype` 経由で呼ぶ（戻り値の node は wasm へ返さない）。
//! `textContent` の設定は対象外: WebIDL の `[[Set]]` は名前付きプロパティを無視する（`ignoreNamedProps`）ので、
//! 部品の名前が `textContent` でも `form.textContent = ""` は組み込みの setter に届く。
//! 祖先の探索（wasm-full）は `fandhe-frontend-wasm-full` の `form_safe` が同じ方法で持つ。

use wasm_bindgen::JsValue;
use web_sys::{Element, Node};

mod proto {
    use wasm_bindgen::prelude::{wasm_bindgen, JsValue};

    #[wasm_bindgen]
    extern "C" {
        /// グローバルの `Node`。`final` の getter が `Node.prototype` から直接引かれる。
        pub type Node;

        #[wasm_bindgen(method, getter, final, js_name = firstChild)]
        pub fn first_child(this: &Node) -> Option<web_sys::Node>;

        #[wasm_bindgen(method, getter, final, js_name = nextSibling)]
        pub fn next_sibling(this: &Node) -> Option<web_sys::Node>;

        #[wasm_bindgen(method, final, js_name = isSameNode)]
        pub fn is_same_node(this: &Node, other: Option<&web_sys::Node>) -> bool;

        #[wasm_bindgen(method, final, js_name = isEqualNode)]
        pub fn is_equal_node(this: &Node, other: Option<&web_sys::Node>) -> bool;

        // 戻り値の node は使わないので `()` で受ける（glue が node を wasm へ返さない）。
        #[wasm_bindgen(method, catch, final, js_name = insertBefore)]
        pub fn insert_before(
            this: &Node,
            node: &web_sys::Node,
            anchor: Option<&web_sys::Node>,
        ) -> Result<(), JsValue>;

        #[wasm_bindgen(method, catch, final, js_name = replaceChild)]
        pub fn replace_child(
            this: &Node,
            new: &web_sys::Node,
            old: &web_sys::Node,
        ) -> Result<(), JsValue>;

        /// グローバルの `Element`。
        pub type Element;

        #[wasm_bindgen(method, getter, final, js_name = tagName)]
        pub fn tag_name(this: &Element) -> String;

        #[wasm_bindgen(method, final)]
        pub fn remove(this: &Element);
    }
}

/// 1 歩の向き。
#[derive(Clone, Copy)]
pub(crate) enum Dir {
    FirstChild,
    NextSibling,
}

/// 走査の 1 歩。`form` を含む雛形では `prototype` の getter、含まない雛形では通常の getter。
pub(crate) fn step(form: bool, n: &Node, dir: Dir) -> Option<Node> {
    if form {
        let n = wasm_bindgen::JsCast::unchecked_ref::<proto::Node>(n);
        return match dir {
            Dir::FirstChild => n.first_child(),
            Dir::NextSibling => n.next_sibling(),
        };
    }
    match dir {
        Dir::FirstChild => n.first_child(),
        Dir::NextSibling => n.next_sibling(),
    }
}

/// 要素のタグ名。`form` を含む雛形では `prototype` の getter（部品の `tagName` に隠されない）。
pub(crate) fn tag_name(form: bool, e: &Element) -> String {
    if form {
        return wasm_bindgen::JsCast::unchecked_ref::<proto::Element>(e).tag_name();
    }
    e.tag_name()
}

/// 2 つの node が同一か。`form` を含む雛形では `prototype` のメソッド（部品の `isSameNode` に隠されない）。
pub(crate) fn is_same_node(form: bool, a: &Node, b: &Node) -> bool {
    if form {
        return wasm_bindgen::JsCast::unchecked_ref::<proto::Node>(a).is_same_node(Some(b));
    }
    a.is_same_node(Some(b))
}

/// 2 つの node が構造として等しいか。`form` を含む雛形では `prototype` のメソッド。
pub(crate) fn is_equal_node(form: bool, a: &Node, b: &Node) -> bool {
    if form {
        return wasm_bindgen::JsCast::unchecked_ref::<proto::Node>(a).is_equal_node(Some(b));
    }
    a.is_equal_node(Some(b))
}

/// 要素を木から外す。`form` を含む雛形では `prototype` のメソッド（部品の `remove` に隠されず、例外にもならない）。
pub(crate) fn remove(form: bool, e: &Element) {
    if form {
        wasm_bindgen::JsCast::unchecked_ref::<proto::Element>(e).remove();
    } else {
        e.remove();
    }
}

/// `parent` の `anchor` の直前（`None` なら末尾）へ挿入する。
/// `Node.prototype` のメソッドを対象を receiver にして呼ぶので、`form` の部品の名前に隠されない。
pub(crate) fn insert_before(
    parent: &Node,
    node: &Node,
    anchor: Option<&Node>,
) -> Result<(), JsValue> {
    wasm_bindgen::JsCast::unchecked_ref::<proto::Node>(parent).insert_before(node, anchor)
}

/// `parent` の子 `old` を `new` へ置き換える（`insert_before` と同じ呼び方）。
pub(crate) fn replace_child(parent: &Node, new: &Node, old: &Node) -> Result<(), JsValue> {
    wasm_bindgen::JsCast::unchecked_ref::<proto::Node>(parent).replace_child(new, old)
}
