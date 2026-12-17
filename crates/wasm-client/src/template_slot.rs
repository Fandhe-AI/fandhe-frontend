//! テンプレート実体の束縛点まわりの純ロジック（DOM 非依存）。
//!
//! 書き込み先の特定（`Binding` の値の等価）と、前回値との比較による書き込み要否を決める。
//! URL 属性は外部の書き換えを次の更新で正すため、同値でも毎回書く。
//! `template_dom`（wasm32 配線層）がこの判定を使う。

use fandhe_frontend_core::{BindKind, Binding};

/// `bindings` の中から `target` と値が等しい束縛の添字を返す。無ければ `None`。
///
/// core は 1 要素内の属性重複を拒否するため、値の等価でスロットは一意に決まる。
/// 出所のテンプレートは見ないので、別テンプレート由来でも path と種別が同じ束縛は受け付ける。
pub(crate) fn find_slot(bindings: &[Binding], target: &Binding) -> Option<usize> {
    bindings.iter().position(|b| b == target)
}

/// `hint` の束縛が `target` と値で等しければ `hint`、違えば（範囲外を含む）[`find_slot`] の結果を返す。
///
/// 戻り値は常に `find_slot(bindings, target)` と同じで、別テンプレートの束縛は拒否のまま。
pub(crate) fn find_slot_at(bindings: &[Binding], hint: usize, target: &Binding) -> Option<usize> {
    match bindings.get(hint) {
        Some(b) if b == target => Some(hint),
        _ => find_slot(bindings, target),
    }
}

/// 書き込みが必要なら `true`。前回値が無い、値が違う、または URL 属性なら `true`。
pub(crate) fn needs_write(kind: BindKind, prev: Option<&str>, next: &str) -> bool {
    match kind {
        BindKind::UrlAttr(_) => true,
        BindKind::Text | BindKind::Attr(_) => prev != Some(next),
    }
}

/// `clear` が DOM を書く必要があるなら `true`。
///
/// 属性は前回値が無ければ既に無いので書かない。テキストは前回値が空なら書かない。
/// URL 属性は外部の書き換えを正すため毎回外す。
pub(crate) fn needs_clear(kind: BindKind, prev: Option<&str>) -> bool {
    match kind {
        BindKind::UrlAttr(_) => true,
        BindKind::Attr(_) => prev.is_some(),
        BindKind::Text => prev != Some(""),
    }
}

/// 子のテキストが空のとき Text ノードを持たない親（RCDATA）なら `true`。
pub(crate) fn is_rcdata_tag(tag: &str) -> bool {
    tag.eq_ignore_ascii_case("textarea") || tag.eq_ignore_ascii_case("title")
}

/// 1 束縛ぶんの走査手順。直前の束縛の経路から引き継いだノード列（根から末尾まで）に対し、
/// 先頭 `keep` 個だけを残し、末尾を `advance` 回右の兄弟へ進め（0 なら進めない）、
/// `descend` の各添字ぶん「最初の子から右の兄弟へ添字回」降りる。
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct WalkStep {
    keep: usize,
    advance: usize,
    descend: Vec<usize>,
}

/// 束縛の経路列から走査手順を作る。直前の経路と共有する接頭辞のノードを使い回す。
///
/// 文書順でない並びや同一経路でも、各束縛の結果は根から辿り直した結果と一致する
/// （右へ進められない場合は祖先から辿り直す）。
pub(crate) fn walk_plan(bindings: &[Binding]) -> Vec<WalkStep> {
    plan_paths(bindings.iter().map(Binding::path))
}

fn plan_paths<'a>(paths: impl IntoIterator<Item = &'a [u16]>) -> Vec<WalkStep> {
    let to_idx = |s: &[u16]| s.iter().map(|&i| usize::from(i)).collect::<Vec<_>>();
    let mut prev: &[u16] = &[];
    let mut first = true;
    let mut plan = Vec::new();
    for p in paths {
        let step = if first {
            WalkStep {
                keep: 1,
                advance: 0,
                descend: to_idx(p),
            }
        } else {
            let c = prev.iter().zip(p).take_while(|(a, b)| a == b).count();
            match (prev.get(c), p.get(c)) {
                (Some(&q), Some(&n)) if n > q => WalkStep {
                    keep: c + 2,
                    advance: usize::from(n - q),
                    descend: to_idx(p.get(c + 1..).unwrap_or_default()),
                },
                (_, Some(_)) => WalkStep {
                    keep: c + 1,
                    advance: 0,
                    descend: to_idx(p.get(c..).unwrap_or_default()),
                },
                (_, None) => WalkStep {
                    keep: c + 1,
                    advance: 0,
                    descend: Vec::new(),
                },
            }
        };
        first = false;
        prev = p;
        plan.push(step);
    }
    plan
}

