//! `form` の部品の `name`・`id` が `firstChild`・`nextSibling` などを隠しても、誤った node へ進まないようにする。
//!
//! `HTMLFormElement` は、部品の名前と同じ名前のプロパティで部品を返す（`form.nextSibling` が
//! `<button name="nextSibling">` になる）。`form` を含む雛形の走査は、文書の `TreeWalker` で辿る。
//! - 制限: ページに `<form name="createTreeWalker">` があると `TreeWalker` を作れず、走査は着く先なし（`None`）で終わる。
//!   誤った node へは書かない。束縛の道順が辿れなければ `Err` になるが、道順を辿らない検査
//!   （雛形の根が複数か・ハイドレーションの 0 行照合）は通ってしまう（`docs/design/csr-row-batch.md`）
//! - 祖先の探索（wasm-full）は `fandhe-frontend-wasm-full` の `form_safe` が持つ

use web_sys::Node;

/// 1 歩の向き。
#[derive(Clone, Copy)]
pub(crate) enum Dir {
    FirstChild,
    NextSibling,
}

/// `n` から `dir` へ 1 歩、文書の `TreeWalker`（文書全体が根・全種別の node が対象・フィルタなし）で進む。
/// 文書が無い・`createTreeWalker` が隠されているなどで作れなければ `None`（誤った node へは進まない）。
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
