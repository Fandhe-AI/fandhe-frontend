//! `fandhe-frontend-dist-server` のビルドスクリプト。
//!
//! ワークスペース直下 `static/` を走査して `(URL パス, ファイル内容)` の静的テーブルを `OUT_DIR` に生成し、`src/assets.rs` が
//! `include!` して配信に使う。埋め込みは debug/release を問わず常時有効で、配信元は `assets.rs::lookup` の `cfg` 分岐が選ぶ。
//!
//! - 実行時依存ゼロ増（REQ-3）: `rust-embed` は依存グラフの深さが 8 になり REQ-3（深さ 6 以内）に違反するため、
//!   埋め込みは自前実装とする。事前圧縮用の `brotli` / `flate2` は `build-dependencies` のみで、実行時の依存グラフに入らない。
//! - 事前圧縮（#4209）: 対象（`precompress_policy::is_compressible`）を brotli と gzip で圧縮し、元より小さい表現だけを
//!   [`EMBEDDED_ASSETS`] に持たせる。圧縮するのは release と `force-embed` のビルドだけ。結果は `OUT_DIR/precompressed/`
//!   に内容キーで保存して再利用し、新規圧縮は展開して元と一致しなければ panic する（fail-closed）。
//! - WASM ステージ（REQ-10 条件 3）: [`wasm_build_enabled`] → [`run_wasm_stage`]（[`expected_wasm_bindgen_version`]
//!   で整合検証 → [`run_wasm_build`] → [`run_wasm_bindgen`]）。生成物は `/static/wasm/<ファイル名>` で
//!   [`EMBEDDED_ASSETS`] へ合流し `OUT_DIR` 完結（`static/` は監視対象なので書くと再ビルドが止まらない）。
//!   `FANDHE_FRONTEND_WASM_BUILD=0`（`skip`/`false` も可）で無効化でき、既定は有効（fail-closed）。
//!   [`workspace_detect::is_workspace_root`] が偽の単体展開ビルド（crates.io 利用等）は警告なしでスキップする。
//! - キャッシュ: ネストビルドは常に実行し、`wasm-bindgen` だけ `.wasm` の内容ハッシュと CLI 実バージョンの
//!   fingerprint（`wasm_stage_cache`）が前回と完全一致するときに再利用する。読み取り失敗・欠落・不一致・成果物欠落は
//!   再実行へ倒し、書き込みは成果物の存在確認後に限る。
//! - 後処理（`docs/ci/wasm-opt-adoption-evaluation.md`）: `wasm-bindgen` に [`WASM_BINDGEN_ARGS`] を渡し、
//!   PATH に `wasm-opt` があるときだけ `wasm-opt -Os` を足す soft-skip（[`detect_wasm_opt`]・[`run_wasm_opt`]）。
//!   構成は fingerprint の入力に含める。
//! - 絶対パス除去: ネストビルドへ `--remap-path-prefix` を `--config` で渡し、最終 `_bg.wasm` にビルド機のパスが
//!   残らないことを検査する（`wasm_path_remap`。漏れは fail-closed）。
//! - feature 集合: ネストビルドは `wasm_dist_features::WASM_DIST_FEATURES` を `--no-default-features` で指定し、
//!   `crates/wasm-full/tests/bundle_size.rs` が同じファイルを `#[path]` で取り込む（計測と配布物が乖離しない）。
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

// キャッシュ判定の純粋関数群（fingerprint 計算・成果物完全性チェック等）は
// `src/wasm_stage_cache.rs` にソースレベルで切り出している。パッケージ自身の
// lib クレートを `build-dependencies` にはできない（循環依存）ため `#[path]`
// でこのファイルをそのまま取り込み、`cargo test -p fandhe-frontend-dist-server`
// （`lib.rs` 経由の通常モジュールとして）でユニットテストできるようにする
// （`bench_support.rs` と同型のパターン。詳細は当該ファイル冒頭コメント参照）。
#[path = "src/wasm_stage_cache.rs"]
mod wasm_stage_cache;

// ハッシュ付き URL の生成規則。`lib.rs` のモジュールと同一ソースを共有する。
#[path = "src/asset_hash.rs"]
mod asset_hash;

// glue が import する snippet の `Link` 先読み断片（ランタイムと同一ソース）。
#[path = "src/snippet_preload.rs"]
mod snippet_preload;

// 強い ETag の生成規則（ランタイムと同一ソース）。判定側の関数は build.rs では使わない。
#[allow(dead_code)]
#[path = "src/etag.rs"]
mod etag;

// 事前圧縮の対象判定とパラメータ版（ランタイムと同一ソース）。
#[path = "src/precompress_policy.rs"]
mod precompress_policy;

// WASM ビルドステージの有効・無効判定（`FANDHE_FRONTEND_WASM_BUILD`）。
// `wasm_stage_cache` と同型のパターンでソースレベル共有する
// （`src/wasm_build_gate.rs` 冒頭コメント参照）。
#[path = "src/wasm_build_gate.rs"]
mod wasm_build_gate;

// パッケージ単体ビルド（ワークスペース外）かどうかの構造的判定。
// `wasm_stage_cache`・`wasm_build_gate` と同型のパターンでソースレベル共有する
// （`src/workspace_detect.rs` 冒頭コメント参照）。
#[path = "src/workspace_detect.rs"]
mod workspace_detect;

// 配布する `fandhe-frontend-wasm-full` の feature 集合（最小インタラクティブ
// 構成、イシュー #2329）。`crates/wasm-full/tests/bundle_size.rs` も同じ
// ファイルを `#[path]` で取り込み、両者が単一定義を参照する（手書き複製に
// よるドリフトを構造的に防ぐ。`src/wasm_dist_features.rs` 冒頭コメント参照）。
#[path = "src/wasm_dist_features.rs"]
mod wasm_dist_features;

