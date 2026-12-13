//! HTTP に依存しないルート解決層。
//!
//! `main.rs` から呼ばれる純粋関数 [`route_request`] を提供する。`hyper` / `tokio` を知らず、`&str` のパスを受け取り
//! [`RouteResponse`]（ステータス・Content-Type・ボディ）を返す同期関数なので、`tests/routes.rs` とユニットテストが
//! サーバー起動なしでルーティング・エスケープ回帰を検証できる。
//!
//! ルーティング方針:
//!
//! 1. `/static/` プレフィックスは、まずハッシュ付き URL（[`assets::lookup_hashed`]）、次に論理 URL
//!    （[`assets::lookup`]）の順で解決する。いずれもパストラバーサル不能（`assets.rs` 参照 — TASK-10.1a）。
//! 2. それ以外は [`fandhe_frontend_server::ssr::respond`]（TASK-6.1c の SSR コア）へ委譲し、[`RouteResponse`] へ詰め替える。
//!    `ssr` 内部の `Router` はワイルドカード（`*path`）に対応しないため、`/static/` は手動のプレフィックス判定で補う。
//!    HTML 応答は [`assets::rewrite_asset_refs`] で `src`/`href` の論理 URL をハッシュ付き URL へ置き換える。
//! 3. いずれにも一致しなければ 404（本文は固定文言のみで内部パス等を含めない、`security.md`）。
//!
//! キャッシュ方針（[`cache_policy`] が唯一の定義場所）:
//!
//! | 経路 | 本番（Embedded） | 開発（DevFilesystem） |
//! |---|---|---|
//! | ハッシュ付きアセット | [`CACHE_IMMUTABLE`] | 該当なし（404） |
//! | 論理 URL のアセット | [`CACHE_REVALIDATE`] | [`CACHE_DEV_NO_STORE`]（REQ-10 即時反映） |
//! | SSR ページ・404 | [`CACHE_REVALIDATE`] | [`CACHE_REVALIDATE`] |
//!
//! ETag: status 200 の応答はすべて本文由来の強い ETag（[`crate::etag`]）を持つ。埋め込みアセットは build 時に確定した値、
//! それ以外（SSR ページ・開発モードのアセット・計測ルート）は最終本文から毎回計算する。ページはパスから決定的に生成され
//! 本文が変われば値も変わるため、`no-cache` の再検証で転送量を省ける。描画後でないと値が定まらないので、304 でも描画時間は
//! 減らない。404 などの非 200 には付けない。
//!
//! 事前圧縮（#4209）: 埋め込みアセットが br / gzip 表現を持つとき、[`AcceptEncoding`] から [`AcceptEncoding::select`] で表現を選び、
//! 本文・ETag・`content_encoding` をその表現にする。表現を持つアセットはどの表現でも `vary` を付ける（共有キャッシュが表現を
//! 取り違えないため）。開発モード・SSR ページ・404・計測ルートは常に無圧縮で、`vary` も `content_encoding` も付けない。
//!
//! Speculation Rules と bfcache（#4210）: [`SpeculationMode`] が `Off` 以外のとき、200 の HTML ページにだけ
//! `Speculation-Rules` ヘッダ値（[`RouteResponse::speculation_rules`]）を付け、ルール JSON を [`speculation::RULES_PATH`]
//! で配る。`Off` では本文・ヘッダとも従来と同一。ページは常に `no-cache` で、bfcache を阻害する `no-store` にしない
//! （`no-store` は開発モードの論理 URL アセットだけ）。
//!
//! 論理 URL を残すのは、アセット内部の固定名参照（ESM import・wasm-bindgen glue の `_bg.wasm`）が解決できる必要があるため。
//!
//! 既定エスケープの引き継ぎ（REQ-1）: ページ本文は `ssr::respond` 経由で [`fandhe_frontend_app::list_page`] /
//! [`fandhe_frontend_app::detail_page`] / [`fandhe_frontend_app::page_shell`]（`fandhe_frontend_core::text` で既定
//! エスケープ済み）だけを呼び、本モジュールが独自に `format!` で HTML を組み立てることはない
//! （`coding-rust.md`「HTML 文字列の直接組み立て禁止」）。