/// 走査手順を実行し、各束縛の位置のノードを返す。範囲外なら `Err(())`。
pub(crate) fn run_walk<N: Clone>(
    plan: &[WalkStep],
    root: N,
    first_child: impl Fn(&N) -> Option<N>,
    next_sibling: impl Fn(&N) -> Option<N>,
) -> Result<Vec<N>, ()> {
    let mut stack = vec![root];
    let mut out = Vec::with_capacity(plan.len());
    for s in plan {
        stack.truncate(s.keep);
        if s.advance > 0 {
            let mut n = stack.pop().ok_or(())?;
            for _ in 0..s.advance {
                n = next_sibling(&n).ok_or(())?;
            }
            stack.push(n);
        }
        for &idx in &s.descend {
            let mut n = first_child(stack.last().ok_or(())?).ok_or(())?;
            for _ in 0..idx {
                n = next_sibling(&n).ok_or(())?;
            }
            stack.push(n);
        }
        out.push(stack.last().ok_or(())?.clone());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::{template, Template};

    const A: Template = template!("p"("class" = bind)[("a"("href" = bind)[text]) text]);
    const B: Template = template!("div"("id" = bind)[text]);

    #[test]
    fn find_slot_at_equals_find_slot_for_any_hint() {
        let bs = A.bindings();
        for (i, b) in bs.iter().enumerate() {
            assert_eq!(find_slot_at(bs, i, b), Some(i));
            for h in 0..=bs.len() + 1 {
                assert_eq!(find_slot_at(bs, h, b), find_slot(bs, b));
            }
        }
    }

    #[test]
    fn find_slot_at_rejects_foreign_binding() {
        let bs = A.bindings();
        for b in B.bindings() {
            for h in 0..=bs.len() + 1 {
                assert_eq!(find_slot_at(bs, h, b), None);
            }
        }
    }

    #[test]
    fn find_slot_matches_by_value() {
        let bs = A.bindings();
        assert_eq!(bs.len(), 4);
        for (i, b) in bs.iter().enumerate() {
            assert_eq!(find_slot(bs, b), Some(i));
        }
    }

    #[test]
    fn find_slot_rejects_foreign_binding() {
        let foreign = B.bindings().first().unwrap();
        assert_eq!(find_slot(A.bindings(), foreign), None);
    }

    #[test]
    fn needs_write_truth_table() {
        for kind in [BindKind::Text, BindKind::Attr("class")] {
            assert!(needs_write(kind, None, " "));
            assert!(needs_write(kind, Some("a"), "b"));
            assert!(!needs_write(kind, Some("a"), "a"));
        }
        let url = BindKind::UrlAttr("href");
        assert!(needs_write(url, None, "/x"));
        assert!(needs_write(url, Some("/x"), "/x"));
        assert!(needs_write(url, Some("/x"), "/y"));
    }

    #[test]
    fn needs_clear_truth_table() {
        assert!(needs_clear(BindKind::Text, None));
        assert!(needs_clear(BindKind::Text, Some("a")));
        assert!(!needs_clear(BindKind::Text, Some("")));
        assert!(!needs_clear(BindKind::Attr("class"), None));
        assert!(needs_clear(BindKind::Attr("class"), Some("a")));
        assert!(needs_clear(BindKind::UrlAttr("href"), None));
        assert!(needs_clear(BindKind::UrlAttr("href"), Some("/x")));
    }

    #[test]
    fn rcdata_tags() {
        assert!(is_rcdata_tag("TEXTAREA"));
        assert!(is_rcdata_tag("title"));
        assert!(!is_rcdata_tag("p"));
    }

    /// メモリ上の木。`kids[i]` が i の子列、親は `parent`。
    struct Tree {
        kids: Vec<Vec<usize>>,
        parent: Vec<usize>,
    }
    impl Tree {
        fn build(shape: &Template) -> Self {
            // 経路を網羅する木: 各束縛の経路上のノードを足し、幅は経路の最大添字 + 1。
            let mut t = Tree {
                kids: vec![Vec::new()],
                parent: vec![usize::MAX],
            };
            for b in shape.bindings() {
                let mut n = 0;
                for &i in b.path() {
                    let i = usize::from(i);
                    while t.kids[n].len() <= i {
                        let id = t.kids.len();
                        t.kids.push(Vec::new());
                        t.parent.push(n);
                        t.kids[n].push(id);
                    }
                    n = t.kids[n][i];
                }
            }
            t
        }
        fn first_child(&self, n: usize) -> Option<usize> {
            self.kids[n].first().copied()
        }
        fn next_sibling(&self, n: usize) -> Option<usize> {
            let p = *self.parent.get(n)?;
            if p == usize::MAX {
                return None;
            }
            let pos = self.kids[p].iter().position(|&k| k == n)?;
            self.kids[p].get(pos + 1).copied()
        }
        fn naive(&self, path: &[u16]) -> Option<usize> {
            let mut n = 0;
            for &i in path {
                let mut c = self.first_child(n)?;
                for _ in 0..i {
                    c = self.next_sibling(c)?;
                }
                n = c;
            }
            Some(n)
        }
    }

    const ROW: Template = template!("tr"[("td"[text])("td"[text])]);
    const DEEP: Template = template!(
        "div"("id" = bind, "class" = bind)[
            ("p"[text ("a"("href" = bind)[text]) text])
            ("ul"[("li"[text]) ("li"("title" = bind)[text]) ("li"[text])])
            text
        ]
    );

    fn assert_equivalent(t: Template) {
        let tree = Tree::build(&t);
        let plan = walk_plan(t.bindings());
        let got = run_walk(
            &plan,
            0usize,
            |&n| tree.first_child(n),
            |&n| tree.next_sibling(n),
        )
        .expect("walk");
        for (b, g) in t.bindings().iter().zip(got) {
            assert_eq!(Some(g), tree.naive(b.path()));
        }
    }

    #[test]
    fn walk_matches_naive_resolution() {
        assert_equivalent(ROW);
        assert_equivalent(DEEP);
        assert_equivalent(A);
        assert_equivalent(B);
    }

    #[test]
    fn walk_row_uses_shared_prefix() {
        let plan = walk_plan(ROW.bindings());
        let tree = Tree::build(&ROW);
        let calls = std::cell::Cell::new(0);
        run_walk(
            &plan,
            0usize,
            |&n| {
                calls.set(calls.get() + 1);
                tree.first_child(n)
            },
            |&n| {
                calls.set(calls.get() + 1);
                tree.next_sibling(n)
            },
        )
        .unwrap();
        // td0, text0, td1 (nextSibling), text1。旧方式は 2 + 3 = 5 回。
        assert_eq!(calls.get(), 4);
    }

    #[test]
    fn walk_handles_unordered_and_repeated_paths() {
        // 文書順でない・重複する経路でも根から辿った結果と一致する（plan は経路だけを見る）。
        let tree = Tree {
            kids: vec![vec![1, 2, 3], vec![4, 5], vec![], vec![], vec![], vec![]],
            parent: vec![usize::MAX, 0, 0, 0, 1, 1],
        };
        let paths: [&[u16]; 7] = [&[2], &[0, 1], &[0, 1], &[0], &[0, 0], &[], &[1]];
        let plan = plan_paths(paths.iter().copied());
        let got = run_walk(
            &plan,
            0usize,
            |&n| tree.first_child(n),
            |&n| tree.next_sibling(n),
        )
        .unwrap();
        for (p, g) in paths.iter().zip(got) {
            assert_eq!(Some(g), tree.naive(p));
        }
    }

    #[test]
    fn walk_out_of_range_is_err() {
        let tree = Tree::build(&ROW);
        let plan = plan_paths([&[0u16, 0, 0, 0][..]]);
        assert!(run_walk(
            &plan,
            0usize,
            |&n| tree.first_child(n),
            |&n| tree.next_sibling(n)
        )
        .is_err());
    }
}
