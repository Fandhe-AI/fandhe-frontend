//! 割り当て回数を数える global allocator（feature `alloc-counter` 限定の診断用）。
//!
//! `System` へそのまま委譲し、副作用としてカウンタを加算するだけである。
//! wasm はシングルスレッドで usize は u32 のため、1 操作ごとに reset する前提で u32 を返す。

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use wasm_bindgen::prelude::wasm_bindgen;

static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static DEALLOCS: AtomicUsize = AtomicUsize::new(0);
static REALLOCS: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);

struct CountingAlloc;

// SAFETY: 呼び出し側の Layout 契約を一切変えず System へ渡すだけで、
// カウンタ加算以外の副作用を持たない。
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
        DEALLOCS.fetch_add(1, Ordering::Relaxed);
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

/// 全カウンタを 0 に戻す。
#[wasm_bindgen]
pub fn bench_alloc_reset() {
    for c in [&ALLOCS, &DEALLOCS, &REALLOCS, &BYTES] {
        c.store(0, Ordering::Relaxed);
    }
}

/// alloc + alloc_zeroed の回数。
#[wasm_bindgen]
pub fn bench_alloc_allocs() -> u32 {
    ALLOCS.load(Ordering::Relaxed) as u32
}

/// dealloc の回数。
#[wasm_bindgen]
pub fn bench_alloc_deallocs() -> u32 {
    DEALLOCS.load(Ordering::Relaxed) as u32
}

/// realloc の回数。
#[wasm_bindgen]
pub fn bench_alloc_reallocs() -> u32 {
    REALLOCS.load(Ordering::Relaxed) as u32
}

/// alloc の size と realloc の new_size の合計バイト数。
#[wasm_bindgen]
pub fn bench_alloc_bytes() -> u32 {
    BYTES.load(Ordering::Relaxed) as u32
}
