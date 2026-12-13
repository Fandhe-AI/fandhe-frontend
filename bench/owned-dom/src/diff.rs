//! 前回キー列だけで DOM 順を揃える keyed 差分（純 Rust・DOM 非依存）。
//!
//! 前提: 各キー列の中でキーは一意。DOM を読み戻さず、移動の anchor は次行のハンドルで決める。
//! キー → 旧位置の引き当ては整列済み `Vec` + 二分探索で行い、`HashMap` を payload へ入れない。
//! 添字アクセスはすべて区間境界（`start..old_end` 等）の内側に閉じており、キー一意の前提を
//! 破る入力でも panic しない（重複キーは後続側が新規作成になるだけ）。

/// ホストが保持する行の指し先。`Old(j)` は前回の j 番目、`New(i)` は今回の i 番目に作った行。
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(test, derive(Debug))]
pub enum Ref {
    /// 前回の列の位置。
    Old(usize),
    /// 今回の列の位置（今回作った行）。
    New(usize),
}

/// DOM 操作の抽象。`create` は未接続の行を作るだけで、接続は `insert_before` が担う。
pub trait Host {
    /// DOM 操作の失敗。`reconcile` はそのまま呼び出し元へ返す。
    type Error;
    /// 全行を一括で取り除く。
    fn remove_all(&mut self) -> Result<(), Self::Error>;
    /// 前回の `old` 番目の行を取り除く。
    fn remove(&mut self, old: usize) -> Result<(), Self::Error>;
    /// 今回の `new` 番目の行を未接続で作る。
    fn create(&mut self, new: usize) -> Result<(), Self::Error>;
    /// 0..count 番目の行を作り、末尾へ順にまとめて接続する（空の状態からの一括作成）。
    fn create_all(&mut self, count: usize) -> Result<(), Self::Error>;
    /// `node` を `anchor` の直前へ置く（`None` は末尾）。接続済みなら移動になる。
    fn insert_before(&mut self, node: Ref, anchor: Option<Ref>) -> Result<(), Self::Error>;
}

