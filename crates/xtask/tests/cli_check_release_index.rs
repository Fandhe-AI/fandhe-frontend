//! `xtask check-release-index` の CLI 契約に対する回帰テスト（イシュー #3959）。
//!
//! `.github/workflows/release.yml` の「guard: crates.io 既公開バージョンの検証」ステップは、
//! 本テストが固定する契約に依拠する。判定ロジック（有効な行の定義・無効な行の読み飛ばし・
//! build metadata の扱い）の網羅は `check_release_index.rs` の単体テストが担い、ここでは
//! 実際の curl プロセスと `std::net::TcpListener` による擬似 sparse index サーバーを通した
//! 終了コード・標準出力/標準エラーの固定文・出力に入力値や本文が混ざらないこと・取得経路の
//! 挙動（切断・リダイレクト・status）を確認する。
//!
//! 契約:
//! - 終了コード 0: 継続してよい（HTTP 404〔本文の内容は検証しない〕、または HTTP 200 で有効な行が 1 行以上あり入力版が
//!   未掲載。無効な行は cargo と同様に読み飛ばす）
//! - 終了コード 1: 既公開、または未公開と確認できない環境エラー（stderr は `environment error: ` で始まる）
//! - 終了コード 2: 引数不備（`--crate`・`--version`・`--index-base-url` の検証を含む。stdout は空）
//! - stdout は `release-index-check: result=<NOT_FOUND|UNPUBLISHED|ALREADY_PUBLISHED|ENVIRONMENT_ERROR>`
//!   に、status が分かるときだけ ` status=<3 桁>` を続けた 1 行
//! - stdout・stderr に、本文・`name`/`vers` の値・入力値（クレート名・版）・curl の stderr・パスを出さない
//!
//! 擬似サーバーを使うシナリオは curl が必要で、無い環境ではスキップする
//! （`cli_check_version_bump.rs` と同じ方針）。curl の代役（PATH 上のシェルスクリプト）や
//! PATH を空にして curl 不在を再現するシナリオは curl を必要としない。

use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
#[cfg(unix)]
use std::path::Path;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn xtask_bin() -> &'static str {
    env!("CARGO_BIN_EXE_xtask")
}

fn curl_available() -> bool {
    Command::new("curl")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// 入力値の非出力を確かめるための、本文・入力値に埋め込む目印。
const CRATE: &str = "leak-crate-name";
const VERSION: &str = "7.8.9-leakcheck.1";
const MARK: &str = "LEAKMARK-7f3a";

/// 擬似サーバーが返す、`CRATE` の正規形の 1 行。
fn entry(vers: &str) -> String {
    format!(
        "{{\"name\":\"{CRATE}\",\"vers\":\"{vers}\",\"deps\":[],\"cksum\":\"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\",\"features\":{{}},\"yanked\":false}}\n"
    )
}

fn scratch_root() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let _ = fs::create_dir_all(&root);
    root
}

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// スコープを抜けると自身を削除する一時ディレクトリ。
struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = scratch_root().join(format!(
            "xtask-check-release-index-{label}-{}-{nanos}-{n}",
            std::process::id()
        ));
        // 既存のパス（ファイル・リンクを含む）には失敗する `create_dir` で、一意なディレクトリを新規に作る。
        fs::create_dir(&dir).expect("一時ディレクトリの作成に失敗した");
        ScratchDir(dir)
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 接続を受けたあとの応答処理。`stop` は擬似サーバーの破棄時に立つ（流し続ける応答が止まるため）。
type Responder = Box<dyn FnOnce(&mut TcpStream, &AtomicBool) -> std::io::Result<()> + Send>;

/// 1 回の接続だけを受けて応答する擬似サーバー。受けたリクエスト行のパスを記録する。
/// 破棄時に `stop` を立ててスレッドを回収する（接続が来ない・流し続ける場合も取り残さない）。
struct FakeServer {
    base_url: String,
    path: Arc<Mutex<Option<String>>>,
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl FakeServer {
    fn start_with(responder: Responder) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("リスナーの起動に失敗した");
        listener.set_nonblocking(true).expect("nonblocking 設定");
        let port = listener.local_addr().unwrap().port();
        let path = Arc::new(Mutex::new(None));
        let recorded = Arc::clone(&path);
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let handle = thread::spawn(move || {
            // 接続が来ない場合にテストが固まらないよう、待機に上限を置く（破棄時は stop で即座に抜ける）。
            let deadline = Instant::now() + Duration::from_secs(20);
            while Instant::now() < deadline && !stop_flag.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = serve(&mut stream, &recorded, &stop_flag, responder);
                        return;
                    }
                    Err(_) => thread::sleep(Duration::from_millis(10)),
                }
            }
        });
        FakeServer {
            base_url: format!("http://127.0.0.1:{port}"),
            path,
            stop,
            handle: Some(handle),
        }
    }

    /// `raw` をそのまま書いて接続を閉じる（`Content-Length` を実際より大きくすれば途中切断を再現できる）。
    fn start_raw(raw: Vec<u8>) -> Self {
        Self::start_with(Box::new(move |stream, _| {
            stream.write_all(&raw)?;
            stream.flush()
        }))
    }

    /// 通常の応答（`Content-Length` どおりの本文）。
    fn start(status: u16, body: &[u8]) -> Self {
        Self::start_raw(http_response(status, &[], body))
    }

    /// `head`（ヘッダ。空行まで）を書いたあと、接続が閉じられるまで本文を流し続ける。`chunked` が true なら
    /// チャンク転送の形式で流す。
    fn start_endless(head: &str, chunked: bool) -> Self {
        let head = head.as_bytes().to_vec();
        Self::start_with(Box::new(move |stream, stop| {
            // 相手が読まなくなっても無期限に詰まらない。
            stream.set_write_timeout(Some(Duration::from_secs(10)))?;
            stream.write_all(&head)?;
            let data = vec![b'x'; 64 * 1024];
            while !stop.load(Ordering::SeqCst) {
                if chunked {
                    stream.write_all(format!("{:x}\r\n", data.len()).as_bytes())?;
                    stream.write_all(&data)?;
                    stream.write_all(b"\r\n")?;
                } else {
                    stream.write_all(&data)?;
                }
            }
            Ok(())
        }))
    }

    fn requested_path(&self) -> Option<String> {
        self.path.lock().unwrap().clone()
    }

    /// サーバー側のスレッドが `timeout` 以内に終わるか。流し続ける応答では、クライアント（curl）が終了して
    /// 接続が閉じられたときだけ終わる（curl が接続を保持し続けていれば終わらない）。
    fn finished_within(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if self.handle.as_ref().is_none_or(|h| h.is_finished()) {
                return true;
            }
            thread::sleep(Duration::from_millis(20));
        }
        false
    }
}

