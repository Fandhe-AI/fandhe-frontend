//! 静的アセット配信の入口（TASK-10.1a）。`routes.rs` の `/static/` 分岐からのみ呼ばれ、
//! `main.rs`（HTTP 層）は本モジュールの型を直接扱わない。
//!
//! - モード（コンパイル時判定）: `debug_assertions` かつ `not(feature = "force-embed")` は
//!   [`AssetMode::DevFilesystem`]（`dev_fs` が実行時に `static/` から読む）、それ以外は
//!   [`AssetMode::Embedded`]（[`embedded_lookup`] が `build.rs` 生成テーブルを完全一致検索）。
//!   [`lookup`] は `cfg` で 2 実装に分岐し、release には `dev_fs` が構造的に含まれない。
//! - dev のフォールバック: URL パスが `WASM_PATH_PREFIX`（`/static/wasm/`）で始まり `dev_fs::lookup` が
//!   `None` のときに限り [`embedded_lookup`] へ回す（WASM 成果物は `static/` に実体がなく `OUT_DIR` 完結）。
//!   広げると、ディスクから削除された通常アセットが配信され dev モードの FS 意味論を壊す。
//! - 即時反映（REQ-10）: `dev_fs::lookup` は毎回 `fs::read` しキャッシュしない（`dev_fs::tests` が固定する
//!   契約なので、内容キャッシュ等を足すときは壊さない）。`/static/wasm/*` は対象外。
//!   `Cache-Control: no-store` は `routes.rs` の `RouteResponse::cache_control` が担う。
//!
//! # セキュリティ不変条件（パストラバーサル、OWASP A01）
//!
//! - [`embedded_lookup`] は固定テーブルの完全一致検索のみで FS に触れず、`../` や URL エンコードされた
//!   トラバーサルはどのキーにも一致せず `None`（404 相当）。
//! - `dev_fs::lookup` は事前拒否（`..`・絶対パス成分・NUL）と事後検証（`fs::canonicalize` 後の
//!   `starts_with`）の二重防御で `static/` ルート配下のみ読める。パーセントデコードはしない。

use std::borrow::Cow;

/// 事前圧縮した 1 表現。`etag` は圧縮後の本文から決めた強い ETag（無圧縮表現とは別の値）。
#[derive(Debug, Clone, Copy)]
pub struct EncodedVariant {
    /// 圧縮後の本文から決めた強い ETag（引用符込み）。
    pub etag: &'static str,
    /// 圧縮後のバイト列。
    pub bytes: &'static [u8],
}

/// `build.rs` が生成する埋め込みアセット 1 件。
#[derive(Debug, Clone, Copy)]
pub struct EmbeddedAsset {
    /// 論理 URL パス。
    pub path: &'static str,
    /// ハッシュ付き URL パス（HTML 属性へ安全に差し込めないパスでは `None`）。
    pub hashed: Option<&'static str>,
    /// 無圧縮表現の強い ETag。
    pub etag: &'static str,
    /// 無圧縮のバイト列。
    pub bytes: &'static [u8],
    /// brotli 表現。対象外・開発ビルド・元より小さくならないときは `None`。
    pub br: Option<EncodedVariant>,
    /// gzip 表現。`br` と同じ条件で `None`。
    pub gzip: Option<EncodedVariant>,
}

include!(concat!(env!("OUT_DIR"), "/embedded_assets.rs"));

/// 静的アセット配信モード（コンパイル時に確定し、実行時には変化しない）。
///
/// `main.rs` の起動ログ・テストから [`active_mode`] 経由で参照される。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetMode {
    /// `build.rs` 生成テーブルへの完全一致検索のみで配信する（release、
    /// または `force-embed` フィーチャー有効時）。実行時のファイルシステム
    /// アクセスは発生しない。
    Embedded,
    /// `static/` ディレクトリから実行時に読み込む（debug かつ `force-embed`
    /// 無効時のみ）。開発時のリビルドなし反映を実現する（キャッシュ・
    /// メモ化しないことと `Cache-Control: no-store` 付与による即時反映保証は
    /// TASK-10.1b、イシュー #107 で回帰テストとして固定済み）。
    DevFilesystem,
}

