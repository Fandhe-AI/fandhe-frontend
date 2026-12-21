//! 前回のキー列だけで行の DOM 順を揃える keyed 差分（純 Rust・DOM 非依存）。
//!
//! DOM を読み戻さず、移動の anchor は行ハンドル（[`Ref`]）で指す。操作は [`Host`] への書き込みだけ。
//! キーの引き当ては整列済み `Vec` + 二分探索で行い、`HashMap` を使わない（ハッシュ衝突の攻撃面を持たない）。
//! 新規行は連続区間ごとに [`Host::insert_new_run`] 1 回（高速経路は区間が全体になる）。

use crate::key_list::KeyList;
use fandhe_frontend_core::keyed::{KeyedListError, MAX_KEYED_LIST_ITEMS, MAX_KEYED_LIST_KEY_BYTES};
use std::cmp::Ordering;
use std::ops::Range;

/// 行ハンドル。`Old(j)` は前回の j 番目、`New(i)` は今回の i 番目に作った行。
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(test, derive(Debug))]
pub(crate) enum Ref {
    /// 前回の列の位置。
    Old(usize),
    /// 今回の列の位置（今回作った行）。
    New(usize),
}

/// DOM 操作の抽象。すべて書き込みで、読み出しを持たない。
pub(crate) trait Host {
    /// DOM 操作の失敗。[`reconcile`] はそのまま返す。
    type Error;
    /// 全行を一括で取り除く。
    fn remove_all(&mut self) -> Result<(), Self::Error>;
    /// 前回の `old` 番目の行を取り除く。
    fn remove(&mut self, old: usize) -> Result<(), Self::Error>;
    /// 今回の `run` 番目の行を未接続で作り、`anchor` の直前へ 1 回で挿入する（`None` は末尾）。
    ///
    /// 2 件以上は fragment 1 つにまとめ、1 件は fragment を作らず直接挿入する。
    fn insert_new_run(&mut self, run: Range<usize>, anchor: Option<Ref>)
        -> Result<(), Self::Error>;
    /// 前回の `old` 番目の行を `anchor` の直前へ移す（`None` は末尾）。
    fn move_before(&mut self, old: usize, anchor: Option<Ref>) -> Result<(), Self::Error>;
}

/// キー長の合計を飽和加算で求める。
///
/// 借用キーは同じバッファを指せるため、wasm32 では通常の加算が溢れて上限検査を迂回しうる。
/// 溢れた場合は `usize::MAX` になり、必ず上限超過として拒否される。
fn total_key_bytes(lens: impl IntoIterator<Item = usize>) -> usize {
    lens.into_iter().fold(0usize, usize::saturating_add)
}

/// 空でないキーが「長さ → バイト列」の順で厳密に増加していれば `true`（空列も `true`）。
///
/// 先頭は空文字と比べる。厳密な増加なら空キーも同じキーの 2 度目も現れないので、`true` は空キーなし・重複なしを意味する。
/// `false` は「この走査では決められない」だけを意味し、不正とは限らない。
fn is_strictly_increasing<K: AsRef<str>>(keys: &[K]) -> bool {
    let mut prev = "";
    keys.iter().all(|k| {
        let key = k.as_ref();
        let up = match prev.len().cmp(&key.len()) {
            Ordering::Less => true,
            Ordering::Equal => prev < key,
            Ordering::Greater => false,
        };
        prev = key;
        up
    })
}

/// 新しいキー列の件数・総バイト数・空キー・重複を検証する。
///
/// 上限 → 空キー → 重複キーの順で `Err` を返す。
/// 走査順で最初に該当した位置が対象で、同じ位置なら空キーが先。
/// 連番のように増加する列は 1 回の走査で合格にし、それ以外は整列して重複を探す（結果は同じ）。
pub(crate) fn validate_keys<K: AsRef<str>>(keys: &[K]) -> Result<(), KeyedListError> {
    if keys.len() > MAX_KEYED_LIST_ITEMS {
        return Err(KeyedListError::TooManyItems { count: keys.len() });
    }
    let total_bytes = total_key_bytes(keys.iter().map(|k| k.as_ref().len()));
    if total_bytes > MAX_KEYED_LIST_KEY_BYTES {
        return Err(KeyedListError::KeyBytesExceeded { total_bytes });
    }
    if is_strictly_increasing(keys) {
        return Ok(());
    }
    let empty = keys.iter().position(|k| k.as_ref().is_empty());
    let sorted: Vec<(&str, usize)> = keys
        .iter()
        .enumerate()
        .filter(|(_, k)| !k.as_ref().is_empty())
        .map(|(i, k)| (k.as_ref(), i))
        .collect();
    let sorted = sort_pairs(sorted);
    // 同じキーの最初と 2 番目の出現が隣り合う。`duplicate_index` が最小の組が最初の重複。
    let duplicate = sorted
        .windows(2)
        .filter_map(|w| match w {
            [(ka, first), (kb, second)] if ka == kb => Some((*first, *second)),
            _ => None,
        })
        .min_by_key(|&(_, second)| second);
    match (empty, duplicate) {
        (Some(index), Some((_, second))) if index <= second => {
            Err(KeyedListError::EmptyKey { index })
        }
        (_, Some((first_index, duplicate_index))) => Err(KeyedListError::DuplicateKey {
            first_index,
            duplicate_index,
        }),
        (Some(index), None) => Err(KeyedListError::EmptyKey { index }),
        (None, None) => Ok(()),
    }
}