impl Drop for FakeServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

/// リクエストヘッダの上限（バイト）。
const MAX_REQUEST_HEAD_BYTES: usize = 16 * 1024;

/// ヘッダの終わり（`\r\n\r\n`）まで、サイズ上限つきで読む。1 回の `read` で済ませない（リクエストが
/// 複数のパケットに分かれても取りこぼさない）。読み取りのタイムアウトは呼び出し側が設定した値のまま。
fn read_request_head(stream: &mut TcpStream) -> std::io::Result<String> {
    let mut head: Vec<u8> = Vec::new();
    let mut buf = [0u8; 1024];
    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
        if head.len() > MAX_REQUEST_HEAD_BYTES {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "request head too large",
            ));
        }
        let n = stream.read(&mut buf)?;
        if n == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        head.extend_from_slice(&buf[..n]);
    }
    Ok(String::from_utf8_lossy(&head).into_owned())
}

fn serve(
    stream: &mut TcpStream,
    recorded: &Arc<Mutex<Option<String>>>,
    stop: &AtomicBool,
    responder: Responder,
) -> std::io::Result<()> {
    stream.set_nonblocking(false)?;
    // 読み書きのどちらも、相手が止まっても無期限に待たない（擬似サーバーのスレッドを取り残さない）。
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    let request = read_request_head(stream)?;
    let path = request
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .map(str::to_string);
    *recorded.lock().unwrap() = path;
    responder(stream, stop)
}

fn http_response(status: u16, extra_headers: &[&str], body: &[u8]) -> Vec<u8> {
    let mut head = format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\n", body.len());
    for h in extra_headers {
        head.push_str(h);
        head.push_str("\r\n");
    }
    head.push_str("Connection: close\r\n\r\n");
    let mut out = head.into_bytes();
    out.extend_from_slice(body);
    out
}

/// 環境のプロキシ設定が無効な宛先（接続できないポート）を指していても、ループバックの擬似サーバーへの
/// 接続は影響を受けない（xtask が curl に `--noproxy '*'` を付ける）ことを、全てのテストで前提にする。
const INVALID_PROXY: &str = "http://127.0.0.1:1";

fn run(args: &[&str]) -> Output {
    let mut command = Command::new(xtask_bin());
    command.args(args);
    for var in [
        "http_proxy",
        "https_proxy",
        "all_proxy",
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "ALL_PROXY",
    ] {
        command.env(var, INVALID_PROXY);
    }
    command
        .env_remove("NO_PROXY")
        .env_remove("no_proxy")
        .output()
        .expect("xtask バイナリの起動に失敗した")
}

fn run_against(base_url: &str) -> Output {
    run(&[
        "check-release-index",
        "--crate",
        CRATE,
        "--version",
        VERSION,
        "--index-base-url",
        base_url,
    ])
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).to_string()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).to_string()
}

/// 出力に入力値・本文由来の目印・ローカルのポート番号つき URL が含まれないこと。
fn assert_no_leak(o: &Output, base_url: &str) {
    let all = format!("{}{}", stdout(o), stderr(o));
    for needle in [CRATE, VERSION, MARK, "leakcheck", base_url, "127.0.0.1"] {
        assert!(
            !all.contains(needle),
            "出力に {needle:?} が含まれる: {all:?}"
        );
    }
}

const STATUS_STDERR_PREFIX: &str = "environment error: xtask check-release-index: ";

// ---------------------------------------------------------------------------
// 引数不備（終了コード 2）
// ---------------------------------------------------------------------------

#[test]
fn usage_errors_exit_two_with_empty_stdout_and_no_input_echo() {
    let secret = "SECRET-INPUT-VALUE";
    let long_name = format!("a{}", "b".repeat(64));
    let cases: Vec<(&str, Vec<&str>)> = vec![
        ("no-args", vec![]),
        ("missing-version", vec!["--crate", "demo"]),
        ("missing-crate", vec!["--version", "1.0.0"]),
        (
            "unknown-argument",
            vec!["--crate", "demo", "--version", "1.0.0", "--bogus", secret],
        ),
        (
            "positional",
            vec!["--crate", "demo", "--version", "1.0.0", secret],
        ),
        ("value-missing", vec!["--crate", "demo", "--version"]),
        ("empty-crate", vec!["--crate", "", "--version", "1.0.0"]),
        ("empty-version", vec!["--crate", "demo", "--version", ""]),
        (
            "duplicate-crate",
            vec!["--crate", "demo", "--crate", secret, "--version", "1.0.0"],
        ),
        (
            "duplicate-version",
            vec!["--crate", "demo", "--version", "1.0.0", "--version", secret],
        ),
        (
            "duplicate-index-base-url",
            vec![
                "--crate",
                "demo",
                "--version",
                "1.0.0",
                "--index-base-url",
                "http://a.invalid",
                "--index-base-url",
                secret,
            ],
        ),
        (
            "crate-name-leading-digit",
            vec!["--crate", "1SECRET-INPUT-VALUE", "--version", "1.0.0"],
        ),
        (
            "crate-name-65-chars",
            vec!["--crate", long_name.as_str(), "--version", "1.0.0"],
        ),
        (
            "invalid-crate-name",
            vec!["--crate", "a/b-SECRET-INPUT-VALUE", "--version", "1.0.0"],
        ),
        (
            "invalid-version-leading-zero",
            vec!["--crate", "demo", "--version", "01.2.3"],
        ),
        (
            "invalid-version-secret",
            vec!["--crate", "demo", "--version", "1.0.0-SECRET-INPUT-VALUE_"],
        ),
    ];
    for (name, args) in cases {
        let mut full = vec!["check-release-index"];
        full.extend(args);
        let o = run(&full);
        assert_eq!(o.status.code(), Some(2), "[{name}] {}", stderr(&o));
        assert_eq!(stdout(&o), "", "[{name}]");
        let err = stderr(&o);
        assert!(
            err.starts_with("xtask check-release-index: usage error: "),
            "[{name}] {err:?}"
        );
        assert_eq!(err.lines().count(), 1, "[{name}] {err:?}");
        assert!(
            !err.starts_with("environment error: "),
            "[{name}] 使い方の誤りが環境エラーの接頭辞を持つ: {err:?}"
        );
        assert!(
            !err.contains(secret),
            "[{name}] 入力値を再掲している: {err:?}"
        );
        assert!(!err.contains("SECRET"), "[{name}] {err:?}");
    }
}