// ネストビルドの絶対パス remap と成果物の漏れ検査（`bundle_size.rs` も共有）。
#[path = "src/wasm_path_remap.rs"]
mod wasm_path_remap;

fn main() {
    // `CARGO_MANIFEST_DIR` は `crates/dist-server/` を指す。埋め込み対象の
    // `static/`（ワークスペースルート直下、クレートではないため移設対象外）や
    // 兄弟クレート（`crates/wasm-full/` 等）へは 2 段上がってワークスペース
    // ルートに到達する（イシュー #436、`crates/` 配下移設）。
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("crates/dist-server/ has a workspace root two levels up")
        .to_path_buf();
    let static_dir = workspace_root.join("static");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let dest_path = out_dir.join("embedded_assets.rs");

    let mut static_entries = Vec::new();
    collect_files(&static_dir, &static_dir, &mut static_entries);

    // `static/` 配下の追加・変更・削除でテーブルを再生成する（既存動作）。
    // WASM 成果物（OUT_DIR 側に生成される）はここに含めない —
    // OUT_DIR は本ファイル自身が毎回書き込む先であり、rerun-if-changed の
    // 対象にすると際限ない再ビルドループになる。
    println!("cargo:rerun-if-changed={}", static_dir.display());
    for (_, abs_path) in &static_entries {
        println!("cargo:rerun-if-changed={}", abs_path.display());
    }

    let mut entries = static_entries;

    // `wasm_assets_embedded` cfg は「このビルドで WASM 成果物が実際に埋め込み
    // テーブルへ合流したか」を `assets.rs`（テスト）へ伝える。`-D warnings` の
    // もとで `unexpected_cfgs` lint に引っかからないよう、使用しない場合も
    // 宣言だけは常に行う。
    println!("cargo::rustc-check-cfg=cfg(wasm_assets_embedded)");

    // パッケージ単体ビルド（ワークスペース外）の構造的判定。判定根拠は
    // `workspace_detect::is_workspace_root` の doc コメント参照。
    // 「非ワークスペース」への縮退はファイル不在（NotFound）のみを根拠とする。
    // 権限エラー等の予期しない読み取り失敗まで静かに非ワークスペース扱いに
    // すると、fail-closed であるべき WASM 検証ステージが気づかれずに欠落する
    // ため、その場合はビルドを失敗させる。
    let root_cargo_toml = match fs::read_to_string(workspace_root.join("Cargo.toml")) {
        Ok(contents) => Some(contents),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
        Err(err) => panic!(
            "failed to read the workspace root Cargo.toml (not a missing file): {}. \
             Fix the file permissions or filesystem state and rebuild.",
            err.kind()
        ),
    };
    let dist_server_manifest_exists = workspace_root
        .join("crates/dist-server/Cargo.toml")
        .exists();
    let in_workspace = workspace_detect::is_workspace_root(
        root_cargo_toml.as_deref(),
        dist_server_manifest_exists,
    );

    if !in_workspace {
        // crates.io からの利用者ビルド・`cargo publish`/`cargo package` の
        // tarball 検証の通常ケース。環境不備ではないため `cargo:warning` は
        // 出さず静かにスキップする（冒頭ドキュメンテーションコメント参照）。
        // `wasm_assets_embedded` cfg は立てない。
    } else if wasm_build_enabled() {
        match run_wasm_stage(&workspace_root, &out_dir) {
            Ok(wasm_entries) => {
                entries.extend(wasm_entries);
                println!("cargo::rustc-cfg=wasm_assets_embedded");
            }
            // フェイルクローズ: オプトアウトしない限り WASM ステージの失敗は
            // ビルド全体を失敗させる（REQ-10 条件 3 を満たさないバイナリを
            // 静かに作らないため）。エラーメッセージは内部パス等の機微情報を
            // 含めず、対処方法（コマンド）のみを提示する（security.md
            // 「機微情報の露出」）。
            Err(message) => panic!("{message}"),
        }
    } else {
        println!(
            "cargo:warning=FANDHE_FRONTEND_WASM_BUILD is disabled; skipping the WASM build stage \
             (/static/wasm/* will not be embedded or served)"
        );
    }

    // `Link` ヘッダへ足す snippet の先読み断片。wasm を出荷しない・snippet が 0 件のビルドでも空で必ず書く。
    write_snippet_preload_fragment(&entries, &out_dir);

    // 生成物の並び順を実行間で安定させる（テーブルの diff が無意味に揺れない
    // ようにするため。lookup 自体は線形走査で順不同でも正しく動く）。
    entries.sort();

    let compress = precompression_enabled();
    let cache_dir = out_dir.join("precompressed");
    let mut used_keys: Vec<String> = Vec::new();
    if compress {
        fs::create_dir_all(&cache_dir).expect("create OUT_DIR/precompressed");
    }

    let mut generated = String::new();
    generated.push_str(
        "/// build.rs が `static/`（および有効時は WASM ビルドステージ）から生成した埋め込みテーブル。\n\
         /// ETag は内容から決まる強い ETag。ハッシュ付き URL は内容の FNV-1a 64bit から決まり、HTML 属性へ安全に\n\
         /// 差し込めないパスでは `None`。事前圧縮表現は release / `force-embed` のビルドで対象アセットにだけ付く。\n\
         pub static EMBEDDED_ASSETS: &[EmbeddedAsset] = &[\n",
    );
    let mut seen_urls: std::collections::HashSet<String> =
        entries.iter().map(|(url, _)| url.clone()).collect();
    for (url_path, abs_path) in &entries {
        let bytes = fs::read(abs_path).expect("read embedded asset for hashing");
        let hashed = if asset_hash::is_rewritable_url_path(url_path) {
            let hashed =
                asset_hash::hashed_url_path(url_path, wasm_stage_cache::fnv1a_hash(&bytes));
            // 論理 URL・他アセットのハッシュ付き URL との衝突は配信の取り違えになるため fail-closed。
            if !seen_urls.insert(hashed.clone()) {
                panic!("hashed asset URL collides with another embedded asset URL: {hashed}");
            }
            Some(hashed)
        } else {
            println!(
                "cargo:warning=asset URL is not eligible for a hashed alias and is served by its logical URL only: {url_path}"
            );
            None
        };
        let (br, gzip) = if compress && precompress_policy::is_compressible(url_path) {
            let (key, variants) = precompress(&cache_dir, url_path, &bytes);
            used_keys.push(key);
            variants
        } else {
            (None, None)
        };
        // `include_bytes!` はこの生成ファイル（OUT_DIR 側）からの相対パス解決に
        // なるため、埋め込み元ファイルは絶対パスで記述する（相対パスのまま
        // 埋め込むと `dist-server/` 基準と `OUT_DIR` 基準がずれてビルドが壊れる）。
        generated.push_str(&format!(
            "    EmbeddedAsset {{ path: {url_path:?}, hashed: {hashed:?}, etag: {etag:?}, bytes: include_bytes!({abs_path:?}), br: {br}, gzip: {gzip} }},\n",
            etag = etag::etag_for(&bytes),
            abs_path = abs_path.display().to_string(),
            br = variant_literal(br),
            gzip = variant_literal(gzip),
        ));
    }
    generated.push_str("];\n");
    if compress {
        remove_unused_cache_entries(&cache_dir, &used_keys);
    }

    fs::write(&dest_path, generated).expect("write OUT_DIR/embedded_assets.rs");

    // WASM ビルドステージの再実行トリガー。これらのパスが変化すると
    // `cargo` は本 build.rs を再実行するが、そこから先の `wasm-bindgen`
    // 再実行要否は fingerprint 比較（`wasm_stage_cache_hit`、TASK-10.2c）が
    // 判断する。生成物自体（OUT_DIR/wasm-assets/*）は上記の理由で監視対象に
    // しない。
    println!(
        "cargo:rerun-if-changed={}",
        workspace_root.join("crates/wasm-full/src").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        workspace_root.join("crates/wasm-full/Cargo.toml").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        workspace_root.join("crates/interactive/src").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        workspace_root.join("crates/core/src").display()
    );
    // `Cargo.lock` の変更（wasm-bindgen 等の依存バージョン更新）も再実行
    // トリガーに含める。これを漏らすと、ロックファイルのみ更新された場合に
    // 本 build.rs が再実行されず、`expected_wasm_bindgen_version` が古い
    // バージョン整合性チェックのまま `/static/wasm/*` に stale な WASM 成果物
    // を埋め込み続けてしまう。
    println!(
        "cargo:rerun-if-changed={}",
        workspace_root.join("Cargo.lock").display()
    );
    println!("cargo:rerun-if-env-changed=FANDHE_FRONTEND_WASM_BUILD");
    // remap の置き換え元（ホーム・cargo home・toolchain）が変わったら成果物を作り直す。
    for key in ["HOME", "CARGO_HOME", "RUSTUP_HOME", "RUSTUP_TOOLCHAIN"] {
        println!("cargo:rerun-if-env-changed={key}");
    }
}

