//! `page_shell` 出力のバイト一致固定テスト（イシュー #3819）。
//!
//! `page_shell` を `Document` 経由の実装へ置き換えた際に出力が 1 バイトも変わらないことの証人。
//! 期待値は置き換え前の実装が返した文字列をそのままリテラル化したもので、`Document` 側の
//! 変更に追随して書き換えてはならない（SSR / SSG / dist-server が同一出力を前提とする）。
//! 例外はイシュー #4232 の契約変更（ハイドレーション対象の無い本文は `hydrate.js` の script を出さない）で、
//! 対象の無い本文の 2 件（`*_omits_hydrate_script`）だけが script 要素を除いた期待値へ改めてある。
use fandhe_frontend_app::{demo_items, detail_page, list_page, page_shell};
use fandhe_frontend_core::{p, text};

#[test]
fn list_page_shell_is_byte_identical() {
    let expected = "<!DOCTYPE html>\n<html lang=\"ja\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><style>@view-transition { navigation: auto; }</style><title>記事一覧</title><link rel=\"stylesheet\" href=\"/static/style.css\"></head><body><div id=\"app-root\" data-fandhe-frontend=\"root\"><h1>記事一覧</h1><main><ul data-testid=\"item-list\"><li><a href=\"/items/1\" data-nav=\"/items/1\">Rust 製フロントエンド基盤の構想</a></li><li><a href=\"/items/2\" data-nav=\"/items/2\">&lt;script&gt;alert(&#x27;xss&#x27;)&lt;/script&gt;&lt;img src=x onerror=alert(1)&gt;</a></li><li><a href=\"/items/3\" data-nav=\"/items/3\">View Transitions API の薄いラッパー評価</a></li></ul></main></div><script type=\"module\" src=\"/static/hydrate.js\"></script></body></html>";
    assert_eq!(page_shell("記事一覧", list_page(&demo_items())), expected);
}

#[test]
fn detail_not_found_page_shell_omits_hydrate_script() {
    let expected = "<!DOCTYPE html>\n<html lang=\"ja\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><style>@view-transition { navigation: auto; }</style><title>記事</title><link rel=\"stylesheet\" href=\"/static/style.css\"></head><body><div id=\"app-root\" data-fandhe-frontend=\"root\"><h1>見つかりません</h1><main><p>指定された記事は存在しません。</p></main></div></body></html>";
    assert_eq!(page_shell("記事", detail_page(None)), expected);
}

#[test]
fn escaped_title_page_shell_omits_hydrate_script() {
    let expected = "<!DOCTYPE html>\n<html lang=\"ja\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><style>@view-transition { navigation: auto; }</style><title>a&lt;&gt;&amp;&#x27;&quot;日本</title><link rel=\"stylesheet\" href=\"/static/style.css\"></head><body><p>x&amp;y</p></body></html>";
    assert_eq!(
        page_shell("a<>&'\"日本", p(vec![], vec![text("x&y")])),
        expected
    );
}

#[test]
fn detail_page_shell_is_byte_identical() {
    let expected = "<!DOCTYPE html>\n<html lang=\"ja\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><style>@view-transition { navigation: auto; }</style><title>記事詳細</title><link rel=\"stylesheet\" href=\"/static/style.css\"></head><body><div id=\"app-root\" data-fandhe-frontend=\"root\"><h1>記事詳細</h1><main><div data-testid=\"item-detail\"><p data-testid=\"item-title\">Rust 製フロントエンド基盤の構想</p><p data-testid=\"item-body\">安全性・Web 標準尊重・思想のグラデーション・単一バイナリ配布を統合する。</p><button id=\"like-btn\" data-hydrate=\"like\">いいね</button><a href=\"/\" data-nav=\"/\">一覧へ戻る</a></div></main></div><script type=\"module\" src=\"/static/hydrate.js\"></script></body></html>";
    assert_eq!(
        page_shell("記事詳細", detail_page(Some(&demo_items()[0]))),
        expected
    );
}

fn interactive_body() -> fandhe_frontend_core::Node {
    use fandhe_frontend_core::{button, div, el, span};
    div(
        vec![("data-hydrate-counter", "0")],
        vec![
            button(vec![("data-action", "inc")], vec![text("+")]),
            span(vec![("data-bind-text", "count")], vec![]),
            el("i", vec![], vec![]),
        ],
    )
}

#[test]
fn interactive_page_shell_is_byte_identical() {
    let expected = "<!DOCTYPE html>\n<html lang=\"ja\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><style>@view-transition { navigation: auto; }</style><title>対話</title><link rel=\"stylesheet\" href=\"/static/style.css\"></head><body><div data-hydrate-counter=\"0\"><button data-action=\"inc\">+</button><span data-bind-text=\"count\"></span><i></i></div><script type=\"module\" src=\"/static/hydrate.js\"></script></body></html>";
    assert_eq!(page_shell("対話", interactive_body()), expected);
}
