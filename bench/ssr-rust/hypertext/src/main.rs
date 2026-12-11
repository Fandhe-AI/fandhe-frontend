//! hypertext（maud 風構文）の SSR 計測。タイマー内: ラベル生成・`maud!` の描画（`String` 化）。
//! 木・vnode を持たないため木構築工程はない。行データの drop は計測外。
//! `(expr)` の既定エスケープ経路のみ使う（`Raw` 系は使わない）。

use bench_ssr_rust_common::{label, run, Spec};
use hypertext::prelude::*;

fn main() -> std::process::ExitCode {
    let spec = Spec {
        framework: "hypertext",
        version_package: "hypertext",
        mode_note: "render;no-tree",
        allowed_tokens: &[],
        manifest_dir: env!("CARGO_MANIFEST_DIR"),
    };
    run(&spec, |rows| {
        let items: Vec<(usize, String)> = (0..rows).map(|i| (i, label(i))).collect();
        // `maud!` は `move` で捕捉するため、所有側（解放は計測外）は借用を渡す。
        let rows_ref = &items;
        let html = maud! {
            html {
                body {
                    header { h1 { "Benchmark" } }
                    table id="bench-table" {
                        tbody {
                            @for (i, text) in rows_ref {
                                tr { td { (i) } td { (text.as_str()) } }
                            }
                        }
                    }
                    footer { p { "generated " (rows) " rows" } }
                }
            }
        }
        .render()
        .into_inner();
        (html, items)
    })
}
