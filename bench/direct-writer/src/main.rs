//! 系列（木構築込み・描画のみ・writer 3 種）を同一プロセス・同一反復で巡回計測する。
//! 標準出力に JSON 1 行を出す。検証に 1 つでも失敗したら終了コード 1。
#![forbid(unsafe_code)]

use bench_direct_writer::{make_rows, page, write_node, write_page, write_page_fmt};
use fandhe_frontend_core::render;
use std::hint::black_box;
use std::time::Instant;

const N: usize = 5;
const NAMES: [&str; N] = [
    "with_tree",
    "render_only",
    "writer",
    "writer_fmt",
    "writer_node",
];
/// 巡回順の対象スロット（0=木構築込み+描画のみ, 1=writer, 2=writer_fmt, 3=writer_node）。
const SLOTS: usize = 4;

fn order(it: usize) -> [usize; SLOTS] {
    let k = it % (SLOTS * 2);
    let mut o = [0, 1, 2, 3];
    o.rotate_left(k % SLOTS);
    if k >= SLOTS {
        o.reverse();
    }
    o
}

fn pct(sorted: &[f64], p: f64) -> f64 {
    sorted[(p * (sorted.len() - 1) as f64).floor() as usize]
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

struct Out {
    json: String,
    byte_identical: bool,
    escape_ok: bool,
    row_count_ok: bool,
    bytes: usize,
}

fn section(rows: usize, warmup: usize, iters: usize) -> Out {
    let mut ms: [Vec<f64>; N] = Default::default();
    let mut html: [String; N] = Default::default();
    for it in 0..warmup + iters {
        // writer_node 用の木は計測外で作る。
        let node = page(rows);
        for &slot in &order(it) {
            match slot {
                0 => {
                    let t0 = Instant::now();
                    let tree = page(black_box(rows));
                    let t1 = Instant::now();
                    let out = black_box(render(&tree));
                    let t2 = Instant::now();
                    drop(black_box(tree));
                    if it >= warmup {
                        ms[0].push((t2 - t0).as_secs_f64() * 1000.0);
                        ms[1].push((t2 - t1).as_secs_f64() * 1000.0);
                    }
                    html[0] = out;
                }
                1 => {
                    let t0 = Instant::now();
                    let data = make_rows(black_box(rows));
                    let out = black_box(write_page(&data));
                    let d = t0.elapsed().as_secs_f64() * 1000.0;
                    drop(black_box(data));
                    if it >= warmup {
                        ms[2].push(d);
                    }
                    html[2] = out;
                }
                2 => {
                    let t0 = Instant::now();
                    let out = black_box(write_page_fmt(black_box(rows)));
                    let d = t0.elapsed().as_secs_f64() * 1000.0;
                    if it >= warmup {
                        ms[3].push(d);
                    }
                    html[3] = out;
                }
                _ => {
                    let t0 = Instant::now();
                    let out = black_box(write_node(black_box(&node)));
                    let d = t0.elapsed().as_secs_f64() * 1000.0;
                    if it >= warmup {
                        ms[4].push(d);
                    }
                    html[4] = out;
                }
            }
        }
        drop(black_box(node));
    }
    // html[1] は未使用（render_only は html[0] と同じ出力）。
    let writers = [2usize, 3, 4];
    let byte_identical = writers.iter().all(|&i| html[i] == html[0]);
    let escape_ok = (0..rows).all(|i| {
        let expected = format!(
            "Row {i} &amp; &quot;quoted&quot; &#x27;single&#x27; &lt;script&gt;alert(1)&lt;/script&gt;"
        );
        let raw = format!("Row {i} & \"quoted\" 'single' <script>alert(1)</script>");
        [0usize, 2, 3, 4]
            .iter()
            .all(|&s| html[s].contains(&expected) && !html[s].contains(&raw))
    });
    let row_count_ok = [0usize, 2, 3, 4]
        .iter()
        .all(|&s| html[s].matches("<tr").count() == rows);

    let mut p50 = [0.0; N];
    let mut series = Vec::new();
    for i in 0..N {
        let (j, m) = stats_json(&ms[i]);
        p50[i] = m;
        series.push(format!("\"{}\":{}", NAMES[i], j));
    }
    let json = format!(
        "{{{},\"ratio_p50\":{{\"with_tree_over_writer\":{:.4},\"with_tree_over_writer_fmt\":{:.4},\"writer_over_render_only\":{:.4},\"writer_node_over_render_only\":{:.4},\"render_only_over_with_tree\":{:.4}}},\"html_bytes\":{}}}",
        series.join(","),
        p50[0] / p50[2],
        p50[0] / p50[3],
        p50[2] / p50[1],
        p50[4] / p50[1],
        p50[1] / p50[0],
        html[0].len()
    );
    Out {
        json,
        byte_identical,
        escape_ok,
        row_count_ok,
        bytes: html[0].len(),
    }
}

/// core の版（`Cargo.toml` の `version`）だけを取り出す。パスは出力しない。
fn core_version() -> &'static str {
    include_str!("../../../crates/core/Cargo.toml")
        .lines()
        .find_map(|l| l.strip_prefix("version = \"")?.strip_suffix('"'))
        .unwrap_or("unknown")
}

fn main() {
    let a = section(1000, 20, 100);
    let b = section(10_000, 2, 10);
    let bytes_ok = a.bytes == 118_931 && b.bytes == 1_207_932;
    let verify = a.byte_identical
        && b.byte_identical
        && a.escape_ok
        && b.escape_ok
        && a.row_count_ok
        && b.row_count_ok
        && bytes_ok;
    println!(
        "{{\"bench\":\"direct-writer\",\"workload_schema_version\":1,\"core_version\":\"{}\",\"rows1k\":{},\"rows10k\":{},\"verify\":{{\"byte_identical\":{},\"escape_ok\":{},\"row_count_ok\":{},\"bytes_ok\":{}}}}}",
        core_version(),
        a.json,
        b.json,
        a.byte_identical && b.byte_identical,
        a.escape_ok && b.escape_ok,
        a.row_count_ok && b.row_count_ok,
        bytes_ok
    );
    if !verify {
        std::process::exit(1);
    }
}