/// 現在のビルドで有効なアセット配信モードを返す。
///
/// `cfg!` はコンパイル時に確定する定数式であり、実行時分岐ではない
/// （[`lookup`] 自体は cfg 属性で 2 実装に分岐しており、本関数はその判定条件を
/// 起動ログ・テストへ公開するための問い合わせ用途）。
pub const fn active_mode() -> AssetMode {
    if cfg!(all(debug_assertions, not(feature = "force-embed"))) {
        AssetMode::DevFilesystem
    } else {
        AssetMode::Embedded
    }
}

/// URL パス（例: `"/static/view-transitions.js"`）から埋め込み済みバイト列を
/// 引く。一致しなければ `None`（呼び出し元が 404 を返す）。
///
/// モード非依存で常にコンパイルされる（[`AssetMode::DevFilesystem`] でも
/// `dev_fs` 単体テストの比較対象・CI の `force-embed` 検証対象として使う）。
pub fn embedded_lookup(url_path: &str) -> Option<&'static [u8]> {
    embedded_entry(url_path).map(|asset| asset.bytes)
}

/// 論理 URL に対応する埋め込みアセット 1 件（無圧縮・事前圧縮の全表現）。固定テーブルの完全一致のみ。
pub fn embedded_entry(url_path: &str) -> Option<&'static EmbeddedAsset> {
    EMBEDDED_ASSETS.iter().find(|asset| asset.path == url_path)
}

/// 論理 URL に対応する埋め込みアセットの強い ETag（build 時に内容から確定済み）。固定テーブルの完全一致のみ。
pub fn embedded_etag(url_path: &str) -> Option<&'static str> {
    embedded_entry(url_path).map(|asset| asset.etag)
}

/// 論理 URL に対応するハッシュ付き URL を返す（[`AssetMode::Embedded`] のみ）。
///
/// 開発モードのハッシュは build 時点の内容で、ディスクの最新内容を返す即時反映（REQ-10）と両立しないため
/// 常に `None`。HTML を自前で組む利用者はこの値（なければ論理 URL）を `src`/`href` へ渡す。
pub fn hashed_url(logical: &str) -> Option<&'static str> {
    if matches!(active_mode(), AssetMode::DevFilesystem) {
        return None;
    }
    embedded_entry(logical).and_then(|asset| asset.hashed)
}

/// ハッシュ付き URL の完全一致でバイト列を引く（[`AssetMode::Embedded`] のみ。開発モードは常に `None`）。
/// 固定テーブルの完全一致のみで FS に触れず、トラバーサル形のパスはどのキーにも一致しない。
pub fn lookup_hashed(url_path: &str) -> Option<&'static [u8]> {
    lookup_hashed_entry(url_path).map(|asset| asset.bytes)
}

/// [`lookup_hashed`] と同じ条件で、アセット 1 件（全表現）を返す。
pub fn lookup_hashed_entry(url_path: &str) -> Option<&'static EmbeddedAsset> {
    if matches!(active_mode(), AssetMode::DevFilesystem) {
        return None;
    }
    EMBEDDED_ASSETS
        .iter()
        .find(|asset| asset.hashed == Some(url_path))
}

/// HTML 中の `src="…"` / `href="…"` のうち、値が論理 URL と完全一致するものをハッシュ付き URL へ置き換える
/// （[`AssetMode::Embedded`] のみ。開発モードは恒等）。置換が無ければ `Cow::Borrowed`。
///
/// 安全性: `fandhe-frontend-core` の出力では生の `"` は属性値の区切りにしか現れず（テキスト・属性値は
/// `&quot;` へエスケープ済み）、差し込む値は build 時定数で `asset_hash::is_rewritable_url_path` を満たす
/// 文字のみ。リクエスト由来の文字列は使わない。新しいエスケープ迂回経路ではない。
pub fn rewrite_asset_refs(html: &str) -> Cow<'_, str> {
    if matches!(active_mode(), AssetMode::DevFilesystem) || !html.contains("/static/") {
        return Cow::Borrowed(html);
    }
    let mut out: Option<String> = None;
    let mut copied = 0;
    let bytes = html.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let rest = &bytes[i..];
        let attr_len = if rest.starts_with(b"src=\"") {
            5
        } else if rest.starts_with(b"href=\"") {
            6
        } else {
            0
        };
        let at_boundary = i > 0 && bytes[i - 1].is_ascii_whitespace();
        if attr_len == 0 || !at_boundary {
            i += 1;
            continue;
        }
        let value_start = i + attr_len;
        let Some(len) = html[value_start..].find('"') else {
            break;
        };
        let value_end = value_start + len;
        if let Some(hashed) = hashed_url(&html[value_start..value_end]) {
            let buf = out.get_or_insert_with(|| String::with_capacity(html.len() + 64));
            buf.push_str(&html[copied..value_start]);
            buf.push_str(hashed);
            copied = value_end;
        }
        i = value_end;
    }
    match out {
        Some(mut buf) => {
            buf.push_str(&html[copied..]);
            Cow::Owned(buf)
        }
        None => Cow::Borrowed(html),
    }
}

