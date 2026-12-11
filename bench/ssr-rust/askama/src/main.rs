//! askama の SSR 計測。タイマー内: ラベル生成・`render`（テンプレートはコンパイル時展開）。
//! 木・vnode を持たないため木構築工程はない。行データの drop は計測外。
//! `{{ expr }}` は html 拡張子の既定エスケープ経路（`|safe` は使わない）。

use askama::Template;
use bench_ssr_rust_common::{label, run, Spec};

#[derive(Template)]
#[template(
    ext = "html",
    source = r#"<html><body><header><h1>Benchmark</h1></header><table id="bench-table"><tbody>{% for (i, text) in rows %}<tr><td>{{ i }}</td><td>{{ text }}</td></tr>{% endfor %}</tbody></table><footer><p>generated {{ rows.len() }} rows</p></footer></body></html>"#
)]
struct Page<'a> {
    rows: &'a [(usize, String)],
}

fn main() -> std::process::ExitCode {
    let spec = Spec {
        framework: "askama",
        version_package: "askama",
        mode_note: "render;no-tree",
        allowed_tokens: &[],
        manifest_dir: env!("CARGO_MANIFEST_DIR"),
    };
    run(&spec, |rows| {
        let items: Vec<(usize, String)> = (0..rows).map(|i| (i, label(i))).collect();
        // 出力先 String への書き込みは失敗しない。
        let html = Page { rows: &items }.render().unwrap_or_default();
        (html, items)
    })
}
