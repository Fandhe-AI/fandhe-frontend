//! sailfish。`<%= expr %>` は既定エスケープ経路（`<%- %>` の raw 出力は使わない）。

use super::Row;
use sailfish::TemplateSimple;

#[derive(TemplateSimple)]
#[template(path = "sailfish.stpl")]
struct Page<'a> {
    rows: &'a [Row],
}

pub fn render_rows(rows: &[Row]) -> String {
    Page { rows }.render_once().unwrap_or_default()
}
