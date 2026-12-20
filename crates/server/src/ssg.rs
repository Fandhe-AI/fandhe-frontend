//! SSG エントリ: [`crate::ssr::respond_with`] の 200 応答ボディをそのまま静的ファイルへ書き出す。
//!
//! - 呼び出し元は `server/src/bin/ssg.rs`。独自の HTML 組み立て・エスケープはしない（REQ-6）。
//! - ルート列挙は一覧 loader（[`fandhe_frontend_app::Loader::load`]）で行うため、loader は 1 回の
//!   [`generate_with`] で複数回呼ばれる。決定的であることは呼び出し側の責務（`server/tests/ssr_ssg_parity.rs` で固定）。
//! - `std::fs` と `std::thread` のみ使用する（REQ-3）。
//! - [`generate_pages`]: 任意の (パス, [`fandhe_frontend_core::Node`]) 列を `render` してファイル化する汎用 API。
//! - [`generate_assets`]: 任意のファイル名（`sitemap.xml` 等）へ文字列をそのまま書く。HTML の組み立てには使わない。
//!
//! # セキュリティ不変条件（OWASP A01 パストラバーサル対策・fail-closed）
//!
//! - 固定ルート表の出力先は `out_dir` 配下に限る。loader 由来の `item.id` は英数字・`-`・`_` のみ許可し、他はエラー。
//! - [`generate_pages`]/[`generate_assets`] は全セグメントを検証し（先頭 `/` 必須・`.`/`..`/空を拒否）、1 件でも
//!   検証・重複判定に失敗したら**ファイルを 1 つも書かず**エラーを返す。
//! - [`generate_assets`] の中間ディレクトリは `is_safe_asset_dir_segment` で検証する。`.well-known` 等のドット
//!   始まりは許可し、ドットのみの名前と `.git`（大文字小文字非区別）は拒否する（git worktree の汚染防止）。
//! - loader 失敗は [`SsgError::LoaderError`] で即失敗とし、`Loader::Error` の値は `SsgError::Display` に含めない。
//! - `unwrap`/`panic!` は使わず、失敗はすべて [`SsgError`] で返す。

use crate::ssr::respond_with_profile;
use fandhe_frontend_app::{
    DemoItemDetailLoader, DemoItemsLoader, Item, Loader, HYDRATE_DEPENDENCY_PATHS, HYDRATE_JS,
    HYDRATE_JS_PATH,
};
use fandhe_frontend_core::{estimated_html_len, render_with, EscapeProfile, HtmlWriter, Node};
use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// [`generate`] の失敗理由。
#[derive(Debug)]
pub enum SsgError {
    /// `Item::id` に `..`・`/`・`\` 等の非許可文字を含み、出力パスの構成を
    /// 拒否した（パストラバーサル対策）。
    UnsafeItemId(String),
    /// 出力先ディレクトリの作成に失敗した。
    CreateDir {
        /// 作成しようとしたディレクトリパス。
        path: PathBuf,
        /// `std::fs::create_dir_all` が返した I/O エラー。
        source: std::io::Error,
    },
    /// ファイル書き込みに失敗した。
    WriteFile {
        /// 書き込み先ファイルパス。
        path: PathBuf,
        /// `std::fs::write` が返した I/O エラー。
        source: std::io::Error,
    },
    /// [`crate::ssr::respond`] が `None` を返した（ルート定義との不整合。
    /// 通常到達しないが、固定ルート表の変更漏れを検知するために保持する）。
    RouteNotFound(String),
    /// [`crate::ssr::respond_with`] が 200 以外のステータス（例: 404）を返した。
    /// `generate_with()` は一覧 loader 自身から導出したパスしか
    /// `write_route` に渡さないため通常到達しないが、「200 応答ボディを
    /// そのまま書き出す」という契約をコード上でも明示的に強制するために
    /// 検証する（ルート表と loader 出力が将来ズレた場合の防御）。500
    /// （loader 失敗）はこのバリアントではなく [`SsgError::LoaderError`] へ
    /// 区別して伝播する。
    UnexpectedStatus {
        /// 対象のリクエストパス。
        path: String,
        /// `respond_with()` が実際に返したステータスコード。
        status: u16,
    },
    /// loader がデータ解決に失敗した（一覧列挙時の直接失敗、または各ルート
    /// 描画時に [`crate::ssr::respond_with`] が 500 応答を返した場合の両方を
    /// 含む）。`Display` はルートパスのみを含み、`Loader::Error` の内部詳細
    /// （内部パス・接続情報等）は一切含めない（fail-closed、設計書 §5・§9-5）。
    LoaderError {
        /// 解決に失敗したルートパス（一覧列挙自体の失敗時は `"/"`）。
        path: String,
    },
    /// [`generate_pages`]/[`generate_assets`] に渡されたページ/アセット
    /// パスが検証を通らなかった（先頭 `/` が無い・`..`/`.` を含む・空
    /// セグメントを含む・非許可文字を含む、のいずれか）。`Display` は
    /// 呼び出し元が渡したパス文字列のみを含み、内部パス等の機微情報は
    /// 含めない。
    UnsafePagePath(String),
    /// [`generate_pages`]/[`generate_assets`] で複数のページ/アセットパスが
    /// 正規化後に同じ出力先（例: `/a` と `/a/` はいずれも `a/index.html`）を
    /// 指した。サイレント上書きを避けるため fail-closed でエラー化する。
    DuplicatePagePath(String),
}

impl fmt::Display for SsgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SsgError::UnsafeItemId(id) => {
                write!(f, "item id contains disallowed characters: {id:?}")
            }
            SsgError::CreateDir { path, source } => {
                write!(f, "failed to create directory {path:?}: {source}")
            }
            SsgError::WriteFile { path, source } => {
                write!(f, "failed to write file {path:?}: {source}")
            }
            SsgError::RouteNotFound(path) => {
                write!(f, "no SSR route matched fixed path {path:?}")
            }
            SsgError::UnexpectedStatus { path, status } => {
                write!(
                    f,
                    "SSR route {path:?} returned unexpected status {status} (expected 200)"
                )
            }
            SsgError::LoaderError { path } => {
                write!(f, "loader failed to resolve data for route {path:?}")
            }
            SsgError::UnsafePagePath(path) => {
                write!(f, "page/asset path failed validation: {path:?}")
            }
            SsgError::DuplicatePagePath(path) => {
                write!(
                    f,
                    "page/asset path resolves to a duplicate output: {path:?}"
                )
            }
        }
    }
}

