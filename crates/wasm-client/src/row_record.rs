//! 一括作成する新規行の値の記録と、1 回の JS 呼び出しへ渡す形への変換（DOM 非依存）。
//!
//! 値は検証済みの [`BoundValue`] からだけ受け取り、Text 以外の束縛は拒否する。

use crate::template_slot::{find_slot, find_slot_at, needs_clear, needs_write, Span};
use fandhe_frontend_core::{BindKind, Binding, BoundValue};

/// 値を書かない束縛の終端の印。
pub(crate) const UNSET: u32 = u32::MAX;

/// 記録・変換の失敗。値を含めない。
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RecordError {
    UnknownBinding,
    KindMismatch,
    TooLarge,
    Mismatch,
}

impl RecordError {
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn message(&self) -> &'static str {
        match self {
            Self::UnknownBinding => "template: unknown binding",
            Self::KindMismatch => "template: binding kind mismatch",
            Self::TooLarge => "rows: too large",
            Self::Mismatch => "rows: record mismatch",
        }
    }
}

/// 文字列の中の位置（バイト・UTF-16）。
type Pos = (u32, u32);

/// 1 回の JS 呼び出しで渡す行の値。終端の列は行 × 束縛の順に並び、値を書かない束縛は [`UNSET`]。
#[derive(Default)]
pub(crate) struct Chunk {
    nb: usize,
    /// 書き終えた行数。
    rows: usize,
    /// 全行の値を文書順に連結した文字列。
    text: String,
    /// `text` の UTF-16 の長さ。
    units: u32,
    /// 各値の終端（UTF-16 単位、`text` の先頭から）。
    ends: Vec<u32>,
    /// 各値の終端（バイト、`text` の先頭から）。
    byte_ends: Vec<u32>,
    /// 書き終えた行の終端（バイト・UTF-16）。
    base: Pos,
}

/// 連続する新規行の値を、JS へ渡す形へ直接書く記録。
///
/// 書き込めるのは [`Self::set_at`]（検証済みの値）と [`Self::clear`] だけ。文書順に 1 回ずつ書く行は末尾へ
/// 足すだけで済み、順不同・書き直しの値だけ行の中を詰め直す。
pub(crate) struct RunRec {
    bindings: &'static [Binding],
    limit: usize,
    done: Vec<Chunk>,
    cur: Chunk,
}

/// 長さ・位置を終端の型へ直す。[`UNSET`] 以上は `Err`。
fn end_of(n: usize) -> Result<u32, RecordError> {
    u32::try_from(n)
        .ok()
        .filter(|n| *n < UNSET)
        .ok_or(RecordError::TooLarge)
}

/// UTF-16 の長さ。
fn units_of(v: &str) -> Result<u32, RecordError> {
    end_of(if v.is_ascii() {
        v.len()
    } else {
        v.encode_utf16().count()
    })
}

/// `end` を `old` ぶん縮めて `new` ぶん伸ばす。
fn shift(end: u32, old: u32, new: u32) -> Result<u32, RecordError> {
    end.checked_sub(old)
        .ok_or(RecordError::Mismatch)?
        .checked_add(new)
        .filter(|e| *e < UNSET)
        .ok_or(RecordError::TooLarge)
}

impl Chunk {
    /// 書きかけの行の `idx` 番目の値の範囲 `(始端, 終端)`。
    /// 書いていなければ、入るべき位置を指す空の範囲と `false`。
    fn range(&self, idx: usize) -> Result<(Pos, Pos, bool), RecordError> {
        let first = self.rows.saturating_mul(self.nb);
        let pair = |i: usize| Some((*self.byte_ends.get(i)?, *self.ends.get(i)?));
        let cell = first + idx;
        let start = (first..cell.min(self.ends.len()))
            .rev()
            .filter_map(pair)
            .find(|(b, _)| *b != UNSET)
            .unwrap_or(self.base);
        match pair(cell) {
            Some(end) if end.0 != UNSET => Ok((start, end, true)),
            _ => Ok((start, start, false)),
        }
    }

    /// 書きかけの行の `idx` 番目の値。書いていなければ `None`。
    fn value(&self, idx: usize) -> Result<Option<&str>, RecordError> {
        // 文書順に書く行では、次の値はまだ無い。
        if self.rows.saturating_mul(self.nb) + idx >= self.ends.len() {
            return Ok(None);
        }
        let (start, end, set) = self.range(idx)?;
        if !set {
            return Ok(None);
        }
        self.text
            .get(start.0 as usize..end.0 as usize)
            .map(Some)
            .ok_or(RecordError::Mismatch)
    }

