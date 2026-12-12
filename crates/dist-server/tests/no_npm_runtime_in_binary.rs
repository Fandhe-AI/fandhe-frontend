//! REQ-12（NPM 互換、`docs/spec/archive/04-requirements.pre-behavior.md`）の受け入れ基準 3「クライアント実行時
//! （配布バイナリ・ブラウザ）に NPM パッケージのコード・Node ランタイムが一切含まれないこと」
//! を固定する回帰テスト（TASK-12.3）。基準 1・2 は `tools/npm-asset-build/` 側で担保済み
//! （`docs/guides/npm-asset-build.md`）で、本ファイルは配布物に対する最終ゲート。
//!
//! # `docker build` を直接実行しない理由
//!
//! `Dockerfile` の最終ステージは `FROM scratch` で `dist-server` バイナリ 1 つだけを `COPY`
//! する。よって「イメージの内容」は「配布バイナリの内容」と「COPY 元・ステージ構成」に還元でき、
//! 前者は [`embedded_assets_do_not_reference_npm_or_node`]・
//! [`distributed_binary_does_not_embed_npm_or_node_runtime`]、後者は
//! [`dockerfile_final_stage_copies_only_the_binary_and_has_no_run_instruction`] で検証する。
//! レイヤ走査が要る場合は `image-size.yml` を補完する別 Issue とする（`out-of-scope-tracking.md`）。
//!
//! # マーカー方式とフェイルクローズの証明
//!
//! 既知シグネチャ（[`NPM_OR_NODE_MARKERS`]）の**不在**を検査する blocklist 方式。検出器が形骸化
//! しないよう、合成した NPM 風ペイロードの検出を [`marker_detector_flags_synthesized_npm_payload`]
//! の負例で固定する。マーカーと検査ロジックの削除・弱体化は禁止（`.claude/rules/coding-rust.md`）。
//! 緩和は実バイナリ・実アセットで誤検知が実測されたときのみとし、判断根拠をコメントに残す。

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use fandhe_frontend_dist_server::assets::EMBEDDED_ASSETS;

/// NPM パッケージ・Node ランタイムに由来すると判断できる既知シグネチャ。
///
/// 配布物中に存在すれば NPM/Node 由来と判断できる、特異的な文字列を選ぶ（`node` 単独等の
/// 短いトークンは識別子・パス・コメントの英字と衝突するため採用しない）。
/// - `"node_modules"`: NPM パッケージの格納ディレクトリ名。
/// - `"#!/usr/bin/env node"` / `"#!/usr/bin/node"`: Node 実行可能スクリプトの shebang。
/// - `"process.binding("`: Node 内部のネイティブバインディング API（ブラウザ JS に無い）。
/// - `"module.exports"`: CommonJS のエクスポート構文（WASM グルーの ES モジュールに無い）。
/// - `"require(\""` / `"require('"`: CommonJS の `require` 呼び出し。引用符まで含めて
///   "requires" 等との衝突を避ける。
/// - `"npm_package_"` / `"npm_config_"`: npm がライフサイクルスクリプトへ注入する環境変数の接頭辞。
/// - `"libnode"`: Node ランタイムを埋め込み配布する際の共有ライブラリ名。
///
/// [`marker_detector_flags_synthesized_npm_payload`] が、検出可能であることを合成ペイロードで証明する。
const NPM_OR_NODE_MARKERS: &[&str] = &[
    "node_modules",
    "#!/usr/bin/env node",
    "#!/usr/bin/node",
    "process.binding(",
    "module.exports",
    "require(\"",
    "require('",
    "npm_package_",
    "npm_config_",
    "libnode",
];

