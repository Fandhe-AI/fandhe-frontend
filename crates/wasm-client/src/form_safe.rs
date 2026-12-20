//! `form` の部品の `name`・`id` が `firstChild`・`nextSibling`・`tagName` などを隠しても、
//! 誤った node へ進まないようにする。
//!
//! `HTMLFormElement` は、部品の名前と同じ名前のプロパティで部品を返す（`form.nextSibling` が
//! `<button name="nextSibling">` になる）。`form` を含む雛形の走査では、`Node.prototype`・
//! `Element.prototype` の getter を対象を receiver にして呼ぶ（wasm-bindgen の `final`）ので、
//! ページの DOM が対象に付けた名前は読まれず、走査は失敗もしない。
//! 祖先の探索（wasm-full）は `fandhe-frontend-wasm-full` の `form_safe` が同じ方法で持つ。

use web_sys::{Element, Node};

mod proto {
    use wasm_bindgen::prelude::wasm_bindgen;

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