impl std::error::Error for SsgError {}

/// `id` が出力パス片として安全（英数字・`-`・`_` のみ）かを検証する。
///
/// デモデータ（[`fandhe_frontend_app::demo_items`]）はすべて数値 id だが、`Item` は
/// 公開構造体であり将来任意の由来（DB・API 等）のデータを持ちうるため、
/// `..`・`/`・`\` を含む id を機械的に拒否する（OWASP A01）。
fn is_safe_path_segment(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// `out_dir` 配下へ `/` と既定 loader（[`DemoItemsLoader`] /
/// [`DemoItemDetailLoader`]）が列挙する各詳細ページを静的ファイルとして
/// 書き出す。[`generate_with`] を既定 loader で呼ぶ薄い互換ラッパーであり、
/// 公開シグネチャは #347 以前から非破壊（`server/src/bin/ssg.rs` は無修正の
/// まま利用継続できる）。
pub fn generate(out_dir: &Path) -> Result<Vec<PathBuf>, SsgError> {
    generate_with(&DemoItemsLoader, &DemoItemDetailLoader, out_dir)
}

/// loader を差し替え可能なジェネリック版。書き出したファイルの絶対パス
/// 一覧を返す。
///
/// - ルート列挙: `list_loader.load(&())` をビルド時に呼ぶ（SSG のビルド時
///   解決）。`Err(_)` は即座に `SsgError::LoaderError { path: "/".into() }`
///   へ変換してビルドを失敗させる（部分成功で握りつぶさない = fail-closed）。
/// - 各ルートの HTML 生成: 従来どおり [`crate::ssr::respond_with`] の 200
///   応答ボディをそのまま書き出す（SSR/SSG バイト完全一致の構造的保証を
///   維持。同一 loader を列挙と描画で 2 回呼ぶ点はモジュール冒頭の注記を
///   参照）。
/// - `is_safe_path_segment` による id ホワイトリスト検証（OWASP A01）は
///   loader 出力の各 `item.id` に対して従来どおり適用する。
pub fn generate_with<L, D>(
    list_loader: &L,
    detail_loader: &D,
    out_dir: &Path,
) -> Result<Vec<PathBuf>, SsgError>
where
    L: Loader<Input = (), Output = Vec<Item>>,
    D: Loader<Input = String, Output = Option<Item>>,
{
    generate_with_profile(list_loader, detail_loader, out_dir, EscapeProfile::Strict)
}

/// [`generate_with`] のエスケープ範囲を [`EscapeProfile`] で指定する版。
///
/// 各ページは [`crate::ssr::respond_with_profile`] の本文をそのまま書くため、同じ `profile` の SSR と
/// バイト単位で一致する。`Strict` は [`generate_with`] と同一。
/// ページに加え、`page_shell` が参照する `/static/hydrate.js`（[`HYDRATE_JS`]）を末尾に書き出す。
/// `hydrate.js` が import する WASM 一式（[`HYDRATE_DEPENDENCY_PATHS`]）は書き出さない。
/// 静的ホスティングでは利用者が同じパスへ配置し、[`missing_hydrate_dependencies`] で欠落を検証する。
pub fn generate_with_profile<L, D>(
    list_loader: &L,
    detail_loader: &D,
    out_dir: &Path,
    profile: EscapeProfile,
) -> Result<Vec<PathBuf>, SsgError>
where
    L: Loader<Input = (), Output = Vec<Item>>,
    D: Loader<Input = String, Output = Option<Item>>,
{
    let items = list_loader.load(&()).map_err(|_| SsgError::LoaderError {
        path: "/".to_string(),
    })?;

    let mut written = Vec::new();

    written.push(write_route(
        list_loader,
        detail_loader,
        out_dir,
        "/",
        "index.html",
        profile,
    )?);

    for item in items {
        if !is_safe_path_segment(&item.id) {
            return Err(SsgError::UnsafeItemId(item.id));
        }
        let request_path = format!("/items/{}", item.id);
        let relative = format!("items/{}/index.html", item.id);
        written.push(write_route(
            list_loader,
            detail_loader,
            out_dir,
            &request_path,
            &relative,
            profile,
        )?);
    }

    // page_shell が参照する script の実体。静的ホスティングでも 200 で返るよう出力へ含める。
    let hydrate_path = normalize_asset_path(HYDRATE_JS_PATH)?;
    written.push(write_file(out_dir, &hydrate_path, HYDRATE_JS)?);

    Ok(written)
}

/// `out_dir` に存在しない WASM 一式のファイルパスを返す（空なら配置済み）。
///
/// - 対象: [`HYDRATE_DEPENDENCY_PATHS`] の 2 件（先頭）と、glue が出力先にあるときはその静的 import
///   `./snippets/...`（wasm-bindgen の `inline_js` 出力。名前に crate 名と版のハッシュを含む）
/// - 安全性: snippet のパスは `normalize_asset_path` を通ったものだけを見る（`..`・絶対パス・不正な文字は
///   読まず、不足にも数えない）。ファイルシステムの存在確認と glue の読み取りのみの読み取り専用関数
///
/// SSG は WASM 一式を生成しないため、`hydrate.js` が 404 の import で止まる配置をデプロイ前に検出する。
pub fn missing_hydrate_dependencies(out_dir: &Path) -> Vec<PathBuf> {
    let mut required: Vec<String> = HYDRATE_DEPENDENCY_PATHS
        .iter()
        .filter_map(|p| normalize_asset_path(p).ok())
        .collect();
    if let Some(glue) = required
        .first()
        .and_then(|rel| fs::read_to_string(out_dir.join(rel)).ok())
    {
        let dir = HYDRATE_DEPENDENCY_PATHS[0]
            .rsplit_once('/')
            .map_or("", |(dir, _)| dir);
        for relative in glue_snippet_imports(&glue) {
            if let Ok(rel) = normalize_asset_path(&format!("{dir}/{relative}")) {
                if !required.contains(&rel) {
                    required.push(rel);
                }
            }
        }
    }
    required
        .into_iter()
        .map(|rel| out_dir.join(rel))
        .filter(|path| !path.is_file())
        .collect()
}

/// glue が引用符付きで相対 import する `snippets/...`（glue からの相対パス）を出現順に返す。
fn glue_snippet_imports(glue_js: &str) -> Vec<&str> {
    const MARKER: &str = "./snippets/";
    let mut out = Vec::new();
    let mut rest = glue_js;
    while let Some(start) = rest.find(MARKER) {
        let quoted = rest[..start].ends_with(['"', '\'']);
        let tail = &rest[start + 2..];
        let end = tail
            .find(|c: char| matches!(c, '"' | '\'' | '`' | ';') || c.is_whitespace())
            .unwrap_or(tail.len());
        if quoted {
            out.push(&tail[..end]);
        }
        rest = &tail[end..];
    }
    out
}

/// 1 ルート分を解決して `out_dir/relative_path` へ書き出す共通処理。
///
/// `respond_with()` が返した 200 応答ボディのみを書き出す契約。500
/// （loader 失敗）は [`SsgError::LoaderError`] へ、それ以外の非 200
/// （`RouteNotFound`/`UnexpectedStatus`）は既存どおり区別してエラーとして
/// 呼び出し元（[`generate_with`]）へ伝播し、いずれもファイルを書き出さない。
fn write_route<L, D>(
    list_loader: &L,
    detail_loader: &D,
    out_dir: &Path,
    request_path: &str,
    relative_path: &str,
    profile: EscapeProfile,
) -> Result<PathBuf, SsgError>
where
    L: Loader<Input = (), Output = Vec<Item>>,
    D: Loader<Input = String, Output = Option<Item>>,
{
    let response = respond_with_profile(list_loader, detail_loader, request_path, profile)
        .ok_or_else(|| SsgError::RouteNotFound(request_path.to_string()))?;
    if response.status == 500 {
        return Err(SsgError::LoaderError {
            path: request_path.to_string(),
        });
    }
    if response.status != 200 {
        return Err(SsgError::UnexpectedStatus {
            path: request_path.to_string(),
            status: response.status,
        });
    }

    write_file(out_dir, relative_path, &response.body)
}

/// `out_dir/relative_path` へ `body` を書き出す共通 I/O ヘルパー。
///
/// [`write_route`]（固定ルート表・`respond_with` 経由）と [`generate_pages`]
/// （任意ページパス・`render` 経由）の両方から呼ばれる、ディレクトリ作成 +
/// ファイル書き込みのみを担う末端処理。呼び出し元がそれぞれの契約
/// （ステータス検証・パス検証）を満たした後にのみ呼ぶこと。
fn write_file(out_dir: &Path, relative_path: &str, body: &str) -> Result<PathBuf, SsgError> {
    let file_path = out_dir.join(relative_path);
    if let Some(parent) = file_path.parent() {
        fs::create_dir_all(parent).map_err(|source| SsgError::CreateDir {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    fs::write(&file_path, body.as_bytes()).map_err(|source| SsgError::WriteFile {
        path: file_path.clone(),
        source,
    })?;

    Ok(file_path)
}

/// [`generate_pages`] 用のページパス正規化・検証。
///
/// - `/` → `"index.html"`
/// - `/guide/foo/`・`/guide/foo`（末尾スラッシュの有無を問わない）→
///   `"guide/foo/index.html"`
/// - 先頭 `/` が無い・`..`/`.` を含む・空セグメント（`//`）を含む・
///   非許可文字（英数字・`-`・`_` 以外）を含む場合は
///   [`SsgError::UnsafePagePath`] を返す。
///
/// セグメント単位の検証は [`generate`]/[`generate_with`] の `item.id`
/// 検証と同じ [`is_safe_path_segment`] を再利用し、ホワイトリストの
/// 二重管理を避ける。先頭 `/` 必須 + 全セグメントホワイトリスト通過に
/// より、戻り値を `out_dir.join(..)` した結果が `out_dir` 外を指す経路は
/// 構造的に存在しない（OWASP A01）。
fn normalize_page_path(path: &str) -> Result<String, SsgError> {
    let Some(rest) = path.strip_prefix('/') else {
        return Err(SsgError::UnsafePagePath(path.to_string()));
    };

    if rest.is_empty() {
        return Ok("index.html".to_string());
    }

    let trimmed = rest.strip_suffix('/').unwrap_or(rest);
    if trimmed.is_empty() {
        // 入力が "/" のみだった場合はここに到達しない（rest.is_empty() で
        // 先に処理済み）。"//" のように先頭スラッシュ直後が空セグメントの
        // ケースはここで拒否する。
        return Err(SsgError::UnsafePagePath(path.to_string()));
    }

    for segment in trimmed.split('/') {
        if !is_safe_path_segment(segment) {
            return Err(SsgError::UnsafePagePath(path.to_string()));
        }
    }

    Ok(format!("{trimmed}/index.html"))
}

/// 任意の (リクエストパス, [`Node`]) 列を `out_dir` 配下へ静的書き出しする汎用 SSG API。
///
/// 固定ルート表の [`generate`]/[`generate_with`] と違い、任意階層のページ（例: `/guide/foo/`）を書き出せる。
///
/// # 契約
///
/// - HTML は `<!DOCTYPE html>\n` に続けて [`HtmlWriter::node`]（`render()` と同一出力）で書く。そのため
///   `Node::Text`・属性値は既定エスケープを通る（REQ-1）。`<!DOCTYPE html>` は固定リテラルの前置のみで、
///   [`fandhe_frontend_app::page_shell`] と同一の許容済みパターン。
/// - 全件のパスを先に `normalize_page_path` で検証し、正規化後の出力先の重複も検出する。1 件でも不正・重複が
///   あれば**ファイルを 1 つも書き出さずに**エラーを返す（fail-closed）。
/// - `pages` が空なら `Ok(vec![])` を返し、何も書き出さない。
/// - 描画と書き出しは `std::thread::scope` で並列に行う。戻り値は入力順で、生成物のバイト列は逐次と同一。
///   小さい入力と、大文字小文字だけが違うパスを含む入力は逐次で処理する。
/// - I/O エラー時は入力順で最小のインデックスのエラーを返す。その時点で残るファイルの集合は保証しない。
///
/// # Errors
///
/// - [`SsgError::UnsafePagePath`][]: いずれかのページパスが検証に失敗した。
/// - [`SsgError::DuplicatePagePath`][]: 正規化後の出力先が重複した。
/// - [`SsgError::CreateDir`][]/[`SsgError::WriteFile`][]: I/O エラー。
pub fn generate_pages(pages: &[(String, Node)], out_dir: &Path) -> Result<Vec<PathBuf>, SsgError> {
    generate_pages_with_profile(pages, out_dir, EscapeProfile::Strict)
}

/// [`generate_pages`] のエスケープ範囲を [`EscapeProfile`] で指定する版。
///
/// `Strict` は [`generate_pages`] とバイト単位で同一。検証・並列化・エラーの契約も同じ。
pub fn generate_pages_with_profile(
    pages: &[(String, Node)],
    out_dir: &Path,
    profile: EscapeProfile,
) -> Result<Vec<PathBuf>, SsgError> {
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get());
    generate_pages_with_workers(pages, out_dir, workers, profile)
}

/// [`generate_pages`] の writer 版。ノード木を作らず、各ページを [`HtmlWriter`] で直接書く。
///
/// 各要素は `(リクエストパス, 容量ヒント, 書き込み関数)`。書き込み関数には `<!DOCTYPE html>\n` を書いた
/// 後のライターが渡され、`<html>` 以降を書く。容量ヒントは出力バイト数の見積もりで、初期容量にだけ使う。
/// パス検証・重複判定・並列化・fail-closed の契約と戻り値は [`generate_pages`] と同じで、
/// 同じ HTML を書く Node 版と生成物がバイト一致する。
///
/// # Errors
///
/// [`generate_pages`] と同じ。
pub fn generate_pages_with_writer<F>(
    pages: &[(String, usize, F)],
    out_dir: &Path,
) -> Result<Vec<PathBuf>, SsgError>
where
    F: Fn(&mut HtmlWriter) + Sync,
{
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get());
    generate_with_workers(
        pages,
        |(path, _, _)| path,
        |(_, hint, write)| {
            let mut w = HtmlWriter::with_capacity(hint.saturating_add(DOCTYPE_LEN));
            w.doctype();
            write(&mut w);
            w.finish()
        },
        out_dir,
        workers,
    )
}

/// `<!DOCTYPE html>\n` のバイト数。
const DOCTYPE_LEN: usize = 16;

/// ワーカー 1 本あたりの最小ページ数。これ未満なら逐次で処理する。
const MIN_PAGES_PER_WORKER: usize = 16;

/// 1 ワーカーの結果: 成功分の出力パス（担当範囲の先頭から連続）と、最初の失敗（インデックス, エラー）。
type ChunkResult = (Vec<PathBuf>, Option<(usize, SsgError)>);

/// [`generate_pages`] の本体。`workers` は上限であり、入力が小さい・大文字小文字だけが違う
/// パスを含む場合は 1（逐次）へ落とす。
fn generate_pages_with_workers(
    pages: &[(String, Node)],
    out_dir: &Path,
    workers: usize,
    profile: EscapeProfile,
) -> Result<Vec<PathBuf>, SsgError> {
    generate_with_workers(
        pages,
        |(path, _)| path,
        |(_, node)| match profile {
            EscapeProfile::Strict => {
                let mut w =
                    HtmlWriter::with_capacity(estimated_html_len(node).saturating_add(DOCTYPE_LEN));
                w.doctype();
                w.node(node);
                w.finish()
            }
            EscapeProfile::Minimal => {
                format!("<!DOCTYPE html>\n{}", render_with(node, profile))
            }
        },
        out_dir,
        workers,
    )
}

/// ページ表現に依存しない書き出し本体。`path_of` でパス、`render_page` で HTML 全体を得る。
fn generate_with_workers<P: Sync>(
    pages: &[P],
    path_of: impl Fn(&P) -> &String + Sync,
    render_page: impl Fn(&P) -> String + Sync,
    out_dir: &Path,
    workers: usize,
) -> Result<Vec<PathBuf>, SsgError> {
    // fail-closed: 書き出し前に全ページのパスを検証・重複判定する。
    let mut relative_paths: Vec<String> = Vec::with_capacity(pages.len());
    let mut seen = HashSet::with_capacity(pages.len());
    let mut seen_lower = HashSet::with_capacity(pages.len());
    let mut case_collision = false;
    for page in pages {
        let path = path_of(page);
        let relative = normalize_page_path(path)?;
        if !seen.insert(relative.clone()) {
            return Err(SsgError::DuplicatePagePath(path.clone()));
        }
        // 大文字小文字非区別の FS では書き込み順が結果を決めるため、逐次へ落とす。
        if !seen_lower.insert(relative.to_ascii_lowercase()) {
            case_collision = true;
        }
        relative_paths.push(relative);
    }

    let workers = if case_collision {
        1
    } else {
        workers.min(pages.len() / MIN_PAGES_PER_WORKER).max(1)
    };

    if workers == 1 {
        let (written, failure) = write_chunk(
            &relative_paths,
            pages,
            0,
            out_dir,
            &AtomicUsize::new(usize::MAX),
            &render_page,
        );
        return match failure {
            Some((_, e)) => Err(e),
            None => Ok(written),
        };
    }

    let chunk_len = pages.len().div_ceil(workers);
    let first_failed = AtomicUsize::new(usize::MAX);
    let results: Vec<ChunkResult> = std::thread::scope(|s| {
        let mut pending = Vec::new();
        for (n, (rels, chunk)) in relative_paths
            .chunks(chunk_len)
            .zip(pages.chunks(chunk_len))
            .enumerate()
        {
            let base = n * chunk_len;
            let first_failed = &first_failed;
            let render_page = &render_page;
            let spawned = std::thread::Builder::new().spawn_scoped(s, move || {
                write_chunk(rels, chunk, base, out_dir, first_failed, render_page)
            });
            match spawned {
                Ok(h) => pending.push(Ok(h)),
                // スレッドを起動できないときは呼び出しスレッドで処理する（panic しない）。
                Err(_) => pending.push(Err(write_chunk(
                    rels,
                    chunk,
                    base,
                    out_dir,
                    first_failed,
                    render_page,
                ))),
            }
        }
        pending
            .into_iter()
            .map(|p| match p {
                Ok(h) => h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)),
                Err(done) => done,
            })
            .collect()
    });

    let mut written = Vec::with_capacity(pages.len());
    let mut first_error: Option<(usize, SsgError)> = None;
    for (paths, failure) in results {
        written.extend(paths);
        if let Some((i, e)) = failure {
            if first_error.as_ref().is_none_or(|(j, _)| i < *j) {
                first_error = Some((i, e));
            }
        }
    }
    match first_error {
        Some((_, e)) => Err(e),
        None => Ok(written),
    }
}

