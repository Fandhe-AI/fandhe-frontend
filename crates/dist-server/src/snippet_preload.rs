//! glue が import する `snippets/...` の `Link: rel=modulepreload` 断片を作る純粋関数
//! （`build.rs` と `#[path]` で共有。`wasm_stage_cache` と同型）。
//!
//! `<crate>-<hash>` は crate の版で変わるため固定文字列では書けず、ビルド時に glue の import から作る。
//! 値はビルド時定数で、リクエスト由来の文字列を含まない。

use crate::asset_hash::is_rewritable_url_path;
use crate::wasm_stage_cache::snippet_import_paths;

/// 配信 URL の接頭辞（glue と同じディレクトリ。glue の相対 import の基準）。
const WASM_URL_DIR: &str = "/static/wasm/";

/// glue が import する snippet の配信 URL（出現順・重複なし）。
///
/// - 許可リスト: `asset_hash::is_rewritable_url_path`（英数字と `-_./`、空・`.`・`..` セグメント不可）を満たすものだけ
/// - 実在: `is_embedded` が真を返すものだけ（404 になる先読みを出さない）
pub fn snippet_urls(glue_js: &str, is_embedded: impl Fn(&str) -> bool) -> Vec<String> {
    snippet_import_paths(glue_js)
        .into_iter()
        .map(|relative| format!("{WASM_URL_DIR}{relative}"))
        .filter(|url| is_rewritable_url_path(url) && is_embedded(url))
        .collect()
}

/// `Link` ヘッダ値へ差し込む断片（各要素の前に `, ` を付ける。0 件なら空文字列）。
pub fn link_fragment(urls: &[String]) -> String {
    urls.iter()
        .map(|url| format!(", <{url}>; rel=modulepreload"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GLUE: &str = "import * as i0 from \"./snippets/c-0123456789abcdef/inline0.js\";\n\
        import { x } from './snippets/d-fedcba9876543210/inline1.js';\n";

    #[test]
    fn builds_urls_and_fragment_in_import_order() {
        let urls = snippet_urls(GLUE, |_| true);
        assert_eq!(
            urls,
            [
                "/static/wasm/snippets/c-0123456789abcdef/inline0.js",
                "/static/wasm/snippets/d-fedcba9876543210/inline1.js"
            ]
        );
        assert_eq!(
            link_fragment(&urls),
            ", </static/wasm/snippets/c-0123456789abcdef/inline0.js>; rel=modulepreload\
             , </static/wasm/snippets/d-fedcba9876543210/inline1.js>; rel=modulepreload"
        );
    }

    #[test]
    fn no_snippets_gives_an_empty_fragment() {
        assert_eq!(link_fragment(&snippet_urls("export {};", |_| true)), "");
        assert_eq!(link_fragment(&[]), "");
    }

    #[test]
    fn drops_urls_outside_the_allowlist_or_not_embedded() {
        let glue = "import \"./snippets/../../etc/x.js\";\n\
            import \"./snippets/a>b/x.js\";\n\
            import \"./snippets/a,b/x.js\";\n\
            import \"./snippets//x.js\";\n\
            import \"./snippets/ok-0123456789abcdef/inline0.js\";\n\
            import \"./snippets/missing-0123456789abcdef/inline0.js\";\n";
        let urls = snippet_urls(glue, |u| !u.contains("missing"));
        assert_eq!(
            urls,
            ["/static/wasm/snippets/ok-0123456789abcdef/inline0.js"]
        );
    }
}
