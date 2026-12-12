//! `Accept-Encoding` の解釈と応答表現の選択（純関数）。
//!
//! 値は線形・確保なしで読み、リクエスト由来の文字列は応答ヘッダへ反映しない（返すのは固定値の [`ContentCoding`] だけ）。
//! 受理できる表現が無いときは 406 にせず identity へ倒す。

/// 応答本文のコンテンツコーディング。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentCoding {
    /// 無圧縮。`Content-Encoding` は付けない。
    Identity,
    /// brotli。
    Br,
    /// gzip。
    Gzip,
}

impl ContentCoding {
    /// `Content-Encoding` ヘッダの固定値。identity は `None`。
    pub const fn as_header_value(self) -> Option<&'static str> {
        match self {
            ContentCoding::Identity => None,
            ContentCoding::Br => Some("br"),
            ContentCoding::Gzip => Some("gzip"),
        }
    }
}

/// 解釈済みの `Accept-Encoding`。各 q 値は千分率（`None` は明示なし）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AcceptEncoding {
    br: Option<u16>,
    gzip: Option<u16>,
    identity: Option<u16>,
    star: Option<u16>,
}

impl AcceptEncoding {
    /// ヘッダなし相当（常に identity を選ぶ）。
    pub const IDENTITY: AcceptEncoding = AcceptEncoding {
        br: None,
        gzip: None,
        identity: None,
        star: None,
    };

    /// 複数のヘッダ行から解釈する。q 値が不正な要素・未知のコーディングは無視する。
    /// 同じコーディングが複数あるときは先に現れたものを採る。
    pub fn parse<'a>(values: impl IntoIterator<Item = &'a [u8]>) -> Self {
        let mut out = Self::IDENTITY;
        for value in values {
            for item in value.split(|&b| b == b',') {
                let mut parts = item.split(|&b| b == b';');
                let name = trim_ows(parts.next().unwrap_or_default());
                let mut q = Some(1000u16);
                for param in parts {
                    let param = trim_ows(param);
                    if param.len() >= 2 && param[..2].eq_ignore_ascii_case(b"q=") {
                        q = parse_qvalue(trim_ows(&param[2..]));
                    }
                }
                let Some(q) = q else { continue };
                let slot = if name.eq_ignore_ascii_case(b"br") {
                    &mut out.br
                } else if name.eq_ignore_ascii_case(b"gzip") || name.eq_ignore_ascii_case(b"x-gzip")
                {
                    &mut out.gzip
                } else if name.eq_ignore_ascii_case(b"identity") {
                    &mut out.identity
                } else if name == b"*" {
                    &mut out.star
                } else {
                    continue;
                };
                slot.get_or_insert(q);
            }
        }
        out
    }

    /// 利用可能な表現の中から応答に使うコーディングを選ぶ。
    ///
    /// 明示された q を使い、無ければ `*` の q、それも無ければ受理しない。q が最大のものを採り同点は br 優先。
    /// identity が明示されていて最良の圧縮表現より q が高いときだけ identity を返す。
    pub fn select(&self, has_br: bool, has_gzip: bool) -> ContentCoding {
        let q_br = if has_br {
            self.br.or(self.star).unwrap_or(0)
        } else {
            0
        };
        let q_gzip = if has_gzip {
            self.gzip.or(self.star).unwrap_or(0)
        } else {
            0
        };
        let (best, best_q) = if q_br >= q_gzip {
            (ContentCoding::Br, q_br)
        } else {
            (ContentCoding::Gzip, q_gzip)
        };
        if best_q == 0 || self.identity.is_some_and(|q| q > best_q) {
            return ContentCoding::Identity;
        }
        best
    }
}

fn trim_ows(mut s: &[u8]) -> &[u8] {
    while let [b' ' | b'\t', rest @ ..] = s {
        s = rest;
    }
    while let [rest @ .., b' ' | b'\t'] = s {
        s = rest;
    }
    s
}

/// RFC 9110 §12.4.2 の qvalue（`0`〜`1`、小数 3 桁まで）を千分率にする。不正なら `None`。
fn parse_qvalue(s: &[u8]) -> Option<u16> {
    let (int, frac) = match s.iter().position(|&b| b == b'.') {
        Some(i) => (&s[..i], &s[i + 1..]),
        None => (s, &b""[..]),
    };
    if frac.len() > 3 || !frac.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let mut millis: u16 = 0;
    for i in 0..3 {
        millis = millis * 10 + frac.get(i).map_or(0, |d| u16::from(d - b'0'));
    }
    match int {
        b"0" => Some(millis),
        b"1" if millis == 0 => Some(1000),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{AcceptEncoding, ContentCoding::*};

    fn pick(headers: &[&str], br: bool, gz: bool) -> super::ContentCoding {
        AcceptEncoding::parse(headers.iter().map(|h| h.as_bytes())).select(br, gz)
    }

    #[test]
    fn selection_table() {
        let cases: &[(&[&str], bool, bool, super::ContentCoding)] = &[
            (&[], true, true, Identity),
            (&[""], true, true, Identity),
            (&["br"], true, true, Br),
            (&["gzip"], true, true, Gzip),
            (&["gzip, br"], true, true, Br),
            (&["br;q=0, gzip"], true, true, Gzip),
            (&["*"], true, true, Br),
            (&["*;q=0"], true, true, Identity),
            (&["identity"], true, true, Identity),
            (&["identity;q=1, br;q=0.5"], true, true, Identity),
            (&["identity;q=0.1, br;q=0.5"], true, true, Br),
            (&["BR"], true, true, Br),
            (&["x-gzip"], true, true, Gzip),
            (&["br;q=1.5"], true, true, Identity),
            (&["br;q=0.001"], true, true, Br),
            (&["br;q=0.0001"], true, true, Identity),
            (&["br;q=abc, gzip"], true, true, Gzip),
            (&["gzip", "br"], true, true, Br),
            (&["  gzip ; Q=0.5 , , br;q=0.4 "], true, true, Gzip),
            (&["br, gzip"], false, true, Gzip),
            (&["br, gzip"], true, false, Br),
            (&["br, gzip"], false, false, Identity),
            (&["deflate, zstd"], true, true, Identity),
            (&["gzip;q=0.5, *;q=0.9"], true, true, Br),
        ];
        for (headers, br, gz, want) in cases {
            assert_eq!(
                pick(headers, *br, *gz),
                *want,
                "{headers:?} br={br} gz={gz}"
            );
        }
    }

    #[test]
    fn header_values_are_fixed() {
        assert_eq!(Identity.as_header_value(), None);
        assert_eq!(Br.as_header_value(), Some("br"));
        assert_eq!(Gzip.as_header_value(), Some("gzip"));
    }
}
