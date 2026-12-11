//! SSR ベンチ（`bench/PROTOCOL.md` §2.1、`crates/xtask/src/bench_ssr.rs` と同一ワークロード）の共通部。
//!
//! 計測範囲は §6「SSR 木構築込み」: コンポーネント実行・木の構築・HTML 文字列化をタイマー内に含め、
//! 木の解放（`drop`）は計測区間の外に置く。検証は fail-closed（`ssr/lib/verify.mjs` と同じ 2 層 + 補助検査）。

use std::hint::black_box;
use std::process::ExitCode;
use std::time::Instant;

pub const ROWS_1K: usize = 1_000;
pub const ROWS_1K_WARMUP: usize = 20;
pub const ROWS_1K_ITERS: usize = 100;
pub const ROWS_10K: usize = 10_000;
pub const ROWS_10K_WARMUP: usize = 2;
pub const ROWS_10K_ITERS: usize = 10;
pub const WORKLOAD_SCHEMA_VERSION: u32 = 1;

const XSS_MARKER: &str = "<script>alert(1)</script>";

/// 行 `i`（0 始まり）のラベル。エスケープ対象 5 文字を全て含む。
#[must_use]
pub fn label(i: usize) -> String {
    format!("Row {i} & \"quoted\" 'single' {XSS_MARKER}")
}

/// ラン内統計。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stats {
    pub iters: usize,
    pub mean_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub min_ms: f64,
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    let Some(&last) = sorted.last() else {
        return 0.0;
    };
    let idx = (p * (sorted.len() - 1) as f64).floor() as usize;
    sorted.get(idx).copied().unwrap_or(last)
}

/// 所要時間（ms）の列から統計を作る。p50 / p95 は `floor(p*(n-1))` 番目（補間なし）。
#[must_use]
pub fn stats_from(mut ms: Vec<f64>) -> Stats {
    ms.sort_by(f64::total_cmp);
    let n = ms.len();
    let sum: f64 = ms.iter().sum();
    Stats {
        iters: n,
        mean_ms: if n == 0 { 0.0 } else { sum / n as f64 },
        p50_ms: percentile(&ms, 0.50),
        p95_ms: percentile(&ms, 0.95),
        min_ms: ms.first().copied().unwrap_or(0.0),
    }
}

/// `render(rows)` を `warmup` 回の後 `iters` 回計測する。`render` は出力 HTML と解放対象
/// （Owner / VirtualDom 等）を返し、解放対象はタイマー停止後に drop する。最終回の HTML も返す。
pub fn measure<D>(
    rows: usize,
    warmup: usize,
    iters: usize,
    render: &mut impl FnMut(usize) -> (String, D),
) -> (Stats, String) {
    for _ in 0..warmup {
        let (html, keep) = render(black_box(rows));
        black_box(&html);
        drop(keep);
    }
    let mut ms = Vec::with_capacity(iters);
    let mut last = String::new();
    for _ in 0..iters {
        let start = Instant::now();
        let (html, keep) = render(black_box(rows));
        let html = black_box(html);
        ms.push(start.elapsed().as_secs_f64() * 1000.0);
        drop(keep);
        last = html;
    }
    (stats_from(ms), last)
}

const ALLOWED_TAG_NAMES: [&str; 11] = [
    "html", "head", "body", "header", "h1", "table", "tbody", "tr", "td", "footer", "p",
];

