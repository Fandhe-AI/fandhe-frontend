//! `crates/cli/src/*.rs` の `#[cfg(test)]` ユニットテスト専用スクラッチ基点。
//!
//! 統合テスト（`tests/` 配下）は `env!("CARGO_TARGET_TMPDIR")` でコンパイル時に `<target>/tmp` を
//! 確定できる（cargo がテストバイナリのコンパイル時のみ設定する）。一方、本クレートの `src/*.rs`
//! 内 `#[cfg(test)]` はユニットテストバイナリとしてコンパイルされるため `CARGO_TARGET_TMPDIR` は
//! 設定されず、`env!("CARGO_TARGET_TMPDIR")` はコンパイルエラーになる。
//!
//! このため以下の優先順位で `<target>/tmp` 相当へ解決し、`/tmp`（world-writable な共有領域、
//! symlink/TOCTOU 面の温床）へは一切フォールバックしない:
//!
//! 1. 実行時 `CARGO_TARGET_TMPDIR`（明示上書き。特殊なテスト実行環境向け）
//! 2. 実行時 `CARGO_TARGET_DIR`（self-hosted runner の共有 `/cargo-target` 環境下では
//!    `/cargo-target/tmp` に収束し、統合テストの `env!("CARGO_TARGET_TMPDIR")` と同一の
//!    管理範囲に閉じる）
//! 3. `env!("CARGO_MANIFEST_DIR")` 基準のローカル既定レイアウト（`<repo>/target/tmp`。
//!    `.cargo/config.toml` の `build.target-dir` 指定は環境変数からは見えない既知の限界だが、
//!    その場合もリポジトリ内 `target/tmp` に収まり `/tmp` へは落ちない）

use std::path::PathBuf;

/// ユニットテスト用スクラッチルートを返す。呼び出し側は返されたディレクトリ
/// 配下にプロセス ID・ナノ秒等で一意な子ディレクトリを作って使う
/// （本関数自身はディレクトリの作成のみ行い、一意性の担保は呼び出し側の
/// 責務。既存呼び出しパターン踏襲）。
pub(crate) fn scratch_root() -> PathBuf {
    let root = std::env::var("CARGO_TARGET_TMPDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            std::env::var("CARGO_TARGET_DIR")
                .map(|d| PathBuf::from(d).join("tmp"))
                .unwrap_or_else(|_| {
                    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp")
                })
        });
    let _ = std::fs::create_dir_all(&root);
    root
}
