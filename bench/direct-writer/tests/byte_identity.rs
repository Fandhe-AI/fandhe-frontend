//! 各 writer 系列が core の `render(&page(rows))` とバイト単位で一致することを固定する。

use bench_direct_writer::{make_rows, page, write_node, write_page, write_page_fmt, xpath};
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

#[test]
fn xtask_replica_variants_match_core_render() {
    for rows in [0usize, 1, 2, 1000, 10_000] {
        let node = page(rows);
        let expected = render(&node);
        assert_eq!(xpath::xw(rows), expected, "xw rows={rows}");
        assert_eq!(xpath::xw_fmt(rows), expected, "xw_fmt rows={rows}");
        assert_eq!(xpath::xw_reuse(rows), expected, "xw_reuse rows={rows}");
        assert_eq!(xpath::xw_nocap(rows), expected, "xw_nocap rows={rows}");
        assert_eq!(
            xpath::xw_predata(&xpath::make_data(rows)),
            expected,
            "xw_predata rows={rows}"
        );
        assert_eq!(
            xpath::render_fixed_cap(&node, rows),
            expected,
            "render_fixed_cap rows={rows}"
        );
    }
}