/// バイト列 `haystack` の中に、いずれかの `markers` が部分文字列として
/// 含まれていれば、最初に一致したマーカーを返す。
///
/// バイナリ（非 UTF-8 混在）に対しても安全に走査できるよう、文字列化を
/// 経由せずバイト列の `windows` 一致で判定する（`str::contains` はバイナリ
/// 全体が有効な UTF-8 であることを要求してしまうため使えない）。
fn find_marker<'a>(haystack: &[u8], markers: &'a [&'a str]) -> Option<&'a str> {
    markers
        .iter()
        .find(|marker| {
            let needle = marker.as_bytes();
            !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
        })
        .copied()
}

/// 層 1（ブラウザ配信物）: コンパイル時埋め込みアセットテーブルに
/// NPM パッケージ由来ファイル・NPM/Node マーカーが混入していないことを検証する。
///
/// `EMBEDDED_ASSETS` は `dist-server/build.rs` が `static/`（および WASM
/// ビルドステージ生成物）を走査して生成する固定テーブルであり、ブラウザへ
/// 実際に配信され得るファイルの全量である（`assets.rs::embedded_lookup`
/// 参照）。ここでの検査はビルド条件（debug/release/`force-embed`）を問わず
/// 常にコンパイル時に確定しているため cfg ゲート不要。
#[test]
fn embedded_assets_do_not_reference_npm_or_node() {
    assert!(
        !EMBEDDED_ASSETS.is_empty(),
        "embedded assets table must not be empty (build.rs must have embedded at least static/view-transitions.js)"
    );

    for asset in EMBEDDED_ASSETS {
        let (path, bytes) = (asset.path, asset.bytes);
        assert!(
            !path.contains("node_modules"),
            "embedded asset path must not originate from node_modules: {path}"
        );
        assert!(
            !path.ends_with("package.json") && !path.ends_with("package-lock.json"),
            "embedded asset must not be an NPM package manifest: {path}"
        );

        // JS 系アセットのみ内容マーカー検査の対象とする（wasm/html/css 等は
        // NPM/Node の実行コード形式ではないため対象外。`mime.rs` の既知拡張子
        // 表と一致する範囲に限定する）。
        let is_js_asset = path.ends_with(".js") || path.ends_with(".mjs") || path.ends_with(".cjs");
        if is_js_asset {
            if let Some(marker) = find_marker(bytes, NPM_OR_NODE_MARKERS) {
                panic!("embedded JS asset {path} contains NPM/Node marker: {marker}");
            }
        }
    }
}

/// 開発モード配信ルート `static/`（ワークスペース直下）に、NPM パッケージ
/// インストールの痕跡（`node_modules/` ディレクトリ・`package.json`）が
/// 存在しないことを検証する。
///
/// dev モード（`assets::AssetMode::DevFilesystem`）はこのディレクトリを
/// 実行時に直接読むため（`assets.rs::dev_fs` 参照）、埋め込みテーブル検査
/// （層 1）だけでは dev 配信経路をカバーできない。本テストがその隙間を埋める。
#[test]
fn dev_static_root_has_no_npm_install_artifacts() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let static_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("crates/dist-server/ has a workspace root two levels up")
        .join("static");

    assert!(
        static_root.is_dir(),
        "workspace static/ directory must exist: {}",
        static_root.display()
    );
    assert!(
        !static_root.join("node_modules").exists(),
        "static/ must not contain an installed node_modules/ directory"
    );
    assert!(
        !static_root.join("package.json").exists(),
        "static/ must not contain a package.json (npm project marker)"
    );
    assert!(
        !static_root.join("package-lock.json").exists(),
        "static/ must not contain a package-lock.json (npm project marker)"
    );
}

/// 層 2（配布バイナリ）: 実際にビルドされた `dist-server` バイナリのバイト列
/// 全体を走査し、NPM パッケージコード・Node ランタイムのマーカーが 1 つも
/// 含まれないことを検証する。
///
/// `env!("CARGO_BIN_EXE_dist-server")` は cargo がテストバイナリのビルドに
/// 先立って実ビルドした `dist-server` バイナリの絶対パスを指す
/// （`tests/isolated_run.rs` と同じ取得方法）。debug/release いずれの
/// プロファイルでも実行可能で、force-embed フィーチャー有無を問わず常に
/// 実行される（実バイナリの内容検査であり `AssetMode` の分岐に依存しない
/// ため、他のテストファイルのような embedded-mode 限定 cfg ゲートは不要）。
#[test]
fn distributed_binary_does_not_embed_npm_or_node_runtime() {
    let binary_path = Path::new(env!("CARGO_BIN_EXE_dist-server"));
    let binary_bytes = fs::read(binary_path).expect("dist-server binary must be readable");

    assert!(
        !binary_bytes.is_empty(),
        "dist-server binary must not be empty"
    );

    if let Some(marker) = find_marker(&binary_bytes, NPM_OR_NODE_MARKERS) {
        panic!(
            "dist-server binary ({}) contains NPM/Node marker: {marker}",
            binary_path.display()
        );
    }
}