fn same<K: AsRef<str>>(a: &str, b: &K) -> bool {
    a == b.as_ref()
}

/// `old` から `new` へ DOM 順を揃え、新位置ごとの旧位置（新規は `None`）を返す。
///
/// 前提: 両列とも [`validate_keys`] 済み（キーは一意）。
pub(crate) fn reconcile<H: Host, K: AsRef<str>>(
    host: &mut H,
    old: &KeyList,
    new: &[K],
) -> Result<Vec<Option<usize>>, H::Error> {
    if new.is_empty() {
        if !old.is_empty() {
            host.remove_all()?;
        }
        return Ok(Vec::new());
    }

    let start = old.iter().zip(new).take_while(|(a, b)| same(a, b)).count();
    let new_rest = new.get(start..).unwrap_or(&[]);
    let suffix = old
        .range_iter(start..old.len())
        .rev()
        .zip(new_rest.iter().rev())
        .take_while(|(a, b)| same(a, b))
        .count();
    let old_end = old.len().saturating_sub(suffix);
    let new_end = new.len().saturating_sub(suffix);

    let mut mapping: Vec<Option<usize>> = vec![None; new.len()];
    for (i, slot) in mapping.iter_mut().enumerate() {
        if i < start {
            *slot = Some(i);
        } else if i >= new_end {
            *slot = Some(old_end + (i - new_end));
        }
    }
    // 中間区間の末尾側の次行。なければ末尾へ接続する。
    let tail_anchor = (old_end < old.len()).then_some(Ref::Old(old_end));
    let old_mid = old.range_iter(start..old_end);
    let new_mid = new.get(start..new_end).unwrap_or(&[]);

    if old_end <= start {
        if !new_mid.is_empty() {
            host.insert_new_run(start..new_end, tail_anchor)?;
        }
        return Ok(mapping);
    }
    if new_mid.is_empty() {
        for j in start..old_end {
            host.remove(j)?;
        }
        return Ok(mapping);
    }

    if is_swap(old_mid.clone(), new_mid) {
        host.move_before(old_end - 1, Some(Ref::Old(start)))?;
        host.move_before(start, tail_anchor)?;
        for (i, slot) in mapping.iter_mut().enumerate() {
            if i == start {
                *slot = Some(old_end - 1);
            } else if i + 1 == new_end {
                *slot = Some(start);
            } else if i > start && i < new_end {
                *slot = Some(i);
            }
        }
        return Ok(mapping);
    }

    let index: Vec<(&str, usize)> = old_mid
        .enumerate()
        .map(|(k, key)| (key, start + k))
        .collect();
    let index = sort_pairs(index);
    let mut used = vec![false; old_end - start];
    let mut sources: Vec<Option<usize>> = Vec::with_capacity(new_mid.len());
    for key in new_mid {
        let key = key.as_ref();
        let found = index
            .binary_search_by(|entry| entry.0.cmp(key))
            .ok()
            .and_then(|pos| index.get(pos))
            .map(|entry| entry.1)
            .and_then(|j| {
                let flag = used.get_mut(j - start)?;
                if *flag {
                    None
                } else {
                    *flag = true;
                    Some(j)
                }
            });
        sources.push(found);
    }

    // 前回のキーが 1 つも残らないなら、行ごとの remove を避けて全置換にする。
    if start == 0 && suffix == 0 && sources.iter().all(Option::is_none) {
        host.remove_all()?;
        host.insert_new_run(0..new.len(), None)?;
        return Ok(mapping);
    }

    for (k, was_used) in used.iter().enumerate() {
        if !was_used {
            host.remove(start + k)?;
        }
    }

    let existing: Vec<usize> = sources.iter().flatten().copied().collect();
    let keep = lis_flags(&existing);
    let mut anchor = tail_anchor;
    let mut rank = existing.len();
    // 新しい列を末尾から走査する。新規行は連続区間ごとに、区間の直後の anchor へまとめて挿入する。
    let mut run_end: Option<usize> = None;
    for (k, source) in sources.iter().enumerate().rev() {
        let i = start + k;
        match source {
            None => {
                run_end.get_or_insert(i + 1);
            }
            Some(j) => {
                if let Some(end) = run_end.take() {
                    host.insert_new_run(i + 1..end, anchor)?;
                    anchor = Some(Ref::New(i + 1));
                }
                rank = rank.saturating_sub(1);
                // 判定できない場合は動かす側へ倒す。
                if !keep.get(rank).copied().unwrap_or(false) {
                    host.move_before(*j, anchor)?;
                }
                if let Some(slot) = mapping.get_mut(i) {
                    *slot = Some(*j);
                }
                anchor = Some(Ref::Old(*j));
            }
        }
    }
    if let Some(end) = run_end {
        host.insert_new_run(start..end, anchor)?;
    }
    Ok(mapping)
}

