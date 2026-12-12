//! 単一バイナリ配布経路での XSS エスケープ維持を検証する統合テスト（TASK-9.4。REQ-9 受け入れ
//! 基準「単一バイナリでの XSS エスケープ（REQ-1）が維持されること」に対応）。
//!
//! # 既存テストとの違い
//!
//! - `core/tests/xss_escape.rs`（`render()` のエスケープ固定）と `dist-server/tests/routes.rs`
//!   （`routes::route_request()` の公開契約固定。プロセス・TCP なし）。
//! - `dist-server/tests/boot.rs`: 実バイナリ起動の検証が主で、XSS は `/` の部分一致 1 本。
//! - **本ファイル**: PoC-4（`docs/spec/03-poc/single-binary-distribution/`）の
//!   `curl http://127.0.0.1:3101/items/2` の手動実測を自動化し、実バイナリ・hyper を貫通する
//!   エスケープ維持を固定する。一覧・詳細ページ双方、in-process SSR 出力とのバイト列完全一致、
//!   percent-encoded ペイロードの非反射を扱う。
//!
//! # モードカバレッジ
//!
//! 既定の `cargo test` は `AssetMode::DevFilesystem`、CI の `dist-server-embedded-mode`
//! ジョブ（`--features force-embed`）は `AssetMode::Embedded` で実行する（本文の生成はモード非依存）。
//!
//! `coding-rust.md` に従い XSS 回帰テストは削除・弱体化せず、`#[ignore]` でごまかさない。
//! `fandhe_frontend_server` は通常 `[dependencies]` なので `[dev-dependencies]` は空のまま（REQ-3）。

mod support;

use support::{response_body, send_http_request, spawn_and_wait_for_port, status_code};

/// `demo_items()[1]`（id="2"）の title に埋め込まれた XSS ペイロード
/// （`app/src/lib.rs` 参照）と、`fandhe_frontend_core::escape` の写像
/// （`&`→`&amp;` / `<`→`&lt;` / `>`→`&gt;` / `"`→`&quot;` / `'`→`&#x27;`）
/// に基づく、期待されるエスケープ済み表現。
const ESCAPED_SCRIPT_TAG: &str = "&lt;script&gt;alert(&#x27;xss&#x27;)&lt;/script&gt;";
const ESCAPED_IMG_TAG: &str = "&lt;img src=x onerror=alert(1)&gt;";

/// 上記の生（未エスケープ）表現。応答に含まれてはならない。
const RAW_SCRIPT_TAG: &str = "<script>alert('xss')</script>";
const RAW_IMG_TAG: &str = "<img src=x onerror=alert(1)>";

#[test]
fn detail_page_via_binary_escapes_xss_payload() {
    let (_guard, port) = spawn_and_wait_for_port(
        std::path::Path::new(env!("CARGO_BIN_EXE_dist-server")),
        None,
    );

    let response = send_http_request(port, "GET", "/items/2");

    assert_eq!(status_code(&response), 200);
    let body = response_body(&response);
    assert!(
        body.contains(ESCAPED_SCRIPT_TAG),
        "detail page must contain the escaped <script> representation (REQ-1): {body}"
    );
    assert!(
        body.contains(ESCAPED_IMG_TAG),
        "detail page must contain the escaped <img> representation (REQ-1): {body}"
    );
    assert!(
        !body.contains(RAW_SCRIPT_TAG),
        "detail page must not contain the raw <script> payload (REQ-1 regression guard): {body}"
    );
    assert!(
        !body.contains(RAW_IMG_TAG),
        "detail page must not contain the raw <img> payload (REQ-1 regression guard): {body}"
    );
}

