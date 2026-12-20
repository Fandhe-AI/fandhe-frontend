//! `form` の部品の `name`・`id` がプロパティを隠しても、誤った node へ進まないようにする。
//!
//! `HTMLFormElement` は、部品の名前と同じ名前のプロパティで部品を返す（`form.nextSibling` が
//! `<button name="nextSibling">` になる）。文書も同様で、`<form name="createTreeWalker">` は
//! `document.createTreeWalker` を隠せる。そこで、ページの DOM から届かない手段だけで node を辿る。
//! - `Document::new()`（グローバルのコンストラクタ。空の文書）で作った `TreeWalker` を 1 本だけ使い回す。
//!   `TreeWalker` は `form` でも文書でもないので、ページの DOM に何があっても隠されない
//! - 雛形の走査（[`step`]）と祖先の探索（[`parent_element`]）が、この `TreeWalker` で
//!   `firstChild` / `nextSibling` / `parentNode` を読む。対象の node 側のプロパティ・メソッドは読まない
//! - `TreeWalker` を作れない環境（`Document` のコンストラクタが無い）は DOM が無いので、
//!   通常の getter へ戻らず例外にする。判定が「無効でない」側へ倒れる経路を作らないため

use wasm_bindgen::UnwrapThrowExt;
use web_sys::{Document, Element, Node, TreeWalker};

/// 1 歩の向き。
#[derive(Clone, Copy)]
pub(crate) enum Dir {
    FirstChild,
    NextSibling,
    Parent,
}

thread_local! {
    /// 空の文書が根の `TreeWalker`（全種別の node が対象・フィルタなし）。
    /// 作れない環境は DOM が無いので、黙って別の経路へ戻らず例外にする（fail-closed）。
    static WALKER: TreeWalker = {
        let doc = Document::new().unwrap_throw();
        doc.create_tree_walker(&doc).unwrap_throw()
    };
}

/// 共有の `TreeWalker` の `currentNode` を `n` に置いて `f` を呼ぶ。
fn with_walker<T>(n: &Node, f: impl FnOnce(&TreeWalker) -> T) -> T {
    WALKER.with(|w| {
        w.set_current_node(n);
        f(w)
    })
}

/// 走査の 1 歩。`form` を含む雛形では `TreeWalker`、含まない雛形では通常の getter。
pub(crate) fn step(form: bool, n: &Node, dir: Dir) -> Option<Node> {
    if form {
        return with_walker(n, |w| match dir {
            Dir::FirstChild => w.first_child(),
            Dir::NextSibling => w.next_sibling(),
            Dir::Parent => w.parent_node(),
        })
        .ok()
        .flatten();
    }
    match dir {
        Dir::FirstChild => n.first_child(),
        Dir::NextSibling => n.next_sibling(),
        Dir::Parent => n.parent_node(),
    }
}

/// `el` の親要素。`Element.parentElement` と同じ結果（親が要素でなければ `None`）を、
/// `el` が `form` で部品が `parentElement` を隠していても返す。
///
/// - 親が文書・`shadow root`・無し（切り離された木）のとき `None`
/// - 祖先の探索はここから先へ進めるので、`form` を越えても無効・読み取り専用の判定は落ちない
#[doc(hidden)]
pub fn parent_element(el: &Element) -> Option<Element> {
    step(true, el, Dir::Parent).and_then(|p| wasm_bindgen::JsCast::dyn_into::<Element>(p).ok())
}
