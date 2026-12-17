//! 計測ワークロード（SSR 規定・SSR 借用データ版・CSR 形）の構築関数。
//!
//! SSR 規定は `crates/xtask/src/bench_ssr.rs` の `page`/`row`、CSR 形は
//! `bench/csr/fandhe` の `build_tbody_node` と同一の構造・ラベルである。
//! 変更すると他計測との比較が崩れるため、構造は固定する。

use crate::{
    el_cow, el_owned, keyed_list_g, text_cow, text_owned, KeyedErr, OwnedNode, ProtoNode,
    BIND_LIST_ATTR, KEY_ATTR,
};
use fandhe_frontend_core::{el, footer, h1, header, p, table, tbody, td, text, tr, Node};
use std::borrow::Cow;

/// ワークロード定義の版（レポートの記録用）。
pub const WORKLOAD_SCHEMA_VERSION: u32 = 1;
const TBODY_ID: &str = "bench-body";

/// 1 行のラベル（xtask・csr と同一の文字列）。
pub fn label(i: usize) -> String {
    format!("Row {i} & \"quoted\" 'single' <script>alert(1)</script>")
}

fn core_row(i: usize) -> Node {
    tr(
        vec![],
        vec![
            td(vec![], vec![text(i.to_string())]),
            td(vec![], vec![text(label(i))]),
        ],
    )
}

/// SSR 規定ワークロード（core）。
pub fn page_core(rows: usize) -> Node {
    let body = el(
        "body",
        vec![],
        vec![
            header(vec![], vec![h1(vec![], vec![text("Benchmark")])]),
            table(
                vec![("id", "bench-table")],
                vec![tbody(vec![], (0..rows).map(core_row).collect())],
            ),
            footer(
                vec![],
                vec![p(vec![], vec![text(format!("generated {rows} rows"))])],
            ),
        ],
    );
    el("html", vec![], vec![body])
}

fn owned_row(i: usize) -> OwnedNode {
    el_owned(
        "tr",
        vec![],
        vec![
            el_owned("td", vec![], vec![text_owned(i.to_string())]),
            el_owned("td", vec![], vec![text_owned(label(i))]),
        ],
    )
}

/// SSR 規定ワークロード（所有版の写し）。
pub fn page_owned(rows: usize) -> OwnedNode {
    let body = el_owned(
        "body",
        vec![],
        vec![
            el_owned(
                "header",
                vec![],
                vec![el_owned("h1", vec![], vec![text_owned("Benchmark")])],
            ),
            el_owned(
                "table",
                vec![("id", "bench-table")],
                vec![el_owned(
                    "tbody",
                    vec![],
                    (0..rows).map(owned_row).collect(),
                )],
            ),
            el_owned(
                "footer",
                vec![],
                vec![el_owned(
                    "p",
                    vec![],
                    vec![text_owned(format!("generated {rows} rows"))],
                )],
            ),
        ],
    );
    el_owned("html", vec![], vec![body])
}

fn proto_row(i: usize) -> ProtoNode<'static> {
    el_cow(
        "tr",
        vec![],
        vec![
            el_cow("td", vec![], vec![text_cow(i.to_string())]),
            el_cow("td", vec![], vec![text_cow(label(i))]),
        ],
    )
}

fn b(s: &'static str) -> Cow<'static, str> {
    Cow::Borrowed(s)
}

/// SSR 規定ワークロード（借用版。静的リテラルだけを借用する）。
pub fn page_proto(rows: usize) -> ProtoNode<'static> {
    let body = el_cow(
        "body",
        vec![],
        vec![
            el_cow(
                "header",
                vec![],
                vec![el_cow("h1", vec![], vec![text_cow("Benchmark")])],
            ),
            el_cow(
                "table",
                vec![(b("id"), b("bench-table"))],
                vec![el_cow("tbody", vec![], (0..rows).map(proto_row).collect())],
            ),
            el_cow(
                "footer",
                vec![],
                vec![el_cow(
                    "p",
                    vec![],
                    vec![text_cow(format!("generated {rows} rows"))],
                )],
            ),
        ],
    );
    el_cow("html", vec![], vec![body])
}

/// 借用データ版の行データ（計測窓の外で先に作る）。
pub struct RowData {
    pub ids: Vec<String>,
    pub labels: Vec<String>,
}

/// 行データを作る（`rowdata_only` 系列はこの関数だけを測る）。
pub fn row_data(rows: usize) -> RowData {
    RowData {
        ids: (0..rows).map(|i| i.to_string()).collect(),
        labels: (0..rows).map(label).collect(),
    }
}

/// 借用データ版（core）。呼び出し側のデータを複製して渡す。
pub fn page_core_data(d: &RowData) -> Node {
    let trs = d
        .ids
        .iter()
        .zip(&d.labels)
        .map(|(id, l)| {
            tr(
                vec![],
                vec![
                    td(vec![], vec![text(id.clone())]),
                    td(vec![], vec![text(l.clone())]),
                ],
            )
        })
        .collect();
    let body = el(
        "body",
        vec![],
        vec![
            header(vec![], vec![h1(vec![], vec![text("Benchmark")])]),
            table(vec![("id", "bench-table")], vec![tbody(vec![], trs)]),
            footer(
                vec![],
                vec![p(
                    vec![],
                    vec![text(format!("generated {} rows", d.ids.len()))],
                )],
            ),
        ],
    );
    el("html", vec![], vec![body])
}