/// 圧縮済み表現 1 件（出力ファイルの絶対パスと、その本文から決めた ETag）。
type Variant = (PathBuf, String);

/// 事前圧縮を行うか。`assets::active_mode()` と同じ条件（debug かつ `force-embed` なしは開発モードで配信に使わない）。
/// 環境変数が読めないときは圧縮しない側に倒す（`PROFILE` が `release` と確認できたときだけ圧縮）。
fn precompression_enabled() -> bool {
    precompress_policy::precompression_decision(
        env::var_os("CARGO_CFG_DEBUG_ASSERTIONS").is_some(),
        env::var_os("CARGO_FEATURE_FORCE_EMBED").is_some(),
        env::var("PROFILE").ok().as_deref(),
    )
}

fn variant_literal(variant: Option<Variant>) -> String {
    match variant {
        Some((path, etag)) => format!(
            "Some(EncodedVariant {{ etag: {etag:?}, bytes: include_bytes!({path:?}) }})",
            path = path.display().to_string()
        ),
        None => "None".to_string(),
    }
}

/// `bytes` を brotli・gzip へ圧縮して（または内容キーのキャッシュから）返す。元より厳密に小さい表現だけ `Some`。
///
/// キャッシュ項目は `<key>.br` / `<key>.gz` / `<key>.src`（元バイト列の写し）。`.src` は最後に置くので、存在すれば項目は完成
/// している。再利用は `.src` が元とバイト一致するときだけ（FNV の衝突・破損は作り直す）。
fn precompress(
    cache_dir: &Path,
    url_path: &str,
    bytes: &[u8],
) -> (String, (Option<Variant>, Option<Variant>)) {
    let key = format!(
        "{:016x}-{:x}-{}",
        wasm_stage_cache::fnv1a_hash(bytes),
        bytes.len(),
        precompress_policy::PARAMS_VERSION
    );
    let (br_path, gz_path, src_path) = (
        cache_dir.join(format!("{key}.br")),
        cache_dir.join(format!("{key}.gz")),
        cache_dir.join(format!("{key}.src")),
    );
    let cached = fs::read(&src_path)
        .ok()
        .filter(|src| src == bytes)
        .and_then(|_| Some((fs::read(&br_path).ok()?, fs::read(&gz_path).ok()?)));
    let (br, gz) = cached.unwrap_or_else(|| {
        let br = brotli_compress(bytes);
        let gz = gzip_compress(bytes);
        verify_round_trip(url_path, bytes, &br, &gz);
        let _ = fs::remove_file(&src_path);
        write_atomic(&br_path, &br);
        write_atomic(&gz_path, &gz);
        write_atomic(&src_path, bytes);
        (br, gz)
    });
    let variant = |compressed: Vec<u8>, path: PathBuf| {
        (compressed.len() < bytes.len()).then(|| (path, etag::etag_for(&compressed)))
    };
    (key, (variant(br, br_path), variant(gz, gz_path)))
}