use crate::assets::{self, EmbeddedAsset};
use crate::encoding::{AcceptEncoding, ContentCoding};
use crate::etag::etag_for;
use crate::mime::content_type_for_path;
use crate::preload;
use crate::speculation::{self, SpeculationMode};
use fandhe_frontend_server::ssr::respond;
use std::borrow::Cow;

/// ハッシュ付きアセット用。URL が内容で変わるため再検証を要さない。
pub const CACHE_IMMUTABLE: &str = "public, max-age=31536000, immutable";
/// ページ・論理 URL 用。毎回オリジンへ再検証させる（共有キャッシュへ `public` は付けない）。
pub const CACHE_REVALIDATE: &str = "no-cache";
/// 開発モードの論理 URL 用。即時反映（REQ-10）のため保存させない。
pub const CACHE_DEV_NO_STORE: &str = "no-store";

/// 応答の経路種別（キャッシュ方針の入力）。
#[derive(Clone, Copy)]
enum RouteKind {
    HashedAsset,
    Asset,
    Page,
    NotFound,
}

/// 経路種別とアセット配信モードから `Cache-Control` の固定文言を決める。
fn cache_policy(kind: RouteKind, mode: assets::AssetMode) -> &'static str {
    match (kind, mode) {
        (RouteKind::HashedAsset, _) => CACHE_IMMUTABLE,
        (RouteKind::Asset, assets::AssetMode::DevFilesystem) => CACHE_DEV_NO_STORE,
        (RouteKind::Asset, assets::AssetMode::Embedded)
        | (RouteKind::Page, _)
        | (RouteKind::NotFound, _) => CACHE_REVALIDATE,
    }
}

/// [`route_request`] の返り値。`main.rs` がこれを HTTP レスポンスへ変換する。
pub struct RouteResponse {
    /// HTTP ステータスコード。
    pub status: u16,
    /// 固定文言の `Content-Type`（リクエスト由来文字列を含まない）。
    pub content_type: &'static str,
    /// レスポンスボディ（HTML は既定エスケープ済み UTF-8、アセットは埋め込み済みバイト列）。
    pub body: Vec<u8>,
    /// `Some` のとき `main.rs` が `Cache-Control` ヘッダとして付与する固定文言。
    ///
    /// 値は [`cache_policy`] が返す固定の `&'static str` のみで、リクエスト由来文字列をヘッダへ流さない
    /// （ヘッダインジェクション対策、`security.md`）。経路別の方針はモジュール doc の表を参照。
    pub cache_control: Option<&'static str>,
    /// status 200 のとき `Some`。本文のハッシュと長さだけから作る強い ETag（引用符込み・文字種は `"` `0-9a-f` `-` のみ）で、
    /// リクエスト由来文字列を含まない。
    pub etag: Option<Cow<'static, str>>,
    /// 事前圧縮表現を返すときの `Content-Encoding` の固定値（`br` / `gzip`）。無圧縮では `None`。
    pub content_encoding: Option<&'static str>,
    /// 事前圧縮表現を持つアセットでは `Some("Accept-Encoding")`（無圧縮を返す場合も含む）。固定文言のみ。
    pub vary: Option<&'static str>,
    /// `Speculation-Rules` ヘッダ値。モードが有効な 200 の HTML ページにだけ `Some`（[`speculation::HEADER_VALUE`] 固定）。
    ///
    /// 値はコンパイル時固定の `&'static str` のみで、リクエスト・環境変数の文字列をヘッダへ流さない
    /// （ヘッダインジェクション対策、`security.md`）。
    pub speculation_rules: Option<&'static str>,
    /// `Link` ヘッダ値。wasm を出荷し、hydrate script を参照する 200 の HTML ページにだけ `Some`（[`preload::LINK_HEADER_VALUE`] 固定）。
    ///
    /// 値はコンパイル時固定の `&'static str` のみで、リクエストの文字列をヘッダへ流さない（ヘッダインジェクション対策）。
    pub link: Option<&'static str>,
}

