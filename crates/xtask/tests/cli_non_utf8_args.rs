//! `xtask` の引数が UTF-8 でないときの CLI 契約（イシュー #3959 のレビュー対応）。
//!
//! `std::env::args()` は非 UTF-8 の引数でパニックするため、`main` は `args_os()` で受けて
//! 変換できなければ、値（断片を含む）を一切表示せず固定文の使用法エラー（終了コード 2）で終わる。
//! 全サブコマンド共通で、サブコマンドの位置・オプションの値の位置のどちらでも同じ。UTF-8 の引数の
//! 挙動は変えない（他のテストが固定する）。非 UTF-8 のバイト列を OS 文字列として渡せる unix のみ。

#![cfg(unix)]

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::process::Command;

const EXPECTED_STDERR: &str = "xtask: usage error: command-line arguments must be valid UTF-8.\n";

fn assert_fixed_usage_error(args: &[&OsStr]) {
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(args)
        .output()
        .expect("xtask バイナリの起動に失敗した");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{args:?}: {stderr}");
    assert!(output.stdout.is_empty(), "{args:?}");
    assert_eq!(stderr, EXPECTED_STDERR, "{args:?}");
    // パニックの文言・値の断片（UTF-8 として読める部分も、置換文字も）を出さない。
    for needle in ["panicked", "RUST_BACKTRACE", "SECRET", "\u{fffd}", "\\x"] {
        assert!(!stderr.contains(needle), "{args:?}: {stderr}");
    }
}

#[test]
fn non_utf8_arguments_exit_two_with_a_fixed_message_for_every_position() {
    let bad = OsStr::from_bytes(b"SECRET\xff\xfe-value");
    let bad_subcommand = OsStr::from_bytes(b"check-\xffindex");
    for args in [
        vec![bad_subcommand],
        vec![OsStr::new("check-release-index"), bad],
        vec![
            OsStr::new("check-release-index"),
            OsStr::new("--crate"),
            bad,
            OsStr::new("--version"),
            OsStr::new("1.0.0"),
        ],
        vec![
            OsStr::new("check-version-bump"),
            OsStr::new("--base-ref"),
            bad,
        ],
        vec![OsStr::new("check-deps"), OsStr::new("--package"), bad],
        vec![OsStr::new("check-loc"), bad],
        vec![OsStr::new("no-such-subcommand"), bad],
    ] {
        assert_fixed_usage_error(&args);
    }
}

#[test]
fn utf8_arguments_still_reach_the_subcommands() {
    // UTF-8 の引数の挙動は変わらない: 不明なサブコマンドは従来どおり終了コード 2 と usage を出す。
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("no-such-subcommand")
        .output()
        .expect("xtask バイナリの起動に失敗した");
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("unknown subcommand"), "{stderr}");
}

#[test]
fn non_utf8_argv0_is_accepted() {
    // argv[0] は出力にも判定にも使わないため、非 UTF-8 でも通常どおり動く（不明なサブコマンドの使用法エラーまで
    // 進み、「UTF-8 でない」エラーにならない。パニックもしない）。
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg0(OsStr::from_bytes(b"xtask-\xff\xfe-SECRET"))
        .arg("no-such-subcommand")
        .output()
        .expect("xtask バイナリの起動に失敗した");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("unknown subcommand `no-such-subcommand`"),
        "{stderr}"
    );
    for needle in [
        "command-line arguments must be valid UTF-8",
        "panicked",
        "SECRET",
        "\u{fffd}",
    ] {
        assert!(!stderr.contains(needle), "{stderr}");
    }
    // 実際に処理が進む例: 引数不備の check-release-index は固定の使用法エラー（終了コード 2）。
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg0(OsStr::from_bytes(b"\xff"))
        .arg("check-release-index")
        .output()
        .expect("xtask バイナリの起動に失敗した");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("usage error: `--crate <NAME>` is required"),
        "{stderr}"
    );
}
