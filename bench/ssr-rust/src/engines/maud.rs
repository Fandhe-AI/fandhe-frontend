//! maud。`(expr)` 補間は既定エスケープ経路（`PreEscaped` は使わない）。

use super::Row;

pub fn render_rows(rows: &[Row]) -> String {
    let n = rows.len();
    maud::html! {
        html {
            body {
                header { h1 { "Benchmark" } }
                table id="bench-table" {
                    tbody {
                        @for r in rows {
                            tr { td { (r.i) } td { (r.label) } }
                        }
                    }
                }
                footer { p { "generated " (n) " rows" } }
            }
        }
    }
    .into_string()
}