/// builder ステージが生成する唯一の配布物のパス（`Dockerfile` の
/// `cp "target/.../dist-server" /dist-server-out` に対応）。
///
/// [`validate_dockerfile_final_stage`] は最終ステージの `COPY` 元をこの定数と厳密一致させる。
/// ディレクトリ・ワイルドカードの拒否だけでは、`COPY --from=builder /work /dist-server` の
/// ようにビルダーの作業ディレクトリを丸ごとコピーする構成（`src` にワイルドカードも末尾
/// スラッシュも現れない）を見逃すため、既知の単一ファイルパスへピン留めする。最終バイナリの
/// 出力パスは変更対象外なので固定してよく、変更が必要になれば本テストが落ちる（フェイルクローズ）。
const BUILDER_ARTIFACT_PATH: &str = "/dist-server-out";

/// Node/npm ランタイム導入を示す明示的なトークン。`nodejs` は
/// `wasm-bindgen --target nodejs` という正当な技術用語としてコメント中にも登場し得るため、
/// [`validate_dockerfile_final_stage`] はコメント行を除いた非コメント本文だけを検査する。
const DOCKERFILE_RUNTIME_MARKERS: &[&str] =
    &["nodejs", "npm install", "npm ci", "apt-get install -y npm"];

/// [`dockerfile_final_stage_copies_only_the_binary_and_has_no_run_instruction`]
/// の検証本体を純粋関数として切り出したもの。
///
/// 実ファイルからの読み込み（I/O）と検証ロジックを分離することで、本体を
/// 実 `Dockerfile` 以外の合成入力（不正な COPY・コメント中の `nodejs` 等）
/// でも駆動でき、[`find_marker`] に対する
/// [`marker_detector_flags_synthesized_npm_payload`] と同様に「検証ロジック
/// が実際に壊れた入力を検出できること」を負例テストで固定できる
/// （PoC-7 以来の慣行、`.claude/rules/coding-rust.md` の弱体化禁止対象）。
///
/// 検証項目:
/// - 2 ステージ以上あり、最終ステージが `FROM scratch`
/// - 最終ステージの `COPY` は 1 件のみ、`--from=builder` を伴う
/// - `COPY` の送り元は [`BUILDER_ARTIFACT_PATH`] と厳密一致（ディレクトリ・
///   ワイルドカードでない、かつ builder の任意コンテンツでない）
/// - `COPY` の送り先は単一ファイルパスであり、`ENTRYPOINT` の実行パスと
///   厳密一致（コピー先が実際に実行されるバイナリであることの保証）
/// - 最終ステージに `RUN` がない
/// - コメントを除いた本文全体に [`DOCKERFILE_RUNTIME_MARKERS`] が出現しない
fn validate_dockerfile_final_stage(content: &str) -> Result<(), String> {
    // `FROM` 行でステージに分割する（`FROM ... AS builder` / `FROM scratch`
    // の 2 ステージ構成を前提とする本 Dockerfile の実際の構造に合わせる。
    // 3 ステージ以上への拡張時は「最終ステージ」の判定のみで足りるため
    // この分割方法のままで対応できる）。
    let mut stages: Vec<Vec<&str>> = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("FROM ") {
            stages.push(Vec::new());
        }
        if let Some(current) = stages.last_mut() {
            current.push(line);
        }
    }
    if stages.len() < 2 {
        return Err("Dockerfile must have at least a builder stage and a final stage".to_string());
    }

    let final_stage = stages.last().expect("stages must not be empty");
    let final_stage_header = final_stage
        .first()
        .expect("each stage has a FROM header line")
        .trim();
    if !final_stage_header.starts_with("FROM scratch") {
        return Err(format!(
            "final stage must be `FROM scratch`, got: {final_stage_header}"
        ));
    }

    let mut copy_instruction_count = 0;
    let mut entrypoint_found = false;
    let mut entrypoint_target: Option<&str> = None;
    let mut copy_dest: Option<&str> = None;
    for line in final_stage.iter().skip(1) {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let instruction = trimmed.split_whitespace().next().unwrap_or("");
        match instruction {
            "COPY" => {
                copy_instruction_count += 1;
                if !trimmed.contains("--from=builder") {
                    return Err(format!(
                        "final stage COPY must come from the builder stage, got: {trimmed}"
                    ));
                }

                // `--from=builder` かつ件数 1 だけでは、builder の任意コンテンツ（ディレクトリ
                // 丸ごと・ワイルドカード等）を 1 回 COPY してもゲートを通る。コピー元・コピー先の
                // パス自体を検証し、「単一のバイナリファイルを ENTRYPOINT の実行パスへ配置する」
                // 構造であることまで確認する。
                let args: Vec<&str> = trimmed
                    .split_whitespace()
                    .skip(1) // "COPY" を除く
                    .filter(|tok| !tok.starts_with("--"))
                    .collect();
                if args.len() != 2 {
                    return Err(format!(
                        "final stage COPY must have exactly one source and one destination \
                         (no multi-source COPY, no directory fan-in), got: {trimmed}"
                    ));
                }
                let (src, dest) = (args[0], args[1]);
                // 送り元はディレクトリ・ワイルドカード拒否だけでは
                // `COPY --from=builder /work /dist-server`（ディレクトリを
                // 単一パス名でコピー）を見逃す。既知の単一成果物パスへの
                // 厳密一致まで要求する。
                if src != BUILDER_ARTIFACT_PATH {
                    return Err(format!(
                        "final stage COPY source must be the known single build artifact \
                         {BUILDER_ARTIFACT_PATH:?}, got: {src:?}"
                    ));
                }
                if dest.ends_with('/') {
                    return Err(format!(
                        "final stage COPY destination must be a single explicit file path, \
                         not a directory (found: {dest})"
                    ));
                }
                copy_dest = Some(dest);
            }
            "USER" | "ENV" | "EXPOSE" => {
                // 非 root 実行・ポート公開・実行時設定は許可された命令
                // （Node/NPM ランタイムを持ち込まない）。
            }
            "ENTRYPOINT" => {
                entrypoint_found = true;
                if !trimmed.contains("/dist-server") {
                    return Err(format!(
                        "ENTRYPOINT must point at the dist-server binary, got: {trimmed}"
                    ));
                }
                // ENTRYPOINT は JSON 配列形式 `["/dist-server"]` を前提とする
                // （本 Dockerfile の実際の書式）。実行対象パスを取り出し、
                // 後段で COPY 先パスと同一であることを突き合わせる。
                entrypoint_target = trimmed
                    .trim_start_matches("ENTRYPOINT")
                    .trim()
                    .trim_start_matches('[')
                    .trim_end_matches(']')
                    .split(',')
                    .next()
                    .map(|s| s.trim().trim_matches('"'));
            }
            "RUN" => {
                return Err(format!(
                    "final stage must not contain RUN (no code execution at image-build time in the final stage): {trimmed}"
                ));
            }
            other => {
                return Err(format!(
                    "unexpected instruction in final stage: {other} (line: {trimmed})"
                ));
            }
        }
    }

    if copy_instruction_count != 1 {
        return Err(format!(
            "final stage must COPY exactly one artifact (the dist-server binary), found: {copy_instruction_count}"
        ));
    }
    if !entrypoint_found {
        return Err("final stage must declare ENTRYPOINT for the dist-server binary".to_string());
    }

    // COPY 先パスと ENTRYPOINT の実行パスが同一であることを確認する。これに
    // より、「builder から COPY された唯一のファイルが、実際に実行される
    // dist-server バイナリそのものである」ことまで構造的に保証する
    // （コピー先が ENTRYPOINT と無関係な別ファイルであるケースを排除する）。
    if copy_dest != entrypoint_target {
        return Err(format!(
            "final stage COPY destination must match the ENTRYPOINT binary path \
             (copy_dest: {copy_dest:?}, entrypoint_target: {entrypoint_target:?})"
        ));
    }

    // ビルダーステージを含む全行に、Node/npm インストールを示す明示的な
    // トークンがないことを確認する。単語境界を意識した特異的なトークンに
    // 限定し、`wasm-bindgen` 等の将来導入（TASK-10.3）とは衝突しないようにする。
    //
    // コメント行（`#` 始まり）は判定対象から除外する。`nodejs` は
    // `wasm-bindgen --target nodejs` の正当な引用としてコメント中にも登場し、単純な
    // `content.contains` ではそれを誤検知する。実行命令（COPY/RUN/FROM 等の非コメント行）
    // だけを対象にして、「実際に Node/NPM を導入する命令」を検出する。
    let non_comment_content: String = content
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    for marker in DOCKERFILE_RUNTIME_MARKERS {
        if non_comment_content.contains(marker) {
            return Err(format!(
                "Dockerfile must not install a Node/NPM runtime (found marker: {marker})"
            ));
        }
    }

    Ok(())
}