// ---------------------------------------------------------------------------
// 擬似サーバー経由の判定
// ---------------------------------------------------------------------------

#[test]
fn unpublished_version_exits_zero_with_fixed_stdout_and_empty_stderr() {
    if !curl_available() {
        eprintln!("curl が利用できない環境のためスキップする");
        return;
    }
    let server = FakeServer::start(
        200,
        format!("{}{}", entry("0.9.0"), entry("0.8.0")).as_bytes(),
    );
    let o = run_against(&server.base_url);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert_eq!(
        stdout(&o),
        "release-index-check: result=UNPUBLISHED status=200\n"
    );
    assert_eq!(stderr(&o), "");
    // クレート名はシャーディング規則に従う index パスへ変換される（`leak-crate-name` → `le/ak/...`）。
    assert_eq!(
        server.requested_path().as_deref(),
        Some("/le/ak/leak-crate-name")
    );
}

#[test]
fn uppercase_crate_name_is_queried_with_a_lowercase_index_path() {
    if !curl_available() {
        eprintln!("curl が利用できない環境のためスキップする");
        return;
    }
    let body = "{\"name\":\"Demo-Crate\",\"vers\":\"0.9.0\",\"deps\":[],\"cksum\":\"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\",\"features\":{},\"yanked\":false}\n";
    let server = FakeServer::start(200, body.as_bytes());
    let o = run(&[
        "check-release-index",
        "--crate",
        "Demo-Crate",
        "--version",
        "1.0.0",
        "--index-base-url",
        &server.base_url,
    ]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert_eq!(
        server.requested_path().as_deref(),
        Some("/de/mo/demo-crate")
    );
}

#[test]
fn already_published_version_exits_one_with_fixed_messages() {
    if !curl_available() {
        eprintln!("curl が利用できない環境のためスキップする");
        return;
    }
    let body = format!("{}{}{}", entry("0.9.0"), entry(VERSION), entry("8.0.0"));
    let server = FakeServer::start(200, body.as_bytes());
    let o = run_against(&server.base_url);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(
        stdout(&o),
        "release-index-check: result=ALREADY_PUBLISHED status=200\n"
    );
    assert_eq!(
        stderr(&o),
        "xtask check-release-index: the requested version is already published on crates.io.\n"
    );
    // 終了コード 1 は環境エラーと共通のため、行頭の接頭辞で区別できなければならない。
    assert!(!stderr(&o).starts_with("environment error: "));
}

#[test]
fn already_published_is_detected_ignoring_build_metadata() {
    if !curl_available() {
        eprintln!("curl が利用できない環境のためスキップする");
        return;
    }
    let server = FakeServer::start(200, entry("7.8.9-leakcheck.1+build.5").as_bytes());
    let o = run_against(&server.base_url);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(
        stdout(&o),
        "release-index-check: result=ALREADY_PUBLISHED status=200\n"
    );
}

#[test]
fn status_404_exits_zero_without_validating_the_body() {
    if !curl_available() {
        eprintln!("curl が利用できない環境のためスキップする");
        return;
    }
    let server = FakeServer::start(404, b"\xff\xfe not an index \x00");
    let o = run_against(&server.base_url);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert_eq!(
        stdout(&o),
        "release-index-check: result=NOT_FOUND status=404\n"
    );
    assert_eq!(stderr(&o), "");
}

#[test]
fn other_statuses_stop_even_with_a_valid_body() {
    if !curl_available() {
        eprintln!("curl が利用できない環境のためスキップする");
        return;
    }
    for status in [
        201u16, 204, 206, 299, 302, 304, 400, 403, 410, 429, 500, 502, 503,
    ] {
        let body = if status == 204 || status == 304 {
            Vec::new()
        } else {
            entry("0.9.0").into_bytes()
        };
        let server = FakeServer::start(status, &body);
        let o = run_against(&server.base_url);
        assert_eq!(o.status.code(), Some(1), "[{status}] {}", stderr(&o));
        assert_eq!(
            stdout(&o),
            format!("release-index-check: result=ENVIRONMENT_ERROR status={status}\n"),
            "[{status}]"
        );
        assert_eq!(
            stderr(&o),
            format!(
                "{STATUS_STDERR_PREFIX}unexpected HTTP status {status} from the crates.io sparse index.\n"
            ),
            "[{status}]"
        );
        assert_no_leak(&o, &server.base_url);
    }
}

#[test]
fn redirects_are_not_followed() {
    if !curl_available() {
        eprintln!("curl が利用できない環境のためスキップする");
        return;
    }
    // リダイレクト先（本物の応答を返す）が 1 度も接続されないこと。
    let target = TcpListener::bind("127.0.0.1:0").unwrap();
    target.set_nonblocking(true).unwrap();
    let target_port = target.local_addr().unwrap().port();
    let location = format!("Location: http://127.0.0.1:{target_port}/le/ak/leak-crate-name");
    let server = FakeServer::start_raw(http_response(301, &[&location], b""));
    let o = run_against(&server.base_url);
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert_eq!(
        stdout(&o),
        "release-index-check: result=ENVIRONMENT_ERROR status=301\n"
    );
    assert!(
        matches!(target.accept(), Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock),
        "リダイレクト先へ接続された"
    );
    assert_no_leak(&o, &server.base_url);
}

const NO_ENTRIES_MESSAGE: &str =
    "the crates.io sparse index response has no valid version entries.";

#[test]
fn bodies_without_any_valid_line_stop_with_environment_error_and_never_echo_the_body() {
    if !curl_available() {
        eprintln!("curl が利用できない環境のためスキップする");
        return;
    }
    let cases: Vec<(&str, Vec<u8>, &str)> = vec![
        ("empty", Vec::new(), NO_ENTRIES_MESSAGE),
        (
            "blank-lines-only",
            b"\n \t\r\n".to_vec(),
            NO_ENTRIES_MESSAGE,
        ),
        (
            "all-garbage",
            format!("{MARK} not json\n{{\"name\":\"{CRATE}\",\"vers\":\"1.0.").into_bytes(),
            NO_ENTRIES_MESSAGE,
        ),
        (
            "other-crate-name",
            format!("{{\"name\":\"{MARK}\",\"vers\":\"{VERSION}\"}}\n").into_bytes(),
            NO_ENTRIES_MESSAGE,
        ),
        (
            "invalid-vers",
            format!("{{\"name\":\"{CRATE}\",\"vers\":\"{MARK}\"}}\n").into_bytes(),
            NO_ENTRIES_MESSAGE,
        ),
        (
            "not-an-object",
            format!("[\"{MARK}\"]\n").into_bytes(),
            NO_ENTRIES_MESSAGE,
        ),
        (
            "invalid-utf8",
            {
                let mut b = entry("0.9.0").into_bytes();
                b.extend_from_slice(b"{\"name\":\"x\xff\"}\n");
                b
            },
            "the crates.io sparse index response is not valid UTF-8.",
        ),
    ];
    for (name, body, message) in cases {
        let server = FakeServer::start(200, &body);
        let o = run_against(&server.base_url);
        assert_eq!(o.status.code(), Some(1), "[{name}] {}", stderr(&o));
        assert_eq!(
            stdout(&o),
            "release-index-check: result=ENVIRONMENT_ERROR status=200\n",
            "[{name}]"
        );
        assert_eq!(
            stderr(&o),
            format!("{STATUS_STDERR_PREFIX}{message}\n"),
            "[{name}]"
        );
        assert_no_leak(&o, &server.base_url);
    }
}

/// 無効な行は cargo と同様に読み飛ばし、判定は有効な行だけで決まる。
#[test]
fn invalid_lines_are_skipped_and_only_valid_lines_decide() {
    if !curl_available() {
        eprintln!("curl が利用できない環境のためスキップする");
        return;
    }
    // 無効な行の版は空白入りにする（コンパクト形 `"vers":"<版>"` は補助判定で停止側になるため、別テストで固定）。
    let junk = format!(
        "{MARK} not json\n{{\"name\":\"{MARK}\",\"vers\": \"{VERSION}\"}}\n[\"{MARK}\"]\n{{\"name\":\"{CRATE}\",\"vers\":\"{MARK}\"}}\n"
    );
    // 有効な行に入力版が無ければ未公開（無関係な行の妥当性は判定に影響しない）。
    let server = FakeServer::start(200, format!("{junk}{}", entry("0.9.0")).as_bytes());
    let o = run_against(&server.base_url);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert_eq!(
        stdout(&o),
        "release-index-check: result=UNPUBLISHED status=200\n"
    );
    assert_eq!(stderr(&o), "");
    assert_no_leak(&o, &server.base_url);
    // 有効な行に入力版があれば、無効な行が混ざっていても既公開。
    let server = FakeServer::start(
        200,
        format!("{}{junk}{}", entry("0.9.0"), entry(VERSION)).as_bytes(),
    );
    let o = run_against(&server.base_url);
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert_eq!(
        stdout(&o),
        "release-index-check: result=ALREADY_PUBLISHED status=200\n"
    );
    assert_no_leak(&o, &server.base_url);
}

/// 無効な行（壊れた JSON）でも、本文にコンパクト形 `"vers":"<VERSION>"` があれば旧実装（`grep -qF`）と
/// 同じく既公開として停止する（停止側の補助判定）。
#[test]
fn compact_version_inside_an_invalid_line_is_already_published_like_the_old_grep() {
    if !curl_available() {
        eprintln!("curl が利用できない環境のためスキップする");
        return;
    }
    let body = format!(
        "{}{{\"name\":\"{CRATE}\",\"vers\":\"{VERSION}\"\n",
        entry("0.9.0")
    );
    let server = FakeServer::start(200, body.as_bytes());
    let o = run_against(&server.base_url);
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert_eq!(
        stdout(&o),
        "release-index-check: result=ALREADY_PUBLISHED status=200\n"
    );
}

/// 空白入りで部分文字列に一致しない無効な行の中にだけ入力版がある場合は未公開（cargo と同じ読み飛ばし）。
/// 最終的な防御は `cargo publish` の `verify_unpublished` と crates.io の一意制約。
#[test]
fn spaced_version_only_inside_an_invalid_line_is_unpublished_like_cargo() {
    if !curl_available() {
        eprintln!("curl が利用できない環境のためスキップする");
        return;
    }
    let body = format!(
        "{}{{\"name\":\"{CRATE}\",\"vers\": \"{VERSION}\"\n",
        entry("0.9.0")
    );
    let server = FakeServer::start(200, body.as_bytes());
    let o = run_against(&server.base_url);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert_eq!(
        stdout(&o),
        "release-index-check: result=UNPUBLISHED status=200\n"
    );
}

/// yanked の行も既公開として停止する（`cargo publish` の `verify_unpublished` と同じ）。
#[test]
fn yanked_entry_is_already_published() {
    if !curl_available() {
        eprintln!("curl が利用できない環境のためスキップする");
        return;
    }
    let body = format!("{{\"name\":\"{CRATE}\",\"vers\":\"{VERSION}\",\"yanked\":true}}\n");
    let server = FakeServer::start(200, body.as_bytes());
    let o = run_against(&server.base_url);
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert_eq!(
        stdout(&o),
        "release-index-check: result=ALREADY_PUBLISHED status=200\n"
    );
}

#[test]
fn format_variations_of_a_correct_response_are_accepted() {
    if !curl_available() {
        eprintln!("curl が利用できない環境のためスキップする");
        return;
    }
    let spaced = format!("{{\"name\": \"{CRATE}\", \"vers\": \"0.6.0\",\"deps\":[],\"cksum\":\"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\",\"features\":{{}},\"yanked\":false}}\n");
    let crlf = format!(
        "{{\"name\":\"{CRATE}\",\"vers\":\"0.6.0\",\"deps\":[],\"cksum\":\"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\",\"features\":{{}},\"yanked\":false}}\r\n{{\"name\":\"{CRATE}\",\"vers\":\"0.5.0\",\"deps\":[],\"cksum\":\"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\",\"features\":{{}},\"yanked\":false}}\r\n"
    );
    let escaped = format!("{{\"name\":\"{CRATE}\",\"\\u0076ers\":\"0\\u002e6\\u002e0\",\"deps\":[],\"cksum\":\"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\",\"features\":{{}},\"yanked\":false}}");
    for (name, body) in [
        ("spaced", spaced),
        ("crlf", crlf),
        ("escaped-no-newline", escaped),
    ] {
        let server = FakeServer::start(200, body.as_bytes());
        let o = run_against(&server.base_url);
        assert_eq!(o.status.code(), Some(0), "[{name}] {}", stderr(&o));
        assert_eq!(
            stdout(&o),
            "release-index-check: result=UNPUBLISHED status=200\n",
            "[{name}]"
        );
    }
    // 書式違いでも入力版が載っていれば既公開として停止する。
    let listed = format!("{{\"name\":\"{CRATE}\",\"vers\": \"7.8.9-leakcheck\\u002e1\",\"deps\":[],\"cksum\":\"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\",\"features\":{{}},\"yanked\":false}}\r\n");
    let server = FakeServer::start(200, listed.as_bytes());
    let o = run_against(&server.base_url);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(
        stdout(&o),
        "release-index-check: result=ALREADY_PUBLISHED status=200\n"
    );
}

// ---------------------------------------------------------------------------
// 取得経路の失敗（curl の終了コード）
// ---------------------------------------------------------------------------

#[test]
fn response_cut_off_before_content_length_stops_as_curl_failure() {
    if !curl_available() {
        eprintln!("curl が利用できない環境のためスキップする");
        return;
    }
    // Content-Length は 1000 だが、有効な 1 行だけ送って接続を閉じる（行の境目での切断）。
    // curl は途中の切断を終了コード 18 で報告し、本コマンドは判定へ進まず停止する。
    let partial = entry("0.9.0");
    let mut raw = "HTTP/1.1 200 OK\r\nContent-Length: 1000\r\nConnection: close\r\n\r\n"
        .to_string()
        .into_bytes();
    raw.extend_from_slice(partial.as_bytes());
    let server = FakeServer::start_raw(raw);
    let o = run_against(&server.base_url);
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert_eq!(
        stdout(&o),
        "release-index-check: result=ENVIRONMENT_ERROR\n"
    );
    assert_eq!(
        stderr(&o),
        format!(
            "{STATUS_STDERR_PREFIX}failed to reach the crates.io sparse index (curl exit code 18). Check network reachability to crates.io.\n"
        )
    );
    assert_no_leak(&o, &server.base_url);
}

// ---------------------------------------------------------------------------
// curl の不在・代役（curl の実物を必要としない）
// ---------------------------------------------------------------------------

/// `PATH` を `dir` だけにして xtask を起動する。
#[cfg(unix)]
fn run_with_path(dir: &Path, args: &[&str]) -> Output {
    Command::new(xtask_bin())
        .args(args)
        .env("PATH", dir)
        // curl の代役が引数を記録するファイル（`install_curl_shim`）。
        .env("SHIM_ARGS_FILE", dir.join("args"))
        // 居座る代役が開いたままにする名前付きパイプ（`oversized_output_...`）。
        .env("SHIM_FIFO", dir.join("fifo"))
        .output()
        .expect("xtask バイナリの起動に失敗した")
}

/// `PATH` を「`dir`（curl の代役）+ 標準のシステムディレクトリ」にして xtask を起動する。代役が `sleep` などの
/// 外部コマンドを使えるようにする（`dir` が先頭なので、実物の curl より代役が優先される）。
#[cfg(unix)]
fn run_with_shim_and_system_path(dir: &Path, args: &[&str]) -> Output {
    let path = format!("{}:/usr/bin:/bin", dir.display());
    Command::new(xtask_bin())
        .args(args)
        .env("PATH", path)
        .env("SHIM_ARGS_FILE", dir.join("args"))
        .env("SHIM_FIFO", dir.join("fifo"))
        .output()
        .expect("xtask バイナリの起動に失敗した")
}

#[cfg(unix)]
fn release_args(base_url: &str) -> Vec<&str> {
    vec![
        "check-release-index",
        "--crate",
        CRATE,
        "--version",
        VERSION,
        "--index-base-url",
        base_url,
    ]
}

// unix のみ: PATH を空のディレクトリだけにして curl 不在を再現するが、Windows はシステムディレクトリも探索するため
// （PATH を差し替えても curl.exe が見つかり得る）同じ前提が成り立たない。
#[cfg(unix)]
#[test]
fn missing_curl_is_an_environment_error() {
    // 空の一時ディレクトリだけを PATH にする（空文字の PATH はカレントディレクトリと解釈され得る）。
    let empty = ScratchDir::new("no-curl");
    let url = "http://127.0.0.1:9";
    let o = run_with_path(&empty.0, &release_args(url));
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert_eq!(
        stdout(&o),
        "release-index-check: result=ENVIRONMENT_ERROR\n"
    );
    assert_eq!(
        stderr(&o),
        format!(
            "{STATUS_STDERR_PREFIX}curl is not available on this runner. Install curl or use a runner image with curl preinstalled.\n"
        )
    );
    assert_no_leak(&o, url);
}

/// 本文を、テストプロセス自身が書き込み用のファイル記述子を持たない形で `path` へ新規に書き、実行可能にする。
/// テストプロセスで書いて閉じる形だと、並列のテストの fork が書き込み fd を継承した瞬間に exec すると
/// `ETXTBSY`（Text file busy）になり得る。`/bin/sh` の子プロセス（`set -C` で既存のパスには失敗する。
/// `O_EXCL` 相当でリンクも追わない）へ stdin で本文を渡し、終了を待つ。
#[cfg(unix)]
fn write_new_executable(path: &Path, body: &str) {
    use std::process::Stdio;
    let mut child = Command::new("/bin/sh")
        .args([
            "-c",
            "set -C; umask 077; cat > \"$1\" && chmod 755 \"$1\"",
            "sh",
        ])
        .arg(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("/bin/sh を起動できる");
    let mut stdin = child.stdin.take().expect("stdin");
    stdin.write_all(body.as_bytes()).expect("本文を渡せる");
    drop(stdin);
    assert!(
        child.wait().expect("sh の終了を待てる").success(),
        "新規作成に失敗した（既存のパス）: {path:?}"
    );
}

/// `dir/curl` に、引数を NUL 区切りで環境変数 `SHIM_ARGS_FILE` のファイルへ記録してから `script` を実行する
/// シェルスクリプトを置く。パスはスクリプトへ埋め込まず、子プロセスの環境変数で渡す（引用した変数参照）。
#[cfg(unix)]
fn install_curl_shim(dir: &Path, script: &str) {
    let body = format!(
        "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\0' \"$a\" >> \"${{SHIM_ARGS_FILE}}\"; done\n{script}\n"
    );
    write_new_executable(&dir.join("curl"), &body);
}

#[cfg(unix)]
fn recorded_args(dir: &Path) -> Vec<String> {
    let raw = fs::read(dir.join("args")).unwrap_or_default();
    raw.split(|b| *b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf8_lossy(s).to_string())
        .collect()
}

#[cfg(unix)]
#[test]
fn curl_is_invoked_with_the_expected_arguments_only() {
    let dir = ScratchDir::new("shim-args");
    install_curl_shim(
        &dir.0,
        "printf '%s\\n200' \"$(printf '{\"name\":\"leak-crate-name\",\"vers\":\"0.1.0\",\"deps\":[],\"cksum\":\"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\",\"features\":{},\"yanked\":false}')\"",
    );
    let o = run_with_path(&dir.0, &release_args("http://127.0.0.1:9/"));
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert_eq!(
        stdout(&o),
        "release-index-check: result=UNPUBLISHED status=200\n"
    );
    // `-q` が先頭、`-f`・`-L` は無い。`--globoff`（URL のグロブを展開しない）・`--proto =http`・
    // `--noproxy *`（ループバックはプロキシを経由しない）が渡る。URL は `--url` の値で、末尾のスラッシュは
    // 1 つにまとめられる。
    assert_eq!(
        recorded_args(&dir.0),
        vec![
            "-q",
            "-sS",
            "--connect-timeout",
            "10",
            "--max-time",
            "30",
            "--globoff",
            "--proto",
            "=http",
            "--noproxy",
            "*",
            "-w",
            "\n%{http_code}",
            "--url",
            "http://127.0.0.1:9/le/ak/leak-crate-name",
        ]
    );
}

#[cfg(unix)]
#[test]
fn default_base_url_uses_https_only_and_keeps_the_environment_proxy_behavior() {
    // 既定（`--index-base-url` なし）は https だけを許し、`--noproxy` は付けない（本番のプロキシ挙動は変えない）。
    let dir = ScratchDir::new("shim-default-url");
    install_curl_shim(
        &dir.0,
        "printf '%s\\n200' \"$(printf '{\"name\":\"leak-crate-name\",\"vers\":\"0.1.0\",\"deps\":[],\"cksum\":\"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\",\"features\":{},\"yanked\":false}')\"",
    );
    let o = run_with_path(
        &dir.0,
        &[
            "check-release-index",
            "--crate",
            CRATE,
            "--version",
            VERSION,
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert_eq!(
        recorded_args(&dir.0),
        vec![
            "-q",
            "-sS",
            "--connect-timeout",
            "10",
            "--max-time",
            "30",
            "--globoff",
            "--proto",
            "=https",
            "-w",
            "\n%{http_code}",
            "--url",
            "https://index.crates.io/le/ak/leak-crate-name",
        ]
    );
}

#[cfg(unix)]
#[test]
fn curl_nonzero_exit_codes_stop_with_the_code_only() {
    // 7 は接続拒否（待ち受けのないポート）、28 はタイムアウト、18 は途中切断（後者は擬似サーバーのテストで別に確認）。
    // 実ポートの未使用に依存せず、curl の代役が返す終了コードで確認する。
    for code in [1, 2, 3, 6, 7, 22, 28, 35, 56, 137, 255] {
        let dir = ScratchDir::new("shim-exit");
        // 外部由来の文字列（stdout・stderr）は出力へ出さない。
        install_curl_shim(
            &dir.0,
            &format!("printf '%s' '{MARK}-stdout'; printf '%s' '{MARK}-stderr' >&2; exit {code}"),
        );
        let o = run_with_path(&dir.0, &release_args("http://127.0.0.1:9"));
        assert_eq!(o.status.code(), Some(1), "[{code}]");
        assert_eq!(
            stdout(&o),
            "release-index-check: result=ENVIRONMENT_ERROR\n",
            "[{code}]"
        );
        assert_eq!(
            stderr(&o),
            format!(
                "{STATUS_STDERR_PREFIX}failed to reach the crates.io sparse index (curl exit code {code}). Check network reachability to crates.io.\n"
            ),
            "[{code}]"
        );
        assert_no_leak(&o, "http://127.0.0.1:9");
    }
}

#[cfg(unix)]
#[test]
fn curl_killed_by_a_signal_stops_with_a_fixed_message() {
    let dir = ScratchDir::new("shim-signal");
    install_curl_shim(&dir.0, "kill -9 $$");
    let o = run_with_path(&dir.0, &release_args("http://127.0.0.1:9"));
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(
        stderr(&o),
        format!(
            "{STATUS_STDERR_PREFIX}failed to reach the crates.io sparse index (curl was terminated by a signal).\n"
        )
    );
}

#[cfg(unix)]
#[test]
fn malformed_curl_output_stops_with_a_fixed_message() {
    // 最後の `\n` の後ろがちょうど 3 桁の ASCII 数字でない出力は、有効な本文があっても停止する。
    let outputs = [
        ("empty", ""),
        ("no-newline", "200"),
        ("no-status", "{}\\n"),
        ("two-digits", "{}\\n20"),
        ("four-digits", "{}\\n2000"),
        ("non-digits", "{}\\n20x"),
        ("letters", "{}\\nabc"),
        ("trailing-newline", "{}\\n200\\n"),
        ("leading-space", "{}\\n 200"),
    ];
    for (name, out) in outputs {
        let dir = ScratchDir::new("shim-malformed");
        install_curl_shim(&dir.0, &format!("printf '{out}'"));
        let o = run_with_path(&dir.0, &release_args("http://127.0.0.1:9"));
        assert_eq!(o.status.code(), Some(1), "[{name}]");
        assert_eq!(
            stdout(&o),
            "release-index-check: result=ENVIRONMENT_ERROR\n",
            "[{name}]"
        );
        assert_eq!(
            stderr(&o),
            format!(
                "{STATUS_STDERR_PREFIX}unexpected curl output (the HTTP status line is missing or malformed).\n"
            ),
            "[{name}]"
        );
    }
}

#[cfg(unix)]
#[test]
fn raw_bytes_from_curl_are_validated_not_replaced() {
    // 不正な UTF-8 を含む本文（置換すれば有効な JSON になる）は停止する。
    let dir = ScratchDir::new("shim-utf8");
    install_curl_shim(
        &dir.0,
        "printf '{\"name\":\"leak-crate-name\",\"vers\":\"0.1.0\"}\\n\\377\\n200'",
    );
    let o = run_with_path(&dir.0, &release_args("http://127.0.0.1:9"));
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert_eq!(
        stderr(&o),
        format!("{STATUS_STDERR_PREFIX}the crates.io sparse index response is not valid UTF-8.\n")
    );
}

#[cfg(unix)]
#[test]
fn status_000_from_curl_is_an_unexpected_status() {
    let dir = ScratchDir::new("shim-000");
    install_curl_shim(&dir.0, "printf '{}\\n000'");
    let o = run_with_path(&dir.0, &release_args("http://127.0.0.1:9"));
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(
        stdout(&o),
        "release-index-check: result=ENVIRONMENT_ERROR status=000\n"
    );
    assert_eq!(
        stderr(&o),
        format!(
            "{STATUS_STDERR_PREFIX}unexpected HTTP status 000 from the crates.io sparse index.\n"
        )
    );
}

// ---------------------------------------------------------------------------
// 応答サイズの上限（`check_release_index::MAX_BODY_BYTES` = 16 MiB。定数の値は単体テストが固定する）
// ---------------------------------------------------------------------------

/// `check_release_index::MAX_BODY_BYTES`。
const MAX_BODY_BYTES: usize = 16 * 1024 * 1024;

const TOO_LARGE_STDERR: &str = "environment error: xtask check-release-index: the crates.io sparse index response is larger than the supported size limit.\n";

/// 有効な 1 行のあとに、空白だけの行（無視される）を足して、本文をちょうど `len` バイトにする。
fn body_of_exact_len(len: usize) -> Vec<u8> {
    let mut body = entry("0.9.0").into_bytes();
    assert!(len > body.len() + 1);
    body.resize(len - 1, b' ');
    body.push(b'\n');
    assert_eq!(body.len(), len);
    body
}

#[test]
fn body_of_exactly_the_limit_is_accepted_and_one_more_byte_stops() {
    if !curl_available() {
        eprintln!("curl が利用できない環境のためスキップする");
        return;
    }
    let server = FakeServer::start(200, &body_of_exact_len(MAX_BODY_BYTES));
    let o = run_against(&server.base_url);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert_eq!(
        stdout(&o),
        "release-index-check: result=UNPUBLISHED status=200\n"
    );

    let server = FakeServer::start(200, &body_of_exact_len(MAX_BODY_BYTES + 1));
    let o = run_against(&server.base_url);
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert_eq!(
        stdout(&o),
        "release-index-check: result=ENVIRONMENT_ERROR\n"
    );
    assert_eq!(stderr(&o), TOO_LARGE_STDERR);
    assert_no_leak(&o, &server.base_url);
}

/// 上限を超えて流し続ける応答（長さ不明を含む）で、固定の環境エラーで停止し、サーバーへの接続が閉じられること
/// （curl が接続を保持し続けていない。curl プロセスの回収までは確認しない）。
#[test]
fn endless_responses_stop_with_a_fixed_error_and_close_the_connection() {
    if !curl_available() {
        eprintln!("curl が利用できない環境のためスキップする");
        return;
    }
    let cases = [
        (
            "content-length-gigabyte",
            "HTTP/1.1 200 OK\r\nContent-Length: 1073741824\r\nConnection: close\r\n\r\n",
            false,
        ),
        (
            "chunked",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n",
            true,
        ),
        (
            "close-delimited-without-length",
            "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n",
            false,
        ),
        (
            "status-404-with-huge-body",
            "HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n",
            false,
        ),
    ];
    for (name, head, chunked) in cases {
        let server = FakeServer::start_endless(head, chunked);
        let started = Instant::now();
        let o = run_against(&server.base_url);
        assert_eq!(o.status.code(), Some(1), "[{name}] {}", stderr(&o));
        assert_eq!(
            stdout(&o),
            "release-index-check: result=ENVIRONMENT_ERROR\n",
            "[{name}]"
        );
        assert_eq!(stderr(&o), TOO_LARGE_STDERR, "[{name}]");
        assert_no_leak(&o, &server.base_url);
        // 上限（16 MiB）を読んだ時点で打ち切る。`--max-time`（30 秒）まで待たない。
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "[{name}] {:?}",
            started.elapsed()
        );
        // curl が終了するなどして接続が閉じられれば、流し続けるサーバーのスレッドは書き込み失敗で終わる。
        assert!(
            server.finished_within(Duration::from_secs(10)),
            "[{name}] サーバーへの接続が閉じられていない（curl が接続を保持し続けている可能性）"
        );
    }
}

/// 居座る curl の代役が自分で終わるまでの秒数。xtask が kill せずに待つ退行をすると、この秒数だけ待たされて
/// 経過時間の assert で失敗する（無期限には待たない）。
#[cfg(unix)]
const STAND_IN_LIFETIME_SECS: u64 = 20;

#[cfg(unix)]
#[test]
fn oversized_output_from_a_curl_stand_in_stops_and_the_curl_process_has_terminated() {
    // curl の代役が上限を超える出力を出して居座っても、xtask は curl を kill して固定の環境エラーで終わる。
    // 代役は有限の時間（`STAND_IN_LIFETIME_SECS` 秒）で自分でも終わるため、xtask が kill しない・待ち続ける
    // 退行をしても、テストは無期限に待たず期限内に assert で失敗する。
    // 確認するのは「代役のプロセスが終了した」ことだけで、親（xtask）が `wait` で回収した（ゾンビを残さない）
    // ことまでは確認しない（それは単体テスト `stop_child_kills_and_waits_for_the_child` が見る）。終了の確認は
    // PID（再利用され得る）ではなく名前付きパイプで行う: 代役は起動直後にパイプを書き込み側で開いて居座る。
    // 書き込み側は代役のプロセスだけが持つため、テスト側の読み手が EOF を受け取れるのは代役が終了した
    // ときに限る。`exec sleep` で代役のシェルを sleep に置き換えるので、kill の対象と fd の持ち主が同じ
    // プロセスになり、孫プロセスが fd を握り続けない。
    let dir = ScratchDir::new("shim-endless");
    let fifo = dir.0.join("fifo");
    let made = Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("mkfifo を起動できる");
    assert!(made.success());
    let (tx, rx) = std::sync::mpsc::channel();
    let reader_path = fifo.clone();
    // 読み出しの open は書き込み側が開くまでブロックする。EOF（全ての書き込み側が閉じた）まで読んで通知する。
    let reader = thread::spawn(move || {
        let mut sink = Vec::new();
        let result = fs::File::open(&reader_path).and_then(|mut f| f.read_to_end(&mut sink));
        let _ = tx.send(result.is_ok());
    });
    // 出力は上限ちょうどを 1 バイト超える量（16 MiB + 4 + 1 = 16777221 バイト）で止め、以降は書かずに居座る
    // （書き続けると読み手が閉じたパイプで SIGPIPE になり、kill しなくても終わってしまう）。
    install_curl_shim(
        &dir.0,
        &format!(
            "exec 3> \"${{SHIM_FIFO}}\"; i=0; while [ $i -lt 16777 ]; do printf '%01000d' 0; i=$((i+1)); done; printf '%0221d' 0; exec sleep {STAND_IN_LIFETIME_SECS}"
        ),
    );
    let started = Instant::now();
    let o = run_with_shim_and_system_path(&dir.0, &release_args("http://127.0.0.1:9"));
    let elapsed = started.elapsed();
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert_eq!(stderr(&o), TOO_LARGE_STDERR);
    // 代役の寿命（20 秒）より十分に短い時間で戻る（待ち続ける退行を検出する）。
    assert!(
        elapsed < Duration::from_secs(STAND_IN_LIFETIME_SECS / 2),
        "xtask が curl の代役の終了を待った: {elapsed:?}"
    );
    // xtask が戻った時点で代役は終了しているはずで、EOF はすぐ届く（居座っていればここで待ちきれず失敗する）。
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(STAND_IN_LIFETIME_SECS / 2)),
        Ok(true),
        "curl の代役のプロセスが終了していない"
    );
    reader.join().expect("読み手のスレッドが終わる");
}

#[cfg(unix)]
#[test]
fn write_new_executable_refuses_existing_paths_and_links() {
    let dir = ScratchDir::new("write-new");
    let new = dir.0.join("new");
    write_new_executable(&new, "#!/bin/sh\nexit 0\n");
    assert_eq!(fs::read_to_string(&new).unwrap(), "#!/bin/sh\nexit 0\n");
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&new).unwrap().permissions().mode() & 0o777,
            0o755
        );
    }
    // 既存のファイル・リンク（宛先がある・ない）には失敗し、宛先の内容を変えない。
    fs::write(dir.0.join("exist"), "keep").unwrap();
    std::os::unix::fs::symlink(dir.0.join("exist"), dir.0.join("link")).unwrap();
    std::os::unix::fs::symlink(dir.0.join("nowhere"), dir.0.join("dangling")).unwrap();
    for name in ["exist", "link", "dangling"] {
        let path = dir.0.join(name);
        let refused = std::panic::catch_unwind(|| write_new_executable(&path, "overwritten"));
        assert!(refused.is_err(), "{name}");
    }
    assert_eq!(fs::read_to_string(dir.0.join("exist")).unwrap(), "keep");
    assert!(!dir.0.join("nowhere").exists());
}

