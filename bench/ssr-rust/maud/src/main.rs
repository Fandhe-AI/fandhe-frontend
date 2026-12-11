//! maud の SSR 計測。タイマー内: ラベル生成・`html!` による描画（`String` 化）。
//! 木・vnode を持たないため木構築工程はない。行データの drop は計測外。
//! `(expr)` の既定エスケープ経路のみ使う（`PreEscaped` は使わない）。

use bench_ssr_rust_common::{label, run, Spec};

fn main() -> std::process::ExitCode {
    let spec = Spec {
        framework: "maud",
        version_package: "maud",
        mode_note: "into_string;no-tree",
        allowed_tokens: &[],
        manifest_dir: env!("CARGO_MANIFEST_DIR"),
    };
    run(&spec, |rows| {
        let items: Vec<(usize, String)> = (0..rows).map(|i| (i, label(i))).collect();
        let html = maud::html! {
            html {
                body {
                    header { h1 { "Benchmark" } }
                    table id="bench-table" {
                        tbody {
                            @for (i, text) in &items {
                                tr { td { (i) } td { (text) } }
                            }
                        }
                    }
                    footer { p { "generated " (rows) " rows" } }
                }
            }
        }
        .into_string();
        (html, items)
    })
}
