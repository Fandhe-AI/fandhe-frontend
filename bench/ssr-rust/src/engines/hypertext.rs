//! hypertext（maud 風構文）。`(expr)` 補間は既定エスケープ経路（`Raw` 系は使わない）。

use super::Row;
use hypertext::prelude::*;

pub fn render_rows(rows: &[Row]) -> String {
    let n = rows.len();
    maud! {
        html {
            body {
                header { h1 { "Benchmark" } }
                table id="bench-table" {
                    tbody {
                        @for r in rows {
                            tr { td { (r.i) } td { (r.label.as_str()) } }
                        }
                    }
                }
                footer { p { "generated " (n) " rows" } }
            }
        }
    }
    .render()
    .into_inner()
}
