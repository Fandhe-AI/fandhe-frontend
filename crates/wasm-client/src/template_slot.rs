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
/// 同一参照なら値も等しいので、値の比較より先に参照で判定する。
pub(crate) fn find_slot_at(bindings: &[Binding], hint: usize, target: &Binding) -> Option<usize> {
    match bindings.get(hint) {
        Some(b) if core::ptr::eq(b, target) || b == target => Some(hint),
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

/// 行ごとの前回値バッファ内の範囲（バイト）。`None` は前回値なし、`len == 0` は空文字を書いた状態。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Span {
    start: u32,
    len: u32,
}

/// 前回値バッファの不整合（範囲外・文字境界違反・`u32` 超過）。
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PrevMismatch;

/// 前回値の範囲を持つスロット。
pub(crate) trait SpanSlot {
    fn span_mut(&mut self) -> &mut Option<Span>;
}

fn bounds(buf: &str, span: Span) -> Result<(usize, usize), PrevMismatch> {
    let start = usize::try_from(span.start).map_err(|_| PrevMismatch)?;
    let end = start
        .checked_add(usize::try_from(span.len).map_err(|_| PrevMismatch)?)
        .ok_or(PrevMismatch)?;
    if end <= buf.len() && buf.is_char_boundary(start) && buf.is_char_boundary(end) {
        Ok((start, end))
    } else {
        Err(PrevMismatch)
    }
}

/// `span` が指す前回値を読む。読めなければ `Err`（`None` 扱いにして判定を変えない）。
pub(crate) fn read_prev(buf: &str, span: Option<Span>) -> Result<Option<&str>, PrevMismatch> {
    match span {
        None => Ok(None),
        Some(s) => {
            let (a, b) = bounds(buf, s)?;
            Ok(Some(buf.get(a..b).ok_or(PrevMismatch)?))
        }
    }
}

/// `idx` 番目以外で `from` 以降に始まる範囲を `delta` だけずらす。
fn shift_after<S: SpanSlot>(
    slots: &mut [S],
    idx: usize,
    from: usize,
    delta: isize,
) -> Result<(), PrevMismatch> {
    for (i, slot) in slots.iter_mut().enumerate() {
        if i == idx {
            continue;
        }
        if let Some(sp) = slot.span_mut().as_mut() {
            let start = usize::try_from(sp.start).map_err(|_| PrevMismatch)?;
            if start >= from {
                let moved = start.checked_add_signed(delta).ok_or(PrevMismatch)?;
                sp.start = u32::try_from(moved).map_err(|_| PrevMismatch)?;
            }
        }
    }
    Ok(())
}

/// 空バッファへの初回書き込みで先行確保する容量の上限（バイト）。
const PREV_RESERVE_CAP: usize = 4096;

/// 同じ一覧の新規行で `prev_buf` へ先に確保する容量の見積もりを更新する。
///
/// `observed` は直前に作った行の最終長。`current` が 0 なら `observed` を採る。
/// `current` の 2 倍を超える実績は外れ値として見積もりに入れず、半分未満なら実績まで下げ、
/// その間なら大きい方を採る。結果は `PREV_RESERVE_CAP` で頭打ちにする。
/// 1 行の巨大な値が後続の行の確保を膨らませるのは、その行が先頭のときの直後 1 行だけになる。
pub(crate) fn prev_capacity_hint(current: usize, observed: usize) -> usize {
    let next = if current == 0 || observed.saturating_mul(2) < current {
        observed
    } else if observed > current.saturating_mul(2) {
        current
    } else {
        current.max(observed)
    };
    next.min(PREV_RESERVE_CAP)
}

/// `idx` の前回値を `next` にする（`None` なら末尾へ追加、`Some` なら範囲を置き換える）。
///
/// - 前提: 呼び出し側は DOM へ書いた後に呼ぶ（書かずに失敗した値を前回値に残さないため）
/// - エラー: 範囲の不整合・`u32` 超過で `Err`。呼び出し側はその行の更新を失敗として返す
pub(crate) fn set_prev<S: SpanSlot>(
    buf: &mut String,
    slots: &mut [S],
    idx: usize,
    next: &str,
) -> Result<(), PrevMismatch> {
    let old = *slots.get_mut(idx).ok_or(PrevMismatch)?.span_mut();
    set_prev_from(buf, slots, idx, old, next)
}

/// [`set_prev`] の本体。呼び出し側が既に読んだ `idx` の前回の範囲 `old` を受け取る。
///
/// - 前提: `old` は `slots[idx]` の現在の範囲と同じで、読んでから `buf`・`slots` を変えていない
/// - `old` の範囲は `bounds` で毎回検証し直す（不整合は `Err`）
pub(crate) fn set_prev_from<S: SpanSlot>(
    buf: &mut String,
    slots: &mut [S],
    idx: usize,
    old: Option<Span>,
    next: &str,
) -> Result<(), PrevMismatch> {
    let new_len = u32::try_from(next.len()).map_err(|_| PrevMismatch)?;
    match old {
        None => {
            if buf.is_empty() {
                // 先行確保は上限付き。1 束縛だけ巨大な値で束縛数倍を要求しないため。
                let extra = next
                    .len()
                    .saturating_mul(slots.len())
                    .min(PREV_RESERVE_CAP)
                    .max(next.len());
                if buf.try_reserve(extra).is_err() {
                    buf.reserve(next.len());
                }
            }
            let start = u32::try_from(buf.len()).map_err(|_| PrevMismatch)?;
            u32::try_from(buf.len() + next.len()).map_err(|_| PrevMismatch)?;
            buf.push_str(next);
            *slots.get_mut(idx).ok_or(PrevMismatch)?.span_mut() = Some(Span {
                start,
                len: new_len,
            });
        }
        Some(s) => {
            let (a, b) = bounds(buf, s)?;
            let delta = isize::try_from(next.len()).map_err(|_| PrevMismatch)?
                - isize::try_from(b - a).map_err(|_| PrevMismatch)?;
            u32::try_from(buf.len().saturating_add(next.len())).map_err(|_| PrevMismatch)?;
            buf.replace_range(a..b, next);
            if delta != 0 {
                shift_after(slots, idx, b, delta)?;
            }
            *slots.get_mut(idx).ok_or(PrevMismatch)?.span_mut() = Some(Span {
                start: s.start,
                len: new_len,
            });
        }
    }
    Ok(())
}

/// `idx` の前回値を取り除く（`None` にする）。
pub(crate) fn drop_prev<S: SpanSlot>(
    buf: &mut String,
    slots: &mut [S],
    idx: usize,
) -> Result<(), PrevMismatch> {
    let old = *slots.get_mut(idx).ok_or(PrevMismatch)?.span_mut();
    if let Some(s) = old {
        let (a, b) = bounds(buf, s)?;
        buf.replace_range(a..b, "");
        if b > a {
            shift_after(
                slots,
                idx,
                b,
                -isize::try_from(b - a).map_err(|_| PrevMismatch)?,
            )?;
        }
        *slots.get_mut(idx).ok_or(PrevMismatch)?.span_mut() = None;
    }
    Ok(())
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

/// 走査スタックの最大の深さ（先に確保する容量の見積もり）。
fn stack_depth(plan: &[WalkStep]) -> usize {
    plan.iter()
        .map(|s| s.keep + s.descend.len())
        .max()
        .unwrap_or(0)
        .max(1)
}

/// 走査手順を実行し、各束縛の位置のノードを順に `visit(index, node)` へ渡す。
/// - 範囲外なら `range_err()` を返す。`visit` の `Err` はその場で打ち切って返す
/// - 中間の `Vec` を作らず、呼び出し側が出力先へ直接書ける
pub(crate) fn walk_visit<N: Clone, E>(
    plan: &[WalkStep],
    root: N,
    first_child: impl Fn(&N) -> Option<N>,
    next_sibling: impl Fn(&N) -> Option<N>,
    mut visit: impl FnMut(usize, &N) -> Result<(), E>,
    range_err: impl Fn() -> E,
) -> Result<(), E> {
    let mut stack = Vec::with_capacity(stack_depth(plan));
    stack.push(root);
    for (i, s) in plan.iter().enumerate() {
        stack.truncate(s.keep);
        if s.advance > 0 {
            let mut n = stack.pop().ok_or_else(&range_err)?;
            for _ in 0..s.advance {
                n = next_sibling(&n).ok_or_else(&range_err)?;
            }
            stack.push(n);
        }
        for &idx in &s.descend {
            let mut n = first_child(stack.last().ok_or_else(&range_err)?).ok_or_else(&range_err)?;
            for _ in 0..idx {
                n = next_sibling(&n).ok_or_else(&range_err)?;
            }
            stack.push(n);
        }
        visit(i, stack.last().ok_or_else(&range_err)?)?;
    }
    Ok(())
}

/// `walk_visit` の結果を `Vec` に集める（テスト用）。
#[cfg(test)]
pub(crate) fn run_walk<N: Clone>(
    plan: &[WalkStep],
    root: N,
    first_child: impl Fn(&N) -> Option<N>,
    next_sibling: impl Fn(&N) -> Option<N>,
) -> Result<Vec<N>, ()> {
    let mut out = Vec::with_capacity(plan.len());
    walk_visit(
        plan,
        root,
        first_child,
        next_sibling,
        |_, n| {
            out.push(n.clone());
            Ok(())
        },
        || (),
    )?;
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
    fn find_slot_at_same_ref_and_copied_value_match_find_slot() {
        let bs = A.bindings();
        for (i, b) in bs.iter().enumerate() {
            let copy = *b;
            for h in 0..=bs.len() + 1 {
                assert_eq!(find_slot_at(bs, h, b), find_slot(bs, b));
                assert_eq!(find_slot_at(bs, h, &copy), find_slot(bs, &copy));
            }
            assert_eq!(find_slot_at(bs, i, &copy), Some(i));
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
    fn prev_capacity_hint_skips_outliers_and_is_capped() {
        assert_eq!(prev_capacity_hint(0, 0), 0);
        assert_eq!(prev_capacity_hint(0, 56), 56);
        assert_eq!(prev_capacity_hint(56, 30), 56);
        assert_eq!(prev_capacity_hint(56, 80), 80);
        // 2 倍を超える実績は外れ値として入れない。
        assert_eq!(prev_capacity_hint(56, 9000), 56);
        assert_eq!(prev_capacity_hint(56, usize::MAX), 56);
        // 半分未満の実績では見積もりを下げる。
        assert_eq!(prev_capacity_hint(PREV_RESERVE_CAP, 56), 56);
        assert_eq!(prev_capacity_hint(0, usize::MAX), PREV_RESERVE_CAP);
    }

    /// 行の長さの列に沿って見積もりを回し、各行で先に確保した容量を返す。
    fn reserved_per_row(lens: &[usize]) -> Vec<usize> {
        let mut hint = 0;
        lens.iter()
            .map(|&len| {
                let reserved = hint;
                hint = prev_capacity_hint(hint, len);
                reserved
            })
            .collect()
    }

    #[test]
    fn outlier_row_does_not_inflate_following_rows() {
        // 途中の外れ値: 後続の行は実績相当の見積もりのまま。
        let mid = reserved_per_row(&[56, 9000, 56, 57, 55, 56]);
        assert_eq!(mid, [0, 56, 56, 56, 57, 57]);
        // 先頭の外れ値: 膨らむのは直後 1 行だけで、その次から実績へ戻る。
        let head = reserved_per_row(&[9000, 56, 56, 57]);
        assert_eq!(head, [0, PREV_RESERVE_CAP, 56, 56]);
    }

    #[test]
    fn row_after_outlier_keeps_capacity_near_actual() {
        let hint = prev_capacity_hint(prev_capacity_hint(0, 56), 9000);
        let mut buf = String::new();
        buf.try_reserve_exact(hint).unwrap();
        let mut slots = [T(None), T(None)];
        set_prev(&mut buf, &mut slots, 0, "123").unwrap();
        set_prev(&mut buf, &mut slots, 1, &"x".repeat(53)).unwrap();
        assert!(buf.capacity() < 2 * 56, "capacity {}", buf.capacity());
    }

    #[test]
    fn hinted_capacity_avoids_growth_for_bench_shaped_row() {
        let mut buf = String::new();
        buf.try_reserve_exact(prev_capacity_hint(0, 56)).unwrap();
        let cap = buf.capacity();
        let mut slots = [T(None), T(None)];
        set_prev(&mut buf, &mut slots, 0, "123").unwrap();
        set_prev(&mut buf, &mut slots, 1, &"x".repeat(53)).unwrap();
        assert_eq!(buf.capacity(), cap);
    }

    struct T(Option<Span>);
    impl SpanSlot for T {
        fn span_mut(&mut self) -> &mut Option<Span> {
            &mut self.0
        }
    }

    fn rd<'a>(buf: &'a str, s: &T) -> Option<&'a str> {
        read_prev(buf, s.0).unwrap()
    }

    #[test]
    fn set_prev_from_matches_set_prev() {
        let seed = ["a", "日本語", "x"];
        for (idx, v) in [
            (0, "ああ"),
            (1, "z"),
            (2, "😀😀"),
            (0, "ああ"),
            (1, "日本語"),
        ] {
            let (mut b1, mut s1) = (String::new(), vec![T(None), T(None), T(None)]);
            for (i, sv) in seed.iter().enumerate() {
                set_prev(&mut b1, &mut s1, i, sv).unwrap();
            }
            let (mut b2, mut s2) = (b1.clone(), vec![T(s1[0].0), T(s1[1].0), T(s1[2].0)]);
            set_prev(&mut b1, &mut s1, idx, v).unwrap();
            let old = s2[idx].0;
            set_prev_from(&mut b2, &mut s2, idx, old, v).unwrap();
            assert_eq!(b1, b2);
            for i in 0..3 {
                assert_eq!(s1[i].0, s2[i].0);
            }
        }
        // None からの追加
        let (mut b1, mut s1) = (String::new(), vec![T(None), T(None)]);
        let (mut b2, mut s2) = (String::new(), vec![T(None), T(None)]);
        set_prev(&mut b1, &mut s1, 1, "q").unwrap();
        set_prev_from(&mut b2, &mut s2, 1, None, "q").unwrap();
        assert_eq!((b1, s1[1].0), (b2, s2[1].0));
    }

    #[test]
    fn set_prev_from_rejects_inconsistent_old() {
        let (mut buf, mut sl) = (String::from("ab"), vec![T(None)]);
        let bad = Some(Span { start: 5, len: 1 });
        assert!(set_prev_from(&mut buf, &mut sl, 0, bad, "x").is_err());
        assert_eq!(buf, "ab");
    }

    #[test]
    fn prev_none_vs_empty() {
        let (mut buf, mut sl) = (String::new(), vec![T(None), T(None)]);
        assert_eq!(rd(&buf, &sl[0]), None);
        set_prev(&mut buf, &mut sl, 0, "").unwrap();
        assert_eq!(rd(&buf, &sl[0]), Some(""));
        assert_eq!(rd(&buf, &sl[1]), None);
    }

    #[test]
    fn prev_update_grow_shrink_same_multibyte_roundtrip() {
        let (mut buf, mut sl) = (String::new(), vec![T(None), T(None), T(None)]);
        for (i, v) in ["a", "日本語", "x"].iter().enumerate() {
            set_prev(&mut buf, &mut sl, i, v).unwrap();
        }
        for (idx, v) in [
            (0, "ああ"),
            (1, "z"),
            (2, "😀😀"),
            (0, ""),
            (1, "z"),
            (1, "yy"),
            (2, "q"),
        ] {
            set_prev(&mut buf, &mut sl, idx, v).unwrap();
            assert_eq!(rd(&buf, &sl[idx]), Some(v));
        }
        assert_eq!(rd(&buf, &sl[0]), Some(""));
        assert_eq!(rd(&buf, &sl[1]), Some("yy"));
        assert_eq!(rd(&buf, &sl[2]), Some("q"));
        drop_prev(&mut buf, &mut sl, 0).unwrap();
        drop_prev(&mut buf, &mut sl, 1).unwrap();
        assert_eq!(rd(&buf, &sl[0]), None);
        assert_eq!(rd(&buf, &sl[1]), None);
        assert_eq!(rd(&buf, &sl[2]), Some("q"));
        set_prev(&mut buf, &mut sl, 1, "back").unwrap();
        assert_eq!(rd(&buf, &sl[1]), Some("back"));
        assert_eq!(rd(&buf, &sl[2]), Some("q"));
    }

    #[test]
    fn prev_empty_before_nonempty_shifts() {
        let (mut buf, mut sl) = (String::new(), vec![T(None), T(None)]);
        set_prev(&mut buf, &mut sl, 0, "").unwrap();
        set_prev(&mut buf, &mut sl, 1, "abc").unwrap();
        set_prev(&mut buf, &mut sl, 0, "XY").unwrap();
        assert_eq!(rd(&buf, &sl[0]), Some("XY"));
        assert_eq!(rd(&buf, &sl[1]), Some("abc"));
    }

    #[test]
    fn prev_first_huge_value_does_not_reserve_per_slot() {
        let mut sl: Vec<T> = (0..100).map(|_| T(None)).collect();
        let mut buf = String::new();
        let big = "a".repeat(1 << 20);
        set_prev(&mut buf, &mut sl, 0, &big).unwrap();
        assert!(buf.capacity() < 2 * big.len(), "cap={}", buf.capacity());
        assert_eq!(rd(&buf, &sl[0]), Some(big.as_str()));
        set_prev(&mut buf, &mut sl, 1, "x").unwrap();
        assert_eq!(rd(&buf, &sl[1]), Some("x"));
    }

    #[test]
    fn prev_mismatch_is_err() {
        assert!(read_prev("abc", Some(Span { start: 2, len: 5 })).is_err());
        assert!(read_prev("日", Some(Span { start: 1, len: 1 })).is_err());
        let mut buf = String::from("a");
        let mut sl = vec![T(Some(Span { start: 9, len: 1 }))];
        assert!(set_prev(&mut buf, &mut sl, 0, "b").is_err());
        assert!(drop_prev(&mut buf, &mut sl, 0).is_err());
        assert!(set_prev(&mut buf, &mut sl, 5, "b").is_err());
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
    fn stack_depth_bounds_actual_stack() {
        let plan = walk_plan(DEEP.bindings());
        let max = plan.iter().map(|s| s.keep + s.descend.len()).max().unwrap();
        assert!(stack_depth(&plan) >= max);
        assert_eq!(stack_depth(&[]), 1);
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
