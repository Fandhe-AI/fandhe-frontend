//! ハッシュ付きアセット URL の生成規則（純関数）。
//!
//! `build.rs` が `#[path]` で取り込み、`lib.rs` 経由の通常モジュールとしてもテストする
//! （`wasm_stage_cache.rs` と同型）。形式は `/static/<stem>.<hash16>.<ext>` で、拡張子を保つため
//! Content-Type 判定は論理 URL と同じになる。

/// 論理 URL（例: `/static/a.js`）の最後の拡張子の直前へ 16 桁小文字 16 進のハッシュを挿入する。
/// 拡張子がなければ末尾へ `.<hash16>` を付ける。
pub fn hashed_url_path(logical: &str, hash: u64) -> String {
    let (dir, name) = match logical.rfind('/') {
        Some(i) => logical.split_at(i + 1),
        None => ("", logical),
    };
    match name.rfind('.').filter(|&i| i > 0) {
        Some(i) => format!("{dir}{}.{hash:016x}{}", &name[..i], &name[i..]),
        None => format!("{dir}{name}.{hash:016x}"),
    }
}

/// HTML 属性値へそのまま差し込める URL か。`/static/` 始まりで `[A-Za-z0-9._/-]` のみ、
/// 空・`.`・`..` セグメントなし。`"` `<` `>` `&` 空白を含み得ないことを構造的に保証する。
pub fn is_rewritable_url_path(path: &str) -> bool {
    let Some(rest) = path.strip_prefix("/static/") else {
        return false;
    };
    !rest.is_empty()
        && rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'/' | b'-'))
        && rest
            .split('/')
            .all(|seg| !seg.is_empty() && seg != "." && seg != "..")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inserts_hash_before_last_extension() {
        assert_eq!(
            hashed_url_path("/static/a.js", 0xabc),
            "/static/a.0000000000000abc.js"
        );
        assert_eq!(
            hashed_url_path("/static/a.min.js", 1),
            "/static/a.min.0000000000000001.js"
        );
        assert_eq!(
            hashed_url_path("/static/wasm/x_bg.wasm", u64::MAX),
            "/static/wasm/x_bg.ffffffffffffffff.wasm"
        );
    }

    #[test]
    fn appends_hash_when_no_extension() {
        assert_eq!(
            hashed_url_path("/static/LICENSE", 2),
            "/static/LICENSE.0000000000000002"
        );
    }

    #[test]
    fn accepts_plain_static_paths() {
        assert!(is_rewritable_url_path("/static/view-transitions.js"));
        assert!(is_rewritable_url_path(
            "/static/wasm/fandhe_frontend_wasm_full_bg.wasm"
        ));
    }

    #[test]
    fn rejects_unsafe_or_out_of_scope_paths() {
        for p in [
            "/static/",
            "/other/a.js",
            "static/a.js",
            "/static/a\".js",
            "/static/a b.js",
            "/static/a<b.js",
            "/static/a&b.js",
            "/static/../a.js",
            "/static/./a.js",
            "/static//a.js",
            "/static/a/",
            "/static/あ.js",
        ] {
            assert!(!is_rewritable_url_path(p), "{p}");
        }
    }
}
