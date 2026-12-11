//! leptos の SSR 計測。タイマー内: `Owner` 生成・ラベル生成・`view!` によるビュー構築・`to_html()`。
//! `Owner` とラベル等の所有文字列はタイマー停止後に drop する（ビュー自体は `to_html` が消費する）。
//! テキストは `view!` の通常の補間のみで出力する（`inner_html` 等の raw HTML 系 API は使わない）。

use bench_ssr_rust_common::{label, run, Spec};
use leptos::prelude::*;
use leptos::tachys::view::RenderHtml;

/// ラベルとフッター文字列は呼び出し側が所有し、ビューは `&str` で借用する。
/// `to_html(self)` はビューを値渡しで消費するため、ビューが所有する `String` を持たせると
/// 解放が `to_html` の内側（計測区間）に入る。借用にして所有側を保持対象へ回す。
fn page<'a>(labels: &'a [String], footer: &'a str) -> impl RenderHtml + 'a {
    let body = labels
        .iter()
        .enumerate()
        .map(|(i, text)| view! { <tr><td>{i}</td><td>{text.as_str()}</td></tr> })
        .collect_view();
    view! {
        <html>
            <body>
                <header><h1>"Benchmark"</h1></header>
                <table id="bench-table"><tbody>{body}</tbody></table>
                <footer><p>{footer}</p></footer>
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
        let labels: Vec<String> = (0..rows).map(label).collect();
        let footer = format!("generated {rows} rows");
        let html = owner.with(|| page(&labels, &footer).to_html());
        (html, (owner, labels, footer))
    })
}
