// `server/src/ssg.rs` の unit test（`cfg(test)`）と `server/tests/three_mode_integration.rs`
// 等の integration test の双方から `include!` で読み込むテスト専用ヘルパー。integration test は
// 別クレートとしてリンクされ、unit test 側の `#[cfg(test)]` アイテムを参照できないため共有する。
//
// `tempfile` 等の外部クレートを追加せず、`<target>/tmp` 配下 + プロセス固有サフィックスで
// 一時ディレクトリを代用する（REQ-3: `fandhe-frontend-server` は外部依存ゼロを維持する）。
//
// unit test バイナリでは `CARGO_TARGET_TMPDIR` がコンパイル時に設定されないため、
// `env!("CARGO_TARGET_TMPDIR")` は使えない。実行時に `CARGO_TARGET_TMPDIR` →
// `CARGO_TARGET_DIR/tmp` → `CARGO_MANIFEST_DIR` 基準の既定レイアウトの順で解決し、
// `std::env::temp_dir()`（= `/tmp`）へはフォールバックしない（self-hosted runner の tmpfs を
// 消費しないため）。
//
// `include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/temp_dir.rs"))` の形で
// インライン展開して使う（`pub` 公開しない。テスト専用コードを公開 API 面に漏らさないため）。
// 標準ライブラリを完全修飾で参照するため、呼び出し側の `use` 状況に依存しない。
//
// 通常の doc コメント（`//!`）ではなく `//` を使うのは、`include!` がファイル中腹に展開され、
// `//!`（内部属性扱い）が `E0753: expected outer doc comment` になるため。

/// テスト専用の一時ディレクトリ。`Drop` でベストエフォート削除する
/// （削除失敗はテスト結果の正当性に影響しないため無視する）。
struct TempDir(std::path::PathBuf);

impl TempDir {
    /// `tag` を含む一意なパス（プロセス ID + ナノ秒タイムスタンプ）を
    /// `<target>/tmp` 配下に生成する。ディレクトリ自体の作成は
    /// 呼び出し先（`ssg::generate` 等）の `create_dir_all` に委ねる。
    fn new(tag: &str) -> Self {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let root = std::env::var("CARGO_TARGET_TMPDIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| {
                std::env::var("CARGO_TARGET_DIR")
                    .map(|d| std::path::PathBuf::from(d).join("tmp"))
                    .unwrap_or_else(|_| {
                        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                            .join("../../target/tmp")
                    })
            });
        let _ = std::fs::create_dir_all(&root);
        let path = root.join(format!(
            "fandhe-frontend-server-test-{tag}-{}-{unique}",
            std::process::id()
        ));
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // 後片付け失敗はテスト失敗にしない（一時ディレクトリの残留は
        // テスト結果の正当性に影響しない）。
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