#[test]
fn list_page_via_binary_escapes_xss_payload() {
    let (_guard, port) = spawn_and_wait_for_port(
        std::path::Path::new(env!("CARGO_BIN_EXE_dist-server")),
        None,
    );

    let response = send_http_request(port, "GET", "/");

    assert_eq!(status_code(&response), 200);
    let body = response_body(&response);
    assert!(
        body.contains(ESCAPED_SCRIPT_TAG),
        "list page must contain the escaped <script> representation (REQ-1): {body}"
    );
    assert!(
        body.contains(ESCAPED_IMG_TAG),
        "list page must contain the escaped <img> representation (REQ-1): {body}"
    );
    assert!(
        !body.contains(RAW_SCRIPT_TAG),
        "list page must not contain the raw <script> payload (REQ-1 regression guard): {body}"
    );
    assert!(
        !body.contains(RAW_IMG_TAG),
        "list page must not contain the raw <img> payload (REQ-1 regression guard): {body}"
    );
}

/// トランスポート層（hyper・`routes.rs` の詰め替え）がエスケープ済み HTML を
/// 一切変換しないことの構造的証明。実バイナリ・TCP 越しの応答本文が、
/// 同一プロセス内で `fandhe_frontend_server::ssr::respond` を直接呼んだ場合の出力と
/// バイト列完全一致することを検証する（`route_request`・`main.rs` の詰め
/// 替えが余分な変換を挟まないことの回帰テスト）。
#[test]
fn http_body_matches_in_process_ssr_output_byte_for_byte() {
    let (_guard, port) = spawn_and_wait_for_port(
        std::path::Path::new(env!("CARGO_BIN_EXE_dist-server")),
        None,
    );

    for path in ["/", "/items/2"] {
        let response = send_http_request(port, "GET", path);
        assert_eq!(status_code(&response), 200);
        let http_body = response_body(&response);

        let in_process = fandhe_frontend_server::ssr::respond(path)
            .unwrap_or_else(|| panic!("in-process ssr::respond must resolve path {path}"));

        // Embedded モードのみ、論理 URL がハッシュ付き URL へ書き換わる（それ以外は同一）。
        let expected = fandhe_frontend_dist_server::assets::rewrite_asset_refs(&in_process.body);
        assert_eq!(
            http_body.as_bytes(),
            expected.as_bytes(),
            "HTTP body for {path} must match in-process SSR output byte-for-byte"
        );
    }
}

/// 反射型 XSS の否定: percent-encode されたペイロードを未知の `id` として
/// 送っても、応答（固定文言の 404 本文）に生ペイロードもエコーバック
/// （percent-encoded のまま）も含まれないことを固定する。
///
/// ルーターは percent-decode を行わない設計（`server/src/router.rs`、
/// out-of-scope-tracking 済み事項）のため、当該 id は「未知の id」として
/// 404 に解決される。生の `<` `>` を含むリクエストラインは hyper 側で
/// 400 になり得るため、本テストは percent-encoded 形のみを送る。
#[test]
fn unknown_item_id_with_payload_is_not_reflected() {
    let (_guard, port) = spawn_and_wait_for_port(
        std::path::Path::new(env!("CARGO_BIN_EXE_dist-server")),
        None,
    );

    let response = send_http_request(port, "GET", "/items/%3Cscript%3Ealert(1)%3C%2Fscript%3E");

    // 未知の id は `fandhe_frontend_server::ssr::respond` が 404 ステータス +
    // `detail_page(None)` の固定文言 HTML（「見つかりません」等）を返す契約
    // （`server/src/ssr.rs` の doc 参照）。`routes::not_found()` の
    // プレーンテキスト固定文言（`/static/` 未一致・完全未一致パス用）とは
    // 別経路のため、ここでは「固定文言 HTML であること」自体は
    // `server/tests`（TASK-6.1c 系）の責務とし、本テストは「入力ペイロードが
    // どちらの形でも反射されないこと」のみを検証する。
    assert_eq!(status_code(&response), 404);
    assert!(
        !response.contains("<script>alert(1)</script>"),
        "response must not reflect the raw payload anywhere: {response}"
    );
    assert!(
        !response.contains("%3Cscript%3E"),
        "response must not echo back the percent-encoded payload anywhere: {response}"
    );
}
