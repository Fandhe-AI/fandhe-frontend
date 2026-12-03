//! `fandhe-frontend-server`: SSR / SSG / 単一バイナリ配布のエントリが共有する共通コア。
//!
//! 外部依存ゼロ（`Cargo.toml` 参照）で、HTTP ソケット層は持たない。HTTP 配信は
//! `fandhe-frontend-dist-server` が [`ssr::respond`] を呼んで担う（`docs/api/app-api.md` 第 4 節）。
//!
//! - [`router`]: HTTP・HTML を知らないパスマッチングルーター。
//! - [`ssr`]: ページ関数を分岐なく呼び、パスをステータス・Content-Type・既定エスケープ済み HTML へ変換する。
//! - [`ssg`]: [`ssr::respond`] の出力をそのままファイルへ書き出す。SSR/SSG の出力は一致する（REQ-6）。
//!
//! # 既定エスケープの引き継ぎ（REQ-1）
//!
//! 本クレートは HTML 文字列を組み立てない。[`router::Params`] を画面へ出力する呼び出し元は、
//! `fandhe_frontend_core::text` / `fandhe_frontend_core::el` の attrs 経由で既定エスケープを通すこと
//! （router は生文字列を返すだけでエスケープしない）。

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod router;
pub mod ssg;
pub mod ssr;
