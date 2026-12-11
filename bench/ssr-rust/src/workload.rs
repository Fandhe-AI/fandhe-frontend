//! ワークロード定数・ラベル生成・計測ループ・統計（PROTOCOL §2.1 / §6）。

use crate::engines::{Engine, Row};
use std::hint::black_box;
use std::time::Instant;

pub const ROWS_1K: usize = 1_000;
pub const ROWS_1K_WARMUP: usize = 20;
pub const ROWS_1K_ITERS: usize = 100;
pub const ROWS_10K: usize = 10_000;
pub const ROWS_10K_WARMUP: usize = 2;
pub const ROWS_10K_ITERS: usize = 10;

/// エスケープ対象 5 文字を含む XSS 回帰用ラベル（既定エスケープ経由でのみ出力する）。
pub fn label(i: usize) -> String {
    format!("Row {i} & \"quoted\" 'single' <script>alert(1)</script>")
}

pub fn make_rows(n: usize) -> Vec<Row> {
    (0..n).map(|i| Row { i, label: label(i) }).collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stats {
    pub iters: usize,
    pub mean_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub min_ms: f64,
}

/// ソート済み配列の `floor(p*(n-1))` 番目（線形補間なし）。
pub fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    sorted[(p * (sorted.len() - 1) as f64).floor() as usize]
}

pub fn summarize(samples: &[f64]) -> Stats {
    let mut s = samples.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    Stats {
        iters: s.len(),
        mean_ms: s.iter().sum::<f64>() / s.len().max(1) as f64,
        p50_ms: percentile(&s, 0.5),
        p95_ms: percentile(&s, 0.95),
        min_ms: s.first().copied().unwrap_or(0.0),
    }
}

/// 行データ生成 + 描画をタイマー内に含め、出力と行データの drop は計測外に置く。
pub fn measure(engine: &Engine, n: usize, warmup: usize, iters: usize) -> Stats {
    let mut samples = Vec::with_capacity(iters);
    for k in 0..warmup + iters {
        let start = Instant::now();
        let rows = make_rows(black_box(n));
        let out = (engine.render_rows)(black_box(&rows));
        let out = black_box(out);
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        drop(out);
        drop(rows);
        if k >= warmup {
            samples.push(ms);
        }
    }
    summarize(&samples)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentile_floor_index() {
        let v: Vec<f64> = (0..10).map(f64::from).collect();
        assert_eq!(percentile(&v, 0.5), 4.0); // floor(4.5)
        assert_eq!(percentile(&v, 0.95), 8.0); // floor(8.55)
        assert_eq!(percentile(&[], 0.5), 0.0);
    }

    #[test]
    fn summarize_basic() {
        let s = summarize(&[3.0, 1.0, 2.0]);
        assert_eq!((s.iters, s.min_ms, s.p50_ms, s.mean_ms), (3, 1.0, 2.0, 2.0));
    }
}