/// 借用データ版（借用）。行データを `Cow::Borrowed` で参照する。
pub fn page_proto_data(d: &RowData) -> ProtoNode<'_> {
    let trs = d
        .ids
        .iter()
        .zip(&d.labels)
        .map(|(id, l)| {
            el_cow(
                "tr",
                vec![],
                vec![
                    el_cow("td", vec![], vec![text_cow(id.as_str())]),
                    el_cow("td", vec![], vec![text_cow(l.as_str())]),
                ],
            )
        })
        .collect();
    let body = el_cow(
        "body",
        vec![],
        vec![
            el_cow(
                "header",
                vec![],
                vec![el_cow("h1", vec![], vec![text_cow("Benchmark")])],
            ),
            el_cow(
                "table",
                vec![(b("id"), b("bench-table"))],
                vec![el_cow("tbody", vec![], trs)],
            ),
            el_cow(
                "footer",
                vec![],
                vec![el_cow(
                    "p",
                    vec![],
                    vec![text_cow(format!("generated {} rows", d.ids.len()))],
                )],
            ),
        ],
    );
    el_cow("html", vec![], vec![body])
}

/// CSR 形の行データ（`bench/csr/fandhe` の `STATE.rows` 相当）。
pub fn csr_rows(update: bool) -> Vec<(u32, String)> {
    (0..1000u32)
        .map(|id| {
            let mut l = label(id as usize);
            if update && id % 10 == 0 {
                l.push_str(" !!!");
            }
            (id, l)
        })
        .collect()
}

/// CSR 形（core の `Node` で、計測時点の `keyed_list` と同じ木を組む。`keyed_list` は #4517 で削除）。
pub fn csr_core(rows: &[(u32, String)]) -> Option<Node> {
    let items: Vec<Node> = rows
        .iter()
        .map(|(id, l)| {
            let key = id.to_string();
            tr(
                vec![(KEY_ATTR, key.as_str())],
                vec![
                    td(vec![], vec![text(id.to_string())]),
                    td(vec![], vec![text(l.clone())]),
                ],
            )
        })
        .collect();
    Some(el(
        "tbody",
        vec![("id", TBODY_ID), (BIND_LIST_ATTR, "rows")],
        items,
    ))
}

/// CSR 形（所有版の写し）。
pub fn csr_owned(rows: &[(u32, String)]) -> Result<OwnedNode, KeyedErr> {
    let items: Vec<(String, OwnedNode)> = rows
        .iter()
        .map(|(id, l)| {
            let key = id.to_string();
            let row = el_owned(
                "tr",
                vec![],
                vec![
                    el_owned("td", vec![], vec![text_owned(id.to_string())]),
                    el_owned("td", vec![], vec![text_owned(l.clone())]),
                ],
            );
            (key, row)
        })
        .collect();
    keyed_list_g(
        "tbody",
        vec![("id".to_string(), TBODY_ID.to_string())],
        "rows".to_string(),
        items,
    )
}

fn proto_csr_row<'a>(id: &u32, l: Cow<'a, str>) -> (Cow<'a, str>, ProtoNode<'a>) {
    let key = Cow::Owned(id.to_string());
    // 後で data-key を 1 件足すので容量を先に確保する（Vec の成長を避ける）。
    let row = el_cow(
        "tr",
        Vec::with_capacity(1),
        vec![
            el_cow("td", vec![], vec![text_cow(id.to_string())]),
            el_cow("td", vec![], vec![text_cow(l)]),
        ],
    );
    (key, row)
}

fn proto_csr_wrap<'a>(
    items: Vec<(Cow<'a, str>, ProtoNode<'a>)>,
) -> Result<ProtoNode<'a>, KeyedErr> {
    let mut attrs = Vec::with_capacity(2);
    attrs.push((b("id"), b(TBODY_ID)));
    keyed_list_g("tbody", attrs, b("rows"), items)
}

/// CSR 形（借用版・`'static`）。静的リテラルと容量だけを借用化し、ラベルは複製する。
pub fn csr_proto_static(rows: &[(u32, String)]) -> Result<ProtoNode<'static>, KeyedErr> {
    proto_csr_wrap(
        rows.iter()
            .map(|(id, l)| proto_csr_row(id, Cow::Owned(l.clone())))
            .collect(),
    )
}

/// CSR 形（借用版・寿命付き）。ラベルも行データから借用する。
pub fn csr_proto_borrowed(rows: &[(u32, String)]) -> Result<ProtoNode<'_>, KeyedErr> {
    proto_csr_wrap(
        rows.iter()
            .map(|(id, l)| proto_csr_row(id, Cow::Borrowed(l.as_str())))
            .collect(),
    )
}
