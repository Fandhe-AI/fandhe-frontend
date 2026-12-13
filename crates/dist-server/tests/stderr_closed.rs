//! stderr の読み取り側が閉じられた後も、サーバーが応答を続け graceful shutdown で正常終了することを
//! 実プロセス起動で検証する（イシュー #4340）。`SIGTERM` は外部コマンド `kill` で送り `unsafe` を使わない。
#![cfg(unix)]

mod support;

use std::io::Write;
use std::net::TcpStream;
use std::time::Duration;
use support::{send_http_request, spawn_and_take_stderr, wait_with_timeout};

fn send_sigterm(pid: u32) {
    let status = std::process::Command::new("kill")
        .args(["-s", "TERM", &pid.to_string()])
        .status()
        .expect("kill command must be spawnable");
    assert!(status.success(), "kill -s TERM must succeed");
}

/// reader を drop して stderr を閉じた後、閉じた後に書かれる connection エラー・shutdown ログの
/// 書き込みが失敗しても panic せず、応答と exit code 0 が保たれる。
#[test]
fn server_keeps_serving_and_exits_cleanly_after_stderr_is_closed() {
    let binary = std::path::PathBuf::from(env!("CARGO_BIN_EXE_dist-server"));
    let (mut guard, port, reader) = spawn_and_take_stderr(&binary);
    drop(reader);

    for _ in 0..3 {
        let response = send_http_request(port, "GET", "/");
        assert!(response.starts_with("HTTP/1.1 200"), "got: {response:.80}");
        std::thread::sleep(Duration::from_millis(50));
    }

    // 不正なリクエストで connection エラーのログを起こす。
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("must connect");
    let _ = stream.write_all(b"NOT HTTP\r\n\r\n");
    drop(stream);
    std::thread::sleep(Duration::from_millis(100));

    let response = send_http_request(port, "GET", "/");
    assert!(response.starts_with("HTTP/1.1 200"), "got: {response:.80}");

    // shutdown ログは必ず stderr を閉じた後に書かれる。
    send_sigterm(guard.0.id());
    let status = wait_with_timeout(&mut guard.0, Duration::from_secs(5));
    assert!(
        status.success(),
        "dist-server must exit successfully after stderr closed, got {status:?}"
    );
}
