//! 一括作成する新規行の値の記録と、1 回の JS 呼び出しへ渡す形への変換（DOM 非依存）。
//!
//! 値は検証済みの [`BoundValue`] からだけ受け取り、Text 以外の束縛は拒否する。

use crate::template_slot::{
    append_prev, find_slot, find_slot_at, needs_clear, needs_write, read_prev, Span,
};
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

/// 1 行ぶんの値の記録。書き込めるのは [`Self::set_at`]（検証済みの値）と [`Self::clear`] だけ。
pub(crate) struct RowRec {
    bindings: &'static [Binding],
    buf: String,
    spans: Vec<Option<Span>>,
}

impl RowRec {
    pub(crate) fn new(bindings: &'static [Binding]) -> Self {
        Self {
            bindings,
            buf: String::new(),
            spans: vec![None; bindings.len()],
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn bindings(&self) -> &'static [Binding] {
        self.bindings
    }

    /// 記録したバイト数。
    fn byte_len(&self) -> usize {
        self.buf.len()
    }

    /// 行の前回値（バッファと束縛ごとの範囲）として取り出す。
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn into_prev(self) -> (String, Vec<Option<Span>>) {
        (self.buf, self.spans)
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
        if !needs_write(kind, self.value(idx)?, value.as_str()) {
            return Ok(false);
        }
        self.put(idx, value.as_str())?;
        Ok(true)
    }

    /// テキストを空にする。
    pub(crate) fn clear(&mut self, binding: &Binding) -> Result<(), RecordError> {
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
pub(crate) fn chunk_len(recs: &[RowRec], limit: usize) -> usize {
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
pub(crate) fn encode(recs: &[RowRec]) -> Result<(String, Vec<u32>), RecordError> {
    let mut text = String::with_capacity(recs.iter().map(RowRec::byte_len).sum());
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template_slot::{set_prev, SpanSlot};
    use fandhe_frontend_core::{template, Template};

    struct Prev(Option<Span>);

    impl SpanSlot for Prev {
        fn span_mut(&mut self) -> &mut Option<Span> {
            &mut self.0
        }
    }

    const ROW: Template = template!("tr"[("td"[text])("td"[text])]);
    const ATTR: Template = template!("a"("href" = bind)[text]);

    fn rec(values: [Option<&str>; 2]) -> RowRec {
        let mut r = RowRec::new(ROW.bindings());
        for (i, (b, v)) in ROW.bindings().iter().zip(values).enumerate() {
            if let Some(v) = v {
                r.set_at(i, b.checked(v).unwrap()).unwrap();
            }
        }
        r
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

    #[test]
    fn encode_roundtrips_non_ascii_empty_and_unset() {
        let rows = [
            [Some("日本語"), Some("𠮷😀👨‍👩‍👧")],
            [Some(""), None],
            [None, Some("<script>alert(1)</script>\0\r\n")],
            [Some("\u{feff}é"), Some("")],
        ];
        let recs: Vec<RowRec> = rows.iter().map(|v| rec(*v)).collect();
        let (text, ends) = encode(&recs).unwrap();
        let want: Vec<Option<String>> =
            rows.iter().flatten().map(|v| v.map(String::from)).collect();
        assert_eq!(decode(&text, &ends), want);
    }

    #[test]
    fn encode_keeps_a_bom_at_the_start_of_the_whole_chunk() {
        // 連結した文字列全体が U+FEFF で始まる（先頭の行の先頭の値）。BOM は 1 UTF-16 単位で、値の一部。
        let rows = [
            [Some("\u{feff}日"), Some("𠮷")],
            [Some("\u{feff}"), None],
            [Some(""), Some("\u{feff}\u{feff}")],
        ];
        let recs: Vec<RowRec> = rows.iter().map(|v| rec(*v)).collect();
        let (text, ends) = encode(&recs).unwrap();
        assert!(text.starts_with('\u{feff}'));
        assert_eq!(ends, [2, 4, 5, UNSET, 5, 7]);
        let want: Vec<Option<String>> =
            rows.iter().flatten().map(|v| v.map(String::from)).collect();
        assert_eq!(decode(&text, &ends), want);
        // 先頭の値が BOM だけの場合も、切り出しは UTF-16 の添字で行う。
        let (text, ends) = encode(&[rec([Some("\u{feff}"), Some("x")])]).unwrap();
        assert_eq!((text.as_str(), ends.as_slice()), ("\u{feff}x", &[1, 2][..]));
    }

    #[test]
    fn encode_uses_document_order_and_last_value() {
        let b = ROW.bindings();
        let mut r = RowRec::new(b);
        assert_eq!(r.set_at(1, b[1].checked("two").unwrap()), Ok(true));
        assert_eq!(r.set_at(0, b[0].checked("one").unwrap()), Ok(true));
        assert_eq!(r.set_at(0, b[0].checked("one").unwrap()), Ok(false));
        assert_eq!(r.set_at(0, b[1].checked("𠮷").unwrap()), Ok(true));
        let (text, ends) = encode(&[r]).unwrap();
        assert_eq!((text.as_str(), ends.as_slice()), ("one𠮷", &[3, 5][..]));
    }

    #[test]
    fn rewritten_value_becomes_a_usable_prev() {
        let mut r = rec([Some("old"), Some("日本")]);
        let b = ROW.bindings();
        assert_eq!(r.set_at(0, b[0].checked("newer").unwrap()), Ok(true));
        let mut slots: Vec<Prev> = r.spans.iter().copied().map(Prev).collect();
        set_prev(&mut r.buf, &mut slots, 1, "x").unwrap();
        set_prev(&mut r.buf, &mut slots, 0, "").unwrap();
        assert_eq!(read_prev(&r.buf, slots[0].0), Ok(Some("")));
        assert_eq!(read_prev(&r.buf, slots[1].0), Ok(Some("x")));
    }

    #[test]
    fn clear_records_empty_text() {
        let mut r = rec([Some("x"), None]);
        for b in ROW.bindings() {
            r.clear(b).unwrap();
        }
        assert_eq!(encode(&[r]).unwrap(), (String::new(), vec![0, 0]));
    }

    #[test]
    fn rejects_foreign_and_non_text_bindings() {
        let href = &ATTR.bindings()[0];
        let mut r = RowRec::new(ROW.bindings());
        let v = href.checked("/a").unwrap();
        assert_eq!(r.set_at(0, v), Err(RecordError::UnknownBinding));
        assert_eq!(r.clear(href), Err(RecordError::UnknownBinding));
        let mut r = RowRec::new(ATTR.bindings());
        assert_eq!(r.set_at(0, v), Err(RecordError::KindMismatch));
        assert_eq!(r.clear(href), Err(RecordError::KindMismatch));
        assert!(r.buf.is_empty());
    }

    #[test]
    fn chunk_len_respects_limit_and_takes_at_least_one() {
        let recs: Vec<RowRec> = (0..4).map(|_| rec([Some("aa"), Some("bb")])).collect();
        assert_eq!(chunk_len(&recs, 8), 2);
        assert_eq!(chunk_len(&recs, 11), 2);
        assert_eq!(chunk_len(&recs, 3), 1);
        assert_eq!(chunk_len(&recs, 100), 4);
        assert_eq!(chunk_len(&[], 100), 0);
    }
}