// ---------------------------------------------------------------------------
// `--index-base-url` の検証（テスト専用の差し替え口を、既定値かループバックの擬似サーバーに限る）
// ---------------------------------------------------------------------------

#[test]
fn disallowed_index_base_urls_exit_two_without_connecting_or_echoing_the_value() {
    // 宛先の候補（擬似サーバー）には、どの値でも接続されない。
    let server = FakeServer::start(200, entry("0.9.0").as_bytes());
    let port = server.base_url.rsplit(':').next().unwrap().to_string();
    let host = format!("127.0.0.1:{port}");
    let cases = vec![
        format!("http://{host}/{{a,b}}"),
        format!("http://{host}/[1-2]"),
        format!("http://{host}/?x=SECRET"),
        format!("http://{host}#SECRET"),
        format!("http://SECRET@{host}"),
        format!("http://{host}@SECRET.invalid"),
        format!("http://{host}/a SECRET"),
        format!("http://{host}/SECRET"),
        format!("http://localhost:{port}/SECRET"),
        format!("http://127.0.0.2:{port}/SECRET"),
        format!("https://{host}/SECRET"),
        "file:///etc/passwd-SECRET".to_string(),
        format!("http://{host}:0"),
        "http://127.0.0.1:65536/SECRET".to_string(),
        "http://127.0.0.1:08080/SECRET".to_string(),
        "https://index.crates.io/SECRET".to_string(),
    ];
    for url in &cases {
        let o = run(&[
            "check-release-index",
            "--crate",
            CRATE,
            "--version",
            VERSION,
            "--index-base-url",
            url,
        ]);
        assert_eq!(o.status.code(), Some(2), "{url}: {}", stderr(&o));
        assert_eq!(stdout(&o), "", "{url}");
        assert_eq!(
            stderr(&o),
            "xtask check-release-index: usage error: `--index-base-url` is not an allowed value (only the default, or a loopback test server `http://127.0.0.1:<port>`)\n",
            "{url}"
        );
        // 固定文は「`http://127.0.0.1:<port>`」という説明を含むため、`assert_no_leak` の `127.0.0.1` 検査は使わず、
        // 値（秘密の目印・ポート・擬似サーバーの URL）が出力に出ないことを見る。
        let all = format!("{}{}", stdout(&o), stderr(&o));
        for needle in [
            "SECRET",
            port.as_str(),
            server.base_url.as_str(),
            CRATE,
            VERSION,
        ] {
            assert!(
                !all.contains(needle),
                "{url}: 出力に {needle:?} が含まれる: {all:?}"
            );
        }
    }
    assert_eq!(server.requested_path(), None, "擬似サーバーへ接続された");
}

