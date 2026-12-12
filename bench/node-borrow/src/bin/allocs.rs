//! 木構築・描画の割り当て回数を数える（feature `alloc-counter` 限定。時間は出さない）。
//!
//! 計測窓は 1 回の構築（または描画）に限り、窓内の `drop` は含めない。回数は
//! 決定的で、同一プロセス内で 3 回繰り返して一致を `deterministic` に出す。
//! 標準出力に JSON 1 行を出す。
#![deny(unsafe_code)]

use bench_node_borrow::render_g;
use bench_node_borrow::workload::*;
use fandhe_frontend_core::render;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering};

static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static REALLOCS: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);

struct CountingAlloc;

// SAFETY: Layout 契約を変えず System へ委譲するだけで、カウンタ加算以外の副作用を持たない。
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        // SAFETY: 契約は呼び出し側から引き継ぐ。
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        // SAFETY: 契約は呼び出し側から引き継ぐ。
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: ptr と layout は alloc 系と同じ組で渡される。
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        REALLOCS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(new_size, Ordering::Relaxed);
        // SAFETY: 契約は呼び出し側から引き継ぐ。
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

#[derive(Clone, Copy, PartialEq, Eq)]
struct C {
    allocs: usize,
    reallocs: usize,
    bytes: usize,
}

/// `f` 1 回分の割り当てを数える。戻り値は窓の外で drop する。
fn count<T>(f: impl FnOnce() -> T) -> C {
    ALLOCS.store(0, Ordering::Relaxed);
    REALLOCS.store(0, Ordering::Relaxed);
    BYTES.store(0, Ordering::Relaxed);
    let v = black_box(f());
    let c = C {
        allocs: ALLOCS.load(Ordering::Relaxed),
        reallocs: REALLOCS.load(Ordering::Relaxed),
        bytes: BYTES.load(Ordering::Relaxed),
    };
    drop(v);
    c
}

fn cj(c: &C) -> String {
    format!(
        "{{\"allocs\":{},\"reallocs\":{},\"bytes\":{}}}",
        c.allocs, c.reallocs, c.bytes
    )
}

type Row = (&'static str, C);

fn ssr(rows: usize) -> Vec<Row> {
    let d = row_data(rows);
    let (nc, no, np) = (page_core(rows), page_owned(rows), page_proto(rows));
    vec![
        ("core_tree", count(|| page_core(rows))),
        ("owned_tree", count(|| page_owned(rows))),
        ("proto_tree", count(|| page_proto(rows))),
        ("rowdata_only", count(|| row_data(rows))),
        ("data_core_tree", count(|| page_core_data(&d))),
        ("data_proto_tree", count(|| page_proto_data(&d))),
        ("core_render", count(|| render(&nc))),
        ("owned_render", count(|| render_g(&no))),
        ("proto_render", count(|| render_g(&np))),
    ]
}

fn csr(update: bool) -> Vec<Row> {
    let r = csr_rows(update);
    vec![
        ("core_tree", count(|| csr_core(&r))),
        ("owned_tree", count(|| csr_owned(&r))),
        ("proto_static_tree", count(|| csr_proto_static(&r))),
        ("proto_borrowed_tree", count(|| csr_proto_borrowed(&r))),
        ("rowdata_only", count(|| csr_rows(update))),
    ]
}

/// 全計測を 1 回分集める（比較用に平坦化）。
fn collect() -> (Vec<Row>, Vec<Row>, Vec<Row>, Vec<Row>) {
    (ssr(1000), ssr(2000), csr(false), csr(true))
}

fn obj(rows: &[Row]) -> String {
    rows.iter()
        .map(|(n, c)| format!("\"{n}\":{}", cj(c)))
        .collect::<Vec<_>>()
        .join(",")
}

fn main() {
    // 初回呼び出しの遅延初期化を計測から外す。
    let _ = black_box(collect());
    let runs = [collect(), collect(), collect()];
    let deterministic = runs.iter().all(|r| {
        let same = |a: &[Row], b: &[Row]| a.iter().zip(b).all(|(x, y)| x.1 == y.1);
        same(&r.0, &runs[0].0)
            && same(&r.1, &runs[0].1)
            && same(&r.2, &runs[0].2)
            && same(&r.3, &runs[0].3)
    });
    let (s1, s2, c0, c1) = &runs[0];
    // 行あたり: 1k と 2k の差を 1000 で割る（固定費が相殺され整数になる）。
    let per_row = s1
        .iter()
        .zip(s2)
        .map(|((n, a), (_, b))| {
            format!(
                "\"{n}\":{{\"allocs\":{},\"reallocs\":{},\"bytes\":{}}}",
                (b.allocs - a.allocs) as f64 / 1000.0,
                (b.reallocs - a.reallocs) as f64 / 1000.0,
                (b.bytes - a.bytes) as f64 / 1000.0
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    println!(
        "{{\"bench\":\"node-borrow-allocs\",\"workload_schema_version\":{WORKLOAD_SCHEMA_VERSION},\"ssr_rows1k\":{{{}}},\"ssr_per_row\":{{{per_row}}},\"csr_create\":{{{}}},\"csr_update\":{{{}}},\"pointer_width\":{},\"deterministic\":{deterministic}}}",
        obj(s1),
        obj(c0),
        obj(c1),
        usize::BITS
    );
    if !deterministic {
        std::process::exit(1);
    }
}
