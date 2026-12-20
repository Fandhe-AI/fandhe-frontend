//! `dist-server/build.rs` の WASM ビルドステージ（TASK-10.2c）が使うキャッシュ判定の純粋関数群。
//!
//! `build.rs` はパッケージ自身の lib を `build-dependencies` にできない（循環依存）ため、ファイル内容ハッシュ・
//! fingerprint 比較・成果物完全性チェックといった単体テストしたいロジックを、`bench_support.rs`（TASK-10.4a）と
//! 同じ「テスト可能なクレート側モジュールへ切り出す」パターンで本ファイルに置く。`build.rs` は
//! `#[path = "src/wasm_stage_cache.rs"] mod wasm_stage_cache;` でソースレベルに取り込み、`lib.rs` からは
//! `#[doc(hidden)] pub mod wasm_stage_cache;` として通常のモジュールになる。下記 `#[cfg(test)]` のユニットテストは
//! `cargo test -p fandhe-frontend-dist-server` で実行され、`build.rs` 側のビルドではコンパイルされない。
//!
//! ここに置く関数は「サブプロセスを起動しない・環境変数を読まない」ものに限る（`wasm-bindgen`/ネスト `cargo build`
//! の起動、バージョン照合等は `build.rs` 本体が担う）。

use std::fs;
use std::path::Path;