/// `Vary` の固定値。
const VARY_ACCEPT_ENCODING: &str = "Accept-Encoding";

/// リクエストパス（クエリ文字列を含んでよい。`fandhe_frontend_server::ssr::respond` 内部
/// の `Router::resolve` が `?` 以降を切り落とす）を解決し、[`RouteResponse`]
/// を返す。`main.rs` の hyper サービス関数から 1 リクエストにつき 1 回呼ばれる。
///
/// `accept` は埋め込みアセットの表現選択にだけ使う（[`AcceptEncoding::IDENTITY`] で常に無圧縮）。
/// `speculation` は Speculation Rules の配信モード（[`SpeculationMode::Off`] で従来と同一の応答）。
pub fn route_request(
    path: &str,
    accept: AcceptEncoding,
    speculation: SpeculationMode,
) -> RouteResponse {
    #[cfg(feature = "bench-route")]
    if path == crate::bench_route::PATH {
        return finish(crate::bench_route::response());
    }
    let mut response = finish(resolve(path, accept, speculation));
    if response.status == 200 && response.content_type.starts_with("text/html") {
        response.speculation_rules = speculation.header_value();
    }
    response
}

/// 200 で ETag が未設定なら本文から計算する。
fn finish(mut response: RouteResponse) -> RouteResponse {
    if response.status == 200 && response.etag.is_none() {
        response.etag = Some(Cow::Owned(etag_for(&response.body)));
    }
    response
}

fn resolve(path: &str, accept: AcceptEncoding, speculation: SpeculationMode) -> RouteResponse {
    if path.split('?').next() == Some(speculation::RULES_PATH) {
        if let Some(json) = speculation.rules_json() {
            return RouteResponse {
                status: 200,
                content_type: speculation::RULES_CONTENT_TYPE,
                body: json.as_bytes().to_vec(),
                cache_control: Some(CACHE_REVALIDATE),
                etag: None,
                content_encoding: None,
                vary: None,
                speculation_rules: None,
                link: None,
            };
        }
    }
    let mode = assets::active_mode();
    if let Some(asset_path) = path.split('?').next().filter(|p| p.starts_with("/static/")) {
        if let Some(asset) = assets::lookup_hashed_entry(asset_path) {
            return embedded_asset_response(asset, RouteKind::HashedAsset, accept);
        }
        return match mode {
            assets::AssetMode::Embedded => assets::embedded_entry(asset_path)
                .map_or_else(not_found, |asset| {
                    embedded_asset_response(asset, RouteKind::Asset, accept)
                }),
            // 開発モードは常に無圧縮。ETag は最新バイト列から `route_request` が計算する（REQ-10）。
            assets::AssetMode::DevFilesystem => match assets::lookup(asset_path) {
                Some(bytes) => RouteResponse {
                    etag: None,
                    status: 200,
                    content_type: content_type_for_path(asset_path),
                    body: bytes.into_owned(),
                    cache_control: Some(cache_policy(RouteKind::Asset, mode)),
                    content_encoding: None,
                    vary: None,
                    speculation_rules: None,
                    link: None,
                },
                None => not_found(),
            },
        };
    }

    // ページ解決の実体は `fandhe_frontend_server::ssr::respond`（TASK-6.1c の SSR コア）
    // に一本化されている。本モジュールは HTTP レスポンス表現への詰め替えのみ
    // 行い、`fandhe-frontend-app` のページ関数を直接呼ばない（重複実装の回避、REQ-6）。
    match respond(path) {
        Some(ssr_response) => {
            let is_html = ssr_response.content_type.starts_with("text/html");
            let link =
                (is_html && ssr_response.status == 200 && preload::applies(&ssr_response.body))
                    .then_some(preload::LINK_HEADER_VALUE);
            let body = if is_html {
                match assets::rewrite_asset_refs(&ssr_response.body) {
                    std::borrow::Cow::Borrowed(_) => ssr_response.body.into_bytes(),
                    std::borrow::Cow::Owned(rewritten) => rewritten.into_bytes(),
                }
            } else {
                ssr_response.body.into_bytes()
            };
            RouteResponse {
                status: ssr_response.status,
                content_type: ssr_response.content_type,
                body,
                cache_control: Some(cache_policy(RouteKind::Page, mode)),
                etag: None,
                content_encoding: None,
                vary: None,
                speculation_rules: None,
                link,
            }
        }
        None => not_found(),
    }
}