/// 層 3（Docker イメージ構造）: ワークスペースルートの `Dockerfile` を
/// 行ベースで解析し、最終ステージ（`FROM scratch`）が
/// 「ビルダーステージからのバイナリ 1 件のみを `COPY` し、`RUN` を含まない」
/// ことを検証する。
///
/// この構造が保たれる限り、最終イメージへ Node ランタイム・NPM パッケージを
/// 持ち込む経路（`RUN npm install` 等の実行）が構造的に存在しない。
/// ビルダーステージ自体は変更対象外（TASK-10.3・イシュー #114 で
/// wasm-bindgen 導入等の正当な変更が入る予定のため）だが、`nodejs`/`npm ` の
/// インストールを示す明示的なトークンがビルダーステージにも存在しないことを
/// 併せて確認し、将来の改変を過度に制約しない形で検査する。
///
/// 検証ロジック自体は [`validate_dockerfile_final_stage`] に切り出してあり、
/// その負例（実効性の証明）は
/// [`dockerfile_validation_rejects_directory_copy_source`]・
/// [`dockerfile_validation_rejects_copy_dest_entrypoint_mismatch`]・
/// [`dockerfile_validation_still_catches_noncomment_nodejs_install`]・
/// [`dockerfile_validation_allows_nodejs_mentioned_only_in_comment`] を参照。
#[test]
fn dockerfile_final_stage_copies_only_the_binary_and_has_no_run_instruction() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dockerfile_path = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("crates/dist-server/ has a workspace root two levels up")
        .join("Dockerfile");

    let content = fs::read_to_string(&dockerfile_path).expect("Dockerfile must be readable");

    validate_dockerfile_final_stage(&content).expect(
        "workspace root Dockerfile must satisfy the final-stage NPM/Node non-inclusion invariant",
    );
}

