//! 事前圧縮の対象判定とパラメータ版（純関数・std のみ）。
//!
//! `build.rs` が `#[path]` で取り込み、`lib.rs` 経由の通常モジュールとしてもテストする（`etag.rs` と同型）。

/// 圧縮パラメータの版。品質・窓・レベルを変えたら値も変える（圧縮結果キャッシュのキーに入る）。
pub const PARAMS_VERSION: &str = "br11w22-gz9";

/// 事前圧縮の対象にする拡張子（小文字）。すでに圧縮済みの形式（画像・フォント等）は含めない。
const COMPRESSIBLE_EXTENSIONS: &[&str] =
    &["js", "mjs", "css", "html", "svg", "json", "txt", "wasm"];

/// URL パスの拡張子が事前圧縮の対象か。
pub fn is_compressible(url_path: &str) -> bool {
    let file = url_path.rsplit('/').next().unwrap_or(url_path);
    file.rsplit_once('.').is_some_and(|(stem, ext)| {
        !stem.is_empty() && COMPRESSIBLE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str())
    })
}

#[cfg(test)]
mod tests {
    use super::is_compressible;

    #[test]
    fn allow_list_matches_text_like_assets_only() {
        for p in [
            "/static/a.js",
            "/static/a.MJS",
            "/static/a.css",
            "/static/x/index.html",
            "/static/i.svg",
            "/static/d.json",
            "/static/t.txt",
            "/static/wasm/app_bg.wasm",
        ] {
            assert!(is_compressible(p), "{p}");
        }
        for p in [
            "/static/a.png",
            "/static/favicon.ico",
            "/static/LICENSE",
            "/static/.js",
            "/static/dir.js/x",
        ] {
            assert!(!is_compressible(p), "{p}");
        }
    }
}