/// 未一致パス共通の 404 応答。内部パス・スタックトレース等の機微情報を
/// 含まない固定文言のみ返す（`security.md`「機微情報の露出」）。
fn not_found() -> RouteResponse {
    RouteResponse {
        status: 404,
        content_type: "text/plain; charset=utf-8",
        body: b"404 Not Found".to_vec(),
        cache_control: Some(cache_policy(RouteKind::NotFound, assets::active_mode())),
        etag: None,
        content_encoding: None,
        vary: None,
        speculation_rules: None,
        link: None,
    }
}

/// 埋め込みアセットの 200 応答。事前圧縮表現を持つなら `accept` で表現を選び、ETag も表現ごとの値にする。
fn embedded_asset_response(
    asset: &'static EmbeddedAsset,
    kind: RouteKind,
    accept: AcceptEncoding,
) -> RouteResponse {
    let coding = accept.select(asset.br.is_some(), asset.gzip.is_some());
    let variant = match coding {
        ContentCoding::Br => asset.br,
        ContentCoding::Gzip => asset.gzip,
        ContentCoding::Identity => None,
    };
    let (etag, bytes, content_encoding) = match variant {
        Some(v) => (v.etag, v.bytes, coding.as_header_value()),
        None => (asset.etag, asset.bytes, None),
    };
    RouteResponse {
        status: 200,
        content_type: content_type_for_path(asset.path),
        body: bytes.to_vec(),
        cache_control: Some(cache_policy(kind, assets::active_mode())),
        etag: Some(Cow::Borrowed(etag)),
        content_encoding,
        vary: (asset.br.is_some() || asset.gzip.is_some()).then_some(VARY_ACCEPT_ENCODING),
        speculation_rules: None,
        link: None,
    }
}

#[cfg(test)]
mod tests {
    #[cfg(not(all(debug_assertions, not(feature = "force-embed"))))]
    use crate::assets;
    use crate::encoding::AcceptEncoding;
    use crate::etag::etag_for;
    use crate::speculation::{self, SpeculationMode};

    fn with_mode(path: &str, mode: SpeculationMode) -> super::RouteResponse {
        super::route_request(path, AcceptEncoding::IDENTITY, mode)
    }

    const MODES: [SpeculationMode; 3] = [
        SpeculationMode::Off,
        SpeculationMode::Prefetch,
        SpeculationMode::Prerender,
    ];

    fn route_request(path: &str) -> super::RouteResponse {
        super::route_request(path, AcceptEncoding::IDENTITY, SpeculationMode::Off)
    }

    fn route_with(path: &str, accept: &str) -> super::RouteResponse {
        super::route_request(
            path,
            AcceptEncoding::parse([accept.as_bytes()]),
            SpeculationMode::Off,
        )
    }

    fn body_as_string(bytes: &[u8]) -> String {
        String::from_utf8(bytes.to_vec()).expect("HTML body is UTF-8")
    }

    #[test]
    fn list_page_route_returns_200_and_escapes_xss_payload_title() {
        let response = route_request("/");
        assert_eq!(response.status, 200);
        assert_eq!(response.content_type, "text/html; charset=utf-8");
        let html = body_as_string(&response.body);
        // demo_items()[1] の title は `<script>...` の XSS ペイロード。
        // 既定エスケープ（REQ-1）により `&lt;script&gt;` として出力される
        // ことを固定する回帰テスト（網羅的な統合テストは TASK-9.4 のスコープ）。
        assert!(html.contains("&lt;script&gt;"));
        assert!(!html.contains("<script>alert"));
    }

    #[test]
    fn detail_page_route_returns_200_for_known_id_and_404_for_unknown_id() {
        let found = route_request("/items/1");
        assert_eq!(found.status, 200);
        assert!(body_as_string(&found.body).contains("Rust 製フロントエンド基盤の構想"));

        let missing = route_request("/items/999");
        assert_eq!(missing.status, 404);
    }