fn brotli_compress(bytes: &[u8]) -> Vec<u8> {
    let params = brotli::enc::BrotliEncoderParams {
        quality: 11,
        lgwin: 22,
        ..Default::default()
    };
    let mut out = Vec::new();
    brotli::BrotliCompress(&mut &bytes[..], &mut out, &params).expect("brotli compression");
    out
}

fn gzip_compress(bytes: &[u8]) -> Vec<u8> {
    use std::io::Write;
    // mtime と OS バイトを固定して出力を決定的にする。
    let mut enc = flate2::GzBuilder::new()
        .mtime(0)
        .operating_system(255)
        .write(Vec::new(), flate2::Compression::new(9));
    enc.write_all(bytes).expect("gzip compression");
    enc.finish().expect("gzip finish")
}

/// 展開結果が元と一致しなければビルドを失敗させる。メッセージは固定文言と URL パスだけ。
fn verify_round_trip(url_path: &str, bytes: &[u8], br: &[u8], gz: &[u8]) {
    use std::io::Read;
    let mut from_br = Vec::new();
    let br_ok = brotli::BrotliDecompress(&mut &br[..], &mut from_br).is_ok() && from_br == bytes;
    let mut from_gz = Vec::new();
    let gz_ok = flate2::read::GzDecoder::new(gz)
        .read_to_end(&mut from_gz)
        .is_ok()
        && from_gz == bytes;
    if !br_ok || !gz_ok {
        panic!("precompressed asset does not round-trip to the original bytes: {url_path}");
    }
}

/// 一時ファイルへ書いて rename する（読み手に書きかけを見せない）。
fn write_atomic(path: &Path, bytes: &[u8]) {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes).expect("write precompressed cache entry");
    fs::rename(&tmp, path).expect("publish precompressed cache entry");
}

/// 今回参照しなかったキャッシュ項目を消し、内容の書き換えで溜まらないようにする。
fn remove_unused_cache_entries(cache_dir: &Path, used_keys: &[String]) {
    let Ok(read_dir) = fs::read_dir(cache_dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        let path = entry.path();
        let used = path
            .file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|stem| used_keys.iter().any(|k| k == stem));
        if !used {
            let _ = fs::remove_file(path);
        }
    }
}

/// WASM ビルドステージが有効かどうかを環境変数 `FANDHE_FRONTEND_WASM_BUILD` から
/// 判定する薄いラッパ。判定ロジック本体は `wasm_build_gate::wasm_build_enabled_for`
/// （純関数、`src/wasm_build_gate.rs`）に分離してあり、そちらは
/// `cargo test -p fandhe-frontend-dist-server` のユニットテスト対象、かつ
/// `crates/wasm-full/tests/bundle_size.rs` が同一契約の判定を独立実装として
/// 重複させている（契約を変更する場合は両ファイルを揃えて更新すること）。
fn wasm_build_enabled() -> bool {
    wasm_build_gate::wasm_build_enabled_for(env::var("FANDHE_FRONTEND_WASM_BUILD").ok().as_deref())
}

