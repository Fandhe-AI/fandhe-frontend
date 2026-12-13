//! 計測専用ルート（feature `bench-route`、既定 off）。配布物には含めない。
//!
//! `GET /__bench/ssr-rows-1k` で `xtask bench-ssr` と同一ワークロード（1,000 行・木構築 + 描画）を返す。
//! `crates/xtask/src/bench_ssr.rs` の `page`/`row` の複製であり、両者の一致は
//! `xtask bench-ssr-http` が応答本文のバイト比較で実行時に検証する。変更時は両方を揃えること。
//! HTML は `fandhe_frontend_core` のノード木 API（既定エスケープ経由）だけで組み立てる。

use crate::routes::RouteResponse;
use fandhe_frontend_core::{el, footer, h1, header, p, render, table, tbody, td, text, tr, Node};

/// 計測ルートのパス（完全一致のみ）。
pub const PATH: &str = "/__bench/ssr-rows-1k";

const ROWS: usize = 1_000;
const XSS_MARKER: &str = "<script>alert(1)</script>";

fn row(i: usize) -> Node {
    let label = format!("Row {i} & \"quoted\" 'single' {XSS_MARKER}");
    tr(
        vec![],
        vec![
            td(vec![], vec![text(i.to_string())]),
            td(vec![], vec![text(label)]),
        ],
    )
}

fn page(rows: usize) -> Node {
    let body = el(
        "body",
        vec![],
        vec![
            header(vec![], vec![h1(vec![], vec![text("Benchmark")])]),
            table(
                vec![("id", "bench-table")],
                vec![tbody(vec![], (0..rows).map(row).collect())],
            ),
            footer(
                vec![],
                vec![p(vec![], vec![text(format!("generated {rows} rows"))])],
            ),
        ],
    );
    el("html", vec![], vec![body])
}

/// 毎リクエストで木を構築して描画した 200 応答を返す。
pub fn response() -> RouteResponse {
    RouteResponse {
        status: 200,
        content_type: "text/html; charset=utf-8",
        body: render(&page(ROWS)).into_bytes(),
        cache_control: None,
        etag: None,
        content_encoding: None,
        vary: None,
        speculation_rules: None,
        link: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_1k_rows_with_default_escaping() {
        let r = response();
        assert_eq!(r.status, 200);
        let html = String::from_utf8(r.body).unwrap();
        assert_eq!(html.matches("<tr").count(), 1000);
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    }
}