    #[test]
    fn static_asset_route_serves_embedded_view_transitions_js() {
        let response = route_request("/static/view-transitions.js");
        assert_eq!(response.status, 200);
        assert_eq!(response.content_type, "text/javascript; charset=utf-8");
        assert!(body_as_string(&response.body).contains("withViewTransition"));
    }

    #[test]
    fn static_asset_traversal_attempts_return_404() {
        // assets::lookup の完全一致検索により、`../` を含むパス・URL エンコード
        // 済みパスのいずれもテーブルに一致せず 404 になることを固定する
        // （OWASP A01 パストラバーサル回帰テスト）。
        assert_eq!(route_request("/static/../Cargo.toml").status, 404);
        assert_eq!(route_request("/static/..%2FCargo.toml").status, 404);
    }

    #[test]
    fn page_routes_with_query_string_resolve_like_bare_paths() {
        // `route_request` 自体はクエリを剥がさず `fandhe_frontend_server::router::Router::resolve`
        // に生パスを渡す（本ファイル冒頭のドキュメンテーションコメント参照）。
        // `Router::resolve` 内部の `path.split_once('?')` によるクエリ除去
        // （`server/src/router.rs`）に暗黙依存しているため、その挙動をこちらの
        // 層でも固定する回帰テスト（Review 指摘: テストギャップの解消）。
        let list_with_query = route_request("/?utm=1");
        assert_eq!(list_with_query.status, 200);
        assert_eq!(list_with_query.body, route_request("/").body);

        let detail_with_query = route_request("/items/1?utm=1&ref=x");
        assert_eq!(detail_with_query.status, 200);
        assert_eq!(detail_with_query.body, route_request("/items/1").body);
    }

    #[test]
    fn unknown_path_returns_404_without_leaking_internal_details() {
        let response = route_request("/no-such-page");
        assert_eq!(response.status, 404);
        let body = body_as_string(&response.body);
        assert!(!body.contains("Cargo"));
        assert!(!body.contains("/home/"));
    }

    #[test]
    fn page_and_404_responses_revalidate() {
        for p in ["/", "/items/1", "/items/999", "/no-such-page"] {
            assert_eq!(route_request(p).cache_control, Some("no-cache"), "{p}");
        }
    }

    #[test]
    fn ok_responses_have_content_etag_and_404_has_none() {
        for p in ["/", "/items/1", "/static/view-transitions.js"] {
            let r = route_request(p);
            assert_eq!(r.etag.as_deref(), Some(etag_for(&r.body).as_str()), "{p}");
            assert_eq!(route_request(p).etag, r.etag, "{p}");
        }
        assert_ne!(route_request("/").etag, route_request("/items/1").etag);
        assert!(route_request("/no-such-page").etag.is_none());
        assert!(route_request("/static/nope.js").etag.is_none());
    }

    #[cfg(not(all(debug_assertions, not(feature = "force-embed"))))]
    #[test]
    fn embedded_mode_logical_and_hashed_assets_share_etag() {
        let logical = route_request("/static/view-transitions.js");
        let hashed_url = assets::hashed_url("/static/view-transitions.js").expect("hashed alias");
        assert_eq!(route_request(hashed_url).etag, logical.etag);
        assert_eq!(
            logical.etag.as_deref(),
            Some(etag_for(&logical.body).as_str())
        );
    }

    #[test]
    fn page_bodies_match_ssr_respond_byte_for_byte() {
        for p in ["/", "/items/1", "/items/999"] {
            // Embedded モードでは論理 URL がハッシュ付き URL へ書き換わるため、同じ書き換えを経た値と比べる。
            let ssr = fandhe_frontend_server::ssr::respond(p).expect("page resolves");
            let expected = crate::assets::rewrite_asset_refs(&ssr.body)
                .into_owned()
                .into_bytes();
            assert_eq!(route_request(p).body, expected, "{p}");
        }
    }

