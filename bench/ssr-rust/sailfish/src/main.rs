//! sailfish の SSR 計測。タイマー内: ラベル生成・`render_once`（テンプレートは構築済みの文字列出力コード）。
//! 木・vnode を持たないため木構築工程はない。行データの drop は計測外。
//! `<%= expr %>` の既定エスケープ経路のみ使う（`<%- %>` の raw 出力は使わない）。

use bench_ssr_rust_common::{label, run, Spec};
use sailfish::TemplateSimple;

#[derive(TemplateSimple)]
#[template(path = "page.stpl")]
struct Page<'a> {
    rows: &'a [(usize, String)],
}

fn main() -> std::process::ExitCode {
    let spec = Spec {
        framework: "sailfish",
        version_package: "sailfish",
        mode_note: "render_once;no-tree",
        allowed_tokens: &[],
        manifest_dir: env!("CARGO_MANIFEST_DIR"),
    };
    run(&spec, |rows| {
        let items: Vec<(usize, String)> = (0..rows).map(|i| (i, label(i))).collect();
        // 出力先 String への書き込みは失敗しない。
        let html = Page { rows: &items }.render_once().unwrap_or_default();
        (html, items)
    })
}
