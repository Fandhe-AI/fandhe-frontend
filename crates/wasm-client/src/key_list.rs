//! キー列を 1 本の連続バッファと終端オフセットの列で持つ [`KeyList`]。
//!
//! キー 1 個ごとの確保をやめ、確保・解放を非空のとき 2 回に固定する。
//! 取り出しは `str::get` / `slice::get` だけで、境界が不整合なら `None`（fail-closed）。`unsafe` は使わない。

use std::iter::FusedIterator;
use std::ops::Range;

/// `TemplateList` が持つキー列（読み取り専用）。
///
/// キー i は連続バッファの `ends[i-1]..ends[i]`（先頭は `0..ends[0]`）。
#[derive(Clone, Default, PartialEq, Eq)]
pub struct KeyList {
    bytes: String,
    ends: Vec<usize>,
}

impl KeyList {
    /// 検証済みのキー列から作る。容量は総バイト数と件数にちょうど合わせ、再確保しない。
    pub(crate) fn from_keys<K: AsRef<str>>(keys: &[K]) -> Self {
        if keys.is_empty() {
            return Self::default();
        }
        let total = keys
            .iter()
            .fold(0usize, |acc, k| acc.saturating_add(k.as_ref().len()));
        let mut bytes = String::with_capacity(total);
        let mut ends = Vec::with_capacity(keys.len());
        for k in keys {
            bytes.push_str(k.as_ref());
            ends.push(bytes.len());
        }
        Self { bytes, ends }
    }

    /// 件数が同じで、全要素が `keys` と一致するか。
    pub(crate) fn eq_keys<K: AsRef<str>>(&self, keys: &[K]) -> bool {
        self.len() == keys.len() && self.iter().zip(keys).all(|(a, b)| a == b.as_ref())
    }

    /// 全キーを捨てる（容量は保持する）。
    pub(crate) fn clear(&mut self) {
        self.bytes.clear();
        self.ends.clear();
    }

    /// `range` の区間を走査する。範囲外は空へ丸める。
    pub(crate) fn range_iter(&self, range: Range<usize>) -> Iter<'_> {
        let end = range.end.min(self.ends.len());
        let start = range.start.min(end);
        Iter {
            list: self,
            front: start,
            back: end,
        }
    }

    /// キー数。
    pub fn len(&self) -> usize {
        self.ends.len()
    }

    /// キーが 1 つもないか。
    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }

    /// `index` 番目のキー。範囲外・境界の不整合は `None`。
    pub fn get(&self, index: usize) -> Option<&str> {
        let end = *self.ends.get(index)?;
        let start = match index.checked_sub(1) {
            Some(prev) => *self.ends.get(prev)?,
            None => 0,
        };
        self.bytes.get(start..end)
    }

    /// 先頭から順にキーを返す。
    pub fn iter(&self) -> Iter<'_> {
        self.range_iter(0..self.ends.len())
    }

    /// 所有する `Vec<String>` へ複製する。
    pub fn to_vec(&self) -> Vec<String> {
        self.iter().map(str::to_owned).collect()
    }
}

impl std::fmt::Debug for KeyList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl<S: AsRef<str>> PartialEq<[S]> for KeyList {
    fn eq(&self, other: &[S]) -> bool {
        self.eq_keys(other)
    }
}

impl<'a> IntoIterator for &'a KeyList {
    type Item = &'a str;
    type IntoIter = Iter<'a>;
    fn into_iter(self) -> Iter<'a> {
        self.iter()
    }
}

/// [`KeyList`] の走査。正逆どちらからも進める。
#[derive(Clone)]
pub struct Iter<'a> {
    list: &'a KeyList,
    front: usize,
    back: usize,
}

impl<'a> Iterator for Iter<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<&'a str> {
        if self.front >= self.back {
            return None;
        }
        let item = self.list.get(self.front);
        self.front += 1;
        item
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = self.back.saturating_sub(self.front);
        (n, Some(n))
    }
}

impl DoubleEndedIterator for Iter<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.front >= self.back {
            return None;
        }
        self.back -= 1;
        self.list.get(self.back)
    }
}

impl ExactSizeIterator for Iter<'_> {}
impl FusedIterator for Iter<'_> {}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(v: &[&str]) -> KeyList {
        KeyList::from_keys(v)
    }

    #[test]
    fn empty_has_no_allocation() {
        let l = list(&[]);
        assert!(l.is_empty());
        assert_eq!(l.len(), 0);
        assert_eq!(l.bytes.capacity(), 0);
        assert_eq!(l.ends.capacity(), 0);
        assert_eq!(l.get(0), None);
        assert_eq!(l.iter().count(), 0);
    }

    #[test]
    fn single_and_many() {
        assert_eq!(list(&["a"]).get(0), Some("a"));
        let l = list(&["k1", "k22", "k333"]);
        assert_eq!(l.len(), 3);
        assert_eq!(l.get(0), Some("k1"));
        assert_eq!(l.get(1), Some("k22"));
        assert_eq!(l.get(2), Some("k333"));
        assert_eq!(l.get(3), None);
        assert_eq!(l.to_vec(), vec!["k1", "k22", "k333"]);
    }

    #[test]
    fn multibyte_keys() {
        let l = list(&["日本語", "🎉", "é"]);
        assert_eq!(l.get(0), Some("日本語"));
        assert_eq!(l.get(1), Some("🎉"));
        assert_eq!(l.get(2), Some("é"));
        assert_eq!(
            l.iter().rev().collect::<Vec<_>>(),
            vec!["é", "🎉", "日本語"]
        );
    }

    #[test]
    fn capacity_is_exact() {
        let l = list(&["ab", "cde", "f"]);
        assert_eq!(l.bytes.capacity(), 6);
        assert_eq!(l.ends.capacity(), 3);
    }

    #[test]
    fn iter_both_ends_and_len() {
        let l = list(&["a", "b", "c", "d"]);
        let mut it = l.iter();
        assert_eq!(it.len(), 4);
        assert_eq!(it.next(), Some("a"));
        assert_eq!(it.next_back(), Some("d"));
        assert_eq!(it.len(), 2);
        assert_eq!(it.next(), Some("b"));
        assert_eq!(it.next_back(), Some("c"));
        assert_eq!(it.next(), None);
        assert_eq!(it.next_back(), None);
    }

    #[test]
    fn range_iter_clamps() {
        let l = list(&["a", "b", "c"]);
        assert_eq!(l.range_iter(1..3).collect::<Vec<_>>(), vec!["b", "c"]);
        assert_eq!(l.range_iter(2..99).collect::<Vec<_>>(), vec!["c"]);
        assert_eq!(l.range_iter(5..9).count(), 0);
        let reversed = Range { start: 2, end: 1 };
        assert_eq!(l.range_iter(reversed).count(), 0);
    }

    #[test]
    fn eq_and_clear() {
        let mut l = list(&["a", "b"]);
        assert!(l.eq_keys(&["a", "b"]));
        assert!(!l.eq_keys(&["a", "c"]));
        assert!(!l.eq_keys(&["a"]));
        assert!(l == ["a", "b"][..]);
        assert_eq!(l.clone(), l);
        l.clear();
        assert!(l.is_empty());
        assert_eq!(l, KeyList::default());
    }
}