/// 第 1 層: 全ての `<` が許可タグ、または `allowed_tokens` の完全一致のどちらかで始まること。
fn raw_structure_ok(html: &str, allowed_tokens: &[&str]) -> bool {
    let bytes = html.as_bytes();
    let mut pos = 0;
    while let Some(off) = html[pos..].find('<') {
        let at = pos + off;
        let rest = &html[at..];
        if let Some(tok) = allowed_tokens.iter().find(|t| rest.starts_with(**t)) {
            pos = at + tok.len();
            continue;
        }
        let closing = rest.as_bytes().get(1) == Some(&b'/');
        let name_start = at + 1 + usize::from(closing);
        let name_len = html[name_start..]
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric())
            .count();
        let name = &html[name_start..name_start + name_len];
        let name_end = name_start + name_len;
        if !ALLOWED_TAG_NAMES
            .iter()
            .any(|n| n.eq_ignore_ascii_case(name))
        {
            return false;
        }
        match bytes.get(name_end) {
            Some(b) if b.is_ascii_whitespace() || *b == b'/' || *b == b'>' => {}
            _ => return false,
        }
        let Some(gt) = html[name_end..].find('>') else {
            return false;
        };
        let between = &html[name_end..name_end + gt];
        if between.contains('<') || (closing && !between.trim().is_empty()) {
            return false;
        }
        pos = name_end + gt + 1;
    }
    true
}

