//! `fandhe-frontend-dist-server` が配布する `fandhe-frontend-wasm-full` の feature 集合。
//!
//! `build.rs`（ネスト `cargo build`）と `crates/wasm-full/tests/bundle_size.rs`（REQ-11 gzip サイズ計測）の**両方が
//! このファイルを唯一の正として参照する**。引数を手書きで複製すると計測と配布物が乖離しゲートが形骸化するため
//! （`docs/design/wasm-full-feature-gating-evaluation.md` §14）、`crates/xtask/tests/wasm_dist_features_contract.rs` が
//! 両消費者を走査し、`nested_cargo_feature_args` を呼ぶこと・手書きの `"--features"` が無いことを固定する。
//! 共有は `#[path]` のソースレベルで行う（`build.rs` は自 lib を `build-dependencies` にできない）。
//!
//! 8 件（`wasm-bindgen-exports` / `owned-dom` / `collapsible` / `dialog` / `popover` / `tooltip` / `position` / `action-keydown`）
//! の判断根拠:
//!
//! - `owned-dom` は入口（`entry` の mount/hydrate）が使う `OwnedRuntime` で、`wasm-bindgen-exports` が含意する。
//!   配布構成が新ランタイムであることを読めるよう明示する。
//! - REQ-11 のワークロード（カウンター・フォーム入力・動的リスト更新相当）は常時配線の `events::wire_events` と
//!   束縛点更新で成立し、scope feature を要求しない（理論下限は `wasm-bindgen-exports` のみ）。
//! - `collapsible`/`dialog`/`popover`/`tooltip` は `crates/wasm-full/src/keynav.rs` に cfg 分岐が無く、keynav off でも
//!   WAI-ARIA 上のキーボード操作が欠けない。keynav の match arm を持つ他の scope feature と、単体 14〜28 KB を占める
//!   `keynav`・`focus-visible`（評価文書 §5）は、keyboard 操作を欠いた部品を出荷しないよう除外する。
//! - `position` は popover / tooltip の位置決めに必要。`action-keydown` は keynav に依存せず追加依存もなく、gzip +2,757 B
//!   （警告しきい値 190,000 B を大きく下回る、`docs/design/wasm-full-architecture.md` §41.4）。配線群別 feature は対象外。
//!
//! 集合を変更する場合は `bundle_size.rs` の `bundle-size:` 1 行サマリ実測値を PR 本文に記録する（`.claude/rules/ci.md`）。

/// dist-server が配布する `fandhe-frontend-wasm-full` の feature 集合
/// （順序固定）。全要素は `crates/wasm-full/Cargo.toml` の `[features]`
/// `default` 配列に含まれる（`crates/xtask/tests/wasm_dist_features_contract.rs`
/// が機械検証する）。
pub const WASM_DIST_FEATURES: &[&str] = &[
    "wasm-bindgen-exports",
    "owned-dom",
    "collapsible",
    "dialog",
    "popover",
    "tooltip",
    "position",
    "action-keydown",
];

/// ネスト `cargo build -p fandhe-frontend-wasm-full` / feature 検証ビルド
/// へ渡す `--no-default-features --features <集合>` の 3 引数を生成する。
///
/// [`WASM_DIST_FEATURES`] を必ず経由することで、呼び出し元が手書きで
/// `--features` 文字列を複製する経路を作らない（本モジュール冒頭の
/// 契約参照）。
pub fn nested_cargo_feature_args() -> [String; 3] {
    [
        "--no-default-features".to_string(),
        "--features".to_string(),
        WASM_DIST_FEATURES.join(","),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    // パス非依存の純粋不変条件のみを検証する（このファイルは
    // `crates/wasm-full/tests/bundle_size.rs` からも `#[path]` で
    // 取り込まれるため、`CARGO_MANIFEST_DIR` に依存する処理をここへ
    // 置かない）。

    #[test]
    fn includes_wasm_bindgen_exports() {
        assert!(WASM_DIST_FEATURES.contains(&"wasm-bindgen-exports"));
    }

    #[test]
    fn has_no_duplicates() {
        let mut sorted = WASM_DIST_FEATURES.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), WASM_DIST_FEATURES.len());
    }

    #[test]
    fn excludes_perf_assert() {
        assert!(!WASM_DIST_FEATURES.contains(&"perf-assert"));
    }

    #[test]
    fn has_no_empty_entries() {
        assert!(WASM_DIST_FEATURES.iter().all(|f| !f.is_empty()));
    }

    #[test]
    fn nested_cargo_feature_args_matches_fixed_shape() {
        let args = nested_cargo_feature_args();
        assert_eq!(args[0], "--no-default-features");
        assert_eq!(args[1], "--features");
        assert_eq!(
            args[2],
            "wasm-bindgen-exports,owned-dom,collapsible,dialog,popover,tooltip,position,action-keydown"
        );
    }
}