#[cfg(unix)]
#[test]
fn disallowed_index_base_urls_never_start_curl() {
    // 検証で拒否される値では curl（の代役）が 1 度も起動されない。
    let dir = ScratchDir::new("shim-no-start");
    install_curl_shim(&dir.0, "exit 0");
    let o = run_with_path(
        &dir.0,
        &[
            "check-release-index",
            "--crate",
            CRATE,
            "--version",
            VERSION,
            "--index-base-url",
            "http://127.0.0.1:8080/{a,b}",
        ],
    );
    assert_eq!(o.status.code(), Some(2));
    assert!(recorded_args(&dir.0).is_empty());
}

#[test]
fn curlrc_and_proxy_environment_do_not_affect_the_loopback_query() {
    if !curl_available() {
        eprintln!("curl が利用できない環境のためスキップする");
        return;
    }
    // `~/.curlrc`（CURL_HOME・HOME）が無効なプロキシ・出力設定を持っていても、`-q` で読まれない。
    // 環境のプロキシは `run` が常に無効な宛先へ向けており、ループバックは `--noproxy '*'` で経由しない。
    let home = ScratchDir::new("curlrc-home");
    fs::write(
        home.0.join(".curlrc"),
        "proxy = \"http://127.0.0.1:1\"\nsilent\noutput = \"/dev/null\"\nmax-time = 1\n",
    )
    .unwrap();
    let server = FakeServer::start(200, entry("0.9.0").as_bytes());
    let o = Command::new(xtask_bin())
        .args([
            "check-release-index",
            "--crate",
            CRATE,
            "--version",
            VERSION,
            "--index-base-url",
            &server.base_url,
        ])
        .env("CURL_HOME", &home.0)
        .env("HOME", &home.0)
        .env("ALL_PROXY", INVALID_PROXY)
        .env("http_proxy", INVALID_PROXY)
        .output()
        .expect("xtask バイナリの起動に失敗した");
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert_eq!(
        stdout(&o),
        "release-index-check: result=UNPUBLISHED status=200\n"
    );
}
