//! 3 系列（core / 写し既定 / 絞り込み）を同一プロセス・同一反復で交互計測する。
//! 標準出力に JSON 1 行を出す。検証に 1 つでも失敗したら終了コード 1。
//! `--xss-table` は XSS コーパスの判定表（Markdown）を出す。
#![forbid(unsafe_code)]

use bench_escape_narrow::{expected_narrow_label, page, render_with, Narrow, Strict};
use fandhe_frontend_core::{render, Node};
use std::hint::black_box;
use std::time::Instant;

const PERMS: [[usize; 3]; 6] = [
    [0, 1, 2],
    [1, 2, 0],
    [2, 0, 1],
    [0, 2, 1],
    [2, 1, 0],
    [1, 0, 2],
];
const NAMES: [&str; 3] = ["core_render", "strict_copy", "narrow"];

fn run(i: usize, node: &Node) -> String {
    match i {
        0 => render(black_box(node)),
        1 => render_with::<Strict>(black_box(node)),
        _ => render_with::<Narrow>(black_box(node)),
    }
}

fn pct(sorted: &[f64], p: f64) -> f64 {
    let idx = (p * (sorted.len() - 1) as f64).floor() as usize;
    sorted[idx]
}

struct Result3 {
    ms: [Vec<f64>; 3],
    html: [String; 3],
}

fn measure(rows: usize, warmup: usize, iters: usize) -> Result3 {
    let mut ms: [Vec<f64>; 3] = [vec![], vec![], vec![]];
    let mut html: [String; 3] = [String::new(), String::new(), String::new()];
    for it in 0..warmup + iters {
        let node = page(rows);
        for &s in &PERMS[it % 6] {
            let t0 = Instant::now();
            let out = run(s, &node);
            let out = black_box(out);
            let d = t0.elapsed().as_secs_f64() * 1000.0;
            if it >= warmup {
                ms[s].push(d);
            }
            html[s] = out;
        }
    }
    Result3 { ms, html }
}

fn stats_json(v: &[f64]) -> (String, f64) {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let mean = s.iter().sum::<f64>() / s.len() as f64;
    let p50 = pct(&s, 0.5);
    (
        format!(
            "{{\"iters\":{},\"mean_ms\":{:.6},\"p50_ms\":{:.6},\"p95_ms\":{:.6},\"min_ms\":{:.6}}}",
            s.len(),
            mean,
            p50,
            pct(&s, 0.95),
            s[0]
        ),
        p50,
    )
}

/// 1 構成の JSON 断片と検証結果 (strict==core, narrow_ok, row_ok) を返す。
fn section(rows: usize, warmup: usize, iters: usize) -> (String, bool, bool, bool, [usize; 3]) {
    let r = measure(rows, warmup, iters);
    let mut series = Vec::new();
    let mut p50 = [0.0; 3];
    for i in 0..3 {
        let (j, m) = stats_json(&r.ms[i]);
        p50[i] = m;
        series.push(format!("\"{}\":{}", NAMES[i], j));
    }
    let strict_eq = r.html[0] == r.html[1];
    let narrow_ok = (0..rows)
        .all(|i| r.html[2].contains(&format!("<td>{}</td>", expected_narrow_label(i))))
        && !r.html[2].contains("<script>");
    let row_ok = [0, 1, 2]
        .iter()
        .all(|&i| r.html[i].matches("<tr>").count() == rows);
    let bytes = [r.html[0].len(), r.html[1].len(), r.html[2].len()];
    let json = format!(
        "{{{},\"ratio_p50\":{{\"narrow_over_strict\":{:.4},\"strict_over_core\":{:.4},\"narrow_over_core\":{:.4}}},\"html_bytes\":{{\"core\":{},\"strict\":{},\"narrow\":{}}}}}",
        series.join(","),
        p50[2] / p50[1],
        p50[1] / p50[0],
        p50[2] / p50[0],
        bytes[0],
        bytes[1],
        bytes[2]
    );
    (json, strict_eq, narrow_ok, row_ok, bytes)
}

fn main() {
    if std::env::args().any(|a| a == "--xss-table") {
        print!("{}", bench_escape_narrow::xss::markdown_table());
        return;
    }
    let (j1, s1, n1, r1, b1) = section(1000, 20, 100);
    let (j10, s10, n10, r10, b10) = section(10_000, 2, 10);
    // 1 行 20 B 差（&quot;x2 と &#x27;x2 の差）。10k の検算。
    let bytes_ok = b1[0] == 118_931 && b1[2] == 98_931 && b10[0] - b10[2] == (b1[0] - b1[2]) * 10;
    let verify = s1 && s10 && n1 && n10 && r1 && r10 && bytes_ok;
    println!(
        "{{\"bench\":\"escape-narrow\",\"workload_schema_version\":1,\"rows1k\":{j1},\"rows10k\":{j10},\"verify\":{{\"strict_eq_core\":{},\"narrow_escape_ok\":{},\"row_count_ok\":{},\"bytes_ok\":{}}}}}",
        s1 && s10,
        n1 && n10,
        r1 && r10,
        bytes_ok
    );
    if !verify {
        std::process::exit(1);
    }
}