/// 既知の実体参照（5 named + 数値）のみをデコードする。未知・不正なものは原文のまま残す。
fn decode_known_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let tail = &rest[amp..];
        let decoded = tail.find(';').filter(|&semi| semi <= 12).and_then(|semi| {
            let body = &tail[1..semi];
            let ch = match body {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => body.strip_prefix('#').and_then(|n| {
                    let cp = match n.strip_prefix(['x', 'X']) {
                        Some(h) => u32::from_str_radix(h, 16).ok()?,
                        None if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => {
                            n.parse().ok()?
                        }
                        None => return None,
                    };
                    char::from_u32(cp)
                }),
            }?;
            Some((ch, semi))
        });
        match decoded {
            Some((ch, semi)) => {
                out.push(ch);
                rest = &tail[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// 第 2 層: 期待ラベルが行数分ちょうど 1 回ずつ出現する（共通末尾の総数 + 各ラベルの存在）。
fn labels_exactly_once(decoded: &str, rows: usize) -> bool {
    let suffix = &label(0)["Row 0".len()..];
    if decoded.matches(suffix).count() != rows {
        return false;
    }
    let mut cursor = 0;
    for i in 0..rows {
        let l = label(i);
        let found = decoded[cursor..]
            .find(&l)
            .map(|p| cursor + p)
            .or_else(|| decoded.find(&l));
        match found {
            Some(idx) => cursor = idx + l.len(),
            None => return false,
        }
    }
    true
}

fn has_unescaped_ampersand(html: &str) -> bool {
    let mut rest = html;
    while let Some(amp) = rest.find('&') {
        let tail = &rest[amp..];
        let ok = tail.find(';').is_some_and(|semi| {
            let body = &tail[1..semi];
            matches!(body, "amp" | "quot" | "apos" | "lt" | "gt")
                || body.strip_prefix('#').is_some_and(|n| {
                    let digits = n.strip_prefix(['x', 'X']).unwrap_or(n);
                    let radix16 = digits.len() != n.len();
                    !digits.is_empty()
                        && digits.bytes().all(|b| {
                            if radix16 {
                                b.is_ascii_hexdigit()
                            } else {
                                b.is_ascii_digit()
                            }
                        })
                })
        });
        if !ok {
            return true;
        }
        rest = &tail[1..];
    }
    false
}

/// `(escape_ok, row_count_ok)`。`allowed_tokens` はフレームワークが出力する既知マーカーの完全一致形。
#[must_use]
pub fn verify(html: &str, rows: usize, allowed_tokens: &[&str]) -> (bool, bool) {
    let escape_ok = raw_structure_ok(html, allowed_tokens)
        && labels_exactly_once(&decode_known_entities(html), rows)
        && !html.contains(XSS_MARKER)
        && !html.contains("& \"quoted\"")
        && !has_unescaped_ampersand(html)
        && html.matches("alert(1)").count() == rows;
    (escape_ok, html.matches("<tr").count() == rows)
}

/// `Cargo.lock`（`manifest_dir` 直下の workspace ルート）から `package` の解決版を読む。
fn resolved_version(lock: &str, package: &str) -> Option<String> {
    let mut lines = lock.lines();
    while let Some(line) = lines.next() {
        if line.trim() == format!("name = \"{package}\"") {
            let v = lines.next()?.trim().strip_prefix("version = \"")?;
            return Some(v.strip_suffix('"')?.to_string());
        }
    }
    None
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn stats_json(s: &Stats) -> String {
    format!(
        "{{\"iters\":{},\"mean_ms\":{:.4},\"p50_ms\":{:.4},\"p95_ms\":{:.4},\"min_ms\":{:.4}}}",
        s.iters, s.mean_ms, s.p50_ms, s.p95_ms, s.min_ms
    )
}

/// フレームワーク別の実行定義。
pub struct Spec<'a> {
    pub framework: &'a str,
    /// `Cargo.lock` から版を引くパッケージ名。
    pub version_package: &'a str,
    /// `notes` に記録する描画モード（例: `to_html`）。
    pub mode_note: &'a str,
    /// 出力に現れる既知マーカー（`<` 始まりの完全一致形）。
    pub allowed_tokens: &'a [&'a str],
    /// 呼び出し側メンバーの `env!("CARGO_MANIFEST_DIR")`（親の `Cargo.lock` を読む起点）。
    pub manifest_dir: &'a str,
}

/// 引数は `--dump`（1k 出力の先頭を stderr へ出す観察用）のみ許可し（他は終了コード 2）、
/// 1k / 10k を計測して JSON 1 行を stdout へ出す。検証失敗は終了コード 1。
pub fn run<D>(spec: &Spec<'_>, render: impl FnMut(usize) -> (String, D)) -> ExitCode {
    run_with_drop_probe(spec, render, None)
}

/// 診断用の `drop_only_rows1k` / `drop_only_rows10k` を足して出す `run`。`drop_probe(rows)` は
/// 行ビューを計測外で作り、`drop` だけをタイマーで測った所要時間（ms）を返す。ウォームアップ・
/// 反復回数は 1k / 10k とも本計測と同じ。描画後に内部で解放される量とは一致しない近似値。
pub fn run_with_drop_probe<D>(
    spec: &Spec<'_>,
    mut render: impl FnMut(usize) -> (String, D),
    mut drop_probe: Option<&mut dyn FnMut(usize) -> f64>,
) -> ExitCode {
    let mut dump = false;
    for a in std::env::args().skip(1) {
        if a == "--dump" {
            dump = true;
        } else {
            eprintln!("unknown argument: {a}");
            return ExitCode::from(2);
        }
    }
    let lock_path = std::path::Path::new(spec.manifest_dir).join("../Cargo.lock");
    let Some(version) = std::fs::read_to_string(&lock_path)
        .ok()
        .and_then(|l| resolved_version(&l, spec.version_package))
    else {
        eprintln!(
            "cannot resolve version of {} from Cargo.lock",
            spec.version_package
        );
        return ExitCode::from(2);
    };

    let (r1k, html_1k) = measure(ROWS_1K, ROWS_1K_WARMUP, ROWS_1K_ITERS, &mut render);
    let (r10k, html_10k) = measure(ROWS_10K, ROWS_10K_WARMUP, ROWS_10K_ITERS, &mut render);
    let drop_json = drop_probe.as_mut().map_or(String::new(), |probe| {
        let mut sample = |rows: usize, warmup: usize, iters: usize| {
            for _ in 0..warmup {
                black_box(probe(black_box(rows)));
            }
            stats_from((0..iters).map(|_| probe(black_box(rows))).collect())
        };
        let d1 = sample(ROWS_1K, ROWS_1K_WARMUP, ROWS_1K_ITERS);
        let d10 = sample(ROWS_10K, ROWS_10K_WARMUP, ROWS_10K_ITERS);
        format!(
            ",\"drop_only_rows1k\":{},\"drop_only_rows10k\":{}",
            stats_json(&d1),
            stats_json(&d10)
        )
    });
    if dump {
        let head: String = html_1k.chars().take(600).collect();
        eprintln!("{head}");
    }
    let (esc1, rows1) = verify(&html_1k, ROWS_1K, spec.allowed_tokens);
    let (esc10, rows10) = verify(&html_10k, ROWS_10K, spec.allowed_tokens);
    let escape_ok = esc1 && esc10;
    let row_count_ok = rows1 && rows10;
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let notes = format!(
        "profile={profile};codegen-units=1;series=tree-inclusive;mode={}",
        spec.mode_note
    );
    println!(
        "{{\"framework\":\"{}\",\"version\":\"{}\",\"mode\":\"ssr\",\"workload_schema_version\":{},\
         \"rows1k\":{},\"rows10k\":{}{},\"html_bytes_1k\":{},\"escape_ok\":{},\"row_count_ok\":{},\"notes\":\"{}\"}}",
        json_escape(spec.framework),
        json_escape(&version),
        WORKLOAD_SCHEMA_VERSION,
        stats_json(&r1k),
        stats_json(&r10k),
        drop_json,
        html_1k.len(),
        escape_ok,
        row_count_ok,
        json_escape(&notes),
    );
    if escape_ok && row_count_ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::{el, footer, h1, header, p, render, table, tbody, td, text, tr};

    /// 正常系はノード木 API（既定エスケープ）で生成する。不正出力は生成後の限定置換で作る。
    fn page(rows: usize) -> String {
        let body = el(
            "body",
            vec![],
            vec![
                header(vec![], vec![h1(vec![], vec![text("Benchmark")])]),
                table(
                    vec![("id", "bench-table")],
                    vec![tbody(
                        vec![],
                        (0..rows)
                            .map(|i| {
                                tr(
                                    vec![],
                                    vec![
                                        td(vec![], vec![text(i.to_string())]),
                                        td(vec![], vec![text(label(i))]),
                                    ],
                                )
                            })
                            .collect(),
                    )],
                ),
                footer(vec![], vec![p(vec![], vec![text("generated rows")])]),
            ],
        );
        render(&el("html", vec![], vec![body]))
    }

    #[test]
    fn accepts_escaped_output() {
        assert_eq!(verify(&page(5), 5, &[]), (true, true));
    }

    #[test]
    fn rejects_raw_script() {
        let bad = page(5)
            .replace("&lt;script&gt;", "<script>")
            .replace("&lt;/script&gt;", "</script>");
        assert!(!verify(&bad, 5, &[]).0);
    }

    #[test]
    fn rejects_start_tag_only_raw() {
        let bad = page(3).replace("&lt;script&gt;", "<script>");
        assert!(!verify(&bad, 3, &[]).0);
    }

    #[test]
    fn accepts_raw_apostrophe_after_decode() {
        let bad = page(3).replace("&#x27;", "'");
        assert!(verify(&bad, 3, &[]).0);
    }

    #[test]
    fn rejects_unescaped_ampersand() {
        let bad = page(3).replace("&amp;", "&");
        assert!(!verify(&bad, 3, &[]).0);
    }

    #[test]
    fn rejects_missing_and_duplicate_rows() {
        let good = page(3);
        assert!(!verify(&good, 4, &[]).0);
        assert!(!verify(&good, 2, &[]).0);
        assert!(!verify(&good, 4, &[]).1);
    }

    #[test]
    fn unknown_comment_rejected_known_token_accepted() {
        let with = page(2).replace("<tbody>", "<tbody><!--x-->");
        assert!(!verify(&with, 2, &[]).0);
        assert!(!verify(&with, 2, &["<!--y-->"]).0);
        assert!(verify(&with, 2, &["<!--x-->"]).0);
    }

    #[test]
    fn stats_use_floor_percentile() {
        let s = stats_from(vec![50.0, 10.0, 40.0, 20.0, 30.0]);
        assert_eq!(
            (s.p50_ms, s.p95_ms, s.min_ms, s.mean_ms),
            (30.0, 40.0, 10.0, 30.0)
        );
    }

    #[test]
    fn resolves_version_from_lock() {
        let lock = "[[package]]\nname = \"a\"\nversion = \"1.0.0\"\n\n[[package]]\nname = \"leptos\"\nversion = \"0.8.23\"\n";
        assert_eq!(resolved_version(lock, "leptos").as_deref(), Some("0.8.23"));
        assert_eq!(resolved_version(lock, "nope"), None);
    }
}
