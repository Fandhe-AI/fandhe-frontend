//! dispatch 後の `Component::view()` を `render` に通した出力の REQ-1 回帰（native）。
//! DOM・`wasm-bindgen` に依存しないため native `cargo test` で検証できる。

use fandhe_frontend_interactive::{dispatch, AppState, Component};

fn render_component_html<C: Component>(component: &C) -> String {
    fandhe_frontend_core::render(&component.view())
}

/// REQ-1 回帰: 状態にスクリプトタグ等の XSS ペイロードを持たせても、
/// `render_component_html` の出力に生の `<script>` タグが現れないこと
/// （`fandhe_frontend_core::render` の既定エスケープが `dom` モジュール経由でも
/// 効いていることの確認）。
#[test]
fn render_component_html_escapes_xss_payload_in_list_items() {
    let mut state = AppState::new();
    let payload = "<script>alert(1)</script>";

    // draft へ XSS ペイロードを設定し AddItem で items へ確定させる。
    // items[i] は `text(item.clone())` としてテキストノードに載るため
    // （interactive/src/lib.rs の render_with_root_attrs）、既定エスケープの
    // 対象になる。
    assert!(dispatch(&mut state, "set_draft", payload));
    assert!(dispatch(&mut state, "add_item", ""));

    let html = render_component_html(&state);

    assert!(
        !html.contains("<script>"),
        "生の <script> タグが出力に含まれてはならない: {html}"
    );
    assert!(
        html.contains("&lt;script&gt;"),
        "エスケープ済みペイロードが出力に含まれること: {html}"
    );
}

/// REQ-1 回帰: 属性値（`value="..."`）経由でも `"` `'` `&` 等がエスケープされ、
/// 属性境界を破壊する生の引用符が出力に現れないこと。
#[test]
fn render_component_html_escapes_xss_payload_in_attribute_value() {
    let mut state = AppState::new();
    let payload = "\" onmouseover=\"alert(1)\" data-x=\"'&";

    assert!(dispatch(&mut state, "set_draft", payload));

    let html = render_component_html(&state);

    assert!(
        !html.contains("onmouseover=\"alert(1)\""),
        "属性値の生の引用符による属性注入が発生してはならない: {html}"
    );
    assert!(
        html.contains("&quot;"),
        "二重引用符がエスケープされること: {html}"
    );
}

/// 未知アクションの安全側 no-op: `dispatch` が `false` を返した場合、
/// `render_component_html` の出力が dispatch 前と変わらないこと
/// （`fandhe-frontend-interactive` 不変条件 4 の継承確認、実装計画 §5-3）。
#[test]
fn render_component_html_is_unchanged_after_unknown_action_noop() {
    let mut state = AppState::new();
    let before = render_component_html(&state);

    let dispatched = dispatch(&mut state, "unknown_action", "payload");

    let after = render_component_html(&state);

    assert!(!dispatched, "未知アクションは dispatch が false を返すこと");
    assert_eq!(before, after, "未知アクション後も描画出力が不変であること");
}

/// REQ-1 回帰: `set_draft` → `add_item` 経路でもエスケープ済みペイロードのみが出力される。
#[test]
fn render_component_html_escapes_xss_payload_after_add_item_dispatch() {
    let mut state = AppState::new();
    let payload = "<script>alert(1)</script>";

    assert!(dispatch(&mut state, "set_draft", payload));
    assert!(dispatch(&mut state, "add_item", ""));

    let html = render_component_html(&state);
    assert!(!html.contains("<script>alert"), "{html}");
    assert!(html.contains("&lt;script&gt;alert"), "{html}");
}
