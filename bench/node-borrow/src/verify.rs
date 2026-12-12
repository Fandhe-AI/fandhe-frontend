//! 出力一致の検証（main の fail-closed 判定とテストで共有する）。

use crate::render_g;
use crate::workload::*;
use fandhe_frontend_core::render;

const RAW_SCRIPT: &str = "<script>alert(1)</script>";

/// SSR 規定・借用データ版の全出力が core の `render` とバイト一致し、
/// 生 `<script>` を含まず `<tr` が行数と一致するか。
pub fn ssr_ok(rows: usize) -> bool {
    let want = render(&page_core(rows));
    let d = row_data(rows);
    let outs = [
        render_g(&page_owned(rows)),
        render_g(&page_proto(rows)),
        render(&page_core_data(&d)),
        render_g(&page_proto_data(&d)),
    ];
    outs.iter().all(|o| *o == want)
        && !want.contains(RAW_SCRIPT)
        && want.matches("<tr").count() == rows
}

/// CSR 形の 4 実装の出力が core の `keyed_list` と一致するか（create / update 後）。
pub fn csr_ok(update: bool) -> bool {
    let rows = csr_rows(update);
    let Some(core) = csr_core(&rows) else {
        return false;
    };
    let want = render(&core);
    let (Ok(o), Ok(ps), Ok(pb)) = (
        csr_owned(&rows),
        csr_proto_static(&rows),
        csr_proto_borrowed(&rows),
    ) else {
        return false;
    };
    render_g(&o) == want
        && render_g(&ps) == want
        && render_g(&pb) == want
        && !want.contains(RAW_SCRIPT)
        && want.matches("<tr").count() == rows.len()
        && want.contains("data-bind-list=\"rows\"")
}