/// std のみで完結する自前 FNV-1a（64bit）実装。`build-dependencies`／通常の
/// 依存へハッシュ用クレートを追加しないための選択（REQ-3・`build.rs`
/// 冒頭ドキュメンテーションコメント「外部依存ゼロの理由」参照）。暗号学的
/// 強度は不要（ビルド成果物の変化検知が目的で、敵対的な衝突耐性は要求しない
/// 用途）。
pub fn fnv1a_hash(bytes: &[u8]) -> u64 {
    const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
    const FNV_PRIME: u64 = 0x100000001b3;

    let mut hash = FNV_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn is_non_empty_file(path: &Path) -> bool {
    fs::metadata(path)
        .map(|metadata| metadata.is_file() && metadata.len() > 0)
        .unwrap_or(false)
}

/// バイト列が WASM バイナリのマジックナンバー（`\0asm`、4 バイト）で始まるか
/// を判定する（`wasm-opt` 出力の完全性確認用、`build.rs::run_wasm_opt` と
/// `crates/wasm-full/tests/bundle_size.rs` の双方から使う。4 バイト未満・
/// 不正なマジックナンバーはいずれも `false`）。
pub fn looks_like_wasm(bytes: &[u8]) -> bool {
    bytes.len() >= 4 && &bytes[..4] == b"\0asm"
}

/// glue JS が相対 import する `snippets/` 配下のファイル（`wasm_assets_dir` からの相対パス）を、
/// 出現順・重複なしで返す。
///
/// `#[wasm_bindgen(inline_js = ...)]` を持つクレートがあると、`wasm-bindgen` は
/// `snippets/<crate>-<hash>/inline<n>.js` を出し、glue の先頭で `./snippets/...` を import する。
/// `<hash>` は crate 名と版で変わるため、固定の名前では参照できない。
pub fn snippet_import_paths(glue_js: &str) -> Vec<String> {
    const MARKER: &str = "./snippets/";
    let mut paths: Vec<String> = Vec::new();
    let mut rest = glue_js;
    while let Some(start) = rest.find(MARKER) {
        let tail = &rest[start..];
        let end = tail
            .find(|c: char| matches!(c, '"' | '\'' | '`' | ';') || c.is_whitespace())
            .unwrap_or(tail.len());
        let relative = tail[2..end].to_string();
        if !paths.contains(&relative) {
            paths.push(relative);
        }
        rest = &tail[end..];
    }
    paths
}

/// `wasm_assets_dir` に、`wasm_binary_path` のファイル幹名（`file_stem`）から
/// 想定される `wasm-bindgen --target web` の 2 大成果物
/// （`<stem>.js`・`<stem>_bg.wasm`）が両方とも存在し、かつ空ファイルでないかを
/// 確認する。加えて、glue が import する `snippets/` 配下のファイル
/// （[`snippet_import_paths`]）がすべて空でなく存在することも確認する（欠けると
/// glue 全体が読み込めない）。キャッシュ HIT 判定・`run_wasm_bindgen` 成功確認の
/// 両方から使う共通ガード（呼び出し元は `build.rs`）。
pub fn wasm_assets_look_complete(wasm_assets_dir: &Path, wasm_binary_path: &Path) -> bool {
    let Some(stem) = wasm_binary_path.file_stem().and_then(|s| s.to_str()) else {
        return false;
    };
    let js_path = wasm_assets_dir.join(format!("{stem}.js"));
    let wasm_path = wasm_assets_dir.join(format!("{stem}_bg.wasm"));
    if !(is_non_empty_file(&js_path) && is_non_empty_file(&wasm_path)) {
        return false;
    }
    let Ok(glue_js) = fs::read_to_string(&js_path) else {
        return false;
    };
    snippet_import_paths(&glue_js).iter().all(|relative| {
        // `..` を含む import は出力ディレクトリの外を指すため完全とは扱わない。
        !relative.split('/').any(|segment| segment == "..")
            && is_non_empty_file(&wasm_assets_dir.join(relative))
    })
}

/// `wasm-bindgen` へ渡す追加フラグ構成を表す fingerprint タグ（固定文字列）。
/// `build.rs::WASM_BINDGEN_ARGS` の `--remove-name-section
/// --remove-producers-section` を指す。フラグ構成自体を変更する場合は、
/// この定数も合わせて更新すること（変更すればキャッシュが自動的に無効化
/// される）。
const WASM_BINDGEN_FLAGS_TAG: &str = "remove-name-section,remove-producers-section";

/// `wasm-opt` へ渡す追加フラグ構成を表す fingerprint タグ（固定文字列）。
/// `build.rs::run_wasm_opt` が組み立てる `-Os --strip-producers` を指す。
/// [`WASM_BINDGEN_FLAGS_TAG`] と対をなす: `wasm-opt` の**バージョン**が変わらないままフラグ構成だけを変えても
/// （`--strip-producers` の追加が実例）、バージョン文字列だけが入力だとキャッシュ HIT により旧フラグでの
/// 実行結果（`producers` section を保持したままの `_bg.wasm`）が再利用されてしまう。
/// フラグ構成自体を変更する場合は、この定数も合わせて更新すること（変更すればキャッシュが自動的に無効化される）。
const WASM_OPT_FLAGS_TAG: &str = "Os,strip-producers";

/// 現在の WASM ステージ入力から fingerprint 文字列を計算する。
///
/// 構成要素は「ネストビルドが生成した `.wasm` の内容ハッシュ（FNV-1a）」
/// 「インストール済み `wasm-bindgen-cli` の実バージョン」「`wasm-bindgen`
/// 追加フラグ構成（`WASM_BINDGEN_FLAGS_TAG`、固定）」「`wasm-opt` の
/// バージョン文字列 + 追加フラグ構成（`WASM_OPT_FLAGS_TAG`、未導入なら
/// `none`）」の 4 つ。1 番目は wasm-full のソース変更を、2 番目は CLI
/// 入れ替え（stale なグルーコード再利用の防止）を、4 番目は `wasm-opt` の
/// 導入・バージョン変更・削除・**フラグ構成の変更**をそれぞれ捉える。`Cargo.lock` が解決する `wasm-bindgen` バージョンは
/// `build.rs::run_wasm_stage` のバージョン整合検証で既に CLI 実バージョンと
/// 一致していることが保証されているため、fingerprint へ別途含める必要は
/// ない。
pub fn compute_wasm_stage_fingerprint(
    wasm_binary_path: &Path,
    installed_wasm_bindgen_version: &str,
    wasm_opt_version: Option<&str>,
) -> Result<String, String> {
    let bytes = fs::read(wasm_binary_path).map_err(|e| {
        format!(
            "failed to read {} for fingerprinting: {e}",
            wasm_binary_path.display()
        )
    })?;
    let hash = fnv1a_hash(&bytes);
    let wasm_opt_component = wasm_opt_version
        .map(|version| format!("{version}+flags={WASM_OPT_FLAGS_TAG}"))
        .unwrap_or_else(|| "none".to_string());
    Ok(format!(
        "{hash:016x}:{installed_wasm_bindgen_version}:bindgen-flags={WASM_BINDGEN_FLAGS_TAG}:wasm-opt={wasm_opt_component}"
    ))
}

/// fingerprint をファイルへ書き込む。呼び出しは `build.rs::run_wasm_stage` の
/// `wasm-bindgen`（および有効時は `wasm-opt`）成功パスからのみ行う（呼び出し
/// 元が成果物の存在を確認済みであることが前提）。ここで初めて「次回はこの
/// 成果物を再利用してよい」という記録が残るため、呼び出し順序を崩さないこと。
pub fn write_wasm_stage_fingerprint(
    wasm_binary_path: &Path,
    installed_wasm_bindgen_version: &str,
    wasm_opt_version: Option<&str>,
    fingerprint_path: &Path,
) -> Result<(), String> {
    let fingerprint = compute_wasm_stage_fingerprint(
        wasm_binary_path,
        installed_wasm_bindgen_version,
        wasm_opt_version,
    )?;
    fs::write(fingerprint_path, fingerprint)
        .map_err(|e| format!("failed to write {}: {e}", fingerprint_path.display()))
}

/// `wasm-bindgen` の再実行をスキップしてよいかを判定する（TASK-10.2c）。
///
/// 判定は次の全条件が揃った場合のみ `true`（HIT）を返す。1 つでも欠ければ
/// `false`（MISS = 再実行）に倒すフェイルクローズ方針を取る。
///
/// - `fingerprint_path` に前回の fingerprint が保存されている（読めない・
///   存在しない場合は即 MISS）
/// - 現在の入力（ネストビルドが生成した `.wasm` の内容ハッシュ + インストール
///   済み `wasm-bindgen-cli` の実バージョン）から計算した fingerprint と完全
///   一致する
/// - `wasm_assets_dir` に前回の成果物一式（`<stem>.js`/`<stem>_bg.wasm`）が
///   実際に残っている（fingerprint だけ一致してディレクトリが空、という
///   事故を防ぐ）
pub fn wasm_stage_cache_hit(
    wasm_binary_path: &Path,
    installed_wasm_bindgen_version: &str,
    wasm_opt_version: Option<&str>,
    fingerprint_path: &Path,
    wasm_assets_dir: &Path,
) -> bool {
    let Some(stored) = fs::read_to_string(fingerprint_path).ok() else {
        return false;
    };
    let Ok(current) = compute_wasm_stage_fingerprint(
        wasm_binary_path,
        installed_wasm_bindgen_version,
        wasm_opt_version,
    ) else {
        return false;
    };
    stored.trim() == current && wasm_assets_look_complete(wasm_assets_dir, wasm_binary_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 一時ディレクトリを 1 つ作り、後始末までまとめて面倒を見るテスト
    /// ヘルパー（`assets.rs::with_temp_static_root` と同じ手法。`tempfile`
    /// 等の外部クレートを追加しない REQ-3 方針）。
    fn with_temp_dir(test_name: &str, body: impl FnOnce(&Path)) {
        let temp_root = crate::test_scratch::scratch_root().join(format!(
            "fandhe-frontend-dist-server-wasm-stage-cache-{test_name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::create_dir_all(&temp_root).expect("create temp dir");

        body(&temp_root);

        let _ = fs::remove_dir_all(&temp_root);
    }

    /// FNV-1a の既知ベクタ（空文字列のオフセットベーシスそのもの、および
    /// "a" 1 バイトの手計算結果）で実装の正しさを固定する。
    #[test]
    fn fnv1a_hash_matches_known_vectors() {
        assert_eq!(fnv1a_hash(b""), 0xcbf29ce484222325);
        // offset_basis(0xcbf29ce484222325) XOR 'a'(0x61) を FNV prime で乗算した値。
        let expected = (0xcbf29ce484222325u64 ^ 0x61).wrapping_mul(0x100000001b3);
        assert_eq!(fnv1a_hash(b"a"), expected);
    }

    #[test]
    fn fnv1a_hash_differs_for_different_inputs() {
        assert_ne!(fnv1a_hash(b"wasm-full v1"), fnv1a_hash(b"wasm-full v2"));
    }

    #[test]
    fn wasm_assets_look_complete_true_when_both_artifacts_present_and_non_empty() {
        with_temp_dir("assets-complete", |dir| {
            let wasm_binary_path = dir.join("fandhe_frontend_wasm_full.wasm");
            fs::write(dir.join("fandhe_frontend_wasm_full.js"), b"glue code").unwrap();
            fs::write(dir.join("fandhe_frontend_wasm_full_bg.wasm"), b"\0asm...").unwrap();
            assert!(wasm_assets_look_complete(dir, &wasm_binary_path));
        });
    }

    #[test]
    fn wasm_assets_look_complete_false_when_wasm_artifact_missing() {
        with_temp_dir("assets-missing-wasm", |dir| {
            let wasm_binary_path = dir.join("fandhe_frontend_wasm_full.wasm");
            fs::write(dir.join("fandhe_frontend_wasm_full.js"), b"glue code").unwrap();
            // `_bg.wasm` を書かない。
            assert!(!wasm_assets_look_complete(dir, &wasm_binary_path));
        });
    }

    #[test]
    fn wasm_assets_look_complete_false_when_artifact_is_empty() {
        with_temp_dir("assets-empty-artifact", |dir| {
            let wasm_binary_path = dir.join("fandhe_frontend_wasm_full.wasm");
            fs::write(dir.join("fandhe_frontend_wasm_full.js"), b"").unwrap();
            fs::write(dir.join("fandhe_frontend_wasm_full_bg.wasm"), b"\0asm...").unwrap();
            assert!(!wasm_assets_look_complete(dir, &wasm_binary_path));
        });
    }

    #[test]
    fn snippet_import_paths_lists_each_snippet_once_in_order() {
        let glue = "import * as import0 from \"./snippets/crate-0123456789abcdef/inline0.js\";\n\
                    import { b } from './snippets/other-fedcba9876543210/inline1.js';\n\
                    import * as again from \"./snippets/crate-0123456789abcdef/inline0.js\";\n\
                    const u = new URL('x_bg.wasm', import.meta.url);";
        assert_eq!(
            snippet_import_paths(glue),
            vec![
                "snippets/crate-0123456789abcdef/inline0.js".to_string(),
                "snippets/other-fedcba9876543210/inline1.js".to_string(),
            ]
        );
        assert!(snippet_import_paths("export function f() {}").is_empty());
    }

    #[test]
    fn wasm_assets_look_complete_requires_imported_snippets() {
        with_temp_dir("assets-snippets", |dir| {
            let wasm_binary_path = dir.join("fandhe_frontend_wasm_full.wasm");
            fs::write(
                dir.join("fandhe_frontend_wasm_full.js"),
                b"import * as i0 from \"./snippets/c-0123456789abcdef/inline0.js\";",
            )
            .unwrap();
            fs::write(dir.join("fandhe_frontend_wasm_full_bg.wasm"), b"\0asm...").unwrap();
            // glue が import する snippet が無い間は不完全。
            assert!(!wasm_assets_look_complete(dir, &wasm_binary_path));

            let snippet_dir = dir.join("snippets").join("c-0123456789abcdef");
            fs::create_dir_all(&snippet_dir).unwrap();
            fs::write(snippet_dir.join("inline0.js"), b"export function f() {}").unwrap();
            assert!(wasm_assets_look_complete(dir, &wasm_binary_path));
        });
    }

    #[test]
    fn wasm_assets_look_complete_rejects_snippet_import_outside_the_directory() {
        with_temp_dir("assets-snippet-escape", |dir| {
            let wasm_binary_path = dir.join("fandhe_frontend_wasm_full.wasm");
            fs::write(
                dir.join("fandhe_frontend_wasm_full.js"),
                b"import * as i0 from \"./snippets/../../etc/inline0.js\";",
            )
            .unwrap();
            fs::write(dir.join("fandhe_frontend_wasm_full_bg.wasm"), b"\0asm...").unwrap();
            assert!(!wasm_assets_look_complete(dir, &wasm_binary_path));
        });
    }

    /// false HIT 回避の中核テスト: fingerprint 保存後に `.wasm` の内容が変化した
    /// （= wasm-full のソースが変わった）場合、キャッシュは必ず MISS を返し
    /// stale な成果物を再利用しないことを固定する。
    #[test]
    fn cache_hit_is_false_when_wasm_binary_content_changed_after_fingerprint_was_written() {
        with_temp_dir("cache-miss-on-content-change", |dir| {
            let wasm_binary_path = dir.join("fandhe_frontend_wasm_full.wasm");
            let wasm_assets_dir = dir.join("wasm-assets");
            let fingerprint_path = dir.join("wasm-stage.fingerprint");
            let version = "0.2.126";

            fs::write(&wasm_binary_path, b"wasm bytes v1").unwrap();
            fs::create_dir_all(&wasm_assets_dir).unwrap();
            fs::write(
                wasm_assets_dir.join("fandhe_frontend_wasm_full.js"),
                b"glue v1",
            )
            .unwrap();
            fs::write(
                wasm_assets_dir.join("fandhe_frontend_wasm_full_bg.wasm"),
                b"\0asm v1",
            )
            .unwrap();
            write_wasm_stage_fingerprint(&wasm_binary_path, version, None, &fingerprint_path)
                .unwrap();

            // 変更前は HIT のはず。
            assert!(wasm_stage_cache_hit(
                &wasm_binary_path,
                version,
                None,
                &fingerprint_path,
                &wasm_assets_dir,
            ));

            // wasm-full のソース変更を模した内容変更。
            fs::write(&wasm_binary_path, b"wasm bytes v2 (different source)").unwrap();

            assert!(
                !wasm_stage_cache_hit(
                    &wasm_binary_path,
                    version,
                    None,
                    &fingerprint_path,
                    &wasm_assets_dir,
                ),
                "stale fingerprint must not HIT after the underlying .wasm content changed"
            );
        });
    }

    /// `wasm-bindgen-cli` の入れ替え（PR #217 review 4719879204 と同種の懸念）
    /// でも、`.wasm` の内容が同一であれば fingerprint のバージョン部分の
    /// 不一致だけで MISS に倒れることを固定する。
    #[test]
    fn cache_hit_is_false_when_wasm_bindgen_cli_version_changed() {
        with_temp_dir("cache-miss-on-version-change", |dir| {
            let wasm_binary_path = dir.join("fandhe_frontend_wasm_full.wasm");
            let wasm_assets_dir = dir.join("wasm-assets");
            let fingerprint_path = dir.join("wasm-stage.fingerprint");

            fs::write(&wasm_binary_path, b"wasm bytes (unchanged)").unwrap();
            fs::create_dir_all(&wasm_assets_dir).unwrap();
            fs::write(
                wasm_assets_dir.join("fandhe_frontend_wasm_full.js"),
                b"glue",
            )
            .unwrap();
            fs::write(
                wasm_assets_dir.join("fandhe_frontend_wasm_full_bg.wasm"),
                b"\0asm",
            )
            .unwrap();
            write_wasm_stage_fingerprint(&wasm_binary_path, "0.2.126", None, &fingerprint_path)
                .unwrap();

            assert!(!wasm_stage_cache_hit(
                &wasm_binary_path,
                "0.2.127",
                None,
                &fingerprint_path,
                &wasm_assets_dir,
            ));
        });
    }

    /// fingerprint は一致していても成果物ディレクトリが空・欠落している
    /// 場合は MISS に倒れることを固定する（レビューコメントが指摘する
    /// 「fingerprint だけ一致してディレクトリが空」の事故防止）。
    #[test]
    fn cache_hit_is_false_when_fingerprint_matches_but_assets_are_missing() {
        with_temp_dir("cache-miss-on-missing-assets", |dir| {
            let wasm_binary_path = dir.join("fandhe_frontend_wasm_full.wasm");
            let wasm_assets_dir = dir.join("wasm-assets");
            let fingerprint_path = dir.join("wasm-stage.fingerprint");
            let version = "0.2.126";

            fs::write(&wasm_binary_path, b"wasm bytes").unwrap();
            write_wasm_stage_fingerprint(&wasm_binary_path, version, None, &fingerprint_path)
                .unwrap();
            // `wasm_assets_dir` を作らない（成果物欠落を模す）。

            assert!(!wasm_stage_cache_hit(
                &wasm_binary_path,
                version,
                None,
                &fingerprint_path,
                &wasm_assets_dir,
            ));
        });
    }

    /// fingerprint ファイル自体が存在しない（初回ビルド）場合も MISS。
    #[test]
    fn cache_hit_is_false_when_fingerprint_file_is_absent() {
        with_temp_dir("cache-miss-no-fingerprint", |dir| {
            let wasm_binary_path = dir.join("fandhe_frontend_wasm_full.wasm");
            let wasm_assets_dir = dir.join("wasm-assets");
            let fingerprint_path = dir.join("wasm-stage.fingerprint");

            fs::write(&wasm_binary_path, b"wasm bytes").unwrap();
            fs::create_dir_all(&wasm_assets_dir).unwrap();
            fs::write(
                wasm_assets_dir.join("fandhe_frontend_wasm_full.js"),
                b"glue",
            )
            .unwrap();
            fs::write(
                wasm_assets_dir.join("fandhe_frontend_wasm_full_bg.wasm"),
                b"\0asm",
            )
            .unwrap();

            assert!(!wasm_stage_cache_hit(
                &wasm_binary_path,
                "0.2.126",
                None,
                &fingerprint_path,
                &wasm_assets_dir,
            ));
        });
    }

    /// `looks_like_wasm` のマジックナンバー判定（イシュー #1971:
    /// `wasm-opt` 出力の完全性確認に使う）。空・4 バイト未満・不正な
    /// マジックナンバーはいずれも `false` に倒れることを固定する。
    #[test]
    fn looks_like_wasm_true_for_valid_magic_number() {
        assert!(looks_like_wasm(b"\0asm\x01\x00\x00\x00"));
    }

    #[test]
    fn looks_like_wasm_false_for_empty_or_short_input() {
        assert!(!looks_like_wasm(b""));
        assert!(!looks_like_wasm(b"\0as"));
    }

    #[test]
    fn looks_like_wasm_false_for_wrong_magic_number() {
        assert!(!looks_like_wasm(b"not-wasm"));
    }

    /// `wasm_opt_version` が `None`/`Some` で fingerprint が異なり、キャッシュが
    /// HIT しないことを固定する（イシュー #1971: `wasm-opt` の後日導入で
    /// 古いキャッシュ済み成果物が誤って再利用されないようにするため）。
    #[test]
    fn cache_hit_is_false_when_wasm_opt_presence_changed() {
        with_temp_dir("cache-miss-on-wasm-opt-presence-change", |dir| {
            let wasm_binary_path = dir.join("fandhe_frontend_wasm_full.wasm");
            let wasm_assets_dir = dir.join("wasm-assets");
            let fingerprint_path = dir.join("wasm-stage.fingerprint");
            let version = "0.2.126";

            fs::write(&wasm_binary_path, b"wasm bytes").unwrap();
            fs::create_dir_all(&wasm_assets_dir).unwrap();
            fs::write(
                wasm_assets_dir.join("fandhe_frontend_wasm_full.js"),
                b"glue",
            )
            .unwrap();
            fs::write(
                wasm_assets_dir.join("fandhe_frontend_wasm_full_bg.wasm"),
                b"\0asm",
            )
            .unwrap();
            write_wasm_stage_fingerprint(&wasm_binary_path, version, None, &fingerprint_path)
                .unwrap();

            assert!(wasm_stage_cache_hit(
                &wasm_binary_path,
                version,
                None,
                &fingerprint_path,
                &wasm_assets_dir,
            ));

            assert!(
                !wasm_stage_cache_hit(
                    &wasm_binary_path,
                    version,
                    Some("wasm-opt version 129"),
                    &fingerprint_path,
                    &wasm_assets_dir,
                ),
                "introducing wasm-opt must invalidate a fingerprint written without it"
            );
        });
    }

    /// `wasm-opt` のバージョンが変わった場合も MISS に倒れることを固定する
    /// （`Some(a)` ↔ `Some(b)`、イシュー #1971）。
    #[test]
    fn cache_hit_is_false_when_wasm_opt_version_changed() {
        with_temp_dir("cache-miss-on-wasm-opt-version-change", |dir| {
            let wasm_binary_path = dir.join("fandhe_frontend_wasm_full.wasm");
            let wasm_assets_dir = dir.join("wasm-assets");
            let fingerprint_path = dir.join("wasm-stage.fingerprint");
            let version = "0.2.126";

            fs::write(&wasm_binary_path, b"wasm bytes").unwrap();
            fs::create_dir_all(&wasm_assets_dir).unwrap();
            fs::write(
                wasm_assets_dir.join("fandhe_frontend_wasm_full.js"),
                b"glue",
            )
            .unwrap();
            fs::write(
                wasm_assets_dir.join("fandhe_frontend_wasm_full_bg.wasm"),
                b"\0asm",
            )
            .unwrap();
            write_wasm_stage_fingerprint(
                &wasm_binary_path,
                version,
                Some("wasm-opt version 129"),
                &fingerprint_path,
            )
            .unwrap();

            assert!(!wasm_stage_cache_hit(
                &wasm_binary_path,
                version,
                Some("wasm-opt version 130"),
                &fingerprint_path,
                &wasm_assets_dir,
            ));
        });
    }

    /// `wasm-opt` の**バージョンは同じまま追加フラグ構成だけが変わった**
    /// 場合も MISS に倒れることを固定する（`--strip-producers` のような後日の
    /// フラグ追加が fingerprint に反映されず、旧フラグでの実行結果が
    /// キャッシュ HIT により誤って再利用されてしまう回帰の防止）。旧フォーマット（[`WASM_OPT_FLAGS_TAG`] 導入前、
    /// バージョン文字列のみを `wasm-opt=` コンポーネントとする fingerprint）
    /// をファイルへ直接書き込み、現在の実装（フラグ構成を織り込んだ
    /// fingerprint）と食い違うことを確認する。
    #[test]
    fn cache_hit_is_false_when_wasm_opt_flags_changed_but_version_unchanged() {
        with_temp_dir("cache-miss-on-wasm-opt-flags-change", |dir| {
            let wasm_binary_path = dir.join("fandhe_frontend_wasm_full.wasm");
            let wasm_assets_dir = dir.join("wasm-assets");
            let fingerprint_path = dir.join("wasm-stage.fingerprint");
            let bindgen_version = "0.2.126";
            let wasm_opt_version = "wasm-opt version 129";

            fs::write(&wasm_binary_path, b"wasm bytes").unwrap();
            fs::create_dir_all(&wasm_assets_dir).unwrap();
            fs::write(
                wasm_assets_dir.join("fandhe_frontend_wasm_full.js"),
                b"glue",
            )
            .unwrap();
            fs::write(
                wasm_assets_dir.join("fandhe_frontend_wasm_full_bg.wasm"),
                b"\0asm",
            )
            .unwrap();

            // 旧フォーマット（フラグタグなし）の fingerprint を模して直接
            // 書き込む。`WASM_OPT_FLAGS_TAG` 導入前に書かれたキャッシュ、
            // または将来フラグ構成のみが変わった場合の旧キャッシュを表す。
            let bytes = fs::read(&wasm_binary_path).unwrap();
            let hash = fnv1a_hash(&bytes);
            let stale_fingerprint = format!(
                "{hash:016x}:{bindgen_version}:bindgen-flags={WASM_BINDGEN_FLAGS_TAG}:wasm-opt={wasm_opt_version}"
            );
            fs::write(&fingerprint_path, stale_fingerprint).unwrap();

            assert!(
                !wasm_stage_cache_hit(
                    &wasm_binary_path,
                    bindgen_version,
                    Some(wasm_opt_version),
                    &fingerprint_path,
                    &wasm_assets_dir,
                ),
                "a fingerprint written without the wasm-opt flags component must MISS \
                 against the current flags-aware fingerprint computation"
            );
        });
    }
}