/// WASM ビルドステージ本体。バージョン整合検証 → ネスト `cargo build` →
/// `wasm-bindgen` の順に実行し、`/static/wasm/<ファイル名>` を URL パスとする
/// `(URL パス, 絶対パス)` の組を返す。呼び出し元（`main`）が
/// [`EMBEDDED_ASSETS`] へ合流させる。
///
/// 失敗時は `Err(メッセージ)` を返す（`main` 側で `panic!` してビルドを
/// 失敗させるかどうかを判断する。本関数自体はパニックしない設計とし、
/// 将来オプトアウト以外の回復経路が必要になった場合の拡張点を残す）。
fn run_wasm_stage(workspace_root: &Path, out_dir: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    // wasm-bindgen が生成する JS グルーコードは、生成に使った `wasm-bindgen`
    // クレートのバージョンと `wasm-bindgen-cli` のバージョンが一致しない場合
    // 実行時に壊れる（wasm-bindgen 自体の既知の制約）。Cargo.lock が解決した
    // バージョンと CLI の実バージョンを事前に突き合わせ、不一致は明確な
    // エラーで止める（REQ-3・security.md「脆弱な依存」観点の一環）。
    let expected_version = expected_wasm_bindgen_version(workspace_root)?;
    let installed_version = installed_wasm_bindgen_cli_version()?;
    if expected_version != installed_version {
        return Err(format!(
            "wasm-bindgen-cli version mismatch: Cargo.lock resolves wasm-bindgen {expected_version}, \
             but `wasm-bindgen --version` reports {installed_version}. \
             Install the matching CLI with: cargo install wasm-bindgen-cli --version {expected_version} --locked"
        ));
    }

    // `wasm-opt` の検出は fingerprint の入力になるため、キャッシュ HIT 判定
    // より前に 1 回だけ行う（冒頭コメントの「後処理」参照）。
    let wasm_opt_version = detect_wasm_opt()?;

    // `wasm-opt` の導入・更新・削除を検知する再実行条件。fingerprint（`wasm_stage_cache`）は
    // `wasm-opt` のバージョンを入力に含めるが、比較には本 build.rs が再実行されることが前提になる。
    // cargo は明示的な `rerun-if-changed`/`rerun-if-env-changed` 以外では再実行しないため、
    // `static/`・ワークスペースソース等のトリガー（`main` 末尾）が変わらないまま「未導入 → 導入」
    // 「バージョン更新」「削除」が起きても検知できない（PATH やツール実体は標準トリガーの対象外）。
    // 以下の 2 種のトリガーで補う:
    // 1. `PATH` 環境変数自体の変更（新しいディレクトリの追加・既存の再配置等）。
    println!("cargo:rerun-if-env-changed=PATH");
    // 2. 現在 `PATH` から解決できる `wasm-opt` の実体そのもの（同じ場所への
    //    バイナリ入れ替え・削除で mtime が変わるケースを拾う）。
    if let Some(wasm_opt_path) = locate_on_path("wasm-opt") {
        println!("cargo:rerun-if-changed={}", wasm_opt_path.display());
    }
    // かつて 3 番目のトリガーとして `PATH` 上の全ディレクトリを
    // `rerun-if-changed` へ個別登録し「未導入 → 導入」（PATH 文字列も既存
    // 監視対象ファイルも変化しないケース）を検知していたが、cargo はディレクトリ
    // 監視を配下全体の再帰走査で行う仕様のため、PATH 上に巨大なディレクトリ
    // ツリー（パッケージマネージャのグローバル領域等、数万ファイル規模）が
    // 含まれる環境では fingerprint 判定のたびにその走査が発生し、ローカル
    // ビルドが実用に耐えない長さで停止した（イシュー #2594）。このトリガーは
    // 削除し、上記 1./2. のみへ縮小する。トレードオフとして、`PATH` 文字列
    // 自体を変えないまま既存ディレクトリへ `wasm-opt` が新規導入されたケース
    // は、次回の `PATH` 変更または `cargo clean -p fandhe-frontend-dist-server`
    // まで検知されない（`wasm-opt` はイシュー #1972 の判断で CI・Dockerfile へ
    // 導入しないローカル限定 soft-skip 最適化のため、この縮退は許容する）。
    //
    // ネストビルド自体は cargo 標準の増分キャッシュが効くため常に実行する。
    // キャッシュ制御の対象はこの後段の `wasm-bindgen`/`wasm-opt` 実行のみ。
    let remap =
        wasm_path_remap::RemapInputs::detect(workspace_root, &wasm_path_remap::nested_build_env())?;
    let leak_needles = wasm_path_remap::leak_needles(&remap);
    let wasm_binary_path = run_wasm_build(workspace_root, &remap)?;
    let wasm_assets_dir = out_dir.join("wasm-assets");
    let fingerprint_path = out_dir.join("wasm-stage.fingerprint");

    if wasm_stage_cache::wasm_stage_cache_hit(
        &wasm_binary_path,
        &installed_version,
        wasm_opt_version.as_deref(),
        &fingerprint_path,
        &wasm_assets_dir,
    ) {
        // SKIP 経路: `wasm-bindgen`/`wasm-opt` の再実行のみを省略する。既存の
        // `OUT_DIR/wasm-assets/` をそのまま埋め込みテーブルの入力として使う
        // ため、呼び出し元（`main`）が期待する「合流エントリ・
        // `wasm_assets_embedded` cfg」の契約は SKIP でも HIT でも同一に保たれる
        // （契約を崩すとテスト側 `wasm_assets.rs` が静かにコンパイル対象外に
        // なる回帰を招くため）。
        eprintln!(
            "wasm-stage cache HIT: reusing {} (wasm-bindgen/wasm-opt not re-run)",
            wasm_assets_dir.display()
        );
    } else {
        // 成果物を上書きする前に旧 fingerprint を無効化する。無効化せずに `wasm-bindgen` が両成果物を
        // 復元し、直後の `wasm-opt` が失敗・中断して `write_wasm_stage_fingerprint` に到達しないと、
        // 旧 fingerprint が現在の入力と偶然一致して次回ビルドが HIT と誤判定し、未最適化の成果物を
        // 最適化済みとして再利用する。削除対象が無い（`NotFound`）場合は無視してよい（旧 fingerprint が
        // 無ければ次回比較は MISS になる）。権限エラー等の削除失敗は、削除できなくても読み取りはできる
        // 可能性があるため無視せず、フェイルクローズで成果物を変更する前に停止する。
        match fs::remove_file(&fingerprint_path) {
            Ok(()) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(format!(
                    "failed to invalidate stale wasm-stage fingerprint {}: {err}",
                    fingerprint_path.display()
                ));
            }
        }

        eprintln!("wasm-stage cache MISS: running wasm-bindgen");
        run_wasm_bindgen(&wasm_binary_path, &wasm_assets_dir)?;

        if let Some(version) = &wasm_opt_version {
            eprintln!("wasm-stage: running wasm-opt -Os ({version})");
            run_wasm_opt(&wasm_binary_path, &wasm_assets_dir, out_dir)?;
        } else {
            println!(
                "cargo:warning=wasm-opt not found on PATH; skipping size optimization \
                 (output correctness unaffected; see docs/ci/wasm-opt-adoption-evaluation.md)"
            );
        }

        // fingerprint の書き込みは成果物確認後の最後の一手にする
        // （冒頭ドキュメンテーションコメントのフェイルクローズ方針参照）。
        wasm_stage_cache::write_wasm_stage_fingerprint(
            &wasm_binary_path,
            &installed_version,
            wasm_opt_version.as_deref(),
            &fingerprint_path,
        )?;
    }

    // キャッシュ HIT・MISS を問わず最終成果物を検査する。漏れは値を出さずラベルだけで停止する（fail-closed）。
    for entry in fs::read_dir(&wasm_assets_dir)
        .map_err(|e| format!("failed to read {}: {e}", wasm_assets_dir.display()))?
    {
        let path = entry
            .map_err(|e| format!("failed to read wasm-assets entry: {e}"))?
            .path();
        if path.extension().is_some_and(|e| e == "wasm") {
            let bytes =
                fs::read(&path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
            if let Some(label) = wasm_path_remap::find_leak(&bytes, &leak_needles) {
                return Err(format!(
                    "build machine path ({label}) remains in a distributed wasm: {}",
                    path.file_name()
                        .map(|n| n.to_string_lossy())
                        .unwrap_or_default()
                ));
            }
        }
    }

    let mut raw_entries = Vec::new();
    collect_files(&wasm_assets_dir, &wasm_assets_dir, &mut raw_entries);
    // `collect_files` は `"/static/" + root からの相対パス` を URL パスとして
    // 付与するため、配信先を `/static/wasm/` 配下へ付け替える。
    let entries = raw_entries
        .into_iter()
        .map(|(url_path, abs_path)| {
            let relative = url_path
                .strip_prefix("/static/")
                .expect("collect_files always prefixes with /static/")
                .to_string();
            (format!("/static/wasm/{relative}"), abs_path)
        })
        .collect();
    Ok(entries)
}

