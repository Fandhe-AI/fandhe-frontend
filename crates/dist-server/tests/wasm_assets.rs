//! WASM ビルドステージ（TASK-10.2b、イシュー #110、`dist-server/build.rs`）の
//! 配信検証。
//!
//! `build.rs` は WASM ステージが実際に埋め込みテーブルへ合流したときのみ
//! `wasm_assets_embedded` cfg を有効にする（`FANDHE_FRONTEND_WASM_BUILD=0` でオプトアウト
//! した場合や、wasm ツールチェーン不在でビルド自体が失敗する経路では
//! 立たない）。本ファイル全体をこの cfg でゲートすることで、
//! - オプトアウトしたジョブ（例: forbid-unsafe。self-hosted で `RUSTFLAGS`
//!   を設定するため WASM ステージ自体を無効化する運用、`.github/workflows/ci.yml`
//!   参照）では本テストは存在しないもの（空バイナリ）として扱われ
//!   `cargo test --workspace` を壊さない
//! - WASM ステージを実行するジョブ（`.github/workflows/ci.yml` の `test`）では
//!   本テストが必ずコンパイル・実行され、REQ-10 条件 3（単一 `cargo build` で
//!   ネイティブ + WASM 双方の成果物が生成される）を静かにスキップせず固定する
//!
//! （`.claude/rules/coding-rust.md`「テストの `#[ignore]` 追加でごまかさない」
//! に対応する、実行時スキップではなくコンパイル時ゲートの選択）。
#![cfg(wasm_assets_embedded)]

use fandhe_frontend_dist_server::assets::EMBEDDED_ASSETS;
use fandhe_frontend_dist_server::encoding::AcceptEncoding;
use fandhe_frontend_dist_server::routes;
use fandhe_frontend_dist_server::speculation::SpeculationMode;
use fandhe_frontend_dist_server::wasm_path_remap;
use fandhe_frontend_dist_server::wasm_stage_cache::snippet_import_paths;

fn route_request(path: &str) -> routes::RouteResponse {
    routes::route_request(path, AcceptEncoding::IDENTITY, SpeculationMode::Off)
}

#[test]
fn wasm_bindgen_js_glue_is_served_with_javascript_content_type() {
    let response = route_request("/static/wasm/fandhe_frontend_wasm_full.js");
    assert_eq!(response.status, 200);
    assert_eq!(response.content_type, "text/javascript; charset=utf-8");
    assert!(!response.body.is_empty());
}

#[test]
fn wasm_bindgen_js_glue_still_exports_hydrate_under_the_minimal_feature_set() {
    // イシュー #2329: 配布物の feature 集合を最小インタラクティブ構成へ
    // 縮小しても、`static/wasm-full-init.js` が import する entry
    // エクスポート（`wasm-bindgen-exports` feature が生成する `hydrate`）が
    // glue JS から消えていないことを固定する回帰テスト
    // （feature 縮小が entry point 自体を巻き込んでしまう事故の検知）。
    let response = route_request("/static/wasm/fandhe_frontend_wasm_full.js");
    assert_eq!(response.status, 200);
    let body = std::str::from_utf8(&response.body).expect("glue JS is valid UTF-8");
    assert!(
        body.contains("export function hydrate"),
        "glue JS is missing the `hydrate` entry export"
    );
}

#[test]
fn wasm_bindgen_js_glue_exports_wire_hydrate_for_hydrate_js() {
    // イシュー #4260: `static/hydrate.js` が import する `wire_hydrate` が glue JS に残ること。
    let response = route_request("/static/wasm/fandhe_frontend_wasm_full.js");
    assert_eq!(response.status, 200);
    let body = std::str::from_utf8(&response.body).expect("glue JS is valid UTF-8");
    assert!(
        body.contains("export function wire_hydrate"),
        "glue JS is missing the `wire_hydrate` entry export"
    );
}

#[test]
fn wasm_binary_is_served_with_wasm_content_type() {
    let response = route_request("/static/wasm/fandhe_frontend_wasm_full_bg.wasm");
    assert_eq!(response.status, 200);
    assert_eq!(response.content_type, "application/wasm");
    assert!(!response.body.is_empty());
    // WASM バイナリのマジックナンバー（`\0asm`）を確認し、空ファイル・破損
    // ファイルの埋め込みを検知する。
    assert_eq!(&response.body[..4], b"\0asm");
}