    /// 書きかけの行の `idx` 番目へ `next` を書く。失敗したら記録を変えない。
    fn put(&mut self, idx: usize, next: &str) -> Result<(), RecordError> {
        let (bytes, units) = (end_of(next.len())?, units_of(next)?);
        let cell = self.rows.saturating_mul(self.nb) + idx;
        if cell >= self.ends.len() {
            let byte_end = shift(end_of(self.text.len())?, 0, bytes)?;
            let unit_end = shift(self.units, 0, units)?;
            self.ends.resize(cell, UNSET);
            self.byte_ends.resize(cell, UNSET);
            self.text.push_str(next);
            self.units = unit_end;
            self.ends.push(unit_end);
            self.byte_ends.push(byte_end);
            return Ok(());
        }
        let (start, end, _) = self.range(idx)?;
        let (old_bytes, old_units) = (end.0 - start.0, end.1 - start.1);
        // 全体の長さが収まれば、後ろの値の終端も収まる。
        shift(end_of(self.text.len())?, old_bytes, bytes)?;
        let total = shift(self.units, old_units, units)?;
        let span = start.0 as usize..end.0 as usize;
        if self.text.get(span.clone()).is_none() {
            return Err(RecordError::Mismatch);
        }
        self.text.replace_range(span, next);
        self.units = total;
        let later = |list: &mut Vec<u32>, at: u32, old: u32, new: u32| {
            for (i, e) in list.iter_mut().enumerate().skip(cell) {
                if i == cell {
                    *e = at + new;
                } else if *e != UNSET {
                    *e = *e - old + new;
                }
            }
        };
        later(&mut self.byte_ends, start.0, old_bytes, bytes);
        later(&mut self.ends, start.1, old_units, units);
        Ok(())
    }

    /// 連結した文字列。
    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    /// 各値の終端（UTF-16 単位）。
    pub(crate) fn ends(&self) -> &[u32] {
        &self.ends
    }

    /// 行ごとの前回値。行の順。
    pub(crate) fn rows(&self) -> impl ExactSizeIterator<Item = RowPrev<'_>> {
        let mut base = 0;
        self.byte_ends
            .chunks_exact(self.nb.max(1))
            .map(move |ends| {
                let start = base;
                base = ends
                    .iter()
                    .rev()
                    .find(|e| **e != UNSET)
                    .copied()
                    .unwrap_or(start);
                RowPrev {
                    text: self.text.get(start as usize..base as usize),
                    start,
                    ends,
                }
            })
    }
}

/// 1 行ぶんの前回値（[`Chunk`] の中を指す）。
pub(crate) struct RowPrev<'a> {
    text: Option<&'a str>,
    start: u32,
    ends: &'a [u32],
}

impl<'a> RowPrev<'a> {
    /// 空のバッファへ値を 1 つずつ足したときの伸び方（倍々・下限 8）で求めた容量。
    /// ちょうどの容量にすると、前回値が伸びる更新での再確保が増える。
    fn capacity(&self) -> usize {
        let mut cap = 0usize;
        for &end in self.ends.iter().filter(|e| **e != UNSET) {
            let need = end.saturating_sub(self.start) as usize;
            if need > cap {
                cap = need.max(cap.saturating_mul(2)).max(8);
            }
        }
        cap
    }

    /// 行の前回値（バッファと束縛ごとの範囲）として取り出す。範囲が合わなければ `Err`。
    pub(crate) fn into_prev(
        self,
    ) -> Result<(String, impl ExactSizeIterator<Item = Option<Span>> + 'a), RecordError> {
        let text = self.text.ok_or(RecordError::Mismatch)?;
        let mut buf = String::with_capacity(self.capacity());
        buf.push_str(text);
        let (base, mut from) = (self.start, self.start);
        let spans = self.ends.iter().map(move |&end| {
            (end != UNSET).then(|| {
                let span = Span::new(from - base, end - from);
                from = end;
                span
            })
        });
        Ok((buf, spans))
    }
}

