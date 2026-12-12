//! 製品の `fandhe_frontend_core::HtmlWriter` で xtask の writer 系列を再現する診断用関数（イシュー #4279）。
//!
//! `xw` / `xw_fmt` は `crates/xtask/src/bench_ssr.rs` の `writer_page` の複製で、変更時は揃える。
//! 変種は 1 点だけ条件を変え、差を仮説ごとに切り分ける。ラベルは必ず `text` 系でエスケープし、
//! `raw_html` は使わない。

use fandhe_frontend_core::{estimated_html_len, HtmlWriter, Node};
use std::fmt::Write as _;

const XSS_MARKER: &str = "<script>alert(1)</script>";

/// xtask と同じ容量式。
pub fn fixed_cap(rows: usize) -> usize {
    rows.saturating_mul(128).saturating_add(256)
}

/// 行の本文を `row` 呼び出しで書く共通の骨格。
fn frame(mut w: HtmlWriter, rows: usize, mut row: impl FnMut(&mut HtmlWriter, usize)) -> String {
    w.element("html", &[], |w| {
        w.element("body", &[], |w| {
            w.element("header", &[], |w| {
                w.element("h1", &[], |w| w.text("Benchmark"))
            });
            w.element("table", &[("id", "bench-table")], |w| {
                w.element("tbody", &[], |w| {
                    for i in 0..rows {
                        row(w, i);
                    }
                });
            });
            w.element("footer", &[], |w| {
                w.element("p", &[], |w| w.text(&format!("generated {rows} rows")));
            });
        });
    });
    w.finish()
}

fn row_strings(w: &mut HtmlWriter, num: &str, label: &str) {
    w.element("tr", &[], |w| {
        w.element("td", &[], |w| w.text(num));
        w.element("td", &[], |w| w.text(label));
    });
}

/// xtask の `writer`: 行ごとに String 2 件を確保し、固定容量で書く。
pub fn xw(rows: usize) -> String {
    frame(HtmlWriter::with_capacity(fixed_cap(rows)), rows, |w, i| {
        let num = i.to_string();
        let label = format!("Row {i} & \"quoted\" 'single' {XSS_MARKER}");
        row_strings(w, &num, &label);
    })
}

/// xtask の `writer_fmt`: 行ごとの確保なし。
pub fn xw_fmt(rows: usize) -> String {
    frame(HtmlWriter::with_capacity(fixed_cap(rows)), rows, |w, i| {
        w.element("tr", &[], |w| {
            w.element("td", &[], |w| w.text_display(i));
            w.element("td", &[], |w| {
                w.text_fmt(format_args!("Row {i} & \"quoted\" 'single' {XSS_MARKER}"));
            });
        });
    })
}

/// H1/H2 の切り分け: String 2 件を再利用する（malloc なし・書式化と二重の処理は残る）。
pub fn xw_reuse(rows: usize) -> String {
    let mut num = String::new();
    let mut label = String::new();
    frame(HtmlWriter::with_capacity(fixed_cap(rows)), rows, |w, i| {
        num.clear();
        label.clear();
        let _ = write!(num, "{i}");
        let _ = write!(label, "Row {i} & \"quoted\" 'single' {XSS_MARKER}");
        row_strings(w, &num, &label);
    })
}

/// H3 の切り分け: 全行データを先に作って書く。呼び出し側がデータの解放を計測の外に置く。
pub fn xw_predata(data: &[(String, String)]) -> String {
    frame(
        HtmlWriter::with_capacity(fixed_cap(data.len())),
        data.len(),
        |w, i| row_strings(w, &data[i].0, &data[i].1),
    )
}

/// `xw_predata` 用の行データ。
pub fn make_data(rows: usize) -> Vec<(String, String)> {
    (0..rows)
        .map(|i| {
            (
                i.to_string(),
                format!("Row {i} & \"quoted\" 'single' {XSS_MARKER}"),
            )
        })
        .collect()
}

/// H4 の切り分け: `xw` と同じで容量だけ `new()` から伸ばす。
pub fn xw_nocap(rows: usize) -> String {
    frame(HtmlWriter::new(), rows, |w, i| {
        let num = i.to_string();
        let label = format!("Row {i} & \"quoted\" 'single' {XSS_MARKER}");
        row_strings(w, &num, &label);
    })
}

/// H7 の切り分け: 構築済みの木を、先行走査なしの固定容量で書く。
pub fn render_fixed_cap(node: &Node, rows: usize) -> String {
    let mut w = HtmlWriter::with_capacity(fixed_cap(rows));
    w.node(node);
    w.finish()
}

/// H7 の切り分け: 容量見積もりの走査だけ。
pub fn estimate_only(node: &Node) -> usize {
    estimated_html_len(node)
}