/// glue の `snippets/...` import から `Link` 先読みの断片を作り `OUT_DIR/snippet_preload_fragment.txt` へ書く。
/// 埋め込み対象（`entries`）に実在する snippet だけを入れる。glue が無い・読めない場合は空。
fn write_snippet_preload_fragment(entries: &[(String, PathBuf)], out_dir: &Path) {
    const GLUE_URL: &str = "/static/wasm/fandhe_frontend_wasm_full.js";
    let glue = entries
        .iter()
        .find(|(url, _)| url == GLUE_URL)
        .and_then(|(_, path)| fs::read_to_string(path).ok())
        .unwrap_or_default();
    let urls = snippet_preload::snippet_urls(&glue, |url| entries.iter().any(|(u, _)| u == url));
    fs::write(
        out_dir.join("snippet_preload_fragment.txt"),
        snippet_preload::link_fragment(&urls),
    )
    .expect("write OUT_DIR/snippet_preload_fragment.txt");
}

/// ワークスペースの `Cargo.lock` を std の文字列処理でパースし、解決済みの
/// `wasm-bindgen` クレートのバージョンを取得する。
///
/// TOML パーサクレートを追加しない（REQ-3・`core は外部依存ゼロ` の精神を
/// `dist-server` の build-dependencies にも適用）。`Cargo.lock` の
/// `[[package]]` ブロック形式は cargo が生成する固定フォーマットであり、
/// `"[[package]]"` で分割して各ブロックの `name`/`version` 行を読むだけで
/// 十分に頑健（ブロック内のキー順序への依存を避けるため、名前・バージョンの
/// 両方が揃うまで走査する）。
fn expected_wasm_bindgen_version(workspace_root: &Path) -> Result<String, String> {
    let lock_path = workspace_root.join("Cargo.lock");
    let content = fs::read_to_string(&lock_path).map_err(|_| {
        "failed to read Cargo.lock to determine the required wasm-bindgen-cli version".to_string()
    })?;

    for block in content.split("[[package]]") {
        let mut name = None;
        let mut version = None;
        for line in block.lines() {
            let line = line.trim();
            if let Some(value) = line.strip_prefix("name = ") {
                name = Some(value.trim_matches('"'));
            } else if let Some(value) = line.strip_prefix("version = ") {
                version = Some(value.trim_matches('"'));
            }
            if name.is_some() && version.is_some() {
                break;
            }
        }
        if name == Some("wasm-bindgen") {
            return version.map(str::to_string).ok_or_else(|| {
                "found a wasm-bindgen entry in Cargo.lock but it has no version field".to_string()
            });
        }
    }

    Err(
        "wasm-bindgen package not found in Cargo.lock (is wasm-full's dependency on it intact?)"
            .to_string(),
    )
}

/// `wasm-bindgen --version` を実行し、インストール済み `wasm-bindgen-cli` の
/// バージョン文字列を返す。未インストール・実行失敗時は、内部パス等を含まない
/// 対処方法つきのエラーメッセージを返す。
fn installed_wasm_bindgen_cli_version() -> Result<String, String> {
    let output = Command::new("wasm-bindgen")
        .arg("--version")
        .output()
        .map_err(|_| {
            "wasm-bindgen-cli not found on PATH. Install it with: \
         cargo install wasm-bindgen-cli --version <version-matching-Cargo.lock> --locked"
                .to_string()
        })?;

    if !output.status.success() {
        return Err("`wasm-bindgen --version` exited with a non-zero status".to_string());
    }

    // 出力形式は `wasm-bindgen <version>`。末尾トークンをバージョンとして扱う。
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .rsplit(' ')
        .next()
        .map(str::to_string)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| "unexpected `wasm-bindgen --version` output format".to_string())
}

