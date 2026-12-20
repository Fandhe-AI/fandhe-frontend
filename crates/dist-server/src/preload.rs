//! hydrate 対象ページの `Link` 応答ヘッダ（glue と、glue が import する snippet の `modulepreload`、wasm の `preload`）。
//!
//! HTML 本文は変えず（SSG と共通の `page_shell` を保つため）、wasm の取得開始を JS 評価から切り離す。
//! URL は論理パスのまま出す。glue 内の `_bg.wasm` 解決も論理 URL のため、ハッシュ付き URL にすると
//! 要求が一致せず二重取得になる。`crossorigin` も glue の `fetch`（cors）との一致に必要。
//! ヘッダ値はコンパイル時固定で、リクエスト由来の文字列を流さない。snippet は `build.rs` が埋め込む glue の
//! import から作る（`snippet_preload`）。glue の取得後に見つかる snippet の往復を、先読みで並列化する。

use crate::assets;
use fandhe_frontend_app::{HYDRATE_DEPENDENCY_PATHS, HYDRATE_JS_PATH};

/// `Link` ヘッダ値（[`HYDRATE_DEPENDENCY_PATHS`] の 2 件と、間に glue が import する snippet。すべて論理 URL）。
/// snippet が 0 件・wasm を出荷しないビルドでは 2 件だけの値になる。
pub const LINK_HEADER_VALUE: &str = concat!(
    "</static/wasm/fandhe_frontend_wasm_full.js>; rel=modulepreload",
    include_str!(concat!(env!("OUT_DIR"), "/snippet_preload_fragment.txt")),
    ", </static/wasm/fandhe_frontend_wasm_full_bg.wasm>; rel=preload; as=fetch; type=\"application/wasm\"; crossorigin"
);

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

    /// ヘッダ値の `<...>` の URL を出現順に取り出す。
    fn header_urls() -> Vec<&'static str> {
        LINK_HEADER_VALUE
            .split(", <")
            .map(|part| part.trim_start_matches('<'))
            .filter_map(|part| part.split_once('>').map(|(url, _)| url))
            .collect()
    }

    #[test]
    fn header_urls_are_embedded_and_not_hashed_aliases() {
        let urls = header_urls();
        assert!(LINK_HEADER_VALUE.starts_with(GLUE_PART));
        assert!(LINK_HEADER_VALUE.ends_with(WASM_PART));
        // glue が先頭、wasm が末尾。間は glue が import する snippet だけ。
        assert_eq!(urls.first(), Some(&HYDRATE_DEPENDENCY_PATHS[0]));
        assert_eq!(urls.last(), Some(&HYDRATE_DEPENDENCY_PATHS[1]));
        for url in &urls[1..urls.len() - 1] {
            assert!(url.starts_with("/static/wasm/snippets/"), "{url}");
        }
        if cfg!(wasm_assets_embedded) {
            for url in &urls {
                let entry = assets::embedded_entry(url).unwrap_or_else(|| panic!("{url}"));
                assert_ne!(
                    entry.hashed,
                    Some(*url),
                    "ハッシュ付き URL を先読みしている"
                );
            }
        } else {
            // wasm を出荷しないビルドは従来の 2 件の値のまま。
            assert_eq!(urls.len(), 2);
            assert_eq!(LINK_HEADER_VALUE, BASE_VALUE);
        }
    }

    const GLUE_PART: &str = "</static/wasm/fandhe_frontend_wasm_full.js>; rel=modulepreload";
    const WASM_PART: &str = ", </static/wasm/fandhe_frontend_wasm_full_bg.wasm>; rel=preload; as=fetch; type=\"application/wasm\"; crossorigin";
    const BASE_VALUE: &str = "</static/wasm/fandhe_frontend_wasm_full.js>; rel=modulepreload, </static/wasm/fandhe_frontend_wasm_full_bg.wasm>; rel=preload; as=fetch; type=\"application/wasm\"; crossorigin";

    #[test]
    fn requires_hydrate_script_reference() {
        assert!(!applies("<html><body>no script</body></html>"));
    }
}
