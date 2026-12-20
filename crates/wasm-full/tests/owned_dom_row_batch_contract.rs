//! 一括作成の契約テスト（ネイティブ）。
//!
//! - ブラウザテストの XSS ペイロードが、既存の XSS テストのものと同じ
//! - 値の検証と書き込みの選択が、1 行ずつ作る経路（`write`）と一括の経路（`record`）で同じ

use std::path::PathBuf;

/// `const <name>: [&str; N] = [ ... ];` の要素の行（前後の空白を除く）。
fn payload_lines(file: &str, name: &str) -> Vec<String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(file);
    let src = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let (_, rest) = src
        .split_once(&format!("const {name}: [&str; "))
        .unwrap_or_else(|| panic!("{file}: const {name} not found"));
    let (_, body) = rest.split_once("= [").unwrap();
    let (body, _) = body.split_once("];").unwrap();
    body.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

#[test]
fn batch_xss_payloads_equal_the_existing_xss_test_payloads() {
    let existing = payload_lines("owned_dom_xss_browser.rs", "PAYLOADS");
    assert_eq!(existing.len(), 6);
    assert_eq!(
        payload_lines("owned_dom_row_batch_browser.rs", "XSS_PAYLOADS"),
        existing
    );
}

/// `fn <name>(` から、行頭が `    }` の閉じ括弧までの本体（コメント行を除く）。
fn body(src: &str, name: &str) -> Vec<String> {
    let head = format!("    fn {name}(");
    let start = src
        .lines()
        .position(|l| l.starts_with(&head))
        .unwrap_or_else(|| panic!("fn {name} not found"));
    let mut out = Vec::new();
    for l in src.lines().skip(start) {
        out.push(l.trim().to_string());
        if l == "    }" {
            break;
        }
    }
    out.into_iter().filter(|l| !l.starts_with("//")).collect()
}

#[test]
fn record_and_write_validate_and_choose_the_write_the_same_way() {
    let src =
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/owned_dom.rs"))
            .unwrap();
    let write = body(&src, "write");
    let record = body(&src, "record");
    // 引数の名前・型と、書き込み先（`inst` と `rec`）だけが違う。判定の本体は同じ行でなければならない。
    let core = |v: &[String]| -> Vec<String> {
        v.iter()
            .skip_while(|l| !l.starts_with("let checked"))
            .map(|l| l.replace("inst.", "sink."))
            .map(|l| l.replace("rec.", "sink."))
            .collect()
    };
    assert_eq!(
        core(&write),
        [
            "let checked = v.and_then(|s| b.checked(s));",
            "match (write_op(b.kind(), checked.map(|c| c.as_str())), checked) {",
            "(WriteOp::Set(_), Some(bv)) => sink.set_at(idx, bv).map(|_| ()),",
            "_ => sink.clear(b),",
            "}",
            "}",
        ]
    );
    assert_eq!(core(&write), core(&record));
}
