//! dioxus の SSR 計測。タイマー内: `VirtualDom` 生成・`rebuild_in_place`（コンポーネント実行と
//! 仮想木の構築、ラベル生成込み）・`dioxus_ssr::render`。`VirtualDom` はタイマー停止後に drop する。
//! テキストは `rsx!` の通常の補間のみで出力する（`dangerous_inner_html` は使わない）。

use bench_ssr_rust_common::{label, run, Spec};
use dioxus::prelude::*;

#[derive(Props, Clone, PartialEq)]
struct PageProps {
    rows: usize,
}

#[allow(non_snake_case)]
fn Page(props: PageProps) -> Element {
    let rows = props.rows;
    let items: Vec<(usize, String)> = (0..rows).map(|i| (i, label(i))).collect();
    rsx! {
        // dioxus 0.7 の rsx には `html` 要素がないため `body` を根にする（出力は他より 13 B 少ない）。
        body {
            header { h1 { "Benchmark" } }
            table { id: "bench-table",
                tbody {
                    for (i, text) in items {
                        tr {
                            td { "{i}" }
                            td { "{text}" }
                        }
                    }
                }
            }
            footer { p { "generated {rows} rows" } }
        }
    }
}

fn main() -> std::process::ExitCode {
    let spec = Spec {
        framework: "dioxus",
        version_package: "dioxus-ssr",
        mode_note: "render",
        allowed_tokens: &[],
        manifest_dir: env!("CARGO_MANIFEST_DIR"),
    };
    run(&spec, |rows| {
        let mut vdom = VirtualDom::new_with_props(Page, PageProps { rows });
        vdom.rebuild_in_place();
        let html = dioxus_ssr::render(&vdom);
        (html, vdom)
    })
}
