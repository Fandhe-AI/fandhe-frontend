//! 木構築・描画の時間を同一プロセス・同一反復で系列を巡回して計測する。
//! 標準出力に JSON 1 行を出す。検証に 1 つでも失敗したら終了コード 1。
#![forbid(unsafe_code)]

use bench_node_borrow::verify::{csr_ok, ssr_ok};
use bench_node_borrow::workload::*;
use bench_node_borrow::{render_g, OwnedNode, ProtoNode};
use fandhe_frontend_core::{render, Node};
use std::hint::black_box;
use std::time::Instant;

type Series<'a> = (&'static str, Box<dyn FnMut() -> f64 + 'a>);

/// 構築だけを測る。drop は計測外。
fn s_tree<'a, T>(name: &'static str, build: impl Fn() -> T + 'a) -> Series<'a> {
    (
        name,
        Box::new(move || {
            let t0 = Instant::now();
            let v = black_box(build());
            let d = t0.elapsed().as_secs_f64() * 1000.0;
            drop(v);
            d
        }),
    )
}

/// 構築済みの木の描画だけを測る。
fn s_render<'a, T>(
    name: &'static str,
    build: impl Fn() -> T + 'a,
    r: impl Fn(&T) -> String + 'a,
) -> Series<'a> {
    (
        name,
        Box::new(move || {
            let v = build();
            let t0 = Instant::now();
            let o = black_box(r(black_box(&v)));
            let d = t0.elapsed().as_secs_f64() * 1000.0;
            drop(o);
            d
        }),
    )
}

/// 構築 + 描画を測る。
fn s_with<'a, T>(
    name: &'static str,
    build: impl Fn() -> T + 'a,
    r: impl Fn(&T) -> String + 'a,
) -> Series<'a> {
    (
        name,
        Box::new(move || {
            let t0 = Instant::now();
            let v = black_box(build());
            let o = black_box(r(&v));
            let d = t0.elapsed().as_secs_f64() * 1000.0;
            drop((v, o));
            d
        }),
    )
}

fn run_group(series: &mut [Series], warmup: usize, iters: usize) -> Vec<Vec<f64>> {
    let n = series.len();
    let mut ms = vec![Vec::new(); n];
    for it in 0..warmup + iters {
        for k in 0..n {
            let s = (it + k) % n;
            let d = (series[s].1)();
            if it >= warmup {
                ms[s].push(d);
            }
        }
    }
    ms
}

fn pct(sorted: &[f64], p: f64) -> f64 {
    sorted[(p * (sorted.len() - 1) as f64).floor() as usize]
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

/// 系列群の JSON 断片と p50 の対応を返す。
fn group_json(
    series: &mut [Series],
    warmup: usize,
    iters: usize,
) -> (String, Vec<(&'static str, f64)>) {
    let ms = run_group(series, warmup, iters);
    let mut parts = Vec::new();
    let mut p50s = Vec::new();
    for (i, (name, _)) in series.iter().enumerate() {
        let (j, p) = stats(&ms[i]);
        parts.push(format!("\"{name}\":{j}"));
        p50s.push((*name, p));
    }
    (parts.join(","), p50s)
}

fn p(p50s: &[(&str, f64)], name: &str) -> f64 {
    p50s.iter()
        .find(|(n, _)| *n == name)
        .map(|x| x.1)
        .unwrap_or(f64::NAN)
}

fn ssr(rows: usize, warmup: usize, iters: usize) -> String {
    let data = row_data(rows);
    let mut series: Vec<Series> = vec![
        s_tree("core_tree", move || page_core(rows)),
        s_tree("owned_tree", move || page_owned(rows)),
        s_tree("proto_tree", move || page_proto(rows)),
        s_render("core_render", move || page_core(rows), |n: &Node| render(n)),
        s_render(
            "owned_render",
            move || page_owned(rows),
            |n: &OwnedNode| render_g(n),
        ),
        s_render(
            "proto_render",
            move || page_proto(rows),
            |n: &ProtoNode| render_g(n),
        ),
        s_with(
            "core_with_tree",
            move || page_core(rows),
            |n: &Node| render(n),
        ),
        s_with(
            "owned_with_tree",
            move || page_owned(rows),
            |n: &OwnedNode| render_g(n),
        ),
        s_with(
            "proto_with_tree",
            move || page_proto(rows),
            |n: &ProtoNode| render_g(n),
        ),
        s_tree("rowdata_only", move || row_data(rows)),
        s_tree("data_core_tree", || page_core_data(&data)),
        s_tree("data_proto_tree", || page_proto_data(&data)),
    ];
    let (j, q) = group_json(&mut series, warmup, iters);
    format!(
        "{{{j},\"ratio_p50\":{{\"tree_proto_over_owned\":{:.4},\"tree_owned_over_core\":{:.4},\"tree_proto_over_core\":{:.4},\"with_tree_proto_over_owned\":{:.4},\"render_proto_over_owned\":{:.4},\"data_tree_proto_over_core\":{:.4}}}}}",
        p(&q, "proto_tree") / p(&q, "owned_tree"),
        p(&q, "owned_tree") / p(&q, "core_tree"),
        p(&q, "proto_tree") / p(&q, "core_tree"),
        p(&q, "proto_with_tree") / p(&q, "owned_with_tree"),
        p(&q, "proto_render") / p(&q, "owned_render"),
        p(&q, "data_proto_tree") / p(&q, "data_core_tree"),
    )
}

fn csr(warmup: usize, iters: usize) -> String {
    let rows = csr_rows(false);
    let mut series: Vec<Series> = vec![
        s_tree("core_tree", || csr_core(&rows)),
        s_tree("owned_tree", || csr_owned(&rows)),
        s_tree("proto_static_tree", || csr_proto_static(&rows)),
        s_tree("proto_borrowed_tree", || csr_proto_borrowed(&rows)),
        s_tree("rowdata_only", || csr_rows(false)),
    ];
    let (j, q) = group_json(&mut series, warmup, iters);
    format!(
        "{{{j},\"ratio_p50\":{{\"static_over_owned\":{:.4},\"borrowed_over_owned\":{:.4},\"owned_over_core\":{:.4}}}}}",
        p(&q, "proto_static_tree") / p(&q, "owned_tree"),
        p(&q, "proto_borrowed_tree") / p(&q, "owned_tree"),
        p(&q, "owned_tree") / p(&q, "core_tree"),
    )
}

fn main() {
    let v1 = ssr_ok(1000);
    let v10 = ssr_ok(10_000);
    let vc = csr_ok(false);
    let vu = csr_ok(true);
    let verify = v1 && v10 && vc && vu;
    let html_1k = render(&page_core(1000)).len();
    let j1 = ssr(1000, 20, 100);
    let j10 = ssr(10_000, 2, 10);
    let jc = csr(20, 100);
    println!(
        "{{\"bench\":\"node-borrow\",\"workload_schema_version\":{WORKLOAD_SCHEMA_VERSION},\"ssr_rows1k\":{j1},\"ssr_rows10k\":{j10},\"csr_rows1k\":{jc},\"size_of\":{{\"core_node\":{},\"proto_node\":{},\"owned_node\":{}}},\"html_bytes_1k\":{html_1k},\"verify\":{{\"ssr_1k\":{v1},\"ssr_10k\":{v10},\"csr_create\":{vc},\"csr_update\":{vu}}}}}",
        std::mem::size_of::<Node>(),
        std::mem::size_of::<ProtoNode<'static>>(),
        std::mem::size_of::<OwnedNode>(),
    );
    if !verify {
        std::process::exit(1);
    }
}