#[test]
fn unknown_wasm_path_still_returns_404() {
    // 既存のパストラバーサル・未知パス防御を WASM 資産追加後も維持することを
    // 固定する回帰テスト。
    assert_eq!(
        route_request("/static/wasm/does-not-exist.wasm").status,
        404
    );
}

/// glue（`fandhe_frontend_wasm_full.js`）が相対 import する `snippets/...` を、配信 URL
/// （`/static/wasm/` 基準）の一覧として返す。
fn glue_snippet_urls() -> Vec<String> {
    let response = route_request("/static/wasm/fandhe_frontend_wasm_full.js");
    assert_eq!(response.status, 200);
    let glue = std::str::from_utf8(&response.body).expect("glue JS is valid UTF-8");
    snippet_import_paths(glue)
        .into_iter()
        .map(|relative| format!("/static/wasm/{relative}"))
        .collect()
}

#[test]
fn glue_snippet_imports_are_served_as_javascript() {
    // イシュー #4582: wasm-client の `inline_js` により、wasm-bindgen は `snippets/<crate>-<hash>/inline0.js` を
    // 出し、glue が相対 import する。欠けると glue 全体が読み込めず hydrate が動かない。
    // `<hash>` は JS の内容で変わるため名前は固定せず、glue の import から引く。
    let urls = glue_snippet_urls();
    assert!(
        !urls.is_empty(),
        "glue JS imports no snippets/ file; if `inline_js` was removed on purpose, update this contract"
    );
    for url in &urls {
        let response = route_request(url);
        assert_eq!(response.status, 200, "{url}");
        assert_eq!(
            response.content_type, "text/javascript; charset=utf-8",
            "{url}"
        );
        assert!(!response.body.is_empty(), "{url}");
        assert!(
            std::str::from_utf8(&response.body)
                .expect("snippet is valid UTF-8")
                .contains("export "),
            "{url} is not an ES module"
        );
        // 本番モード（release / `force-embed`）では、ハッシュ付き URL（HTML への差し込み用）でも同じ内容で引ける。
        // 開発モード（debug・`force-embed` なし）はハッシュ付き URL を持たない。
        #[cfg(any(not(debug_assertions), feature = "force-embed"))]
        {
            let entry = EMBEDDED_ASSETS
                .iter()
                .find(|asset| asset.path == url)
                .unwrap_or_else(|| panic!("{url} is not embedded"));
            let hashed = entry
                .hashed
                .unwrap_or_else(|| panic!("{url} has no hashed alias"));
            assert_eq!(route_request(hashed).body, response.body, "{hashed}");
        }
    }
}

#[test]
fn snippet_is_served_precompressed_when_the_client_accepts_it() {
    // 事前圧縮は release / `force-embed` のビルドでだけ付く。付く構成では Content-Encoding と展開後の一致まで確かめ、
    // 付かない構成（開発ビルド）では無圧縮のまま返ることだけを確かめる。
    for url in glue_snippet_urls() {
        let plain = route_request(&url);
        let accept_br = AcceptEncoding::parse([b"br".as_slice()]);
        let encoded = routes::route_request(&url, accept_br, SpeculationMode::Off);
        assert_eq!(encoded.status, 200, "{url}");
        assert_eq!(encoded.content_type, "text/javascript; charset=utf-8");
        match encoded.content_encoding {
            Some(coding) => {
                assert_eq!(coding, "br", "{url}");
                assert!(encoded.body.len() < plain.body.len(), "{url}");
            }
            None => assert_eq!(encoded.body, plain.body, "{url}"),
        }
    }
}