/// 中間区間が「両端の入れ替え + 内側は同順」なら `true`。
fn is_swap<K: AsRef<str>>(mut old_mid: crate::key_list::Iter<'_>, new_mid: &[K]) -> bool {
    let n = old_mid.len();
    if n < 2 || new_mid.len() != n {
        return false;
    }
    let (Some(of), Some(ol), Some(nf), Some(nl)) = (
        old_mid.next(),
        old_mid.next_back(),
        new_mid.first(),
        new_mid.last(),
    ) else {
        return false;
    };
    if !(same(of, nl) && same(ol, nf)) {
        return false;
    }
    let inner_new = new_mid.get(1..n - 1).unwrap_or(&[]);
    old_mid.zip(inner_new).all(|(a, b)| same(a, b))
}

/// 相異なる値の列に対する最長増加部分列。残す要素に `true` を立てる（O(n log n)）。
fn lis_flags(seq: &[usize]) -> Vec<bool> {
    let at = |i: usize| seq.get(i).copied().unwrap_or(usize::MAX);
    let mut tails: Vec<usize> = Vec::new();
    let mut prev: Vec<Option<usize>> = vec![None; seq.len()];
    for (i, &value) in seq.iter().enumerate() {
        let pos = tails.partition_point(|&t| at(t) < value);
        if let Some(p) = prev.get_mut(i) {
            *p = pos.checked_sub(1).and_then(|q| tails.get(q).copied());
        }
        match tails.get_mut(pos) {
            Some(t) => *t = i,
            None => tails.push(i),
        }
    }
    let mut flags = vec![false; seq.len()];
    let mut cur = tails.last().copied();
    while let Some(c) = cur {
        if let Some(f) = flags.get_mut(c) {
            *f = true;
        }
        cur = prev.get(c).copied().flatten();
    }
    flags
}