/// 最小構成の合成 Dockerfile を組み立てるヘルパー。`copy_line` を最終ステージの
/// `COPY` 命令として差し込み、[`validate_dockerfile_final_stage`] の負例テストが
/// 実 Dockerfile の周辺記述に依存せず COPY 検証だけを駆動できるようにする。
fn synthetic_dockerfile_with_copy(copy_line: &str) -> String {
    format!(
        "FROM rust:1.96-slim-bookworm AS builder\nRUN cargo build --release\n\nFROM scratch\n{copy_line}\nENTRYPOINT [\"/dist-server\"]\n"
    )
}

/// レビュー指摘 1（COPY path identity unchecked）に対する負例テスト:
/// `--from=builder` かつ COPY 件数が 1 件であっても、送り元がディレクトリ
/// （builder の作業ディレクトリ丸ごと）であれば検証は失敗しなければならない。
/// この負例が通ることが、送り元パスの厳密一致チェック（[`BUILDER_ARTIFACT_PATH`]）
/// が実効的であることの証明になる。
#[test]
fn dockerfile_validation_rejects_directory_copy_source() {
    let dockerfile = synthetic_dockerfile_with_copy("COPY --from=builder /work /dist-server");
    assert!(
        validate_dockerfile_final_stage(&dockerfile).is_err(),
        "COPY of an arbitrary builder directory into the entrypoint path must be rejected"
    );
}

