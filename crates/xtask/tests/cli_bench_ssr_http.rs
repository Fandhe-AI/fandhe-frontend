//! `xtask bench-ssr-http` の CLI 契約（イシュー #4228）。実サーバーの計測は行わない。

use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("bench-ssr-http")
        .args(args)
        .output()
        .expect("xtask バイナリの起動に失敗した")
}

#[test]
fn bad_arguments_exit_with_2() {
    for args in [
        vec!["--runs", "4"],
        vec!["--runs", "x"],
        vec!["--runs"],
        vec!["--bogus"],
    ] {
        assert_eq!(run(&args).status.code(), Some(2), "{args:?}");
    }
}

#[cfg(debug_assertions)]
#[test]
fn debug_build_refuses_without_building() {
    let out = run(&[]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--release"));
    assert!(out.stdout.is_empty());
}