/// WASM ビルド成果物の URL パスプレフィックス。`dist-server/build.rs` が
/// `OUT_DIR` に生成する埋め込みテーブルにのみ実体を持ち、ソースツリー
/// `static/` には書き込まれない（TASK-10.2b、イシュー #110）。[`lookup`] の
/// dev モードフォールバックをこのプレフィックスに限定する根拠となる定数。
///
/// [`AssetMode::Embedded`]（release / `force-embed`）では [`lookup`] が
/// 常に [`embedded_lookup`] を使うため参照されず、dev モードの分岐にのみ
/// 必要（未使用警告回避のため cfg で dev モードに限定する）。
#[cfg(all(debug_assertions, not(feature = "force-embed")))]
const WASM_PATH_PREFIX: &str = "/static/wasm/";

/// URL パスからアセットのバイト列を引く（[`routes.rs`](crate::routes) の
/// `/static/` プレフィックス分岐から呼ばれる公開入口）。
///
/// [`AssetMode::Embedded`] では [`embedded_lookup`] の借用をそのまま返し
/// （`Cow::Borrowed`）、[`AssetMode::DevFilesystem`] では `dev_fs::lookup`
/// が読み込んだ所有バイト列を返す（`Cow::Owned`）。呼び出し元はいずれの
/// モードでも同一シグネチャで扱える。
#[cfg(all(debug_assertions, not(feature = "force-embed")))]
pub fn lookup(url_path: &str) -> Option<Cow<'static, [u8]>> {
    if let Some(bytes) = dev_fs::lookup(url_path) {
        return Some(Cow::Owned(bytes));
    }

    // WASM 成果物（TASK-10.2b、イシュー #110）はソースツリー `static/` へ
    // 書き込まれず `build.rs` の OUT_DIR で完結する（再ビルドループ回避、
    // `build.rs` 冒頭ドキュメント参照）。そのため dev モードでもファイル
    // システムに実体が存在せず、`dev_fs::lookup` は常に `None` を返す。
    // `embedded_lookup`（コンパイル時固定テーブルの完全一致検索のみ・実行時
    // ファイルシステムアクセスなし）へのフォールバックは `WASM_PATH_PREFIX`
    // 配下に限定する（[`is_wasm_asset_path`] 参照）。ここを無条件にすると、
    // コンパイル時には存在したが実行時にディスクから削除・変更された通常
    // アセットまで埋め込みテーブルから配信されてしまい、REQ-10（即時反映。
    // 上記モジュール doc 参照）が保証する「ディスクの状態がそのまま反映
    // される」dev モードのファイルシステム意味論を壊す。
    if is_wasm_asset_path(url_path) {
        return embedded_lookup(url_path).map(Cow::Borrowed);
    }

    None
}

/// `url_path` が WASM ビルド成果物（[`WASM_PATH_PREFIX`] 配下）を指すか
/// どうかを判定する。[`lookup`] の dev モードにおける [`embedded_lookup`]
/// フォールバック可否を決める唯一の条件（ファイルシステムの状態に依存
/// しない純粋な判定のため、フォールバック対象範囲を単体テストで直接固定
/// できる）。
#[cfg(all(debug_assertions, not(feature = "force-embed")))]
fn is_wasm_asset_path(url_path: &str) -> bool {
    url_path.starts_with(WASM_PATH_PREFIX)
}

