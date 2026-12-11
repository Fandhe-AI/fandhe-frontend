//! askama。`{{ expr }}` は html 拡張子の既定エスケープ経路（`|safe` は使わない）。

use super::Row;
use askama::Template;

#[derive(Template)]
#[template(
    ext = "html",
    source = r#"<html><body><header><h1>Benchmark</h1></header><table id="bench-table"><tbody>{% for r in rows %}<tr><td>{{ r.i }}</td><td>{{ r.label }}</td></tr>{% endfor %}</tbody></table><footer><p>generated {{ rows.len() }} rows</p></footer></body></html>"#
)]
struct Page<'a> {
    rows: &'a [Row],
}

pub fn render_rows(rows: &[Row]) -> String {
    // 出力先 String への書き込みは失敗しない。
    Page { rows }.render().unwrap_or_default()
}