/// 担当範囲（全体でのインデックスは `base` 始まり）を入力順に描画・書き出しする。
/// 自分より小さいインデックスで失敗が出ていれば着手しない。
fn write_chunk<P>(
    relative_paths: &[String],
    pages: &[P],
    base: usize,
    out_dir: &Path,
    first_failed: &AtomicUsize,
    render_page: &impl Fn(&P) -> String,
) -> ChunkResult {
    let mut written = Vec::with_capacity(pages.len());
    for (offset, (relative, page)) in relative_paths.iter().zip(pages.iter()).enumerate() {
        let index = base + offset;
        if index > first_failed.load(Ordering::Relaxed) {
            break;
        }
        let body = render_page(page);
        match write_file(out_dir, relative, &body) {
            Ok(p) => written.push(p),
            Err(e) => {
                first_failed.fetch_min(index, Ordering::Relaxed);
                return (written, Some((index, e)));
            }
        }
    }
    (written, None)
}

/// アセットのファイル名（[`normalize_asset_path`] の最終セグメント）が
/// 出力パス片として安全かを検証する。
///
/// [`is_safe_path_segment`] の許可文字集合（英数字・`-`・`_`）に加え、
/// ファイル拡張子（`sitemap.xml`・`robots.txt` 等）を表現するための `.`
/// を許可する。ただし `.`・`..`・`...` のようなドットのみの名前は
/// パストラバーサル対策として構造的に拒否するため、非 `.` 文字を最低 1
/// つ含むことを必須条件とする（`/`・`\` はそもそも許可文字集合に無く
/// 拒否される）。
fn is_safe_asset_file_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
        && name.chars().any(|c| c != '.')
}