/// `old` から `new` へ DOM 順を揃え、新位置ごとの旧位置（新規は `None`）を返す。
pub fn reconcile<H: Host>(
    host: &mut H,
    old: &[u32],
    new: &[u32],
) -> Result<Vec<Option<usize>>, H::Error> {
    if new.is_empty() {
        if !old.is_empty() {
            host.remove_all()?;
        }
        return Ok(Vec::new());
    }
    if old.is_empty() {
        host.create_all(new.len())?;
        return Ok(vec![None; new.len()]);
    }

    let start = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let suffix = old[start..]
        .iter()
        .rev()
        .zip(new[start..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let (old_end, new_end) = (old.len() - suffix, new.len() - suffix);

    let mut mapping: Vec<Option<usize>> = vec![None; new.len()];
    for (i, slot) in mapping.iter_mut().enumerate().take(start) {
        *slot = Some(i);
    }
    for k in 0..(new.len() - new_end) {
        mapping[new_end + k] = Some(old_end + k);
    }
    // 中間区間の末尾側の次行。なければ末尾接続。
    let tail_anchor = (old_end < old.len()).then_some(Ref::Old(old_end));

    if start == old_end {
        for i in start..new_end {
            host.create(i)?;
            host.insert_before(Ref::New(i), tail_anchor)?;
        }
        return Ok(mapping);
    }
    if start == new_end {
        for j in start..old_end {
            host.remove(j)?;
        }
        return Ok(mapping);
    }

    let swap = old_end - start == new_end - start
        && old_end - start >= 2
        && old[start] == new[new_end - 1]
        && old[old_end - 1] == new[start]
        && old[start + 1..old_end - 1] == new[start + 1..new_end - 1];
    if swap {
        host.insert_before(Ref::Old(old_end - 1), Some(Ref::Old(start)))?;
        host.insert_before(Ref::Old(start), tail_anchor)?;
        mapping[start] = Some(old_end - 1);
        mapping[new_end - 1] = Some(start);
        for (k, slot) in mapping
            .iter_mut()
            .enumerate()
            .take(new_end - 1)
            .skip(start + 1)
        {
            *slot = Some(k);
        }
        return Ok(mapping);
    }

    let mut index: Vec<(u32, usize)> = old[start..old_end]
        .iter()
        .enumerate()
        .map(|(k, &key)| (key, start + k))
        .collect();
    index.sort_unstable();
    let mut used = vec![false; old_end - start];
    let mut sources: Vec<Option<usize>> = Vec::with_capacity(new_end - start);
    for key in &new[start..new_end] {
        let found = index
            .binary_search_by_key(key, |entry| entry.0)
            .ok()
            .map(|pos| index[pos].1)
            .filter(|&j| !std::mem::replace(&mut used[j - start], true));
        sources.push(found);
    }
    for (k, &was_used) in used.iter().enumerate() {
        if !was_used {
            host.remove(start + k)?;
        }
    }

    let existing: Vec<usize> = sources.iter().flatten().copied().collect();
    let keep = lis_flags(&existing);
    let mut anchor = tail_anchor;
    let mut rank = existing.len();
    for i in (start..new_end).rev() {
        let node = match sources[i - start] {
            Some(j) => {
                rank -= 1;
                if !keep[rank] {
                    host.insert_before(Ref::Old(j), anchor)?;
                }
                mapping[i] = Some(j);
                Ref::Old(j)
            }
            None => {
                host.create(i)?;
                host.insert_before(Ref::New(i), anchor)?;
                Ref::New(i)
            }
        };
        anchor = Some(node);
    }
    Ok(mapping)
}

/// 相異なる値の列に対する最長増加部分列。残す要素に `true` を立てる（O(n log n)）。
fn lis_flags(seq: &[usize]) -> Vec<bool> {
    let mut tails: Vec<usize> = Vec::new();
    let mut prev: Vec<Option<usize>> = vec![None; seq.len()];
    for (i, &value) in seq.iter().enumerate() {
        let pos = tails.partition_point(|&t| seq[t] < value);
        prev[i] = pos.checked_sub(1).map(|p| tails[p]);
        if pos == tails.len() {
            tails.push(i);
        } else {
            tails[pos] = i;
        }
    }
    let mut flags = vec![false; seq.len()];
    let mut cur = tails.last().copied();
    while let Some(c) = cur {
        flags[c] = true;
        cur = prev[c];
    }
    flags
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        dom: Vec<Ref>,
        removes: usize,
        remove_alls: usize,
        creates: usize,
        moves: usize,
        inserts: usize,
    }

    impl Host for Mock {
        type Error = ();
        fn remove_all(&mut self) -> Result<(), ()> {
            self.dom.clear();
            self.remove_alls += 1;
            Ok(())
        }
        fn remove(&mut self, old: usize) -> Result<(), ()> {
            let at = self
                .dom
                .iter()
                .position(|r| *r == Ref::Old(old))
                .ok_or(())?;
            self.dom.remove(at);
            self.removes += 1;
            Ok(())
        }
        fn create(&mut self, _new: usize) -> Result<(), ()> {
            self.creates += 1;
            Ok(())
        }
        fn create_all(&mut self, count: usize) -> Result<(), ()> {
            self.creates += count;
            self.dom.extend((0..count).map(Ref::New));
            Ok(())
        }
        fn insert_before(&mut self, node: Ref, anchor: Option<Ref>) -> Result<(), ()> {
            if let Some(at) = self.dom.iter().position(|r| *r == node) {
                self.dom.remove(at);
                self.moves += 1;
            }
            let at = match anchor {
                Some(a) => self.dom.iter().position(|r| *r == a).ok_or(())?,
                None => self.dom.len(),
            };
            self.dom.insert(at, node);
            self.inserts += 1;
            Ok(())
        }
    }

    fn run(old: &[u32], new: &[u32]) -> Mock {
        let mut mock = Mock {
            dom: (0..old.len()).map(Ref::Old).collect(),
            ..Mock::default()
        };
        let mapping = reconcile(&mut mock, old, new).unwrap();
        let expected: Vec<Ref> = mapping
            .iter()
            .enumerate()
            .map(|(i, m)| m.map_or(Ref::New(i), Ref::Old))
            .collect();
        assert_eq!(mock.dom, expected);
        for (i, m) in mapping.iter().enumerate() {
            if let Some(j) = m {
                assert_eq!(old[*j], new[i]);
            }
        }
        mock
    }

    fn seq(n: u32) -> Vec<u32> {
        (0..n).collect()
    }

    #[test]
    fn empty_to_n_creates_only() {
        let m = run(&[], &seq(1000));
        assert_eq!((m.creates, m.moves, m.removes), (1000, 0, 0));
    }

    #[test]
    fn n_to_empty_is_one_remove_all() {
        let m = run(&seq(1000), &[]);
        assert_eq!((m.remove_alls, m.removes, m.creates), (1, 0, 0));
    }

    #[test]
    fn same_order_has_no_ops() {
        let m = run(&seq(1000), &seq(1000));
        assert_eq!(
            (m.creates, m.inserts, m.removes, m.remove_alls),
            (0, 0, 0, 0)
        );
    }

    #[test]
    fn append_prepend_and_middle_insert() {
        let m = run(&seq(10), &seq(13));
        assert_eq!((m.creates, m.moves), (3, 0));
        let new: Vec<u32> = (100..103).chain(0..10).collect();
        let m = run(&seq(10), &new);
        assert_eq!((m.creates, m.moves), (3, 0));
        let new: Vec<u32> = (0..5).chain(100..102).chain(5..10).collect();
        let m = run(&seq(10), &new);
        assert_eq!((m.creates, m.moves), (2, 0));
    }

    #[test]
    fn remove_one_moves_nothing() {
        let mut new = seq(1000);
        new.remove(1);
        let m = run(&seq(1000), &new);
        assert_eq!((m.removes, m.inserts, m.creates), (1, 0, 0));
    }

    #[test]
    fn swap_is_two_inserts() {
        let mut new = seq(1000);
        new.swap(1, 998);
        let m = run(&seq(1000), &new);
        assert_eq!((m.inserts, m.removes, m.creates), (2, 0, 0));
        let mut new = seq(5);
        new.swap(0, 4);
        assert_eq!(run(&seq(5), &new).inserts, 2);
    }

    #[test]
    fn reverse_and_mixed() {
        let new: Vec<u32> = (0..100).rev().collect();
        let m = run(&seq(100), &new);
        assert_eq!(m.moves, 99);
        let new = vec![3, 200, 1, 7, 201, 0, 9, 8];
        run(&seq(10), &new);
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

    #[test]
    fn random_permutations_move_at_most_len_minus_lis_plus_one() {
        let mut state = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for case in 0..200 {
            let n = 3 + (next() % 40) as usize;
            let old = seq(n as u32);
            // 削除・挿入・並べ替えを混ぜた新列を作る。
            let mut new: Vec<u32> = old.iter().copied().filter(|_| next() % 7 != 0).collect();
            for i in (1..new.len()).rev() {
                if next() % 3 == 0 {
                    let k = (next() % (i as u64 + 1)) as usize;
                    new.swap(i, k);
                }
            }
            for extra in 0..(next() % 4) as u32 {
                let at = (next() % (new.len() as u64 + 1)) as usize;
                new.insert(at, 1000 + extra);
            }
            let m = run(&old, &new);
            let existing: Vec<usize> = new
                .iter()
                .filter(|k| **k < 1000)
                .map(|k| *k as usize)
                .collect();
            // +1 は隣接 2 行の swap 高速経路が 2 回動かす分（LIS 経路なら 1 回）。
            let general = m.moves <= existing.len() - lis_len(&existing) + 1;
            assert!(general, "case {case}: moves {} for {:?}", m.moves, new);
        }
    }
}
