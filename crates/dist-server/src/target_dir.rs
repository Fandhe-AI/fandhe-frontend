//! `OUT_DIR` から、そのビルドが使っている `CARGO_TARGET_DIR` を逆算する
//! 純粋関数。
//!
//! `lib.rs` 経由の通常クレートモジュールで、`cargo test -p fandhe-frontend-dist-server` のユニットテスト対象。

use std::path::{Path, PathBuf};

/// `OUT_DIR`（cargo の固定階層 `<CARGO_TARGET_DIR>/[<triple>/]<profile>/build/<pkg>-<hash>/out`）から
/// このビルドの `CARGO_TARGET_DIR` を逆算する。現在は `lib.rs` 経由のユニットテストからのみ呼ばれる。
///
/// - 逆算: `OUT_DIR` の 4 段上の祖先を返す。`--target <triple>` 指定ビルドでは cargo が `<triple>` 階層を
///   挟むため、4 段目のディレクトリ名が `target_triple`（呼び出し元は `TARGET` 環境変数を渡す）と一致する
///   ときはさらに 1 段上がる。一致しなければホストビルドとみなして 4 段目をそのまま返す。
/// - 優先順位: 逆算を常に優先する。`OUT_DIR` は cargo が絶対パスで設定するため結果も絶対パスになり、
///   `CARGO_TARGET_DIR=target` のような相対指定や `--target-dir` との不一致に左右されない。
/// - フォールバック: 逆算できない（想定より浅い `OUT_DIR`）場合に限り `cargo_target_dir_env` を使う。
///   相対値は `current_dir` を基準に絶対化し、`current_dir` が無ければ比較不能な相対パスを返さず `None`。
/// - `None`: いずれでも解決できない。呼び出し元は除外なし（フェイルオープン）として扱う。
///
/// 戻り値を `Path::starts_with`（コンポーネント単位の比較）に使う側は、双方が絶対パスである前提を守ること。
pub fn cargo_target_dir_from_out_dir(
    out_dir: &Path,
    target_triple: Option<&str>,
    cargo_target_dir_env: Option<&str>,
    current_dir: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(resolved) = out_dir.ancestors().nth(4) {
        let level4 = resolved.to_path_buf();

        if let Some(triple) = target_triple {
            if level4.file_name().and_then(|name| name.to_str()) == Some(triple) {
                return level4.parent().map(Path::to_path_buf);
            }
        }

        return Some(level4);
    }

    match cargo_target_dir_env {
        Some(dir) if !dir.is_empty() => {
            let candidate = PathBuf::from(dir);
            if candidate.is_absolute() {
                Some(candidate)
            } else {
                current_dir.map(|base| base.join(candidate))
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::cargo_target_dir_from_out_dir;
    use std::path::PathBuf;

    /// ホストビルド（`--target` なし）の `OUT_DIR` 形状
    /// `<CARGO_TARGET_DIR>/<profile>/build/<pkg>-<hash>/out` からは、4 段上の
    /// 祖先がそのまま `CARGO_TARGET_DIR` になる。
    #[test]
    fn host_build_out_dir_resolves_to_target_dir() {
        let out_dir = PathBuf::from("/repo/target/release/build/pkg-abcdef/out");
        let resolved =
            cargo_target_dir_from_out_dir(&out_dir, Some("x86_64-unknown-linux-gnu"), None, None);
        assert_eq!(resolved, Some(PathBuf::from("/repo/target")));
    }

    /// `--target <triple>` 指定ビルドの `OUT_DIR` 形状
    /// `<CARGO_TARGET_DIR>/<triple>/<profile>/build/<pkg>-<hash>/out` では、
    /// 4 段上の祖先は triple ディレクトリでしかないため、triple 名が一致した
    /// 場合はさらに 1 段上がって `CARGO_TARGET_DIR` を返す。
    #[test]
    fn target_triple_build_out_dir_resolves_to_target_dir() {
        let out_dir =
            PathBuf::from("/repo/target/wasm32-unknown-unknown/release/build/pkg-abcdef/out");
        let resolved =
            cargo_target_dir_from_out_dir(&out_dir, Some("wasm32-unknown-unknown"), None, None);
        assert_eq!(resolved, Some(PathBuf::from("/repo/target")));
    }

    /// 4 段目ディレクトリ名が `target_triple` と一致しない場合
    /// （ホストビルド、あるいは profile 名がたまたま別の triple と同名の
    /// 場合はない前提）は、誤って余分に 1 段上がらずホスト扱いのまま返す。
    #[test]
    fn non_matching_triple_does_not_overshoot() {
        let out_dir = PathBuf::from("/repo/target/debug/build/pkg-abcdef/out");
        let resolved =
            cargo_target_dir_from_out_dir(&out_dir, Some("wasm32-unknown-unknown"), None, None);
        assert_eq!(resolved, Some(PathBuf::from("/repo/target")));
    }

    /// `target_triple` が渡されない（`None`）場合は triple 判定をスキップし、
    /// 常にホストビルド扱い（4 段上の祖先をそのまま返す）にフォールバックする。
    #[test]
    fn no_triple_provided_skips_triple_check() {
        let out_dir =
            PathBuf::from("/repo/target/wasm32-unknown-unknown/release/build/pkg-abcdef/out");
        let resolved = cargo_target_dir_from_out_dir(&out_dir, None, None, None);
        assert_eq!(
            resolved,
            Some(PathBuf::from("/repo/target/wasm32-unknown-unknown"))
        );
    }

    /// `OUT_DIR` から正しく逆算できる場合は、`CARGO_TARGET_DIR` 環境変数が
    /// 明示されていても逆算結果を優先する。`OUT_DIR` は cargo が常に絶対
    /// パスとして設定するため、呼び出し元の `Path::starts_with` 比較
    /// （双方が絶対パスであることが前提）が確実に機能する（環境変数を優先すると
    /// 相対指定や `--target-dir` との不一致で比較が外れる）。
    #[test]
    fn out_dir_resolution_takes_priority_over_env() {
        let out_dir =
            PathBuf::from("/repo/target/wasm32-unknown-unknown/release/build/pkg-abcdef/out");
        let resolved = cargo_target_dir_from_out_dir(
            &out_dir,
            Some("wasm32-unknown-unknown"),
            Some("/custom/target"),
            None,
        );
        assert_eq!(resolved, Some(PathBuf::from("/repo/target")));
    }

    /// `CARGO_TARGET_DIR` 環境変数が相対パス（例: `CARGO_TARGET_DIR=target`）
    /// で指定されていても、`OUT_DIR` から逆算できる限りそちらが優先される
    /// ため、呼び出し元が相対パスを受け取って比較を失敗させることはない。
    #[test]
    fn relative_env_does_not_override_successful_resolution() {
        let out_dir = PathBuf::from("/repo/target/release/build/pkg-abcdef/out");
        let resolved = cargo_target_dir_from_out_dir(
            &out_dir,
            Some("x86_64-unknown-linux-gnu"),
            Some("target"),
            None,
        );
        assert_eq!(resolved, Some(PathBuf::from("/repo/target")));
    }

    /// `CARGO_TARGET_DIR` 環境変数と実際の `--target-dir` 指定が異なる
    /// （通常は起こらないが防御的に検証する）場合でも、`OUT_DIR` からの
    /// 逆算が優先されるため実際のビルド生成物ディレクトリと一致する。
    #[test]
    fn out_dir_resolution_wins_even_when_env_disagrees() {
        let out_dir =
            PathBuf::from("/actual/target/wasm32-unknown-unknown/release/build/pkg-abcdef/out");
        let resolved = cargo_target_dir_from_out_dir(
            &out_dir,
            Some("wasm32-unknown-unknown"),
            Some("/stale/target"),
            None,
        );
        assert_eq!(resolved, Some(PathBuf::from("/actual/target")));
    }

    /// 想定より浅い階層（テスト環境等で cargo の固定階層を満たさない `OUT_DIR`）
    /// では逆算できないため、`CARGO_TARGET_DIR` 環境変数へフォールバックする。
    #[test]
    fn shallow_out_dir_falls_back_to_env() {
        let out_dir = PathBuf::from("/out");
        let resolved = cargo_target_dir_from_out_dir(
            &out_dir,
            Some("wasm32-unknown-unknown"),
            Some("/custom/target"),
            None,
        );
        assert_eq!(resolved, Some(PathBuf::from("/custom/target")));
    }

    /// 想定より浅い階層かつ `CARGO_TARGET_DIR` 環境変数も未設定の場合は
    /// `None`（除外なし、フェイルオープン）を返す。
    #[test]
    fn shallow_out_dir_without_env_returns_none() {
        let out_dir = PathBuf::from("/out");
        let resolved =
            cargo_target_dir_from_out_dir(&out_dir, Some("wasm32-unknown-unknown"), None, None);
        assert_eq!(resolved, None);
    }

    /// `CARGO_TARGET_DIR` 環境変数が相対値（`CARGO_TARGET_DIR=target`）でも、
    /// 通常経路（`OUT_DIR` が固定階層を満たす）では逆算が優先されるため、
    /// 返る値は常に `OUT_DIR` 由来の絶対パスであり、相対値の `current_dir`
    /// 解決は行われない。
    #[test]
    fn relative_env_never_leaks_when_out_dir_resolution_succeeds() {
        let out_dir = PathBuf::from("/repo/target/release/build/pkg-abcdef/out");
        let resolved = cargo_target_dir_from_out_dir(
            &out_dir,
            Some("x86_64-unknown-linux-gnu"),
            Some("target"),
            Some(&PathBuf::from("/somewhere/else")),
        );
        assert_eq!(resolved, Some(PathBuf::from("/repo/target")));
    }

    /// `--target-dir`（`CARGO_TARGET_DIR` 環境変数として渡ってくる値）が
    /// 実際のビルドで使われた場所（`OUT_DIR` から逆算できる場所）と異なって
    /// いても、`OUT_DIR` 側の絶対パスが優先して返る。
    #[test]
    fn out_dir_resolution_wins_over_differing_target_dir_option() {
        let out_dir =
            PathBuf::from("/actual/target/wasm32-unknown-unknown/debug/build/pkg-abcdef/out");
        let resolved = cargo_target_dir_from_out_dir(
            &out_dir,
            Some("wasm32-unknown-unknown"),
            Some("../different-target-dir"),
            Some(&PathBuf::from("/cwd")),
        );
        assert_eq!(resolved, Some(PathBuf::from("/actual/target")));
    }

    /// 想定より浅い `OUT_DIR` 階層でフォールバックへ入り、かつ
    /// `CARGO_TARGET_DIR` 環境変数が相対値の場合は、`current_dir` を基準に
    /// 絶対化してから返す。フォールバック経路にも相対パスを残さない。
    #[test]
    fn shallow_out_dir_fallback_absolutizes_relative_env_with_current_dir() {
        let out_dir = PathBuf::from("/out");
        let resolved = cargo_target_dir_from_out_dir(
            &out_dir,
            Some("wasm32-unknown-unknown"),
            Some("target"),
            Some(&PathBuf::from("/repo")),
        );
        assert_eq!(resolved, Some(PathBuf::from("/repo/target")));
    }

    /// フォールバック経路で `CARGO_TARGET_DIR` 環境変数が相対値かつ
    /// `current_dir` が渡されない場合は、比較不能な相対パスを返すより
    /// `None`（除外なし、フェイルオープン）を返す方が安全なため、
    /// 絶対化を諦めて `None` を返す。
    #[test]
    fn shallow_out_dir_fallback_relative_env_without_current_dir_returns_none() {
        let out_dir = PathBuf::from("/out");
        let resolved = cargo_target_dir_from_out_dir(
            &out_dir,
            Some("wasm32-unknown-unknown"),
            Some("target"),
            None,
        );
        assert_eq!(resolved, None);
    }
}
