//! xtask の writer 系列を製品の `HtmlWriter` で再現し、差の原因を切り分ける診断（イシュー #4279）。
//! 同一プロセス・同一反復で巡回計測し、JSON 1 行を出す。検証に失敗したら終了コード 1。
#![forbid(unsafe_code)]

use bench_direct_writer::{page, xpath};
use fandhe_frontend_core::render;
use std::hint::black_box;
use std::time::Instant;

const NAMES: [&str; 10] = [
    "with_tree",
    "tree_only",
    "render_only",
    "xw",
    "xw_fmt",
    "xw_reuse",
    "xw_predata",
    "xw_nocap",
    "render_fixed_cap",
    "estimate_only",
];
const SLOTS: usize = 8;

fn order(it: usize) -> [usize; SLOTS] {
    let k = it % (SLOTS * 2);
    let mut o: [usize; SLOTS] = std::array::from_fn(|i| i);
    o.rotate_left(k % SLOTS);
    if k >= SLOTS {
        o.reverse();
    }
    o
}

fn pct(s: &[f64], p: f64) -> f64 {
    s[(p * (s.len() - 1) as f64).floor() as usize]
}

fn stats(v: &[f64]) -> (String, f64) {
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

fn ms_since(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

struct Out {
    json: String,
    verify: bool,
}

fn section(rows: usize, warmup: usize, iters: usize) -> Out {
    let mut ms: [Vec<f64>; 10] = Default::default();
    let mut html: [String; 8] = Default::default();
    for it in 0..warmup + iters {
        let keep = it >= warmup;
        // render_fixed_cap / estimate_only 用の木とデータは計測の外で作る。
        let node = page(rows);
        let data = xpath::make_data(rows);
        for &slot in &order(it) {
            match slot {
                0 => {
                    let t0 = Instant::now();
                    let tree = page(black_box(rows));
                    let t1 = Instant::now();
                    let out = black_box(render(&tree));
                    let t2 = Instant::now();
                    drop(black_box(tree));
                    if keep {
                        ms[0].push((t2 - t0).as_secs_f64() * 1000.0);
                        ms[1].push((t1 - t0).as_secs_f64() * 1000.0);
                        ms[2].push((t2 - t1).as_secs_f64() * 1000.0);
                    }
                    html[0] = out;
                }
                1 => {
                    let t = Instant::now();
                    let out = black_box(xpath::xw(black_box(rows)));
                    if keep {
                        ms[3].push(ms_since(t));
                    }
                    html[1] = out;
                }
                2 => {
                    let t = Instant::now();
                    let out = black_box(xpath::xw_fmt(black_box(rows)));
                    if keep {
                        ms[4].push(ms_since(t));
                    }
                    html[2] = out;
                }
                3 => {
                    let t = Instant::now();
                    let out = black_box(xpath::xw_reuse(black_box(rows)));
                    if keep {
                        ms[5].push(ms_since(t));
                    }
                    html[3] = out;
                }
                4 => {
                    let t = Instant::now();
                    let out = black_box(xpath::xw_predata(black_box(&data)));
                    if keep {
                        ms[6].push(ms_since(t));
                    }
                    html[4] = out;
                }
                5 => {
                    let t = Instant::now();
                    let out = black_box(xpath::xw_nocap(black_box(rows)));
                    if keep {
                        ms[7].push(ms_since(t));
                    }
                    html[5] = out;
                }
                6 => {
                    let t = Instant::now();
                    let out = black_box(xpath::render_fixed_cap(black_box(&node), rows));
                    if keep {
                        ms[8].push(ms_since(t));
                    }
                    html[6] = out;
                }
                _ => {
                    let t = Instant::now();
                    let n = black_box(xpath::estimate_only(black_box(&node)));
                    if keep {
                        ms[9].push(ms_since(t));
                    }
                    html[7] = n.to_string();
                }
            }
        }
        drop(black_box(node));
        drop(black_box(data));
    }
    let outs = [0usize, 1, 2, 3, 4, 5, 6];
    let byte_identical = outs.iter().all(|&i| html[i] == html[0]);
    let raw = "<script>alert(1)</script>";
    let escape_ok = (0..rows).all(|i| {
        let expected = format!(
            "Row {i} &amp; &quot;quoted&quot; &#x27;single&#x27; &lt;script&gt;alert(1)&lt;/script&gt;"
        );
        outs.iter().all(|&s| html[s].contains(&expected))
    }) && outs.iter().all(|&s| !html[s].contains(raw));
    let row_count_ok = outs.iter().all(|&s| html[s].matches("<tr").count() == rows);

    let mut p = [0.0; 10];
    let mut series = Vec::new();
    for i in 0..10 {
        let (j, m) = stats(&ms[i]);
        p[i] = m;
        series.push(format!("\"{}\":{}", NAMES[i], j));
    }
    let r = |a: usize, b: usize| p[a] / p[b];
    let json = format!(
        "{{{},\"ratio_p50\":{{\"xw_over_xw_fmt\":{:.4},\"xw_over_xw_reuse\":{:.4},\"xw_reuse_over_xw_fmt\":{:.4},\"xw_over_xw_predata\":{:.4},\"xw_over_xw_nocap\":{:.4},\"with_tree_over_xw\":{:.4},\"with_tree_over_xw_fmt\":{:.4},\"render_only_over_render_fixed_cap\":{:.4},\"estimate_only_over_render_only\":{:.4},\"tree_only_over_with_tree\":{:.4}}},\"html_bytes\":{}}}",
        series.join(","),
        r(3, 4),
        r(3, 5),
        r(5, 4),
        r(3, 6),
        r(3, 7),
        r(0, 3),
        r(0, 4),
        r(2, 8),
        r(9, 2),
        r(1, 0),
        html[0].len()
    );
    Out {
        json,
        verify: byte_identical && escape_ok && row_count_ok,
    }
}

fn main() {
    let a = section(1000, 20, 100);
    let b = section(10_000, 2, 10);
    let verify = a.verify && b.verify;
    println!(
        "{{\"bench\":\"ssr-path-diag\",\"rows1k\":{},\"rows10k\":{},\"verify\":{}}}",
        a.json, b.json, verify
    );
    if !verify {
        std::process::exit(1);
    }
}