/// レビュー指摘 1 に対する負例テスト: COPY 送り先が ENTRYPOINT の実行パスと
/// 一致しない場合（＝実際には実行されない別ファイルをコピーしている場合）は
/// 検証が失敗しなければならない。
#[test]
fn dockerfile_validation_rejects_copy_dest_entrypoint_mismatch() {
    let dockerfile = synthetic_dockerfile_with_copy(&format!(
        "COPY --from=builder {BUILDER_ARTIFACT_PATH} /some-other-file"
    ));
    assert!(
        validate_dockerfile_final_stage(&dockerfile).is_err(),
        "COPY destination that does not match ENTRYPOINT must be rejected"
    );
}

/// レビュー指摘 2（Broad nodejs Dockerfile marker）に対する負例テスト（フェイル
/// クローズの証明・その 1）: 非コメント行（実行命令）に現れる `nodejs` は、
/// コメント除外ロジック導入後も引き続き検出されなければならない。
#[test]
fn dockerfile_validation_still_catches_noncomment_nodejs_install() {
    let dockerfile = format!(
        "FROM rust:1.96-slim-bookworm AS builder\nRUN apt-get install -y nodejs\n\nFROM scratch\nCOPY --from=builder {BUILDER_ARTIFACT_PATH} /dist-server\nENTRYPOINT [\"/dist-server\"]\n"
    );
    assert!(
        validate_dockerfile_final_stage(&dockerfile).is_err(),
        "a non-comment `nodejs` installation instruction must still be flagged"
    );
}

/// レビュー指摘 2 に対する負例テスト（フェイルクローズの証明・その 2、誤検知
/// しないことの確認）: `# ... wasm-bindgen --target nodejs ...` のような
/// コメント中の正当な技術用語言及は誤検知してはならない。
#[test]
fn dockerfile_validation_allows_nodejs_mentioned_only_in_comment() {
    let dockerfile = format!(
        "FROM rust:1.96-slim-bookworm AS builder\n# 参考: wasm-bindgen --target nodejs は将来 TASK-10.3 で導入予定\nRUN cargo build --release\n\nFROM scratch\nCOPY --from=builder {BUILDER_ARTIFACT_PATH} /dist-server\nENTRYPOINT [\"/dist-server\"]\n"
    );
    assert!(
        validate_dockerfile_final_stage(&dockerfile).is_ok(),
        "a `nodejs` mention confined to a comment line must not be flagged"
    );
}

/// マーカー検出器（[`find_marker`]）の実効性を、合成した NPM 風ペイロードで
/// 証明する負例テスト。
///
/// blocklist 方式の検出器は「マーカーが古くなって何も検出できなくなる」
/// 形で静かに骨抜きになり得る（例: 生成ツールのバージョンが変わりマーカーの
/// 綴りが変化した等）。本テストはそれを防ぐフェイルクローズの証明であり、
/// 上記の実アセット・実バイナリ検査（正例が「クリーンである」ことしか
/// 示さない）を補完する。
#[test]
fn marker_detector_flags_synthesized_npm_payload() {
    let synthetic_payloads: &[&[u8]] = &[
        b"// generated glue\nrequire(\"node_modules/foo/index.js\");\n",
        b"#!/usr/bin/env node\nconsole.log('hello');\n",
        b"module.exports = { run() {} };\n",
        b"process.binding('fs');\n",
        b"process.env.npm_package_name;\n",
    ];

    for payload in synthetic_payloads {
        assert!(
            find_marker(payload, NPM_OR_NODE_MARKERS).is_some(),
            "detector failed to flag synthesized NPM/Node payload: {:?}",
            std::str::from_utf8(payload).unwrap_or("<non-utf8>")
        );
    }

    // 対照実験: NPM/Node と無関係な第一者 JS 相当のペイロードは検出されない
    // こと（誤検知していないことの確認）。
    let benign_payload = b"export function withViewTransition(update) { return update(); }\n";
    assert!(
        find_marker(benign_payload, NPM_OR_NODE_MARKERS).is_none(),
        "detector must not flag benign first-party ES module code"
    );
}