#[test]
fn embedded_snippets_are_exactly_the_ones_glue_imports() {
    // `wasm-assets` に前回の出力が残ると、内容が変わった後も古い `snippets/<crate>-<hash>/` が埋め込まれて配信される。
    // 埋め込み済みの snippets 一式が glue の import と一致することで、取り残しを検知する。
    let mut imported = glue_snippet_urls();
    imported.sort();
    let mut embedded: Vec<String> = EMBEDDED_ASSETS
        .iter()
        .filter(|asset| asset.path.starts_with("/static/wasm/snippets/"))
        .map(|asset| asset.path.to_string())
        .collect();
    embedded.sort();
    assert_eq!(embedded, imported);
}

/// WASM バイナリ形式（LEB128 セクション列）を std のみで走査し、custom
/// section の名前一覧を返す。TOML パーサ等を追加しない REQ-3 方針
/// （`build.rs::expected_wasm_bindgen_version` と同じ「固定フォーマットを
/// 自前で読む」選択）を踏襲する。
///
/// フォーマット: 8 バイトヘッダ（`\0asm` + version）→ セクションの繰り返し
/// （`id`(1B) + `size`(ULEB128) + `size` バイトの内容）。`id == 0` は custom
/// section で、内容の先頭が `name`(ULEB128 長 + UTF-8 バイト列)。
fn custom_section_names(bytes: &[u8]) -> Vec<String> {
    let mut names = Vec::new();
    // 8 バイトヘッダ（マジックナンバー 4B + バージョン 4B）をスキップする。
    let mut pos = 8usize;

    fn read_uleb128(bytes: &[u8], pos: &mut usize) -> Option<u64> {
        let mut result: u64 = 0;
        let mut shift = 0u32;
        loop {
            let byte = *bytes.get(*pos)?;
            *pos += 1;
            result |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Some(result);
            }
            shift += 7;
            if shift >= 64 {
                return None;
            }
        }
    }

    while pos < bytes.len() {
        let Some(&section_id) = bytes.get(pos) else {
            break;
        };
        pos += 1;
        let Some(section_size) = read_uleb128(bytes, &mut pos) else {
            break;
        };
        let section_size = section_size as usize;
        let Some(section_end) = pos.checked_add(section_size) else {
            break;
        };
        if section_end > bytes.len() {
            break;
        }

        if section_id == 0 {
            let mut name_pos = pos;
            if let Some(name_len) = read_uleb128(bytes, &mut name_pos) {
                let name_len = name_len as usize;
                if let Some(name_end) = name_pos.checked_add(name_len) {
                    if name_end <= section_end {
                        if let Ok(name) = std::str::from_utf8(&bytes[name_pos..name_end]) {
                            names.push(name.to_string());
                        }
                    }
                }
            }
        }

        pos = section_end;
    }

    names
}

#[test]
fn served_wasm_binary_has_no_name_or_producers_custom_sections() {
    // イシュー #1971 Step A（`wasm-bindgen --remove-name-section
    // --remove-producers-section`）の end-to-end 検証。`build.rs` が
    // 実際に配信対象へ埋め込む `_bg.wasm` から、除去対象の custom section
    // （`name`・`producers`）が消えていることを固定する。
    let response = route_request("/static/wasm/fandhe_frontend_wasm_full_bg.wasm");
    assert_eq!(response.status, 200);

    let names = custom_section_names(&response.body);
    assert!(
        !names.iter().any(|n| n == "name"),
        "expected no `name` custom section, found sections: {names:?}"
    );
    assert!(
        !names.iter().any(|n| n == "producers"),
        "expected no `producers` custom section, found sections: {names:?}"
    );
}

#[test]
fn served_wasm_binary_has_no_build_machine_paths() {
    // 配布 wasm にビルド機のホーム・checkout 先の絶対パスが残らないこと（値は出さずラベルだけ報告する）。
    let response = route_request("/static/wasm/fandhe_frontend_wasm_full_bg.wasm");
    assert_eq!(response.status, 200);
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root");
    let inputs = wasm_path_remap::RemapInputs::detect(root, &wasm_path_remap::nested_build_env())
        .unwrap_or_else(|message| panic!("{message}"));
    let needles = wasm_path_remap::leak_needles(&inputs);
    if let Some(label) = wasm_path_remap::find_leak(&response.body, &needles) {
        panic!("wasm binary still contains a build machine path ({label})");
    }
}
