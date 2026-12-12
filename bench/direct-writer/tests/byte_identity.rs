//! 各 writer 系列が core の `render(&page(rows))` とバイト単位で一致することを固定する。

use bench_direct_writer::{make_rows, page, write_node, write_page, write_page_fmt};
use fandhe_frontend_core::render;

#[test]
fn all_series_match_core_render() {
    for rows in [0usize, 1, 2, 1000, 10_000] {
        let expected = render(&page(rows));
        assert_eq!(write_page(&make_rows(rows)), expected, "writer rows={rows}");
        assert_eq!(write_page_fmt(rows), expected, "writer_fmt rows={rows}");
        assert_eq!(write_node(&page(rows)), expected, "writer_node rows={rows}");
    }
}

#[test]
fn html_bytes_match_baseline() {
    assert_eq!(write_page(&make_rows(1000)).len(), 118_931);
    assert_eq!(write_page(&make_rows(10_000)).len(), 1_207_932);
}
