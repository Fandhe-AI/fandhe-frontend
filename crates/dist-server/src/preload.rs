//! hydrate 対象ページの `Link` 応答ヘッダ（glue の `modulepreload` と wasm の `preload`）。
//!
//! HTML 本文は変えず（SSG と共通の `page_shell` を保つため）、wasm の取得開始を JS 評価から切り離す。
//! URL は論理パスのまま出す。glue 内の `_bg.wasm` 解決も論理 URL のため、ハッシュ付き URL にすると
//! 要求が一致せず二重取得になる。`crossorigin` も glue の `fetch`（cors）との一致に必要。
//! ヘッダ値はコンパイル時固定で、リクエスト由来の文字列を流さない。

use crate::assets;
use fandhe_frontend_app::{HYDRATE_DEPENDENCY_PATHS, HYDRATE_JS_PATH};

/// `Link` ヘッダ値（[`HYDRATE_DEPENDENCY_PATHS`] の 2 件と同じ論理 URL）。
pub const LINK_HEADER_VALUE: &str = "</static/wasm/fandhe_frontend_wasm_full.js>; rel=modulepreload, </static/wasm/fandhe_frontend_wasm_full_bg.wasm>; rel=preload; as=fetch; type=\"application/wasm\"; crossorigin";

/// 書き換え前の HTML が hydrate script を参照し、かつ wasm 一式が埋め込み済みなら true。
///
/// wasm を出荷しないビルド（`FANDHE_FRONTEND_WASM_BUILD=0` 等）では 404 になる preload を出さない。
pub fn applies(html: &str) -> bool {
    html.contains(&format!("src=\"{HYDRATE_JS_PATH}\""))
        && HYDRATE_DEPENDENCY_PATHS
            .iter()
            .all(|p| assets::embedded_entry(p).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_lists_every_hydrate_dependency() {
        for p in HYDRATE_DEPENDENCY_PATHS {
            assert!(LINK_HEADER_VALUE.contains(&format!("<{p}>")), "{p}");
        }
        assert!(LINK_HEADER_VALUE.contains("rel=modulepreload"));
        assert!(LINK_HEADER_VALUE
            .contains("rel=preload; as=fetch; type=\"application/wasm\"; crossorigin"));
    }

    #[test]
    fn header_uses_logical_urls_and_is_a_valid_header_value() {
        assert!(
            !has_hash_segment(LINK_HEADER_VALUE),
            "ハッシュ付き URL を含む"
        );
        hyper::header::HeaderValue::from_static(LINK_HEADER_VALUE);
    }

    /// `name.<16 桁 hex>.ext` 形式の断片があるか。
    fn has_hash_segment(s: &str) -> bool {
        s.split('.')
            .any(|seg| seg.len() == 16 && seg.bytes().all(|b| b.is_ascii_hexdigit()))
    }

    #[test]
    fn requires_hydrate_script_reference() {
        assert!(!applies("<html><body>no script</body></html>"));
    }
}