    #[test]
    fn cache_policy_table_is_fixed() {
        use super::{cache_policy, RouteKind::*};
        use crate::assets::AssetMode::{DevFilesystem, Embedded};
        assert_eq!(cache_policy(HashedAsset, Embedded), super::CACHE_IMMUTABLE);
        assert_eq!(cache_policy(Asset, Embedded), "no-cache");
        assert_eq!(cache_policy(Asset, DevFilesystem), "no-store");
        for mode in [Embedded, DevFilesystem] {
            assert_eq!(cache_policy(Page, mode), "no-cache");
            assert_eq!(cache_policy(NotFound, mode), "no-cache");
        }
        assert_eq!(
            super::CACHE_IMMUTABLE,
            "public, max-age=31536000, immutable"
        );
    }

    // 静的アセット応答の `cache_control` はビルド構成（開発 / 本番モード）で変わるため、
    // `assets.rs` の `active_mode_is_*` テストと同じ cfg ゲートでモードごとに固定する。
    #[cfg(all(debug_assertions, not(feature = "force-embed")))]
    #[test]
    fn static_asset_response_sets_no_store_cache_control_in_dev_filesystem_mode() {
        let response = route_request("/static/view-transitions.js");
        assert_eq!(response.status, 200);
        assert_eq!(response.cache_control, Some("no-store"));
    }

    #[cfg(not(all(debug_assertions, not(feature = "force-embed"))))]
    #[test]
    fn embedded_mode_hashed_asset_is_immutable_and_logical_asset_revalidates() {
        let logical = route_request("/static/view-transitions.js");
        assert_eq!(logical.status, 200);
        assert_eq!(logical.cache_control, Some("no-cache"));

        let hashed_url = assets::hashed_url("/static/view-transitions.js").expect("hashed alias");
        let hashed = route_request(hashed_url);
        assert_eq!(hashed.status, 200);
        assert_eq!(hashed.content_type, "text/javascript; charset=utf-8");
        assert_eq!(hashed.body, logical.body);
        assert_eq!(
            hashed.cache_control,
            Some("public, max-age=31536000, immutable")
        );
    }

    #[cfg(all(debug_assertions, not(feature = "force-embed")))]
    #[test]
    fn dev_mode_hashed_urls_are_not_found() {
        assert_eq!(
            route_request("/static/view-transitions.0000000000000000.js").status,
            404
        );
    }

    #[cfg(not(feature = "bench-route"))]
    #[test]
    fn bench_route_is_absent_by_default() {
        assert_eq!(route_request("/__bench/ssr-rows-1k").status, 404);
    }

    #[cfg(feature = "bench-route")]
    #[test]
    fn bench_route_serves_escaped_1k_rows_when_enabled() {
        let response = route_request("/__bench/ssr-rows-1k");
        assert_eq!(response.status, 200);
        assert_eq!(response.content_type, "text/html; charset=utf-8");
        let html = body_as_string(&response.body);
        assert_eq!(html.matches("<tr").count(), 1000);
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert_eq!(
            response.etag.as_deref(),
            Some(etag_for(&response.body).as_str())
        );
    }

    #[cfg(not(all(debug_assertions, not(feature = "force-embed"))))]
    #[test]
    fn embedded_mode_serves_negotiated_precompressed_variants() {
        let logical = "/static/view-transitions.js";
        let hashed = assets::hashed_url(logical).expect("hashed alias");
        let identity = route_request(logical);
        assert_eq!(identity.vary, Some("Accept-Encoding"));
        assert_eq!(identity.content_encoding, None);
        for path in [logical, hashed] {
            let br = route_with(path, "br");
            assert_eq!(br.content_encoding, Some("br"), "{path}");
            assert_eq!(br.vary, Some("Accept-Encoding"), "{path}");
            assert_eq!(br.etag.as_deref(), Some(etag_for(&br.body).as_str()));
            assert_ne!(br.etag, identity.etag);
            assert!(br.body.len() < identity.body.len());
            assert_eq!(br.content_type, identity.content_type);
            assert_eq!(br.cache_control, route_request(path).cache_control);

            let gz = route_with(path, "gzip, deflate");
            assert_eq!(gz.content_encoding, Some("gzip"), "{path}");
            assert_eq!(&gz.body[..3], &[0x1f, 0x8b, 0x08]);
            assert_ne!(gz.etag, br.etag);

            let refused = route_with(path, "br;q=0, gzip;q=0");
            assert_eq!(refused.body, identity.body);
            assert_eq!(refused.vary, Some("Accept-Encoding"));
        }
    }

