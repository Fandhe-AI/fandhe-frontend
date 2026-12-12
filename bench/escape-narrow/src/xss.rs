//! XSS コーパスの判定（テストと `--xss-table` で共有）。
//! ペイロードの出典は `crates/core/tests/xss_escape.rs` の
//! `XSS_PAYLOADS` と `payloads::all()`（重複は除く）。
//! 判定の期待値は検証対象の関数で作らない（固定リテラルは tests 側）。

use crate::{render_with, Escaper, Narrow, NarrowTextInAttr, Strict};
use fandhe_frontend_core::{el, text};

pub const PAYLOADS: &[&str] = &[
    "<script>alert('xss')</script><img src=x onerror=alert(1)>",
    "<svg onload=alert(1)>",
    "<iframe src=\"javascript:alert(1)\"></iframe>",
    "\"><script>alert(1)</script>",
    "' onmouseover='alert(1)",
    "&lt;script&gt;",
    "日本語<script>alert('侵入')</script>絵文字🎉",
    "<script>alert('xss')</script>",
    "<img src=x onerror=alert(1)>",
    "&amp;lt;",
    "</title><script>alert(1)</script>",
    "こんにちは<script>alert(1)</script>世界",
];

fn decode(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&amp;", "&")
}

fn no_raw_tags(html: &str) -> bool {
    ["<script", "<img", "<svg", "<iframe"]
        .iter()
        .all(|t| !html.contains(t))
}

/// 本文文脈（`<p>payload</p>`）。要素の内側に `<` が無く、生タグが無く、復号で元に戻る。
pub fn text_ok<E: Escaper>(payload: &str) -> bool {
    let html = render_with::<E>(&el("p", vec![], vec![text(payload)]));
    let Some(inner) = html
        .strip_prefix("<p>")
        .and_then(|h| h.strip_suffix("</p>"))
    else {
        return false;
    };
    !inner.contains('<') && no_raw_tags(&html) && decode(inner) == payload
}

/// 二重引用符属性文脈（`<p data-x="payload">`）。値の最初の `"` が `">` の直前にあり、
/// 値に生の `"` `<` が無く、属性数が 1 のまま、復号で元に戻る。
pub fn attr_ok<E: Escaper>(payload: &str) -> bool {
    let html = render_with::<E>(&el("p", vec![("data-x", payload)], vec![]));
    let Some(rest) = html.strip_prefix("<p data-x=\"") else {
        return false;
    };
    let Some(end) = rest.find('"') else {
        return false;
    };
    let (value, tail) = rest.split_at(end);
    tail == "\"></p>"
        && !value.contains('<')
        && !value.contains('"')
        && html.matches("=\"").count() == 1
        && no_raw_tags(&html)
        && decode(value) == payload
}

fn mark(b: bool) -> &'static str {
    if b {
        "合格"
    } else {
        "不合格"
    }
}

/// ペイロード x 文脈 x 版の判定表（Markdown）。末尾に陰性対照の行を付ける。
pub fn markdown_table() -> String {
    let mut s = String::from(
        "| # | ペイロード | 既定 本文 | 既定 属性 | 絞り込み 本文 | 絞り込み 属性 | 陰性対照 属性（本文用関数の誤用） |\n|---|---|---|---|---|---|---|\n",
    );
    for (i, p) in PAYLOADS.iter().enumerate() {
        let label = p
            .replace('|', "\\|")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        s.push_str(&format!(
            "| {} | `{}` | {} | {} | {} | {} | {} |\n",
            i + 1,
            label,
            mark(text_ok::<Strict>(p)),
            mark(attr_ok::<Strict>(p)),
            mark(text_ok::<Narrow>(p)),
            mark(attr_ok::<Narrow>(p)),
            mark(attr_ok::<NarrowTextInAttr>(p)),
        ));
    }
    s
}