/// アセットパスの中間セグメント（ディレクトリ名）が出力パス片として安全かを検証する。
///
/// [`is_safe_asset_file_name`] と同じ許可文字集合・「ドットのみの名前を拒否」の不変条件を再利用し、
/// `.well-known` のようなドット始まりのディレクトリを許可する（RFC 8615）。加えて `.git`
/// （ASCII 大文字小文字非区別）を defense-in-depth として拒否する。`out_dir` が git worktree の場合、
/// `.git/config`・`.git/hooks/...` への書き出しは任意コード実行につながり得るため（OWASP A01）。
/// `.git` 判定は末尾の `.` を trim してから比較する。Windows のパス正規化はコンポーネント末尾の `.` を
/// 除去するため、trim 無しでは `.git.` が許可を通過して実際の `.git` へ正規化され得る。
fn is_safe_asset_dir_segment(name: &str) -> bool {
    is_safe_asset_file_name(name) && !name.trim_end_matches('.').eq_ignore_ascii_case(".git")
}

/// [`generate_assets`] 用のアセットパス正規化・検証。
///
/// - `/sitemap.xml` → `"sitemap.xml"`、`/assets/site.css` →
///   `"assets/site.css"`、`/healthz` → `"healthz"`（拡張子の有無を問わない）、
///   `/.well-known/security.txt` → `".well-known/security.txt"`
///   （イシュー #1137、ドット始まり中間ディレクトリの許可）。
/// - 先頭 `/` が無い・末尾が `/`（[`normalize_page_path`] と異なりアセットは
///   常にファイルを指すため `/healthz/` のような表記は非対応）・空セグメント
///   （`//`）を含む場合は [`SsgError::UnsafePagePath`] を返す。
/// - 中間セグメント（ディレクトリ名相当）・最終セグメント（ファイル名）の
///   いずれにも [`is_safe_asset_dir_segment`]/[`is_safe_asset_file_name`]
///   （英数字・`-`・`_`・`.`、ドットのみの名前は拒否）を適用する。中間
///   セグメントはさらに `.git`（大文字小文字非区別）を拒否する
///   （[`is_safe_asset_dir_segment`] 参照）。`.`・`..`・`...` はいずれの
///   セグメント位置でも構造的に拒否されるため、`out_dir.join(..)` した
///   結果が `out_dir` 外を指す経路は本変更後も存在しない。
fn normalize_asset_path(path: &str) -> Result<String, SsgError> {
    let Some(rest) = path.strip_prefix('/') else {
        return Err(SsgError::UnsafePagePath(path.to_string()));
    };

    if rest.is_empty() || rest.ends_with('/') {
        return Err(SsgError::UnsafePagePath(path.to_string()));
    }

    let segments: Vec<&str> = rest.split('/').collect();
    let (file_name, dir_segments) = segments
        .split_last()
        .expect("split('/') always yields at least one segment");

    for segment in dir_segments {
        if !is_safe_asset_dir_segment(segment) {
            return Err(SsgError::UnsafePagePath(path.to_string()));
        }
    }
    if !is_safe_asset_file_name(file_name) {
        return Err(SsgError::UnsafePagePath(path.to_string()));
    }

    Ok(rest.to_string())
}

