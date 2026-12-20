//! `form` の部品の `name`・`id` がプロパティを隠しても、誤った node へ進まないようにする。
//!
//! `HTMLFormElement` は、部品の名前と同じ名前のプロパティで部品を返す（`form.nextSibling` が
//! `<button name="nextSibling">` になる）。
//! - 雛形の走査（[`walk`]）: `TreeWalker` は `form` ではないので隠されず、正しい node に着く
//! - 祖先の探索（[`parent_element`]）: 返った親が `el` を含まなければ部品なので、`None`（fail-closed）にする

use web_sys::{Element, Node};

/// 1 歩の向き。
#[derive(Clone, Copy)]
pub(crate) enum Dir {
    FirstChild,
    NextSibling,
}

/// `n` から `dir` へ 1 歩、`TreeWalker`（文書全体が根・全種別の node が対象・フィルタなし）で進む。
/// 文書が無いなどで作れなければ `None`（fail-closed）。
fn walk(n: &Node, dir: Dir) -> Option<Node> {
    let doc = web_sys::window()?.document()?;
    let w = doc.create_tree_walker(&doc).ok()?;
    w.set_current_node(n);
    match dir {
        Dir::FirstChild => w.first_child(),
        Dir::NextSibling => w.next_sibling(),
    }
    .ok()
    .flatten()
}

/// 走査の 1 歩。`form` を含む雛形では `TreeWalker`、含まない雛形では通常の getter。
pub(crate) fn step(form: bool, n: &Node, dir: Dir) -> Option<Node> {
    if form {
        return walk(n, dir);
    }
    match dir {
        Dir::FirstChild => n.first_child(),
        Dir::NextSibling => n.next_sibling(),
    }
}

/// `el` の親要素（親が要素でなければ `None`）。
///
/// - 前提: `el` が `form` で部品が `parentElement` を隠すと、`parentElement` は部品を返す
/// - 戻り値: 返った親が `el` を含むときだけ `Some`。部品は祖先の `form` を含まないので `None` になり、
///   呼び出し側の祖先探索はそこで止まる（部品へ飛んで祖先を巡り続けない）
#[doc(hidden)]
pub fn parent_element(el: &Element) -> Option<Element> {
    let p = el.parent_element()?;
    p.contains(Some(el)).then_some(p)
}
