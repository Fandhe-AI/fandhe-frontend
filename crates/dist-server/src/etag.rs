//! 強い ETag の生成と `If-None-Match` の判定（純関数）。
//!
//! `build.rs` が `#[path]` で取り込み、`lib.rs` 経由の通常モジュールとしてもテストする（`asset_hash.rs` と同型）。
//! 値は `"<FNV-1a 64bit 16 桁小文字 16 進>-<本文長の小文字 16 進>"`（引用符込み）で、文字種は `"` `0-9a-f` `-` のみ。
//! 長さを含めて偶発的な衝突を下げるが、FNV-1a は暗号学的ハッシュではない。

use crate::wasm_stage_cache::fnv1a_hash;

/// 本文バイト列から強い ETag（引用符込み）を決定的に作る。
pub fn etag_for(bytes: &[u8]) -> String {
    format!("\"{:016x}-{:x}\"", fnv1a_hash(bytes), bytes.len())
}

/// `If-None-Match` の値（複数ヘッダ行可）のいずれかが `etag` に弱比較で一致するか。
///
/// 各値を引用符の外の `,` で分割して前後の SP/HTAB を除き、`*` は一致、先頭の `W/`（大文字小文字区別）を外した残りを
/// `etag` とバイト完全一致で比べる。引用符で囲まれない要素・空要素は無視する。線形・確保なし。
pub fn if_none_match_matches<'a>(values: impl IntoIterator<Item = &'a [u8]>, etag: &str) -> bool {
    let etag = etag.as_bytes();
    values.into_iter().any(|value| {
        split_outside_quotes(value).any(|item| {
            let item = trim_ows(item);
            if item == b"*" {
                return true;
            }
            let item = item.strip_prefix(b"W/").unwrap_or(item);
            item.len() >= 2 && item.starts_with(b"\"") && item.ends_with(b"\"") && item == etag
        })
    })
}

/// 引用符（`"`）の外にある `,` だけで分割する。引用符内のカンマは ETag の一部として残す。
fn split_outside_quotes(value: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = Some(value);
    std::iter::from_fn(move || {
        let cur = rest?;
        let mut in_quotes = false;
        for (i, &b) in cur.iter().enumerate() {
            match b {
                b'"' => in_quotes = !in_quotes,
                b',' if !in_quotes => {
                    rest = Some(&cur[i + 1..]);
                    return Some(&cur[..i]);
                }
                _ => {}
            }
        }
        rest = None;
        Some(cur)
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    const TAG: &str = "\"00000000000000ab-3\"";

    fn m(values: &[&str], etag: &str) -> bool {
        if_none_match_matches(values.iter().map(|v| v.as_bytes()), etag)
    }

    #[test]
    fn etag_is_deterministic_quoted_and_restricted_charset() {
        let a = etag_for(b"hello");
        assert_eq!(a, etag_for(b"hello"));
        assert_ne!(a, etag_for(b"hellp"));
        assert!(a.starts_with('"') && a.ends_with('"'));
        assert!(a[1..a.len() - 1]
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f' | b'-')));
        assert_eq!(etag_for(b""), "\"cbf29ce484222325-0\"");
    }

    #[test]
    fn matches_exact_weak_list_wildcard_and_multiple_lines() {
        assert!(m(&[TAG], TAG));
        assert!(m(&[&format!("W/{TAG}")], TAG));
        assert!(m(&[&format!("\"x\" ,\t{TAG} , \"y\"")], TAG));
        assert!(m(&["*"], TAG));
        assert!(m(&["\"x\"", TAG], TAG));
    }

    #[test]
    fn rejects_other_unquoted_empty_and_partial() {
        assert!(!m(&[], TAG));
        assert!(!m(&["\"other\""], TAG));
        assert!(!m(&["00000000000000ab-3"], TAG));
        assert!(!m(&[""], TAG));
        assert!(!m(&[" , "], TAG));
        assert!(!m(&["W/"], TAG));
        assert!(!m(&[&format!("w/{TAG}")], TAG));
        assert!(!m(&["\"00000000000000ab-3"], TAG));
        assert!(!m(&["\"00000000000000ab-34\""], TAG));
        assert!(!m(&["**"], TAG));
        assert!(!m(&["\"a,*,b\""], TAG));
        assert!(!m(&["\"a,*,b\", \"c\""], TAG));
    }

    #[test]
    fn quoted_comma_does_not_hide_following_match() {
        assert!(m(&[&format!("\"a,b\", {TAG}")], TAG));
    }
}