/// 任意の (リクエストパス, コンテンツ文字列) 列を `out_dir` 配下へパス検証付きで書き出す汎用アセット API。
///
/// [`generate_pages`] が `<path>/index.html` 固定なのに対し、`sitemap.xml` / `robots.txt` 等の任意のファイル名を
/// 同じ fail-closed のパス検証（`normalize_asset_path`）を通して書き出す。
///
/// # 契約
///
/// - コンテンツは無加工で書く。`render` を経由しないため既定エスケープ（REQ-1）は適用されない。
///   **HTML ページの生成には [`generate_pages`] を使うこと**。`404.html` 等の HTML アセットは、呼び出し側が
///   ノード木 API 経由で文字列化してから渡す（本 API は HTML を組み立てない。`coding-rust.md`）。
///   `sitemap.xml` 内の URL 等、コンテンツ内部のエスケープは呼び出し側の責務。
/// - 全件のパスを先に `normalize_asset_path` で検証し、正規化後の出力先の重複も検出する。1 件でも不正・重複が
///   あれば**ファイルを 1 つも書き出さずに**エラーを返す（fail-closed。[`generate_pages`] と同型）。
/// - `assets` が空なら `Ok(vec![])` を返し、何も書き出さない。
/// - 他の `generate*` との併用時の出力衝突（例: アセット `/index.html` とページ `/`）は検出しない。
///
/// # Errors
///
/// - [`SsgError::UnsafePagePath`][]: いずれかのアセットパスが検証に失敗した。
/// - [`SsgError::DuplicatePagePath`][]: 正規化後の出力先が重複した。
/// - [`SsgError::CreateDir`][]/[`SsgError::WriteFile`][]: I/O エラー。
pub fn generate_assets(
    assets: &[(String, String)],
    out_dir: &Path,
) -> Result<Vec<PathBuf>, SsgError> {
    // fail-closed: generate_pages と同じく、書き出し前に全アセットの
    // パスを検証・重複判定する（部分成功で dist/ を汚さない）。
    let mut relative_paths = Vec::with_capacity(assets.len());
    for (path, _) in assets {
        let relative = normalize_asset_path(path)?;
        if relative_paths.contains(&relative) {
            return Err(SsgError::DuplicatePagePath(path.clone()));
        }
        relative_paths.push(relative);
    }

    let mut written = Vec::with_capacity(assets.len());
    for (relative, (_, content)) in relative_paths.iter().zip(assets.iter()) {
        written.push(write_file(out_dir, relative, content)?);
    }

    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssr::respond;
    use fandhe_frontend_app::demo_items;
    use std::fs;

    // `TempDir` は integration test（`server/tests/three_mode_integration.rs`）
    // と重複実装しない共有ヘルパー。unit test（本モジュール）と integration
    // test は別クレートとしてリンクされ `#[cfg(test)]` アイテムを跨いで
    // 共有できないため、`include!` でソースを直接展開する
    // （`server/tests/support/temp_dir.rs` 参照）。
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/support/temp_dir.rs"
    ));

    /// 受け入れ条件 2 用フィクスチャ: 一覧 loader が必ず失敗する
    /// （`server/src/ssr.rs` の `FailingListLoader` と同様、ダミー機微文字列
    /// を `Error` に含める）。
    struct FailingListLoader;

    impl Loader for FailingListLoader {
        type Input = ();
        type Output = Vec<Item>;
        type Error = String;

        fn load(&self, _input: &()) -> Result<Vec<Item>, String> {
            Err("db_password=dummy-secret /internal/path".to_string())
        }
    }

    #[test]
    fn generate_writes_index_and_each_item_matching_ssr_bytes() {
        let dir = TempDir::new("basic");
        let written = generate(&dir.0).expect("generate should succeed");

        // ルート表: index.html + demo_items() 件数分の items/{id}/index.html + static/hydrate.js。
        assert_eq!(written.len(), 1 + demo_items().len() + 1);
        assert!(written.contains(&dir.0.join("static/hydrate.js")));

        let index_body = fs::read_to_string(dir.0.join("index.html")).unwrap();
        assert_eq!(index_body, respond("/").unwrap().body);

        for item in demo_items() {
            let path = dir.0.join("items").join(&item.id).join("index.html");
            let body = fs::read_to_string(&path).unwrap();
            assert_eq!(body, respond(&format!("/items/{}", item.id)).unwrap().body);
        }
    }

    #[test]
    fn is_safe_path_segment_rejects_traversal_like_ids() {
        assert!(!is_safe_path_segment(".."));
        assert!(!is_safe_path_segment("../etc/passwd"));
        assert!(!is_safe_path_segment("a/b"));
        assert!(!is_safe_path_segment("a\\b"));
        assert!(!is_safe_path_segment(""));
        assert!(is_safe_path_segment("1"));
        assert!(is_safe_path_segment("item-2_final"));
    }

    #[test]
    fn write_route_rejects_non_200_ssr_response() {
        // 存在しないアイテム id は `respond_with()` が 404 を返す固定ルートで、
        // `write_route` がステータス検証で書き出しを拒否することを固定する
        // （「200 応答ボディをそのまま書き出す」契約のコード上の担保）。
        let dir = TempDir::new("unexpected-status");
        let err = write_route(
            &DemoItemsLoader,
            &DemoItemDetailLoader,
            &dir.0,
            "/items/does-not-exist",
            "items/does-not-exist/index.html",
            EscapeProfile::Strict,
        )
        .expect_err("404 route should be rejected before writing");

        match err {
            SsgError::UnexpectedStatus { path, status } => {
                assert_eq!(path, "/items/does-not-exist");
                assert_eq!(status, 404);
            }
            other => panic!("expected UnexpectedStatus, got {other:?}"),
        }
        assert!(!dir.0.join("items/does-not-exist/index.html").exists());
    }

    /// 受け入れ条件 2: 一覧 loader が失敗した場合、`generate_with` が
    /// `SsgError::LoaderError` を返し、ファイルを 1 つも書き出さないこと
    /// （fail-closed・部分成功で握りつぶさないことの直接証明）。
    #[test]
    fn generate_with_returns_loader_error_and_writes_nothing_when_list_loader_fails() {
        let dir = TempDir::new("loader-error");
        let err = generate_with(&FailingListLoader, &DemoItemDetailLoader, &dir.0)
            .expect_err("failing list loader should abort the build");

        match err {
            SsgError::LoaderError { path } => assert_eq!(path, "/"),
            other => panic!("expected LoaderError, got {other:?}"),
        }
        assert!(!dir.0.join("index.html").exists());
        assert!(fs::read_dir(&dir.0)
            .map(|mut entries| entries.next().is_none())
            .unwrap_or(true));
    }

    /// 受け入れ条件 1: `normalize_page_path` の正常系（多階層・末尾スラッシュ
    /// の有無・ルート）を固定する。
    #[test]
    fn normalize_page_path_accepts_valid_paths() {
        assert_eq!(normalize_page_path("/").unwrap(), "index.html");
        assert_eq!(
            normalize_page_path("/guide/foo/").unwrap(),
            "guide/foo/index.html"
        );
        assert_eq!(
            normalize_page_path("/guide/foo").unwrap(),
            "guide/foo/index.html"
        );
        assert_eq!(normalize_page_path("/about").unwrap(), "about/index.html");
    }

    /// 受け入れ条件 2: `normalize_page_path` の拒否系（先頭 `/` 無し・
    /// `..`・空セグメント・非許可文字）を固定する。
    #[test]
    fn normalize_page_path_rejects_unsafe_paths() {
        for input in [
            "guide/foo",       // 先頭 / なし
            "/../etc",         // .. トラバーサル
            "/guide/..",       // .. トラバーサル
            "//",              // 空セグメント
            "/a//b",           // 中間の空セグメント
            "/guide/foo\\bar", // バックスラッシュ
            "/guide/./foo",    // ドットセグメント
        ] {
            assert!(
                matches!(normalize_page_path(input), Err(SsgError::UnsafePagePath(_))),
                "expected UnsafePagePath for {input:?}"
            );
        }
    }

    /// `SsgError::Display` の文言にダミー機微文字列が含まれないこと
    /// （`Loader::Error` の値を一切参照しない構造の直接証明）。
    #[test]
    fn loader_error_display_does_not_leak_loader_error_details() {
        let err = SsgError::LoaderError {
            path: "/".to_string(),
        };
        let message = err.to_string();
        assert!(!message.contains("db_password"));
        assert!(!message.contains("dummy-secret"));
        assert!(!message.contains("/internal/path"));
        assert!(message.contains('/'));
    }

    /// `is_safe_asset_file_name` の境界値: `.`/`..`/`...` のようなドットのみ
    /// の名前を拒否し、拡張子付き通常名は許可することを固定する
    /// （パストラバーサル対策、イシュー #1119）。
    #[test]
    fn is_safe_asset_file_name_rejects_dot_only_names() {
        assert!(!is_safe_asset_file_name("."));
        assert!(!is_safe_asset_file_name(".."));
        assert!(!is_safe_asset_file_name("..."));
        assert!(!is_safe_asset_file_name(""));
        assert!(!is_safe_asset_file_name("a/b"));
        assert!(!is_safe_asset_file_name("a\\b"));
        assert!(is_safe_asset_file_name("sitemap.xml"));
        assert!(is_safe_asset_file_name("robots.txt"));
        assert!(is_safe_asset_file_name("healthz"));
        assert!(is_safe_asset_file_name("404.html"));
        assert!(is_safe_asset_file_name(".htaccess"));
    }

    /// `is_safe_asset_dir_segment` の境界値: ドット始まりディレクトリ名
    /// （`.well-known` 等）を許可しつつ、ドットのみの名前・`.git`（大文字
    /// 小文字問わず）を拒否することを固定する（イシュー #1137）。
    #[test]
    fn is_safe_asset_dir_segment_allows_dot_leading_dirs_but_rejects_git_and_dot_only() {
        assert!(is_safe_asset_dir_segment(".well-known"));
        assert!(is_safe_asset_dir_segment("assets"));
        assert!(is_safe_asset_dir_segment(".hidden"));

        assert!(!is_safe_asset_dir_segment("."));
        assert!(!is_safe_asset_dir_segment(".."));
        assert!(!is_safe_asset_dir_segment("..."));
        assert!(!is_safe_asset_dir_segment(""));
        assert!(!is_safe_asset_dir_segment(".git"));
        assert!(!is_safe_asset_dir_segment(".GIT"));
        assert!(!is_safe_asset_dir_segment(".Git"));
        assert!(!is_safe_asset_dir_segment("a/b"));
        assert!(!is_safe_asset_dir_segment("a\\b"));
    }

    /// `.git` の末尾に `.` を 1 個以上付けた名前（`.git.`・`.git..` 等）も拒否することを固定する。
    /// Windows のパス正規化はコンポーネント末尾の `.` を除去するため、trim 無しの比較では
    /// `.git.` が許可を通過して実際の `.git` ディレクトリへ書き込まれてしまう。
    #[test]
    fn is_safe_asset_dir_segment_rejects_git_with_trailing_dots() {
        assert!(!is_safe_asset_dir_segment(".git."));
        assert!(!is_safe_asset_dir_segment(".git.."));
        assert!(!is_safe_asset_dir_segment(".git..."));
        assert!(!is_safe_asset_dir_segment(".GIT."));
        assert!(!is_safe_asset_dir_segment(".Git.."));

        // 末尾ドット除去後も `.git` と一致しない名前は引き続き許可する
        // （過剰拒否を防ぐ回帰）。
        assert!(is_safe_asset_dir_segment(".gitignore"));
        assert!(is_safe_asset_dir_segment(".gitx"));
    }

    /// `normalize_asset_path` の正常系（拡張子付き・拡張子なし・ネスト
    /// パス・ドット始まり中間ディレクトリ）を固定する。
    #[test]
    fn normalize_asset_path_accepts_valid_paths() {
        assert_eq!(normalize_asset_path("/sitemap.xml").unwrap(), "sitemap.xml");
        assert_eq!(normalize_asset_path("/robots.txt").unwrap(), "robots.txt");
        assert_eq!(normalize_asset_path("/healthz").unwrap(), "healthz");
        assert_eq!(
            normalize_asset_path("/assets/site.css").unwrap(),
            "assets/site.css"
        );
        // イシュー #1137: RFC 8615 well-known URI 配下への出力を許可する。
        assert_eq!(
            normalize_asset_path("/.well-known/security.txt").unwrap(),
            ".well-known/security.txt"
        );
        assert_eq!(
            normalize_asset_path("/.well-known/acme-challenge/token").unwrap(),
            ".well-known/acme-challenge/token"
        );
    }

    /// `normalize_asset_path` の拒否系（先頭 `/` 無し・`..`・末尾 `/`・
    /// 空セグメント・非許可文字・ドットのみのセグメント・`.git`・ドット
    /// 始まりディレクトリ経由のトラバーサル）を固定する。
    #[test]
    fn normalize_asset_path_rejects_unsafe_paths() {
        for input in [
            "sitemap.xml",           // 先頭 / なし
            "/../etc/passwd",        // .. トラバーサル
            "/a/../b.txt",           // .. トラバーサル
            "/healthz/",             // 末尾スラッシュ（ファイル前提のため非対応）
            "//",                    // 空セグメント
            "/a//b.txt",             // 中間の空セグメント
            "/.",                    // ファイル名がドットのみ
            "/..",                   // ファイル名がドットのみ（トラバーサル）
            "/...",                  // ファイル名がドットのみ
            "/guide/foo\\bar.txt",   // バックスラッシュ
            "/./x.txt",              // 中間セグメントがドットのみ
            "/.../x.txt",            // 中間セグメントがドットのみ
            "/.git/config",          // .git ディレクトリ（defense-in-depth）
            "/.GIT/config",          // .git 大文字小文字非区別
            "/a/.git/hooks",         // ネストした .git ディレクトリ
            "/.well-known/../x.txt", // ドット始まりディレクトリ経由のトラバーサル回帰
        ] {
            assert!(
                matches!(
                    normalize_asset_path(input),
                    Err(SsgError::UnsafePagePath(_))
                ),
                "expected UnsafePagePath for {input:?}"
            );
        }
    }

    fn par_page(label: &str) -> Node {
        use fandhe_frontend_core::{el, text};
        el(
            "html",
            vec![],
            vec![el(
                "body",
                vec![],
                vec![text(format!("<script>{label}&\"x\""))],
            )],
        )
    }

    fn par_pages(n: usize) -> Vec<(String, Node)> {
        (0..n)
            .map(|i| (format!("/s{}/p{i}/", i % 5), par_page(&format!("p{i}"))))
            .collect()
    }

    fn read_tree(root: &Path) -> Vec<(String, String)> {
        fn walk(dir: &Path, root: &Path, out: &mut Vec<(String, String)>) {
            for e in fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    walk(&p, root, out);
                } else {
                    let rel = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
                    out.push((rel, fs::read_to_string(&p).unwrap()));
                }
            }
        }
        let mut out = Vec::new();
        walk(root, root, &mut out);
        out.sort();
        out
    }

    #[test]
    fn writer_pages_are_byte_identical_to_node_pages() {
        let pages = par_pages(40);
        let writer_pages: Vec<(String, usize, _)> = (0..40)
            .map(|i| {
                let label = format!("p{i}");
                let f = move |w: &mut HtmlWriter| {
                    w.element("html", &[], |w| {
                        w.element("body", &[], |w| {
                            w.text_fmt(format_args!("<script>{label}&\"x\""));
                        });
                    });
                };
                (format!("/s{}/p{i}/", i % 5), 64, f)
            })
            .collect();
        let a = TempDir::new("w-node");
        let b = TempDir::new("w-writer");
        generate_pages(&pages, &a.0).unwrap();
        generate_pages_with_writer(&writer_pages, &b.0).unwrap();
        assert_eq!(read_tree(&a.0), read_tree(&b.0));
    }

    #[test]
    fn writer_pages_with_unsafe_path_write_nothing() {
        let write: fn(&mut HtmlWriter) = |w| w.text("a");
        let pages = vec![
            ("/ok/".to_string(), 0, write),
            ("/../x/".to_string(), 0, write),
        ];
        let d = TempDir::new("w-unsafe");
        assert!(matches!(
            generate_pages_with_writer(&pages, &d.0),
            Err(SsgError::UnsafePagePath(_))
        ));
        assert!(!d.0.exists() || read_tree(&d.0).is_empty());
    }

    #[test]
    fn parallel_output_is_byte_identical_to_sequential_and_ordered() {
        let pages = par_pages(100);
        let seq = TempDir::new("par-seq");
        let par = TempDir::new("par-par");
        let w1 = generate_pages_with_workers(&pages, &seq.0, 1, EscapeProfile::Strict).unwrap();
        let w6 = generate_pages_with_workers(&pages, &par.0, 6, EscapeProfile::Strict).unwrap();
        assert_eq!(w1.len(), 100);
        let rel = |v: &[PathBuf], root: &Path| -> Vec<PathBuf> {
            v.iter()
                .map(|p| p.strip_prefix(root).unwrap().to_path_buf())
                .collect()
        };
        assert_eq!(rel(&w1, &seq.0), rel(&w6, &par.0));
        let tree = read_tree(&par.0);
        assert_eq!(tree, read_tree(&seq.0));
        for (i, (path, node)) in pages.iter().enumerate() {
            let expected = format!("<!DOCTYPE html>\n{}", fandhe_frontend_core::render(node));
            let body = fs::read_to_string(&w6[i]).unwrap();
            assert_eq!(body, expected, "{path}");
            assert!(body.contains("&lt;script&gt;"));
        }
    }

    #[test]
    fn parallel_validation_failures_write_nothing() {
        for bad in ["/../x", "/s0/p0"] {
            let dir = TempDir::new("par-failclosed");
            let mut pages = par_pages(100);
            pages.push((bad.to_string(), par_page("bad")));
            let err =
                generate_pages_with_workers(&pages, &dir.0, 6, EscapeProfile::Strict).unwrap_err();
            assert!(matches!(
                err,
                SsgError::UnsafePagePath(_) | SsgError::DuplicatePagePath(_)
            ));
            assert!(!dir.0.exists() || fs::read_dir(&dir.0).unwrap().next().is_none());
        }
    }

    #[test]
    fn parallel_io_error_is_lowest_index_and_deterministic() {
        for _ in 0..5 {
            let dir = TempDir::new("par-ioerr");
            fs::create_dir_all(&dir.0).unwrap();
            fs::write(dir.0.join("b10"), "f").unwrap();
            fs::write(dir.0.join("b150"), "f").unwrap();
            let mut pages = par_pages(200);
            pages[10].0 = "/b10/x/".to_string();
            pages[150].0 = "/b150/x/".to_string();
            match generate_pages_with_workers(&pages, &dir.0, 8, EscapeProfile::Strict).unwrap_err()
            {
                SsgError::CreateDir { path, .. } => assert_eq!(path, dir.0.join("b10").join("x")),
                other => panic!("unexpected error: {other:?}"),
            }
        }
    }

    #[test]
    fn case_only_collision_falls_back_to_sequential_order() {
        let dir = TempDir::new("par-case");
        let mut pages = vec![("/A".to_string(), par_page("upper"))];
        pages.extend((0..100).map(|i| (format!("/q{i}"), par_page("q"))));
        pages.push(("/a".to_string(), par_page("lower")));
        generate_pages_with_workers(&pages, &dir.0, 8, EscapeProfile::Strict).unwrap();
        let body = fs::read_to_string(dir.0.join("a/index.html")).unwrap();
        assert!(body.contains("lower"));
    }
}