/// 下から併合する整列（キー、同じキーは位置の順）。
/// - 前提: 添字は一意（呼び出し元が位置を入れる）。このため `sort_unstable` と同じ列を返す
fn sort_pairs(mut src: Vec<(&str, usize)>) -> Vec<(&str, usize)> {
    let n = src.len();
    let mut dst = Vec::with_capacity(n);
    let mut w = 1;
    while w < n {
        dst.clear();
        for pair in src.chunks(w * 2) {
            let (mut a, mut b) = pair.split_at(w.min(pair.len()));
            while let (Some((x, at)), Some((y, bt))) = (a.split_first(), b.split_first()) {
                if y < x {
                    dst.push(*y);
                    b = bt;
                } else {
                    dst.push(*x);
                    a = at;
                }
            }
            dst.extend_from_slice(a);
            dst.extend_from_slice(b);
        }
        std::mem::swap(&mut src, &mut dst);
        w *= 2;
    }
    src
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        dom: Vec<Ref>,
        removes: usize,
        remove_alls: usize,
        runs: usize,
        created: usize,
        moves: usize,
        calls: usize,
    }

    impl Mock {
        fn pos(&self, r: Ref) -> Result<usize, ()> {
            self.dom.iter().position(|x| *x == r).ok_or(())
        }
    }

    impl Host for Mock {
        type Error = ();
        fn remove_all(&mut self) -> Result<(), ()> {
            self.calls += 1;
            self.dom.clear();
            self.remove_alls += 1;
            Ok(())
        }
        fn remove(&mut self, old: usize) -> Result<(), ()> {
            self.calls += 1;
            let at = self.pos(Ref::Old(old))?;
            self.dom.remove(at);
            self.removes += 1;
            Ok(())
        }
        fn insert_new_run(&mut self, run: Range<usize>, anchor: Option<Ref>) -> Result<(), ()> {
            self.calls += 1;
            assert!(!run.is_empty());
            let at = match anchor {
                Some(a) => self.pos(a)?,
                None => self.dom.len(),
            };
            for (at, i) in (at..).zip(run) {
                self.dom.insert(at, Ref::New(i));
                self.created += 1;
            }
            self.runs += 1;
            Ok(())
        }
        fn move_before(&mut self, old: usize, anchor: Option<Ref>) -> Result<(), ()> {
            self.calls += 1;
            let at = self.pos(Ref::Old(old))?;
            self.dom.remove(at);
            let at = match anchor {
                Some(a) => self.pos(a)?,
                None => self.dom.len(),
            };
            self.dom.insert(at, Ref::Old(old));
            self.moves += 1;
            Ok(())
        }
    }

    fn keys(v: &[u32]) -> Vec<String> {
        v.iter().map(|k| format!("k{k}")).collect()
    }

    fn run(old: &[u32], new: &[u32]) -> Mock {
        let (old, new) = (KeyList::from_keys(&keys(old)), keys(new));
        let mut mock = Mock {
            dom: (0..old.len()).map(Ref::Old).collect(),
            ..Mock::default()
        };
        let mapping = reconcile(&mut mock, &old, &new).unwrap();
        assert_eq!(mapping.len(), new.len());
        let expected: Vec<Ref> = mapping
            .iter()
            .enumerate()
            .map(|(i, m)| m.map_or(Ref::New(i), Ref::Old))
            .collect();
        assert_eq!(mock.dom, expected);
        for (i, m) in mapping.iter().enumerate() {
            if let Some(j) = m {
                assert_eq!(old.get(*j), Some(new[i].as_str()));
            }
        }
        mock
    }

    fn seq(n: u32) -> Vec<u32> {
        (0..n).collect()
    }

    #[test]
    fn empty_to_n_is_one_run() {
        let m = run(&[], &seq(1000));
        assert_eq!((m.runs, m.created, m.moves, m.removes), (1, 1000, 0, 0));
    }

    #[test]
    fn n_to_empty_is_one_remove_all() {
        let m = run(&seq(1000), &[]);
        assert_eq!((m.remove_alls, m.removes, m.calls), (1, 0, 1));
    }

    #[test]
    fn same_order_has_no_ops() {
        assert_eq!(run(&seq(1000), &seq(1000)).calls, 0);
        assert_eq!(run(&[], &[]).calls, 0);
    }

    #[test]
    fn append_prepend_and_middle_insert_are_one_run() {
        let m = run(&seq(10), &seq(13));
        assert_eq!((m.runs, m.created, m.moves), (1, 3, 0));
        let new: Vec<u32> = (100..103).chain(0..10).collect();
        let m = run(&seq(10), &new);
        assert_eq!((m.runs, m.created, m.moves), (1, 3, 0));
        let new: Vec<u32> = (0..5).chain(100..102).chain(5..10).collect();
        let m = run(&seq(10), &new);
        assert_eq!((m.runs, m.created, m.moves), (1, 2, 0));
    }

    #[test]
    fn full_replace_is_remove_all_plus_one_run() {
        let new: Vec<u32> = (1000..1100).collect();
        let m = run(&seq(100), &new);
        assert_eq!((m.remove_alls, m.removes, m.runs, m.moves), (1, 0, 1, 0));
    }

    #[test]
    fn remove_one_moves_nothing() {
        let mut new = seq(1000);
        new.remove(1);
        let m = run(&seq(1000), &new);
        assert_eq!((m.removes, m.moves, m.runs, m.calls), (1, 0, 0, 1));
    }

    #[test]
    fn swap_is_two_moves() {
        let mut new = seq(1000);
        new.swap(1, 998);
        let m = run(&seq(1000), &new);
        assert_eq!((m.moves, m.removes, m.runs), (2, 0, 0));
        let mut new = seq(5);
        new.swap(0, 4);
        assert_eq!(run(&seq(5), &new).moves, 2);
        assert_eq!(run(&[1, 2], &[2, 1]).moves, 2);
    }

    #[test]
    fn reverse_moves_n_minus_one() {
        let new: Vec<u32> = (0..100).rev().collect();
        assert_eq!(run(&seq(100), &new).moves, 99);
    }

    #[test]
    fn mixed_new_runs_split_by_kept_rows() {
        let new = vec![3, 200, 1, 7, 201, 202, 0, 9, 8];
        let m = run(&seq(10), &new);
        assert_eq!(m.runs, 2);
        assert_eq!(m.created, 3);
    }

    fn lis_len(v: &[usize]) -> usize {
        let mut best = vec![1usize; v.len()];
        for i in 0..v.len() {
            for j in 0..i {
                if v[j] < v[i] {
                    best[i] = best[i].max(best[j] + 1);
                }
            }
        }
        best.into_iter().max().unwrap_or(0)
    }

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
    }

    #[test]
    fn random_transitions_keep_order_and_bound_ops() {
        let mut rng = Rng(0x2545_f491_4f6c_dd1d);
        for case in 0..600 {
            let n = (rng.next() % 40) as usize;
            let old = seq(n as u32);
            let mut new: Vec<u32> = old
                .iter()
                .copied()
                .filter(|_| !rng.next().is_multiple_of(7))
                .collect();
            for i in (1..new.len()).rev() {
                if rng.next().is_multiple_of(3) {
                    let k = (rng.next() % (i as u64 + 1)) as usize;
                    new.swap(i, k);
                }
            }
            for extra in 0..(rng.next() % 5) as u32 {
                let at = (rng.next() % (new.len() as u64 + 1)) as usize;
                new.insert(at, 1000 + extra);
            }
            let m = run(&old, &new);
            let existing: Vec<usize> = new
                .iter()
                .filter(|k| **k < 1000)
                .map(|k| *k as usize)
                .collect();
            // 全置換・swap 経路を除く一般経路の上限。swap は 2 回なので +1 の余裕を持つ。
            let bound = existing.len() - lis_len(&existing) + 1;
            assert!(
                m.moves <= bound,
                "case {case}: moves {} for {new:?}",
                m.moves
            );
            // 新規行の挿入回数は連続区間の数以下（全体が 1 回の高速経路を含む）。
            let mut runs = 0;
            let mut prev_new = false;
            for k in &new {
                let is_new = *k >= 1000;
                if is_new && !prev_new {
                    runs += 1;
                }
                prev_new = is_new;
            }
            assert!(
                m.runs <= runs.max(1),
                "case {case}: runs {} > {runs}",
                m.runs
            );
        }
    }

    /// 検証順の仕様（上限 → 走査順で最初の空キー・重複キー）をそのまま書いた参照実装。
    fn oracle(ks: &[String]) -> Result<(), KeyedListError> {
        if ks.len() > MAX_KEYED_LIST_ITEMS {
            return Err(KeyedListError::TooManyItems { count: ks.len() });
        }
        let total: usize = ks.iter().map(String::len).sum();
        if total > MAX_KEYED_LIST_KEY_BYTES {
            return Err(KeyedListError::KeyBytesExceeded { total_bytes: total });
        }
        let mut seen = std::collections::HashMap::new();
        for (index, k) in ks.iter().enumerate() {
            if k.is_empty() {
                return Err(KeyedListError::EmptyKey { index });
            }
            if let Some(&first_index) = seen.get(k.as_str()) {
                return Err(KeyedListError::DuplicateKey {
                    first_index,
                    duplicate_index: index,
                });
            }
            seen.insert(k.as_str(), index);
        }
        Ok(())
    }

    #[test]
    fn validate_matches_reference_order() {
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
        for _ in 0..1000 {
            let n = (rng.next() % 12) as usize;
            let ks: Vec<String> = (0..n)
                .map(|_| match rng.next() % 6 {
                    0 => String::new(),
                    v => format!("k{}", v + rng.next() % 3),
                })
                .collect();
            assert_eq!(validate_keys(&ks), oracle(&ks), "{ks:?}");
        }
    }

    /// 近道を持たない検証（整列だけで判定する版）。近道を足しても結果が変わらないことの比較相手。
    fn sorted_only(keys: &[String]) -> Result<(), KeyedListError> {
        if keys.len() > MAX_KEYED_LIST_ITEMS {
            return Err(KeyedListError::TooManyItems { count: keys.len() });
        }
        let total_bytes = total_key_bytes(keys.iter().map(String::len));
        if total_bytes > MAX_KEYED_LIST_KEY_BYTES {
            return Err(KeyedListError::KeyBytesExceeded { total_bytes });
        }
        let empty = keys.iter().position(String::is_empty);
        let mut sorted: Vec<(&str, usize)> = keys
            .iter()
            .enumerate()
            .filter(|(_, k)| !k.is_empty())
            .map(|(i, k)| (k.as_str(), i))
            .collect();
        sorted.sort_unstable();
        let duplicate = sorted
            .windows(2)
            .filter(|w| w[0].0 == w[1].0)
            .map(|w| (w[0].1, w[1].1))
            .min_by_key(|&(_, second)| second);
        match (empty, duplicate) {
            (Some(index), Some((_, second))) if index <= second => {
                Err(KeyedListError::EmptyKey { index })
            }
            (_, Some((first_index, duplicate_index))) => Err(KeyedListError::DuplicateKey {
                first_index,
                duplicate_index,
            }),
            (Some(index), None) => Err(KeyedListError::EmptyKey { index }),
            (None, None) => Ok(()),
        }
    }

    fn owned(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    /// 検証・整列だけの版・仕様の参照実装が同じ結果になることを確かめ、その結果を返す。
    fn check(ks: &[String]) -> Result<(), KeyedListError> {
        let got = validate_keys(ks);
        assert_eq!(got, sorted_only(ks), "{ks:?}");
        assert_eq!(got, oracle(ks), "{ks:?}");
        got
    }

    #[test]
    fn increasing_keys_take_the_shortcut() {
        let seq: Vec<String> = (0..1000).map(|i| i.to_string()).collect();
        assert!(is_strictly_increasing(&seq));
        assert_eq!(check(&seq), Ok(()));
        for ks in [
            &[][..],
            &["a"],
            &["9", "10"],
            &["b", "aa", "ab", "aaa"],
            &["z", "é", "日", "\u{1F600}"],
        ] {
            assert!(is_strictly_increasing(&owned(ks)), "{ks:?}");
            assert_eq!(check(&owned(ks)), Ok(()), "{ks:?}");
        }
    }

    #[test]
    fn keys_off_the_shortcut_keep_the_sorted_result() {
        let dup = |first_index, duplicate_index| {
            Err(KeyedListError::DuplicateKey {
                first_index,
                duplicate_index,
            })
        };
        let empty = |index| Err(KeyedListError::EmptyKey { index });
        for (ks, want) in [
            // 重複: 隣接・離れた位置・末尾・3 回。
            (&["1", "2", "2", "3"][..], dup(1, 2)),
            (&["1", "2", "3", "10", "2"], dup(1, 4)),
            (&["1", "1"], dup(0, 1)),
            (&["5", "5", "5"], dup(0, 1)),
            // 2 組ある重複は、2 つ目の出現が早い組。
            (&["a", "b", "b", "a"], dup(1, 2)),
            // 空キー: 先頭・途中・末尾・空キーだけ・空キーどうし。
            (&["", "1", "2"], empty(0)),
            (&["1", "", "2"], empty(1)),
            (&["1", "2", ""], empty(2)),
            (&[""], empty(0)),
            (&["", ""], empty(0)),
            // 空キーと重複は、先に該当した方。
            (&["1", "1", ""], dup(0, 1)),
            (&["1", "", "1"], empty(1)),
            // 重複なしで増加していない列: 逆順・長さだけ減る・同じ長さで減る。
            (&["3", "2", "1"], Ok(())),
            (&["aaa", "aa", "a"], Ok(())),
            (&["10", "9"], Ok(())),
            (&["ab", "aa"], Ok(())),
        ] {
            let ks = owned(ks);
            assert!(!is_strictly_increasing(&ks), "{ks:?}");
            assert_eq!(check(&ks), want, "{ks:?}");
        }
        // 長さだけ違うキーの増加と逆順。
        let mut lens: Vec<String> = (1..200).map(|n| "a".repeat(n)).collect();
        assert!(is_strictly_increasing(&lens));
        assert_eq!(check(&lens), Ok(()));
        lens.reverse();
        assert!(!is_strictly_increasing(&lens));
        assert_eq!(check(&lens), Ok(()));
    }

    #[test]
    fn limits_come_before_the_shortcut() {
        // どちらも厳密に増加する列だが、上限の検査が先に落とす。
        let many: Vec<String> = (0..MAX_KEYED_LIST_ITEMS + 1)
            .map(|i| i.to_string())
            .collect();
        assert!(is_strictly_increasing(&many));
        assert_eq!(
            check(&many),
            Err(KeyedListError::TooManyItems { count: many.len() })
        );
        assert_eq!(check(&many[..MAX_KEYED_LIST_ITEMS]), Ok(()));
        let half = MAX_KEYED_LIST_KEY_BYTES / 2;
        let exact = vec![
            "x".repeat(half),
            "y".repeat(MAX_KEYED_LIST_KEY_BYTES - half),
        ];
        assert_eq!(validate_keys(&exact), Ok(()));
        let over = vec![
            "x".repeat(half),
            "y".repeat(MAX_KEYED_LIST_KEY_BYTES - half + 1),
        ];
        assert!(is_strictly_increasing(&over));
        assert_eq!(
            validate_keys(&over),
            Err(KeyedListError::KeyBytesExceeded {
                total_bytes: MAX_KEYED_LIST_KEY_BYTES + 1
            })
        );
    }

    #[test]
    fn random_sequences_match_the_sorted_only_validation() {
        let mut rng = Rng(0xd1b5_4a32_d192_ed03);
        let mut at = |n: usize| (rng.next() % n.max(1) as u64) as usize;
        let (mut fast, mut slow, mut failed) = (0, 0, 0);
        for case in 0..20_000 {
            // 増加列を作り、0〜2 か所だけ崩す。
            let start = at(120);
            let mut ks: Vec<String> = (start..start + at(24))
                .map(|i| match case % 3 {
                    0 => i.to_string(),
                    1 => format!("日{i}"),
                    _ => "k".repeat(i % 40 + 1),
                })
                .collect();
            for _ in 0..at(3) {
                let (i, j) = (at(ks.len()), at(ks.len()));
                match at(6) {
                    _ if ks.is_empty() => {}
                    0 => ks.swap(i, j),
                    1 => ks[i] = String::new(),
                    2 => ks[i] = ks[j].clone(),
                    3 => ks.insert(i, ks[j].clone()),
                    4 => ks.reverse(),
                    _ => ks[i].push('0'),
                }
            }
            let result = check(&ks);
            if is_strictly_increasing(&ks) {
                assert_eq!(result, Ok(()), "{ks:?}");
                fast += 1;
            } else {
                slow += 1;
            }
            failed += usize::from(result.is_err());
        }
        // 近道・整列・失敗のどれも十分な回数を通っていること。
        assert!(
            fast > 1000 && slow > 1000 && failed > 1000,
            "{fast} {slow} {failed}"
        );
    }

    #[test]
    fn validate_limits_match_reference() {
        let many: Vec<String> = (0..MAX_KEYED_LIST_ITEMS + 1)
            .map(|i| format!("k{i}"))
            .collect();
        assert_eq!(validate_keys(&many), oracle(&many));
        assert!(matches!(
            validate_keys(&many),
            Err(KeyedListError::TooManyItems { .. })
        ));
        let big = vec!["x".repeat(MAX_KEYED_LIST_KEY_BYTES + 1)];
        assert_eq!(validate_keys(&big), oracle(&big));
        assert!(matches!(
            validate_keys(&big),
            Err(KeyedListError::KeyBytesExceeded { .. })
        ));
    }

    #[test]
    fn total_key_bytes_saturates_instead_of_wrapping() {
        // wasm32 では 1 MiB のキーを MAX_KEYED_LIST_ITEMS 件並べた合計が 2^32 で 0 に折り返す。
        // 折り返さず usize::MAX に留まり、上限超過として拒否されること。
        assert_eq!(total_key_bytes([usize::MAX, 1]), usize::MAX);
        assert_eq!(
            total_key_bytes([usize::MAX / 2 + 1, usize::MAX / 2 + 1]),
            usize::MAX
        );
        assert!(total_key_bytes([usize::MAX, 1]) > MAX_KEYED_LIST_KEY_BYTES);
        let one_mib = 1usize << 20;
        let total = total_key_bytes(std::iter::repeat_n(one_mib, MAX_KEYED_LIST_ITEMS));
        assert!(total > MAX_KEYED_LIST_KEY_BYTES);
        assert_eq!(total_key_bytes([0usize; 0]), 0);
        assert_eq!(total_key_bytes([3, 4]), 7);
    }

    /// host への呼び出しを順に記録するだけのホスト。
    #[derive(Debug, PartialEq)]
    enum Call {
        RemoveAll,
        Remove(usize),
        Insert(Range<usize>, Option<Ref>),
        Move(usize, Option<Ref>),
    }

    #[derive(Default)]
    struct Recorder(Vec<Call>);

    impl Host for Recorder {
        type Error = ();
        fn remove_all(&mut self) -> Result<(), ()> {
            self.0.push(Call::RemoveAll);
            Ok(())
        }
        fn remove(&mut self, old: usize) -> Result<(), ()> {
            self.0.push(Call::Remove(old));
            Ok(())
        }
        fn insert_new_run(&mut self, run: Range<usize>, anchor: Option<Ref>) -> Result<(), ()> {
            self.0.push(Call::Insert(run, anchor));
            Ok(())
        }
        fn move_before(&mut self, old: usize, anchor: Option<Ref>) -> Result<(), ()> {
            self.0.push(Call::Move(old, anchor));
            Ok(())
        }
    }

    /// 前回が空のとき、host 呼び出しの列と戻り値を固定する（今回が空・1 件・複数）。
    #[test]
    fn empty_old_issues_one_insert_at_the_end() {
        let record = |new: &[&str]| {
            let new = owned(new);
            let mut host = Recorder::default();
            let mapping = reconcile(&mut host, &KeyList::default(), &new).unwrap();
            (host.0, mapping)
        };
        assert_eq!(record(&[]), (vec![], vec![]));
        assert_eq!(record(&["a"]), (vec![Call::Insert(0..1, None)], vec![None]));
        assert_eq!(
            record(&["a", "b", "c"]),
            (vec![Call::Insert(0..3, None)], vec![None, None, None])
        );
        let many: Vec<String> = (0..1000).map(|i| format!("k{i}")).collect();
        let mut host = Recorder::default();
        let mapping = reconcile(&mut host, &KeyList::default(), &many).unwrap();
        assert_eq!(host.0, vec![Call::Insert(0..1000, None)]);
        assert_eq!(mapping, vec![None; 1000]);
    }

    /// 乱数・併合幅の境界・整列済み・逆順・重複・空キーで、`sort_pairs` が `sort_unstable` と一致する。
    #[test]
    fn sort_pairs_matches_sort_unstable() {
        fn check_pairs(keys: &[&str]) {
            let pairs: Vec<(&str, usize)> = keys.iter().enumerate().map(|(i, k)| (*k, i)).collect();
            let mut expected = pairs.clone();
            expected.sort_unstable();
            assert_eq!(sort_pairs(pairs), expected, "{keys:?}");
        }
        check_pairs(&[]);
        check_pairs(&["a"]);
        check_pairs(&["a", "b"]);
        check_pairs(&["b", "a"]);
        check_pairs(&["a", "a"]);
        check_pairs(&["c", "a", "b"]);
        check_pairs(&["b", "a", "b", "a", "b"]);
        check_pairs(&["", "b", "", "a", ""]);
        check_pairs(&["日", "a", "日本", "", "日"]);

        // 整列済み・逆順・全件同じキーを、併合幅の境界（2 の冪の前後）の件数で調べる。
        let pool: Vec<String> = (0..1100).map(|i| format!("k{i:04}")).collect();
        for n in [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 15, 16, 17, 31, 32, 33, 1000] {
            let up: Vec<&str> = pool.iter().take(n).map(String::as_str).collect();
            let down: Vec<&str> = up.iter().rev().copied().collect();
            let same: Vec<&str> = vec!["x"; n];
            check_pairs(&up);
            check_pairs(&down);
            check_pairs(&same);
        }

        // 固定シードの乱数。キーの種類を少なくして重複を多く含め、空キーも混ぜる。
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
        for case in 0..3000 {
            let n = (rng.next() % 70) as usize;
            let kinds = 1 + (rng.next() % 40) as usize;
            let owned_keys: Vec<String> = (0..n)
                .map(|_| match rng.next() % 10 {
                    0 => String::new(),
                    _ => format!("{}", rng.next() as usize % kinds),
                })
                .collect();
            let keys: Vec<&str> = owned_keys.iter().map(String::as_str).collect();
            let pairs: Vec<(&str, usize)> = keys.iter().enumerate().map(|(i, k)| (*k, i)).collect();
            let mut expected = pairs.clone();
            expected.sort_unstable();
            assert_eq!(sort_pairs(pairs), expected, "case {case}: {keys:?}");
        }

        // 2 の冪から外れた大きな件数と、上限件数の整列済み・逆順・同一キー。
        for n in [1025, 1500, 4097] {
            let owned_keys: Vec<String> = (0..n).map(|_| format!("{}", rng.next() % 997)).collect();
            check_pairs(&owned_keys.iter().map(String::as_str).collect::<Vec<_>>());
        }
        let big: Vec<String> = (0..MAX_KEYED_LIST_ITEMS)
            .map(|i| format!("{i:05}"))
            .collect();
        let up: Vec<&str> = big.iter().map(String::as_str).collect();
        check_pairs(&up);
        check_pairs(&up.iter().rev().copied().collect::<Vec<_>>());
        check_pairs(&vec!["x"; MAX_KEYED_LIST_ITEMS]);
    }
}