/// [`lookup`] の本番（[`AssetMode::Embedded`]）実装。`dev_fs` を一切参照
/// しないため、release バイナリにファイルシステム読み込みコードが
/// 含まれないことをコンパイラが構造的に保証する。
#[cfg(not(all(debug_assertions, not(feature = "force-embed"))))]
pub fn lookup(url_path: &str) -> Option<Cow<'static, [u8]>> {
    embedded_lookup(url_path).map(Cow::Borrowed)
}

/// 開発モード専用: `static/` ディレクトリを実行時に読み込む。
///
/// `#[cfg(all(debug_assertions, not(feature = "force-embed")))]` でゲートされ、
/// release ビルド・`force-embed` 有効時にはコンパイルされない
/// （[`AssetMode::Embedded`] のバイナリにファイルシステムアクセス経路が
/// 構造的に存在しないことの根拠）。
#[cfg(all(debug_assertions, not(feature = "force-embed")))]
mod dev_fs {
    use std::fs;
    use std::path::{Path, PathBuf};

    /// URL パスプレフィックス。この文字列で始まらないパスは即座に拒否する。
    const STATIC_PREFIX: &str = "/static/";

    /// `static/` ディレクトリの絶対パスを返す。
    ///
    /// `build.rs`（`crates/dist-server/build.rs`）と同一の基準
    /// （`CARGO_MANIFEST_DIR` の 2 段上（ワークスペースルート）+ `static`、
    /// イシュー #436 の `crates/` 配下移設で 1 段から 2 段へ変更）を用いる。
    /// 開発ビルドはソースツリー上での実行が前提であり、`CARGO_MANIFEST_DIR` は
    /// コンパイル時に埋め込まれる定数のためリクエスト入力に依存しない
    /// （`parent()` チェーンが `None` になるのは `CARGO_MANIFEST_DIR` が
    /// ファイルシステムルート付近の場合のみで、cargo ワークスペース構成では
    /// 実質到達不能）。ただし `coding-rust.md`「ライブラリコードでの
    /// `unwrap()`/`expect()`/`panic!` を避ける」に従い、`parent()` 不在時も
    /// パニックせず `static/`（カレントディレクトリ相対）へフォールバック
    /// する。フォールバック時は本来の `static/` を指さない可能性があるが、
    /// [`resolve_under_root`] が `canonicalize` 失敗を `None`（404）に丸める
    /// ため安全側に倒れる。
    fn static_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .map(|workspace_root| workspace_root.join("static"))
            .unwrap_or_else(|| PathBuf::from("static"))
    }

    /// URL パスから `static/` ルート配下のファイルを読み込む。
    ///
    /// # セキュリティ不変条件（OWASP A01 パストラバーサル、二重防御）
    ///
    /// 1. **事前拒否**（文字列検査。パーセントデコードは行わない —
    ///    `..%2f` 等はデコードされないため単なる不明ファイル名として
    ///    扱われ 404 になる。デコード処理を書かない = 実装漏れによる
    ///    回避経路を作らない方針）:
    ///    - `STATIC_PREFIX` で始まらない → 拒否
    ///    - 除去後の相対部分が空、`..` 成分を含む、絶対パス/ルート成分
    ///      （`/` 始まり・Windows ドライブ文字等）を含む、NUL を含む
    ///      のいずれか → 拒否
    /// 2. **事後検証**: 結合後パスを `fs::canonicalize` し、`static/` ルート
    ///    （同じく canonicalize 済み）配下（`starts_with`）であることを
    ///    確認する。シンボリックリンク経由でルート外へ脱出する試みは
    ///    ここで遮断される（1 だけでは防げない）。
    ///
    /// 読み込み失敗（NotFound・権限不足・canonicalize 失敗等）はすべて
    /// `None` に丸め、エラー詳細・内部絶対パスをレスポンスへ露出しない
    /// （`security.md`「機微情報の露出」）。
    pub fn lookup(url_path: &str) -> Option<Vec<u8>> {
        resolve_under_root(&static_root(), url_path)
    }

    /// [`lookup`] の本体。`root` を引数化することで、実運用の `static_root()`
    /// に依存せず一時ディレクトリ上でシンボリックリンク脱出ケースを
    /// 単体テストできるようにする（`static_root()` は `env!` 定数に固定され
    /// テスト側から差し替えられないため）。
    fn resolve_under_root(root: &Path, url_path: &str) -> Option<Vec<u8>> {
        let relative = url_path.strip_prefix(STATIC_PREFIX)?;
        if !is_safe_relative_path(relative) {
            return None;
        }

        let candidate = root.join(relative);

        // canonicalize はファイルが実在しない場合も失敗するため、存在確認と
        // シンボリックリンク解決を同時に行う。失敗は「404 として扱う」に
        // 丸め、OS エラー種別・絶対パスは呼び出し元へ伝えない。
        let canonical_root = fs::canonicalize(root).ok()?;
        let canonical_candidate = fs::canonicalize(&candidate).ok()?;

        if !canonical_candidate.starts_with(&canonical_root) {
            // 事前拒否をすり抜けたシンボリックリンク等によるルート外脱出。
            // 事後検証が最終防衛線として遮断する。
            return None;
        }

        fs::read(&canonical_candidate).ok()
    }

    /// `static/` からの相対パス片が安全か検査する（事前拒否、上記 doc 参照）。
    fn is_safe_relative_path(relative: &str) -> bool {
        if relative.is_empty() || relative.contains('\0') {
            return false;
        }
        let path = Path::new(relative);
        if path.is_absolute() {
            return false;
        }
        path.components()
            .all(|component| matches!(component, std::path::Component::Normal(_)))
    }

    #[cfg(test)]
    mod tests {
        use super::lookup;
        use std::fs;

        #[test]
        fn reads_existing_static_file_matching_source_on_disk() {
            let bytes = lookup("/static/view-transitions.js")
                .expect("static/view-transitions.js exists in workspace tree");
            let text = std::str::from_utf8(&bytes).expect("static asset is UTF-8 text");
            assert!(text.contains("withViewTransition"));
        }

        #[test]
        fn unknown_file_returns_none() {
            assert!(lookup("/static/does-not-exist.js").is_none());
        }

        #[test]
        fn dot_dot_traversal_is_rejected_before_filesystem_access() {
            assert!(lookup("/static/../Cargo.toml").is_none());
            assert!(lookup("/static/../../etc/passwd").is_none());
        }

        #[test]
        fn percent_encoded_traversal_is_not_decoded_and_therefore_not_found() {
            // パーセントデコードを行わない方針（doc 参照）: `..%2F` はそのまま
            // 「..%2FCargo.toml」というファイル名として解決を試み、
            // static/ 配下に存在しないため 404 になる。
            assert!(lookup("/static/..%2FCargo.toml").is_none());
        }

        #[test]
        fn absolute_path_component_is_rejected() {
            assert!(lookup("/static//etc/passwd").is_none());
        }

        #[test]
        fn empty_relative_path_is_rejected() {
            assert!(lookup("/static/").is_none());
        }

        #[test]
        fn missing_static_prefix_is_rejected() {
            assert!(lookup("/other/view-transitions.js").is_none());
        }

        #[test]
        fn dotdot_relative_path_is_rejected_by_pre_check() {
            // `..` 成分を含むため `is_safe_relative_path`（事前拒否）で
            // 弾かれる。canonicalize + starts_with（事後検証）まで到達しない
            // ケース。その独立した検証は下記
            // `symlink_escaping_static_root_is_rejected_by_canonicalize_check`
            // が担う。
            assert!(lookup("/static/sub/../../Cargo.toml").is_none());
        }

        /// 事前拒否（`..` 成分検査）をすり抜けるシンボリックリンク経由の
        /// ルート外脱出を、事後検証（`fs::canonicalize` + `starts_with`）が
        /// 独立して遮断することを固定する回帰テスト。
        ///
        /// `resolve_under_root` に一時ディレクトリを注入し、
        /// `static_root()`（`env!` 定数に固定され差し替え不能）に依存せず
        /// 検証する。`std::env::temp_dir` 配下に一時ディレクトリを作成し、
        /// テスト終了時に必ず削除する（他クレートの `build.rs` と同様、
        /// 追加の外部依存は使わない std のみの実装）。
        #[test]
        #[cfg(unix)]
        fn symlink_escaping_static_root_is_rejected_by_canonicalize_check() {
            use std::os::unix::fs::symlink;

            let temp_root = crate::test_scratch::scratch_root().join(format!(
                "fandhe-frontend-dist-server-dev-fs-symlink-test-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
            let fake_static = temp_root.join("static");
            let outside_secret = temp_root.join("outside").join("secret.txt");

            fs::create_dir_all(&fake_static).expect("create fake static/ dir");
            fs::create_dir_all(outside_secret.parent().expect("has parent"))
                .expect("create outside/ dir");
            fs::write(&outside_secret, b"should not be reachable").expect("write secret file");

            // `static/leak` → `../outside/secret.txt`（ルート外）へのリンク。
            // 事前拒否は `leak` という 1 コンポーネントの相対パスしか見ないため
            // 通過し、事後検証（canonicalize 後の starts_with）でのみ弾かれる。
            let link_path = fake_static.join("leak");
            symlink(&outside_secret, &link_path).expect("create escaping symlink");

            let result = super::resolve_under_root(&fake_static, "/static/leak");

            // 後始末はアサート前に行わない（失敗時に温度がわかる状態を残す
            // 意図はないが、`fs::remove_dir_all` 自体の失敗でテストの本題が
            // 隠れないよう、まず判定してから片付ける）。
            assert!(
                result.is_none(),
                "symlink escaping static/ root must be rejected by canonicalize+starts_with check"
            );

            let _ = fs::remove_dir_all(&temp_root);
        }

        /// 一時 `static/` ルートを 1 つ作り、後始末までまとめて面倒を見る
        /// テストヘルパー。即時反映回帰テスト 3 種（下記）が共通して使う。
        /// `static_root()`（`env!` 定数固定）に依存せず、
        /// `resolve_under_root` へ直接ルートを注入して検証する
        /// （既存の symlink テストと同じ手法）。
        fn with_temp_static_root(test_name: &str, body: impl FnOnce(&std::path::Path)) {
            let temp_root = crate::test_scratch::scratch_root().join(format!(
                "fandhe-frontend-dist-server-dev-fs-{test_name}-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
            fs::create_dir_all(&temp_root).expect("create temp static/ root");

            body(&temp_root);

            let _ = fs::remove_dir_all(&temp_root);
        }

        /// REQ-10（アセット即時反映）の核心契約: [`super::resolve_under_root`]
        /// はリクエストのたびにディスクを読み直し、内容をキャッシュ・
        /// メモ化しない。将来の最適化でこの契約が静かに壊れるのを防ぐ回帰
        /// テスト（TASK-10.1b、イシュー #107）。
        #[test]
        fn updated_file_content_is_reflected_on_next_lookup() {
            with_temp_static_root("updated-file", |root| {
                let file_path = root.join("style.css");
                fs::write(&file_path, b"body { color: red; }").expect("write initial content");

                let first = super::resolve_under_root(root, "/static/style.css")
                    .expect("file exists after initial write");
                assert_eq!(first, b"body { color: red; }");

                fs::write(&file_path, b"body { color: blue; }").expect("overwrite content");

                let second = super::resolve_under_root(root, "/static/style.css")
                    .expect("file still exists after overwrite");
                assert_eq!(
                    second, b"body { color: blue; }",
                    "lookup must return the latest on-disk content, not a cached copy"
                );
            });
        }

        /// 起動後に新規作成されたファイルが、リビルド・再起動なしで次の
        /// リクエストから配信されることを固定する回帰テスト（REQ-10）。
        #[test]
        fn file_created_after_startup_is_served_immediately() {
            with_temp_static_root("created-file", |root| {
                let file_path = root.join("new-asset.js");

                assert!(
                    super::resolve_under_root(root, "/static/new-asset.js").is_none(),
                    "file must not be servable before it is created"
                );

                fs::write(&file_path, b"console.log('new');").expect("create new file");

                let bytes = super::resolve_under_root(root, "/static/new-asset.js")
                    .expect("newly created file must be servable immediately");
                assert_eq!(bytes, b"console.log('new');");
            });
        }

        /// 配信済みファイルが削除された場合、stale なキャッシュを返さず即座に
        /// `None`（404 相当）へ戻ることを固定する回帰テスト（REQ-10。
        /// キャッシュ・メモ化していないことの裏返しの契約）。
        #[test]
        fn deleted_file_returns_none_immediately() {
            with_temp_static_root("deleted-file", |root| {
                let file_path = root.join("removed.txt");
                fs::write(&file_path, b"temporary").expect("write file to be deleted");

                assert!(super::resolve_under_root(root, "/static/removed.txt").is_some());

                fs::remove_file(&file_path).expect("delete file");

                assert!(
                    super::resolve_under_root(root, "/static/removed.txt").is_none(),
                    "deleted file must not remain servable via a stale cache"
                );
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::embedded_lookup;

    #[test]
    fn embedded_view_transitions_js_is_present_and_matches_source() {
        let bytes =
            embedded_lookup("/static/view-transitions.js").expect("embedded in build.rs table");
        let text = std::str::from_utf8(bytes).expect("static asset is UTF-8 text");
        assert!(text.contains("withViewTransition"));
    }

    #[test]
    fn traversal_and_unknown_paths_do_not_match_the_table() {
        assert!(embedded_lookup("/static/../Cargo.toml").is_none());
        assert!(embedded_lookup("/static/..%2FCargo.toml").is_none());
        assert!(embedded_lookup("/static/does-not-exist.js").is_none());
    }

    #[test]
    fn traversal_shaped_hashed_paths_do_not_match() {
        assert!(super::lookup_hashed("/static/../x.0000000000000000.js").is_none());
        assert!(super::lookup_hashed("/static/view-transitions.js").is_none());
    }

    #[cfg(all(debug_assertions, not(feature = "force-embed")))]
    #[test]
    fn dev_mode_never_resolves_or_rewrites_hashed_urls() {
        assert!(super::hashed_url("/static/view-transitions.js").is_none());
        let html = r#"<script src="/static/view-transitions.js"></script>"#;
        assert!(matches!(
            super::rewrite_asset_refs(html),
            std::borrow::Cow::Borrowed(_)
        ));
        let hashed = super::EMBEDDED_ASSETS
            .iter()
            .find_map(|asset| asset.hashed)
            .expect("at least one hashed asset");
        assert!(super::lookup_hashed(hashed).is_none());
    }

    #[cfg(not(all(debug_assertions, not(feature = "force-embed"))))]
    mod embedded_hashing {
        use super::super::{
            embedded_entry, embedded_etag, embedded_lookup, hashed_url, lookup_hashed,
            lookup_hashed_entry, rewrite_asset_refs, EMBEDDED_ASSETS,
        };
        use crate::asset_hash::hashed_url_path;
        use crate::wasm_stage_cache::fnv1a_hash;
        use std::borrow::Cow;

        #[test]
        fn hashed_urls_resolve_to_the_same_bytes_and_match_content_hash() {
            let mut seen = 0;
            for asset in EMBEDDED_ASSETS {
                let (logical, etag, bytes) = (asset.path, asset.etag, asset.bytes);
                assert_eq!(etag, crate::etag::etag_for(bytes), "{logical}");
                assert_eq!(embedded_etag(logical), Some(etag));
                let Some(hashed) = asset.hashed else { continue };
                seen += 1;
                let entry = lookup_hashed_entry(hashed).expect("hashed entry");
                assert_eq!((entry.etag, entry.bytes), (etag, bytes));
                assert_eq!(lookup_hashed(hashed), Some(bytes));
                assert_eq!(lookup_hashed(hashed), embedded_lookup(logical));
                assert_eq!(hashed, hashed_url_path(logical, fnv1a_hash(bytes)));
            }
            assert!(seen > 0);
        }

        /// 圧縮が実際に走ったことと表現の整合を固定する（展開は build.rs の往復検証が担う）。
        #[test]
        fn text_assets_carry_smaller_precompressed_variants_with_distinct_etags() {
            let entry = embedded_entry("/static/view-transitions.js").expect("entry");
            let (br, gz) = (
                entry.br.expect("br variant"),
                entry.gzip.expect("gzip variant"),
            );
            assert!(br.bytes.len() < entry.bytes.len());
            assert!(gz.bytes.len() < entry.bytes.len());
            assert_eq!(&gz.bytes[..3], &[0x1f, 0x8b, 0x08]);
            for v in [br, gz] {
                assert_eq!(v.etag, crate::etag::etag_for(v.bytes));
                assert_ne!(v.etag, entry.etag);
            }
            for asset in EMBEDDED_ASSETS {
                for v in [asset.br, asset.gzip].into_iter().flatten() {
                    assert!(v.bytes.len() < asset.bytes.len(), "{}", asset.path);
                    assert!(
                        crate::precompress_policy::is_compressible(asset.path),
                        "{}",
                        asset.path
                    );
                }
            }
        }

        #[test]
        fn rewrites_exact_attribute_values_only() {
            let hashed = hashed_url("/static/view-transitions.js").expect("hashed alias");
            let html = r#"<script type="module" src="/static/view-transitions.js"></script><link href="/static/view-transitions.js">"#;
            let out = rewrite_asset_refs(html);
            assert_eq!(out.matches(hashed).count(), 2);
            assert!(!out.contains("\"/static/view-transitions.js\""));

            for untouched in [
                r#"<a data-src="/static/view-transitions.js">"#,
                r#"<script src="/static/view-transitions.js?v=1">"#,
                r#"<script src="/static/view-transitions.js#x">"#,
                r#"<p>&quot;/static/view-transitions.js&quot;</p>"#,
                r#"<script src="/static/unknown.js">"#,
            ] {
                assert!(
                    matches!(rewrite_asset_refs(untouched), Cow::Borrowed(_)),
                    "{untouched}"
                );
            }
        }
    }

    // `active_mode()` は cfg 条件どおりの値を返すことを両モードぶん固定する。
    // 通常の `cargo test`（debug・force-embed 無効）は DevFilesystem 側のみ、
    // `--features force-embed` / `--release` は Embedded 側のみコンパイル
    // されるため、それぞれのビルド構成で片方の assert のみが有効になる。
    #[cfg(all(debug_assertions, not(feature = "force-embed")))]
    #[test]
    fn active_mode_is_dev_filesystem_in_debug_build_without_force_embed() {
        assert_eq!(super::active_mode(), super::AssetMode::DevFilesystem);
    }

    #[cfg(not(all(debug_assertions, not(feature = "force-embed"))))]
    #[test]
    fn active_mode_is_embedded_in_release_or_force_embed_build() {
        assert_eq!(super::active_mode(), super::AssetMode::Embedded);
    }

    // 以下は dev モード（[`super::lookup`] が `dev_fs` フォールバック経路を
    // 持つビルド構成）限定の回帰テスト。`embedded_lookup` へのフォールバックが
    // `WASM_PATH_PREFIX` 配下に限られること（ディスクから削除・変更された通常
    // アセットが埋め込みテーブルから配信されず、REQ-10 の即時反映意味論を保つこと）
    // を固定する。
    #[cfg(all(debug_assertions, not(feature = "force-embed")))]
    mod dev_mode_fallback_scope {
        use super::super::is_wasm_asset_path;

        #[test]
        fn wasm_paths_are_recognized_as_fallback_eligible() {
            assert!(is_wasm_asset_path("/static/wasm/app.wasm"));
            assert!(is_wasm_asset_path("/static/wasm/app_bg.wasm"));
        }

        #[test]
        fn non_wasm_paths_are_not_fallback_eligible() {
            // `/static/wasm/*` 以外は、コンパイル時に埋め込みテーブルへ
            // 収録されていても dev モードでは埋め込みへフォールバック
            // しない（実行時にディスクから消えていれば 404 として扱う）。
            assert!(!is_wasm_asset_path("/static/view-transitions.js"));
            assert!(!is_wasm_asset_path("/static/does-not-exist.js"));
            assert!(!is_wasm_asset_path("/static/"));
            // プレフィックス自体は「配下」ではないため対象外
            // （末尾に `/` を含む `WASM_PATH_PREFIX` と完全一致するのみで、
            // ファイル名部分がない）。
            assert!(!is_wasm_asset_path("/static/wasm"));
        }
    }
}