impl RunRec {
    /// `rows` 行の記録を始める。1 つの塊は合計 `limit` バイト以下（1 行で超える行は 1 行だけ）にする。
    pub(crate) fn new(bindings: &'static [Binding], rows: usize, limit: usize) -> Self {
        let cells = rows.saturating_mul(bindings.len());
        Self {
            bindings,
            limit,
            done: Vec::new(),
            cur: Chunk {
                nb: bindings.len(),
                ends: Vec::with_capacity(cells),
                byte_ends: Vec::with_capacity(cells),
                ..Chunk::default()
            },
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn bindings(&self) -> &'static [Binding] {
        self.bindings
    }

    /// 検証済みの値を書きかけの行へ記録する。記録したら `true`、同値なら `false`。
    pub(crate) fn set_at(
        &mut self,
        index: usize,
        value: BoundValue<'_, '_>,
    ) -> Result<bool, RecordError> {
        let idx = find_slot_at(self.bindings, index, value.binding())
            .ok_or(RecordError::UnknownBinding)?;
        let kind = value.binding().kind();
        if kind != BindKind::Text {
            return Err(RecordError::KindMismatch);
        }
        if !needs_write(kind, self.cur.value(idx)?, value.as_str()) {
            return Ok(false);
        }
        self.cur.put(idx, value.as_str())?;
        Ok(true)
    }

    /// 書きかけの行のテキストを空にする。
    pub(crate) fn clear(&mut self, binding: &Binding) -> Result<(), RecordError> {
        let idx = find_slot(self.bindings, binding).ok_or(RecordError::UnknownBinding)?;
        if binding.kind() != BindKind::Text {
            return Err(RecordError::KindMismatch);
        }
        if needs_clear(binding.kind(), self.cur.value(idx)?) {
            self.cur.put(idx, "")?;
        }
        Ok(())
    }

    /// 書きかけの行を終える。この行で塊の上限を超えたら、この行から新しい塊にする。
    pub(crate) fn end_row(&mut self) -> Result<(), RecordError> {
        let cur = &mut self.cur;
        let first = cur.rows.saturating_mul(cur.nb);
        let full = first.saturating_add(cur.nb);
        cur.ends.resize(full, UNSET);
        cur.byte_ends.resize(full, UNSET);
        if cur.rows > 0 && cur.text.len() > self.limit {
            let (bytes, units) = cur.base;
            let at = bytes as usize;
            if !cur.text.is_char_boundary(at) {
                return Err(RecordError::Mismatch);
            }
            let rebase = |list: &mut Vec<u32>, base: u32| {
                let mut tail = list.split_off(first);
                for e in tail.iter_mut().filter(|e| **e != UNSET) {
                    *e -= base;
                }
                tail
            };
            let next = Chunk {
                nb: cur.nb,
                rows: 0,
                text: cur.text.split_off(at),
                units: cur.units - units,
                ends: rebase(&mut cur.ends, units),
                byte_ends: rebase(&mut cur.byte_ends, bytes),
                base: (0, 0),
            };
            cur.units = units;
            self.done.push(std::mem::replace(cur, next));
        }
        self.cur.rows += 1;
        self.cur.base = (end_of(self.cur.text.len())?, self.cur.units);
        Ok(())
    }

    /// 記録を塊の列として取り出す。書き終えていない行があれば `Err`。
    pub(crate) fn finish(mut self) -> Result<Vec<Chunk>, RecordError> {
        if self.cur.ends.len() != self.cur.rows.saturating_mul(self.cur.nb) {
            return Err(RecordError::Mismatch);
        }
        if self.cur.rows > 0 {
            self.done.push(self.cur);
        }
        Ok(self.done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template_slot::{read_prev, set_prev, PrevMismatch, SpanSlot};
    use fandhe_frontend_core::{template, Template};

    /// `next` を末尾へ足し、その範囲を返す。比較相手（`RefRec`）だけが使う。
    fn append_prev(buf: &mut String, next: &str) -> Result<Span, PrevMismatch> {
        let start = u32::try_from(buf.len()).map_err(|_| PrevMismatch)?;
        let len = u32::try_from(next.len()).map_err(|_| PrevMismatch)?;
        start.checked_add(len).ok_or(PrevMismatch)?;
        buf.push_str(next);
        Ok(Span::new(start, len))
    }

    /// 比較相手: 行ごとに記録してから連結する版。書き込めるのは [`Self::set_at`]（検証済みの値）と [`Self::clear`] だけ。
    struct RefRec {
        bindings: &'static [Binding],
        buf: String,
        spans: Vec<Option<Span>>,
    }

    impl RefRec {
        fn new(bindings: &'static [Binding]) -> Self {
            Self {
                bindings,
                buf: String::new(),
                spans: vec![None; bindings.len()],
            }
        }

        /// 記録したバイト数。
        fn byte_len(&self) -> usize {
            self.buf.len()
        }

        /// `idx` の値。書いていなければ `None`。
        fn value(&self, idx: usize) -> Result<Option<&str>, RecordError> {
            let span = *self.spans.get(idx).ok_or(RecordError::Mismatch)?;
            read_prev(&self.buf, span).map_err(|_| RecordError::Mismatch)
        }

        /// 書き直しでも末尾へ足す（前の値は参照されないまま `buf` に残る）。
        fn put(&mut self, idx: usize, next: &str) -> Result<(), RecordError> {
            let slot = self.spans.get_mut(idx).ok_or(RecordError::Mismatch)?;
            *slot = Some(append_prev(&mut self.buf, next).map_err(|_| RecordError::TooLarge)?);
            Ok(())
        }

        /// 検証済みの値を記録する。記録したら `true`、同値なら `false`。
        fn set_at(&mut self, index: usize, value: BoundValue<'_, '_>) -> Result<bool, RecordError> {
            let idx = find_slot_at(self.bindings, index, value.binding())
                .ok_or(RecordError::UnknownBinding)?;
            let kind = value.binding().kind();
            if kind != BindKind::Text {
                return Err(RecordError::KindMismatch);
            }
            if !needs_write(kind, self.value(idx)?, value.as_str()) {
                return Ok(false);
            }
            self.put(idx, value.as_str())?;
            Ok(true)
        }

        /// テキストを空にする。
        fn clear(&mut self, binding: &Binding) -> Result<(), RecordError> {
            let idx = find_slot(self.bindings, binding).ok_or(RecordError::UnknownBinding)?;
            if binding.kind() != BindKind::Text {
                return Err(RecordError::KindMismatch);
            }
            if needs_clear(binding.kind(), self.value(idx)?) {
                self.put(idx, "")?;
            }
            Ok(())
        }
    }

    /// `recs` の先頭から 1 回の呼び出しで渡す行数。合計が `limit` バイト以下になる範囲で、最低 1 行。
    fn chunk_len(recs: &[RefRec], limit: usize) -> usize {
        let mut bytes = 0usize;
        let fit = recs
            .iter()
            .take_while(|r| {
                bytes = bytes.saturating_add(r.byte_len());
                bytes <= limit
            })
            .count();
        fit.max(1).min(recs.len())
    }

    /// 行の値を文書順に連結した文字列と、各値の終端（UTF-16 単位。書かない束縛は [`UNSET`]）。
    fn encode(recs: &[RefRec]) -> Result<(String, Vec<u32>), RecordError> {
        let mut text = String::with_capacity(recs.iter().map(RefRec::byte_len).sum());
        let mut ends = Vec::with_capacity(recs.iter().map(|r| r.spans.len()).sum());
        let mut units = 0u32;
        for rec in recs {
            for idx in 0..rec.spans.len() {
                let Some(v) = rec.value(idx)? else {
                    ends.push(UNSET);
                    continue;
                };
                let n = if v.is_ascii() {
                    v.len()
                } else {
                    v.encode_utf16().count()
                };
                units = u32::try_from(n)
                    .ok()
                    .and_then(|n| units.checked_add(n))
                    .filter(|u| *u < UNSET)
                    .ok_or(RecordError::TooLarge)?;
                text.push_str(v);
                ends.push(units);
            }
        }
        Ok((text, ends))
    }

    struct Prev(Option<Span>);

    impl SpanSlot for Prev {
        fn span_mut(&mut self) -> &mut Option<Span> {
            &mut self.0
        }
    }

    const ROW: Template = template!("tr"[("td"[text])("td"[text])]);
    const ROW4: Template = template!("tr"[("td"[text])("td"[text])("td"[text])("td"[text])]);
    const ATTR: Template = template!("a"("href" = bind)[text]);
    const NO_LIMIT: usize = usize::MAX;

    /// 書き込み 1 回。`None` は `clear`。
    type Op<'a> = (usize, Option<&'a str>);

    fn record(t: &Template, rows: &[Vec<Op<'_>>], limit: usize) -> Vec<Chunk> {
        let b = t.bindings();
        let mut rec = RunRec::new(b, rows.len(), limit);
        for row in rows {
            for &(i, v) in row {
                match v {
                    Some(v) => {
                        rec.set_at(i, b[i].checked(v).unwrap()).unwrap();
                    }
                    None => rec.clear(&b[i]).unwrap(),
                }
            }
            rec.end_row().unwrap();
        }
        rec.finish().unwrap()
    }

    fn row2(v: [Option<&'static str>; 2]) -> Vec<Op<'static>> {
        (0..2).filter_map(|i| v[i].map(|v| (i, Some(v)))).collect()
    }

    /// JS と同じ切り出し（UTF-16 の添字）で値を復元する。
    fn decode(text: &str, ends: &[u32]) -> Vec<Option<String>> {
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut s = 0;
        let out = ends
            .iter()
            .map(|&e| {
                (e != UNSET).then(|| {
                    let v = String::from_utf16(&units[s..e as usize]).unwrap();
                    s = e as usize;
                    v
                })
            })
            .collect();
        assert_eq!(s, units.len());
        out
    }

    /// 行ごとの前回値を、行の実体と同じ読み方で取り出す。
    fn prevs(chunk: &Chunk) -> Vec<Vec<Option<String>>> {
        chunk
            .rows()
            .map(|r| {
                let (buf, spans) = r.into_prev().unwrap();
                spans
                    .map(|s| read_prev(&buf, s).unwrap().map(String::from))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn roundtrips_non_ascii_empty_and_unset() {
        let rows = [
            [Some("日本語"), Some("𠮷😀👨‍👩‍👧")],
            [Some(""), None],
            [None, Some("<script>alert(1)</script>\0\r\n")],
            [None, None],
            [Some("\u{feff}é"), Some("")],
        ];
        let chunks = record(&ROW, &rows.map(row2), NO_LIMIT);
        assert_eq!(chunks.len(), 1);
        let want: Vec<Option<String>> =
            rows.iter().flatten().map(|v| v.map(String::from)).collect();
        assert_eq!(decode(chunks[0].text(), chunks[0].ends()), want);
        assert_eq!(prevs(&chunks[0]).concat(), want);
    }

    #[test]
    fn keeps_a_bom_at_the_start_of_the_whole_chunk() {
        // 連結した文字列全体が U+FEFF で始まる（先頭の行の先頭の値）。BOM は 1 UTF-16 単位で、値の一部。
        let rows = [
            [Some("\u{feff}日"), Some("𠮷")],
            [Some("\u{feff}"), None],
            [Some(""), Some("\u{feff}\u{feff}")],
        ];
        let chunks = record(&ROW, &rows.map(row2), NO_LIMIT);
        assert!(chunks[0].text().starts_with('\u{feff}'));
        assert_eq!(chunks[0].ends(), [2, 4, 5, UNSET, 5, 7]);
        let want: Vec<Option<String>> =
            rows.iter().flatten().map(|v| v.map(String::from)).collect();
        assert_eq!(decode(chunks[0].text(), chunks[0].ends()), want);
        // 先頭の値が BOM だけの場合も、切り出しは UTF-16 の添字で行う。
        let chunks = record(&ROW, &[row2([Some("\u{feff}"), Some("x")])], NO_LIMIT);
        assert_eq!(
            (chunks[0].text(), chunks[0].ends()),
            ("\u{feff}x", &[1, 2][..])
        );
    }

    #[test]
    fn out_of_order_and_rewritten_values_end_up_in_document_order() {
        let b = ROW.bindings();
        let mut r = RunRec::new(b, 2, NO_LIMIT);
        // 前の行の値は、後の行の詰め直しで動かない。
        assert_eq!(r.set_at(0, b[0].checked("前").unwrap()), Ok(true));
        r.end_row().unwrap();
        assert_eq!(r.set_at(1, b[1].checked("two").unwrap()), Ok(true));
        assert_eq!(r.set_at(0, b[0].checked("one").unwrap()), Ok(true));
        assert_eq!(r.set_at(0, b[0].checked("one").unwrap()), Ok(false));
        // 目安の位置が違っても、束縛の値で書き先を決める。
        assert_eq!(r.set_at(0, b[1].checked("𠮷").unwrap()), Ok(true));
        r.end_row().unwrap();
        let chunks = r.finish().unwrap();
        assert_eq!(
            (chunks[0].text(), chunks[0].ends()),
            ("前one𠮷", &[1, UNSET, 4, 6][..])
        );
        let s = |v: &str| Some(v.to_string());
        assert_eq!(
            prevs(&chunks[0]),
            [vec![s("前"), None], vec![s("one"), s("𠮷")]]
        );
    }

    #[test]
    fn rewritten_value_becomes_a_usable_prev() {
        let rows = [
            row2([Some("x"), Some("y")]),
            vec![(0, Some("old")), (1, Some("日本")), (0, Some("newer"))],
        ];
        let chunks = record(&ROW, &rows, NO_LIMIT);
        let (mut buf, spans) = chunks[0].rows().nth(1).unwrap().into_prev().unwrap();
        assert_eq!(buf, "newer日本");
        let mut slots: Vec<Prev> = spans.map(Prev).collect();
        set_prev(&mut buf, &mut slots, 1, "x").unwrap();
        set_prev(&mut buf, &mut slots, 0, "").unwrap();
        assert_eq!(read_prev(&buf, slots[0].0), Ok(Some("")));
        assert_eq!(read_prev(&buf, slots[1].0), Ok(Some("x")));
    }

    #[test]
    fn prev_capacity_leaves_room_like_growing_one_value_at_a_time() {
        for (row, want) in [
            (vec![], 0),
            (vec![(0, Some(""))], 0),
            (vec![(0, Some("abc"))], 8),
            (vec![(0, Some("12345")), (1, Some("67890"))], 16),
            (
                vec![(0, Some("1")), (1, Some("0123456789abcdefghijklmno"))],
                26,
            ),
            (vec![(1, Some("日本語日本"))], 15),
        ] {
            // 前の行の長さに左右されない。
            let rows = [row2([Some("前の行"), Some("x")]), row];
            let chunks = record(&ROW, &rows, NO_LIMIT);
            let prev = chunks[0].rows().nth(1).unwrap();
            assert_eq!(prev.capacity(), want, "{rows:?}");
            let (buf, _) = prev.into_prev().unwrap();
            assert!(buf.capacity() >= want, "{rows:?}");
        }
    }

    #[test]
    fn clear_records_empty_text() {
        let chunks = record(
            &ROW,
            &[vec![(0, Some("x")), (0, None), (1, None)]],
            NO_LIMIT,
        );
        assert_eq!((chunks[0].text(), chunks[0].ends()), ("", &[0, 0][..]));
        assert_eq!(
            prevs(&chunks[0]),
            [vec![Some(String::new()), Some(String::new())]]
        );
    }

    #[test]
    fn rejected_values_leave_the_record_unchanged() {
        let href = &ATTR.bindings()[0];
        let v = href.checked("/a").unwrap();
        let b = ROW.bindings();
        let mut r = RunRec::new(b, 2, NO_LIMIT);
        assert_eq!(r.set_at(0, b[0].checked("日").unwrap()), Ok(true));
        assert_eq!(r.set_at(0, v), Err(RecordError::UnknownBinding));
        assert_eq!(r.clear(href), Err(RecordError::UnknownBinding));
        assert_eq!(r.set_at(1, b[1].checked("z").unwrap()), Ok(true));
        r.end_row().unwrap();
        let chunks = r.finish().unwrap();
        assert_eq!((chunks[0].text(), chunks[0].ends()), ("日z", &[1, 2][..]));
        let mut r = RunRec::new(ATTR.bindings(), 1, NO_LIMIT);
        assert_eq!(r.set_at(0, v), Err(RecordError::KindMismatch));
        assert_eq!(r.clear(href), Err(RecordError::KindMismatch));
        assert!(r.cur.text.is_empty() && r.cur.ends.is_empty());
    }

    #[test]
    fn too_large_values_leave_the_record_unchanged() {
        // 実際に 4 GiB を作らず、長さだけを上限の手前へ置く。
        let mut c = Chunk {
            nb: 2,
            units: UNSET - 2,
            base: (0, UNSET - 2),
            ..Chunk::default()
        };
        assert_eq!(c.put(0, "ab"), Err(RecordError::TooLarge));
        assert!(c.text.is_empty() && c.ends.is_empty() && c.units == UNSET - 2);
        assert_eq!(c.put(0, "a"), Ok(()));
        assert_eq!(c.ends, [UNSET - 1]);
        // 書き直しの途中でも、確認に落ちたら文字列と終端を変えない。
        assert_eq!(c.put(0, "ab"), Err(RecordError::TooLarge));
        assert_eq!(
            (c.text.as_str(), c.ends.as_slice()),
            ("a", &[UNSET - 1][..])
        );
    }

    #[test]
    fn unfinished_row_is_an_error() {
        let b = ROW.bindings();
        let mut r = RunRec::new(b, 1, NO_LIMIT);
        r.set_at(0, b[0].checked("x").unwrap()).unwrap();
        assert_eq!(r.finish().err(), Some(RecordError::Mismatch));
        assert!(RunRec::new(b, 0, NO_LIMIT).finish().unwrap().is_empty());
    }

    #[test]
    fn chunks_respect_the_limit_and_take_at_least_one_row() {
        let rows = vec![row2([Some("aa"), Some("bb")]); 4];
        let sizes = |limit| -> Vec<usize> {
            record(&ROW, &rows, limit)
                .iter()
                .map(|c| c.rows().len())
                .collect()
        };
        assert_eq!(sizes(8), [2, 2]);
        assert_eq!(sizes(11), [2, 2]);
        assert_eq!(sizes(3), [1, 1, 1, 1]);
        assert_eq!(sizes(100), [4]);
        // 塊ごとに終端は 0 から始まる。
        for c in record(&ROW, &rows, 8) {
            assert_eq!((c.text(), c.ends()), ("aabbaabb", &[2, 4, 6, 8][..]));
        }
    }

    struct Rng(u64);

    impl Rng {
        fn next(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % n as u64) as usize
        }
    }

    /// 行ごとに記録する版と、文字列・終端・前回値・記録の有無・塊の分け方が一致すること。
    #[test]
    fn random_writes_match_the_row_by_row_version() {
        const VALUES: [&str; 9] = [
            "",
            "a",
            "bcd",
            "é",
            "日本",
            "𠮷",
            "😀x😀",
            "\u{feff}",
            "<b>&\"'",
        ];
        let mut rng = Rng(0xa076_1d64_78bd_642f);
        let b = ROW4.bindings();
        let (mut split, mut reordered) = (0, 0);
        for case in 0..5000 {
            let n = rng.next(6);
            let limit = [0, 4, 12, 40, NO_LIMIT][rng.next(5)];
            let mut rec = RunRec::new(b, n, limit);
            let mut refs = Vec::new();
            let mut rewrote = false;
            for _ in 0..n {
                let mut old = RefRec::new(b);
                let ordered = rng.next(2) == 0;
                let mut last = None;
                for step in 0..rng.next(8) {
                    let i = if ordered { step } else { rng.next(4) };
                    if i >= b.len() {
                        break;
                    }
                    rewrote |= old.spans[i].is_some();
                    reordered += usize::from(last.is_some_and(|l| i < l));
                    last = Some(i);
                    if rng.next(5) == 0 {
                        assert_eq!(rec.clear(&b[i]), old.clear(&b[i]));
                    } else {
                        let v = b[i].checked(VALUES[rng.next(VALUES.len())]).unwrap();
                        // 目安の位置は外れていてもよい。
                        let hint = if rng.next(4) == 0 { rng.next(6) } else { i };
                        assert_eq!(rec.set_at(hint, v), old.set_at(hint, v));
                    }
                }
                rec.end_row().unwrap();
                refs.push(old);
            }
            let chunks = rec.finish().unwrap();
            split += usize::from(chunks.len() > 1);
            assert_eq!(chunks.iter().map(|c| c.rows().len()).sum::<usize>(), n);
            let mut rest = refs.as_slice();
            for c in &chunks {
                // 書き直しの無い並びでは、塊の分け方も一致する（比較相手は書き直しの前の値も長さに数える）。
                if !rewrote {
                    assert_eq!(c.rows().len(), chunk_len(rest, limit), "case {case}");
                }
                let (head, tail) = rest.split_at(c.rows().len());
                rest = tail;
                let (text, ends) = encode(head).unwrap();
                assert_eq!((c.text(), c.ends()), (text.as_str(), ends.as_slice()));
                let want: Vec<Vec<Option<String>>> = head
                    .iter()
                    .map(|r| {
                        (0..b.len())
                            .map(|i| r.value(i).unwrap().map(String::from))
                            .collect()
                    })
                    .collect();
                assert_eq!(prevs(c), want, "case {case}");
            }
        }
        assert!(split > 500 && reordered > 500, "{split} {reordered}");
    }
}
