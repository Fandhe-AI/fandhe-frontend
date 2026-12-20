//! `fandhe-frontend-dist-server`: TASK-9.1b。`fandhe-frontend-core` / `fandhe-frontend-app` / `fandhe-frontend-server` を
//! 単一実行ファイルへ統合し、コンパイル時埋め込みの静的アセット（`static/`）と
//! `fandhe-frontend-app` の SSR ページ（`/`・`/items/:id`）を配信する配布用サーバー。
//!
//! # クレート構成
//!
//! - [`mime`]: 拡張子 → `Content-Type` の固定表（`mime_guess` の代替）。
//! - [`assets`]: 静的アセット配信層。[`assets::AssetMode`] に応じて、`debug_assertions` かつ
//!   `not(feature = "force-embed")` では `static/` からの実行時読み込み、release または `force-embed` では
//!   `build.rs` 生成テーブルの完全一致検索に切り替える（TASK-10.1a）。
//! - [`routes`]: HTTP に依存しないルート解決層（[`routes::route_request`]）。ページは
//!   `fandhe_frontend_server::ssr::respond`（TASK-6.1c の SSR コア）へ委譲し、静的アセットは `assets::lookup` で解決する。
//! - [`encoding`]: `Accept-Encoding` の解釈。埋め込みアセットは build 時に br / gzip へ事前圧縮し、リクエストに応じて表現を選ぶ（#4209）。
//! - [`speculation`]: `Speculation-Rules` ヘッダとルール JSON の配信設定（既定 off、#4210）。
//! - `main.rs`: hyper 接続処理（テスト容易性のため HTTP 層と純粋なルーティング層を分離）。起動時にアセット配信
//!   モードを 1 行ログ出力し（[`assets::active_mode`]）、`SIGTERM`/`SIGINT` 受信時は graceful shutdown の各段を出力する。
//!
//! 開発モードは、パストラバーサル不能性（OWASP A01）と、リビルドなし反映（REQ-10: 毎回読み直し + `Cache-Control:
//! no-store`、[`routes::RouteResponse::cache_control`]）を維持する（詳細は `assets.rs`）。依存は REQ-3 の深さ上限（6）
//! のため `rust-embed`・`axum` を使わず `hyper` + `hyper-util` + `http-body-util` + `tokio` の直接構成（`Cargo.toml` 参照）。
//! HTML 文字列は独自に組み立てず（`routes` 参照）、`unsafe` も使わない（`docs/policy/unsafe-boundary.md` の対象外）。

#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[doc(hidden)]
pub mod asset_hash;
pub mod assets;
/// 計測専用ルート（feature `bench-route`、既定 off）。`src/bench_route.rs` 冒頭参照。
#[cfg(feature = "bench-route")]
#[doc(hidden)]
pub mod bench_route;
/// TASK-10.4a（イシュー #119、REQ-10）: `benches/rebuild_latency.rs` の判定・
/// サマリ整形ロジック。ベンチ本体からのみ利用する内部ユーティリティのため
/// `#[doc(hidden)]` とし、クレートの公開 API 面には含めない。
#[doc(hidden)]
pub mod bench_support;
/// `Accept-Encoding` の解釈と応答表現の選択（`src/encoding.rs` 冒頭参照）。
pub mod encoding;
/// 強い ETag の生成と `If-None-Match` 判定（`build.rs` と `#[path]` で共有、`src/etag.rs` 冒頭参照）。
#[doc(hidden)]
pub mod etag;
pub mod mime;
/// 事前圧縮の対象判定（`build.rs` と `#[path]` で共有、`src/precompress_policy.rs` 冒頭参照）。
#[doc(hidden)]
pub mod precompress_policy;
pub mod preload;
pub mod routes;
/// glue が import する snippet の `Link` 先読み断片（`build.rs` と `#[path]` で共有、`src/snippet_preload.rs` 冒頭参照）。
#[doc(hidden)]
pub mod snippet_preload;
/// Speculation Rules の配信設定（オプトイン、`src/speculation.rs` 冒頭参照、#4210）。
pub mod speculation;
/// `build.rs` の `OUT_DIR` から `CARGO_TARGET_DIR` を逆算する純粋関数
/// （`PATH` 監視ループで Cargo 生成物ディレクトリを除外するために使う）。`wasm_stage_cache`・`workspace_detect` と同様に
/// `build.rs` から `#[path]` でソースレベル共有する
/// （`src/target_dir.rs` 冒頭コメント参照）。
#[doc(hidden)]
pub mod target_dir;
#[cfg(test)]
mod test_scratch;
/// WASM ビルドステージの有効・無効判定（`FANDHE_FRONTEND_WASM_BUILD`）。
/// `wasm_stage_cache` と同様に `build.rs` から `#[path]` でソースレベル共有
/// する（`src/wasm_build_gate.rs` 冒頭コメント参照）。
#[doc(hidden)]
pub mod wasm_build_gate;
/// dist-server が配布する `fandhe-frontend-wasm-full` の feature 集合
/// （最小インタラクティブ構成、イシュー #2329）。`build.rs` と
/// `crates/wasm-full/tests/bundle_size.rs` が唯一の正として参照する
/// （`src/wasm_dist_features.rs` 冒頭コメント参照）。他の `#[path]` 共有
/// モジュールと同様に `#[doc(hidden)]` とする。
#[doc(hidden)]
pub mod wasm_dist_features;
/// wasm 成果物からビルド機の絶対パスを除く remap と漏れ検査（`build.rs`・`bundle_size.rs` と `#[path]` で共有、
/// `src/wasm_path_remap.rs` 冒頭コメント参照）。
#[doc(hidden)]
pub mod wasm_path_remap;
/// TASK-10.2c（イシュー #111）: `build.rs` の WASM ビルドステージ キャッシュ
/// 判定ロジック（fingerprint 計算・成果物完全性チェック）。`build.rs` 自身は
/// パッケージ自身の lib を `build-dependencies` にできないため、
/// `src/wasm_stage_cache.rs` を `#[path]` でソースレベル共有し、こちら側
/// （通常のクレートモジュール）では `cargo test` によるユニットテスト対象と
/// する。ベンチ本体からのみ利用する `bench_support` と同様、クレートの公開
/// API 面を汚さないよう `#[doc(hidden)]` とする。
#[doc(hidden)]
pub mod wasm_stage_cache;
/// `build.rs` がワークスペース内ビルドかパッケージ単体ビルド（`cargo publish`
/// の tarball 検証・crates.io 利用者ビルド等）かを判定する純粋関数。
/// `wasm_build_gate`・`wasm_stage_cache` と同様に `build.rs` から `#[path]` で
/// ソースレベル共有する（`src/workspace_detect.rs` 冒頭コメント参照）。
#[doc(hidden)]
pub mod workspace_detect;
