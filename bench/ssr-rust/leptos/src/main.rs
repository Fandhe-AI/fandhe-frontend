//! leptos の SSR 計測。タイマー内: `Owner` 生成・コンポーネント実行（ラベル生成込み）・`to_html()`。
//! テキストは `view!` の通常の補間のみで出力する（`inner_html` 等の raw HTML 系 API は使わない）。

use bench_ssr_rust_common::{label, run, Spec};
use leptos::prelude::*;
use leptos::tachys::view::RenderHtml;

#[component]
fn Page(rows: usize) -> impl IntoView {
    let body = (0..rows)
        .map(|i| {
            let text = label(i);
            view! { <tr><td>{i}</td><td>{text}</td></tr> }
        })
        .collect_view();
    view! {
        <html>
            <body>
                <header><h1>"Benchmark"</h1></header>
                <table id="bench-table"><tbody>{body}</tbody></table>
                <footer><p>{format!("generated {rows} rows")}</p></footer>
            </body>
        </html>
    }
}

fn main() -> std::process::ExitCode {
    let spec = Spec {
        framework: "leptos",
        version_package: "leptos",
        mode_note: "to_html",
        // `collect_view` が行リスト末尾へ付ける区切りコメント（実出力で 1 件観察）。
        allowed_tokens: &["<!>"],
        manifest_dir: env!("CARGO_MANIFEST_DIR"),
    };
    run(&spec, |rows| {
        let owner = Owner::new();
        let html = owner.with(|| view! { <Page rows=rows/> }.to_html());
        (html, owner)
    })
}