/// ネストした `cargo build -p fandhe-frontend-wasm-full --target wasm32-unknown-unknown
/// --release` を実行し、生成された `.wasm` バイナリの絶対パスを返す。
///
/// # 環境の分離（決定性確保）
///
/// - `--target-dir` を親ビルドと別ディレクトリ（`target/wasm-dist`）にする。親 cargo と同一 target dir
///   を共有すると、親が保持するディレクトリロックとネストプロセスがデッドロックする
/// - `Command::env_clear()` で外部環境を遮断し、`PATH`/`HOME`/`CARGO_HOME`/`RUSTUP_HOME`/
///   `RUSTUP_TOOLCHAIN` のみ許可リストで引き継ぐ。CI の `RUSTFLAGS='-F unsafe_code' cargo check`
///   （forbid-unsafe ジョブ参照）等が伝播すると、`wasm-bindgen`/`web-sys` の FFI 境界が正当に使う
///   `unsafe` と衝突するため、`RUSTFLAGS`/`CARGO_ENCODED_RUSTFLAGS`/`CARGO_TARGET_DIR` 等は引き継がない
/// - プロファイルは常に release 固定（配布用埋め込み成果物。REQ-11 のバンドルサイズ基準に沿う）。
///   開発時の高速確認は `--target nodejs` のオプトイン経路
///   （`docs/design/wasm-build-integration.md` §6.4）が担う
fn run_wasm_build(
    workspace_root: &Path,
    remap: &wasm_path_remap::RemapInputs,
) -> Result<PathBuf, String> {
    let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let wasm_target_dir = workspace_root.join("target").join("wasm-dist");
    // ビルド機の絶対パスを成果物へ残さない（`.cargo/config.toml` の rustflags と結合される）。
    let remap_config = wasm_path_remap::cargo_config_arg(&wasm_path_remap::remap_flags(remap)?)?;

    let mut command = Command::new(&cargo);
    command.env_clear();
    command.envs(wasm_path_remap::nested_build_env());
    command
        .arg("--config")
        .arg(&remap_config)
        .current_dir(workspace_root)
        .args([
            "build",
            "-p",
            "fandhe-frontend-wasm-full",
            "--target",
            "wasm32-unknown-unknown",
            "--release",
        ])
        .args(wasm_dist_features::nested_cargo_feature_args())
        .arg("--target-dir")
        .arg(&wasm_target_dir);

    let status = command.status().map_err(|e| {
        format!("failed to spawn nested `cargo build -p fandhe-frontend-wasm-full`: {e}")
    })?;
    if !status.success() {
        return Err(
            "nested `cargo build -p fandhe-frontend-wasm-full --target wasm32-unknown-unknown --release` failed. \
             Ensure the wasm32-unknown-unknown target is installed: rustup target add wasm32-unknown-unknown"
                .to_string(),
        );
    }

    Ok(wasm_target_dir
        .join("wasm32-unknown-unknown")
        .join("release")
        .join("fandhe_frontend_wasm_full.wasm"))
}

/// `wasm-bindgen` に渡す固定引数。`--remove-name-section --remove-producers-section` は新規依存なしで
/// gzip 後サイズを縮める size optimization（冒頭コメントの「後処理」参照）。
///
/// `crates/wasm-full/tests/bundle_size.rs::WASM_BINDGEN_ARGS` が同一配列を
/// 独立実装として複製しており（`bundle_size.rs` は `dist-server` に依存
/// させない設計のため）、この配列を変更する場合は両ファイルを揃えて
/// 更新すること。
const WASM_BINDGEN_ARGS: &[&str] = &[
    "--target",
    "web",
    "--no-typescript",
    "--remove-name-section",
    "--remove-producers-section",
];

/// `wasm-bindgen` を実行し、生成された JS グルーコード・`_bg.wasm` を
/// `wasm_assets_dir`（`OUT_DIR/wasm-assets/`、呼び出し元 [`run_wasm_stage`] が
/// 用意する）へ出力する。フラグ構成は [`WASM_BINDGEN_ARGS`] 参照。
///
/// `--no-typescript` は `.d.ts` が実行時配信に不要という PoC-4 の発見事項に
/// 対応する（型定義ファイルはこのサーバーが配信する対象に含めない）。
/// `--target web` は本番配布用の ES module 形式（`<script type="module">` から
/// 直接 import 可能）を選択する。`nodejs`/`bundler` 等の使い分けは
/// イシュー #161 のスコープ。
///
/// キャッシュ HIT 時（TASK-10.2c）は呼び出されない。呼び出し元が
/// `wasm_stage_cache::wasm_stage_cache_hit` で再利用可否を判定する。
fn run_wasm_bindgen(wasm_binary_path: &Path, wasm_assets_dir: &Path) -> Result<(), String> {
    // 前回の出力を残さない。`snippets/<crate>-<hash>/` の名前は crate 名と版で決まるため、掃除しないと
    // 版上げの後も古い snippet が残り、`collect_files` がそれまで埋め込んで配信する。
    // `wasm-opt` の一時ファイルは `wasm-assets` の外に置く（`run_wasm_opt` 参照）ため巻き込まない。
    match fs::remove_dir_all(wasm_assets_dir) {
        Ok(()) => {}
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(err) => {
            return Err(format!(
                "failed to clean {} before wasm-bindgen: {err}",
                wasm_assets_dir.display()
            ));
        }
    }
    fs::create_dir_all(wasm_assets_dir)
        .map_err(|e| format!("failed to create {}: {e}", wasm_assets_dir.display()))?;

    let status = Command::new("wasm-bindgen")
        .args(WASM_BINDGEN_ARGS)
        .arg("--out-dir")
        .arg(wasm_assets_dir)
        .arg(wasm_binary_path)
        .status()
        .map_err(|e| format!("failed to spawn wasm-bindgen: {e}"))?;
    if !status.success() {
        return Err(
            "wasm-bindgen failed to generate JS bindings for fandhe-frontend-wasm-full".to_string(),
        );
    }

    if !wasm_stage_cache::wasm_assets_look_complete(wasm_assets_dir, wasm_binary_path) {
        // wasm-bindgen が成功ステータスを返したにも関わらず期待した成果物
        // （`<stem>.js`/`<stem>_bg.wasm`）が揃っていない異常系。fingerprint を
        // 書かず、次回ビルドで確実に再実行させる（フェイルクローズ）。
        return Err(format!(
            "wasm-bindgen reported success but expected artifacts are missing under {}",
            wasm_assets_dir.display()
        ));
    }

    Ok(())
}

/// `PATH` 上から `exe_name`（拡張子なし）という名前の実行可能ファイルを
/// 探索し、見つかった最初の絶対パスを返す。サブプロセスは起動しない
/// 純粋な探索であり、`detect_wasm_opt` とは別目的（cargo の再実行トリガー
/// 登録用に実体の場所を特定するだけ。存在確認のみで実行可能性までは
/// 検証しない）。見つからなければ `None`。
fn locate_on_path(exe_name: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(exe_name);
        if candidate.is_file() {
            return Some(candidate);
        }
        if cfg!(windows) {
            let candidate_exe = dir.join(format!("{exe_name}.exe"));
            if candidate_exe.is_file() {
                return Some(candidate_exe);
            }
        }
    }
    None
}