    #[cfg(all(debug_assertions, not(feature = "force-embed")))]
    #[test]
    fn dev_mode_assets_are_never_compressed() {
        let r = route_with("/static/view-transitions.js", "br, gzip");
        assert_eq!(r.status, 200);
        assert_eq!((r.content_encoding, r.vary), (None, None));
    }

    #[test]
    fn pages_and_404_ignore_accept_encoding() {
        for p in ["/", "/items/1", "/items/999", "/no-such-page"] {
            let r = route_with(p, "br, gzip");
            assert_eq!((r.content_encoding, r.vary), (None, None), "{p}");
            assert_eq!(r.body, route_request(p).body, "{p}");
        }
    }

    #[test]
    fn off_never_sets_speculation_header_and_rules_path_is_404() {
        for p in [
            "/",
            "/items/1",
            "/items/999",
            "/static/view-transitions.js",
            "/no-such-page",
        ] {
            assert_eq!(
                with_mode(p, SpeculationMode::Off).speculation_rules,
                None,
                "{p}"
            );
        }
        assert_eq!(
            with_mode(speculation::RULES_PATH, SpeculationMode::Off).status,
            404
        );
    }

    #[test]
    fn enabled_modes_tag_only_html_200_pages() {
        for mode in [SpeculationMode::Prefetch, SpeculationMode::Prerender] {
            for p in ["/", "/items/1"] {
                assert_eq!(
                    with_mode(p, mode).speculation_rules,
                    Some(speculation::HEADER_VALUE),
                    "{p}"
                );
            }
            for p in [
                "/items/999",
                "/static/view-transitions.js",
                "/no-such-page",
                speculation::RULES_PATH,
            ] {
                assert_eq!(with_mode(p, mode).speculation_rules, None, "{p}");
            }
        }
    }

    #[test]
    fn rules_json_response_is_fixed_and_revalidated() {
        for mode in [SpeculationMode::Prefetch, SpeculationMode::Prerender] {
            for p in [speculation::RULES_PATH, "/speculation-rules.json?x=1"] {
                let r = with_mode(p, mode);
                assert_eq!(r.status, 200);
                assert_eq!(r.content_type, speculation::RULES_CONTENT_TYPE);
                assert_eq!(r.body, mode.rules_json().unwrap().as_bytes());
                assert_eq!(r.cache_control, Some("no-cache"));
                assert_eq!(r.etag.as_deref(), Some(etag_for(&r.body).as_str()));
                assert!(r.vary.is_none() && r.content_encoding.is_none());
            }
        }
    }

    #[test]
    fn pages_stay_bfcache_eligible_in_every_mode() {
        for mode in MODES {
            for p in ["/", "/items/1", "/items/999", speculation::RULES_PATH] {
                let r = with_mode(p, mode);
                assert_ne!(r.cache_control, Some("no-store"), "{p} {mode:?}");
            }
            assert_eq!(with_mode("/", mode).cache_control, Some("no-cache"));
        }
    }

    #[test]
    fn page_bodies_are_identical_across_modes() {
        for p in ["/", "/items/1"] {
            let base = with_mode(p, SpeculationMode::Off);
            for mode in MODES {
                let r = with_mode(p, mode);
                assert_eq!(r.body, base.body, "{p} {mode:?}");
                assert_eq!(r.etag, base.etag, "{p} {mode:?}");
            }
        }
    }

    #[cfg(feature = "bench-route")]
    #[test]
    fn bench_route_never_gets_speculation_header() {
        let r = with_mode("/__bench/ssr-rows-1k", SpeculationMode::Prerender);
        assert_eq!(r.status, 200);
        assert_eq!(r.speculation_rules, None);
    }
}