/// PATH 上の `wasm-opt`（binaryen）を検出する。
///
/// 3 分岐（冒頭コメントの「後処理」参照）:
/// - 見つからない（`Command::spawn` が `NotFound`）→ `Ok(None)`（soft-skip）
/// - 見つかったが起動・実行に失敗（`NotFound` 以外の spawn エラー、非 0
///   終了、空出力）→ `Err`（hard fail。壊れた環境を黙って素通りしない）
/// - 見つかって正常終了 → `Ok(Some(バージョン文字列))`（`wasm-opt --version`
///   の出力そのもの。fingerprint の入力として使う）
fn detect_wasm_opt() -> Result<Option<String>, String> {
    let output = match Command::new("wasm-opt").arg("--version").output() {
        Ok(output) => output,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => {
            return Err(format!(
                "failed to spawn `wasm-opt --version` (found on PATH but could not execute it): {err}"
            ));
        }
    };

    if !output.status.success() {
        return Err("`wasm-opt --version` exited with a non-zero status".to_string());
    }

    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if version.is_empty() {
        return Err("`wasm-opt --version` produced no output".to_string());
    }

    Ok(Some(version))
}

/// `wasm-opt -Os --strip-producers` を `wasm_binary_path` の file stem から求めた `<stem>_bg.wasm`
/// （`wasm_assets_dir` 配下、`wasm-bindgen` が生成済み）に適用し、意味論を変えずにサイズのみ縮める。
///
/// `--strip-producers` は `wasm-opt` が producers custom section を書き戻すのを防ぐ。
/// `run_wasm_bindgen` の `--remove-producers-section` で除去した section が復活すると、
/// `crates/dist-server/tests/wasm_assets.rs` の
/// `served_wasm_binary_has_no_name_or_producers_custom_sections` が binaryen 導入環境で崩れる。
///
/// 一時ファイルは `out_dir` の**兄弟ディレクトリ**（`OUT_DIR/wasm-opt-tmp/`）に置く。
/// `OUT_DIR/wasm-assets/` の中に置くと `collect_files` が残置した一時ファイルまで埋め込んで
/// 配信対象にする（兄弟なので `fs::rename` は同一ファイルシステム内の atomic 置換のまま成立する）。
///
/// 出力が非空かつ `\0asm` マジックナンバーで始まることを確認してから `fs::rename` で置換する。
/// `wasm-opt` が失敗した場合は一時ファイルを削除し `Err` を返す（`_bg.wasm` は無傷、フェイルクローズ）。
fn run_wasm_opt(
    wasm_binary_path: &Path,
    wasm_assets_dir: &Path,
    out_dir: &Path,
) -> Result<(), String> {
    let stem = wasm_binary_path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| {
            format!(
                "could not determine file stem of {}",
                wasm_binary_path.display()
            )
        })?;
    let bg_wasm = wasm_assets_dir.join(format!("{stem}_bg.wasm"));

    let tmp_dir = out_dir.join("wasm-opt-tmp");
    fs::create_dir_all(&tmp_dir)
        .map_err(|e| format!("failed to create {}: {e}", tmp_dir.display()))?;
    let tmp_path = tmp_dir.join(format!("{stem}_bg.wasm"));

    let status = Command::new("wasm-opt")
        .arg("-Os")
        .arg("--strip-producers")
        .arg(&bg_wasm)
        .arg("-o")
        .arg(&tmp_path)
        .status()
        .map_err(|e| format!("failed to spawn wasm-opt: {e}"))?;
    if !status.success() {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "wasm-opt failed while optimizing {}",
            bg_wasm.display()
        ));
    }

    let optimized = fs::read(&tmp_path)
        .map_err(|e| format!("failed to read wasm-opt output {}: {e}", tmp_path.display()))?;
    if !wasm_stage_cache::looks_like_wasm(&optimized) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "wasm-opt produced an unexpected (empty or non-wasm) output at {}",
            tmp_path.display()
        ));
    }

    fs::rename(&tmp_path, &bg_wasm).map_err(|e| {
        format!(
            "failed to replace {} with wasm-opt output: {e}",
            bg_wasm.display()
        )
    })?;

    Ok(())
}

// `wasm_stage_cache_hit` / `compute_wasm_stage_fingerprint` /
// `write_wasm_stage_fingerprint` / `wasm_assets_look_complete` /
// `fnv1a_hash` はいずれも `wasm_stage_cache` モジュール（`src/wasm_stage_cache.rs`
// を `#[path]` でソースレベル共有、本ファイル冒頭の `mod` 宣言参照）へ移した。
// ユニットテストは `cargo test -p fandhe-frontend-dist-server`（`src/wasm_stage_cache.rs`
// の `#[cfg(test)]`）が担う。

/// `dir` 以下を再帰的に走査し、`(URL パス, 絶対パス)` を `out` へ積む。
///
/// `root` は URL パス片（`"/static/" + root からの相対パス`）の算出基準。
/// シンボリックリンクは `fs::metadata`（リンク先を辿る）で判定するため、
/// ワークスペース外を指すリンクを埋め込む事故を避けるには `static/` 配下に
/// 外部リンクを置かない運用を前提とする（現時点で `static/` は単一ファイル
/// のみで実害なし。将来の運用注意点としてここに残す）。
///
/// WASM ビルドステージ（[`run_wasm_stage`]）でも `OUT_DIR/wasm-assets/` を
/// 走査する用途に再利用する（`root` を差し替えるだけで URL パス算出ロジックを
/// 共有できるため）。
fn collect_files(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let read_dir = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(_) => return,
    };
    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(root, &path, out);
            continue;
        }
        let relative = path
            .strip_prefix(root)
            .expect("walked path is under root")
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
        let url_path = format!("/static/{relative}");
        out.push((url_path, path));
    }
}
